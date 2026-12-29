use crate::db::get_app_data_dir;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::{STANDARD as B64_STD, URL_SAFE_NO_PAD as B64_URL};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL, S_FALSE, S_OK};
use windows::Win32::Security::Cryptography::{
    BCryptGenRandom, CryptProtectData, CryptUnprotectData, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    CRYPT_INTEGER_BLOB,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const BUNDLED_OAUTH_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/bundled_oauth.json"));
const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/userinfo.email";
const FOLDER_NAME: &str = "Pomo Pomo";
const REMOTE_FILE_NAME: &str = "study.db";
const TASKS_API_BASE: &str = "https://tasks.googleapis.com/tasks/v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthState {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at: i64,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub folder_id: String,
    #[serde(default)]
    pub file_id: String,
    #[serde(default = "default_true")]
    pub auto_sync: bool,
    #[serde(default)]
    pub granted_scope: String,
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub last_sync_error: String,
}

fn default_true() -> bool {
    true
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            expires_at: 0,
            email: String::new(),
            folder_id: String::new(),
            file_id: String::new(),
            auto_sync: true,
            granted_scope: String::new(),
            last_sync_at: None,
            last_sync_error: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct DriveStatus {
    pub connected: bool,
    pub tasks_authorized: bool,
    pub email: String,
    pub auto_sync: bool,
    pub last_sync_at: Option<String>,
    pub last_sync_error: String,
    pub syncing: bool,
    #[allow(dead_code)]
    pub folder_id: String,
    pub folder_name: String,
    pub file_name: String,
}

#[derive(Clone, Debug)]
pub struct TaskListItem {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct GoogleTaskItem {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub completed: bool,
    pub due: String,
}

#[derive(Deserialize)]
struct BundledCreds {
    #[serde(rename = "clientId", alias = "client_id", default)]
    client_id: String,
    #[serde(rename = "clientSecret", alias = "client_secret", default)]
    client_secret: String,
}

#[derive(Serialize, Deserialize)]
struct AuthWrapper {
    encrypted: bool,
    data: String,
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    unsafe {
        let _ = BCryptGenRandom(None, &mut buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    buf
}

fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&mut in_blob, None, None, None, None, 0, &mut out_blob)
            .map_err(|e| format!("DPAPI protect failed: {e}"))?;
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(HLOCAL(out_blob.pbData as _));
        Ok(vec)
    }
}

fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&mut in_blob, None, None, None, None, 0, &mut out_blob)
            .map_err(|e| format!("DPAPI unprotect failed: {e}"))?;
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(HLOCAL(out_blob.pbData as _));
        Ok(vec)
    }
}

fn build_http_agent(timeout_secs: u64) -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new()
        .map_err(|e| format!("Failed initializing Windows TLS: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .tls_connector(Arc::new(tls))
        .build())
}

fn open_url_in_browser(url: &str) -> Result<(), String> {
    let wide: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    unsafe {
        let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let hinst = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if co == S_OK || co == S_FALSE {
            CoUninitialize();
        }
        if (hinst.0 as usize) <= 32 {
            return Err(format!(
                "Failed to open browser window for Google sign-in (ShellExecute code {}).",
                hinst.0 as usize
            ));
        }
    }
    Ok(())
}

/// Ensures accepted socket is blocking (Windows inherits non-blocking mode from listener)
/// and reads the complete HTTP request header block.
fn read_loopback_http_request(stream: &mut TcpStream) -> String {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n")
                    || buf.windows(2).any(|w| w == b"\n\n")
                    || buf.len() >= 32768
                {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn write_http_response(stream: &mut TcpStream, status_line: &str, content_type: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn escape_drive_query(val: &str) -> String {
    val.replace('\\', "\\\\").replace('\'', "\\'")
}

fn now_epoch_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn render_oauth_callback_html(success: bool, detail: &str) -> String {
    let title = if success {
        "Google Connected"
    } else {
        "Connection Failed"
    };
    let badge = if success { "CONNECTED" } else { "ERROR" };
    let accent = if success { "#22c55e" } else { "#f43f5e" };
    let safe_detail = html_escape(detail);
    format!(
        "<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"UTF-8\">
  <title>Pomo Pomo — {title}</title>
  <style>
    body {{
      margin: 0;
      min-height: 100vh;
      display: grid;
      place-items: center;
      background: #0d1118;
      color: #f8fafc;
      font-family: 'Segoe UI', system-ui, sans-serif;
    }}
    .card {{
      max-width: 420px;
      padding: 28px 32px;
      border-radius: 14px;
      background: #141a25;
      border: 1px solid rgba(255,255,255,0.12);
      text-align: center;
      box-shadow: 0 18px 40px rgba(0,0,0,0.45);
    }}
    .badge {{
      display: inline-block;
      padding: 4px 12px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 700;
      color: {accent};
      background: rgba(255,255,255,0.06);
      border: 1px solid {accent};
      margin-bottom: 12px;
    }}
    h1 {{ font-size: 20px; margin: 0 0 8px; }}
    p {{ font-size: 13.5px; color: #94a3b8; margin: 0; line-height: 1.5; }}
  </style>
</head>
<body>
  <div class=\"card\">
    <div class=\"badge\">{badge}</div>
    <h1>{title}</h1>
    <p>{safe_detail}</p>
  </div>
</body>
</html>"
    )
}

fn parse_query_params(raw_query: &str) -> Vec<(String, String)> {
    raw_query
        .split('&')
        .filter(|s| !s.is_empty())
        .map(|pair| {
            let mut parts = pair.splitn(2, '=');
            let k = parts.next().unwrap_or("");
            let v = parts.next().unwrap_or("");
            let dk = urlencoding::decode(k).map(|x| x.into_owned()).unwrap_or_else(|_| k.to_string());
            let dv = urlencoding::decode(&v.replace('+', " "))
                .map(|x| x.into_owned())
                .unwrap_or_else(|_| v.to_string());
            (dk, dv)
        })
        .collect()
}

pub struct GoogleDriveSync {
    auth_file_path: PathBuf,
    legacy_auth_path: PathBuf,
    local_state_path: PathBuf,
    state: Mutex<AuthState>,
    sync_in_flight: Arc<Mutex<bool>>,
}

impl GoogleDriveSync {
    pub fn new() -> Self {
        let dir = get_app_data_dir();
        let auth_file_path = dir.join("gdrive-auth-native.dat");
        let legacy_auth_path = dir.join("gdrive-auth.dat");
        let local_state_path = dir.join("Local State");

        let mut mgr = Self {
            auth_file_path,
            legacy_auth_path,
            local_state_path,
            state: Mutex::new(AuthState::default()),
            sync_in_flight: Arc::new(Mutex::new(false)),
        };
        let loaded = mgr.load_initial_state();
        *mgr.state.lock().unwrap() = loaded;
        mgr
    }

    fn load_initial_state(&mut self) -> AuthState {
        if self.auth_file_path.exists() {
            if let Ok(raw) = fs::read_to_string(&self.auth_file_path) {
                if let Ok(wrapper) = serde_json::from_str::<AuthWrapper>(&raw) {
                    if let Ok(bytes) = B64_STD.decode(wrapper.data.trim()) {
                        let plain_bytes = if wrapper.encrypted {
                            dpapi_unprotect(&bytes).ok()
                        } else {
                            Some(bytes)
                        };
                        if let Some(pb) = plain_bytes {
                            if let Ok(st) = serde_json::from_slice::<AuthState>(&pb) {
                                return st;
                            }
                        }
                    }
                }
            }
        }

        // Try read-only migration from Electron's gdrive-auth.dat + Chromium Local State
        if let Some(migrated) = self.try_read_electron_auth() {
            return migrated;
        }

        AuthState::default()
    }

    fn try_read_electron_auth(&self) -> Option<AuthState> {
        let raw = fs::read_to_string(&self.legacy_auth_path).ok()?;
        let wrapper: AuthWrapper = serde_json::from_str(&raw).ok()?;
        let data = B64_STD.decode(wrapper.data.trim()).ok()?;
        if !wrapper.encrypted {
            return serde_json::from_slice::<AuthState>(&data).ok();
        }
        // Check if plain DPAPI or Chromium v10/v11 AES-GCM
        if data.starts_with(b"v10") || data.starts_with(b"v11") {
            let ls_raw = fs::read_to_string(&self.local_state_path).ok()?;
            let ls_json: serde_json::Value = serde_json::from_str(&ls_raw).ok()?;
            let enc_key_b64 = ls_json
                .get("os_crypt")?
                .get("encrypted_key")?
                .as_str()?;
            let mut enc_key = B64_STD.decode(enc_key_b64).ok()?;
            if enc_key.starts_with(b"DPAPI") {
                enc_key = enc_key[5..].to_vec();
            }
            let key = dpapi_unprotect(&enc_key).ok()?;
            if key.len() != 32 || data.len() < 3 + 12 + 16 {
                return None;
            }
            let cipher = Aes256Gcm::new_from_slice(&key).ok()?;
            let nonce = Nonce::from_slice(&data[3..15]);
            let plain = cipher.decrypt(nonce, &data[15..]).ok()?;
            return serde_json::from_slice::<AuthState>(&plain).ok();
        }
        let plain = dpapi_unprotect(&data).ok()?;
        serde_json::from_slice::<AuthState>(&plain).ok()
    }

    fn save_state(&self, st: &AuthState) {
        if let Some(parent) = self.auth_file_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let Ok(json_bytes) = serde_json::to_vec(st) else {
            return;
        };
        let wrapper = match dpapi_protect(&json_bytes) {
            Ok(enc) => AuthWrapper {
                encrypted: true,
                data: B64_STD.encode(enc),
            },
            Err(_) => AuthWrapper {
                encrypted: false,
                data: B64_STD.encode(json_bytes),
            },
        };
        if let Ok(out) = serde_json::to_string(&wrapper) {
            let tmp = PathBuf::from(format!("{}.tmp", self.auth_file_path.display()));
            if fs::write(&tmp, out).is_ok() {
                let _ = fs::rename(&tmp, &self.auth_file_path);
            }
        }
    }

    fn effective_credentials(&self, st: &AuthState) -> (String, String) {
        let mut bundled = BundledCreds {
            client_id: String::new(),
            client_secret: String::new(),
        };
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for p in [
                    dir.join("gdrive-oauth.json"),
                    dir.join("resources").join("gdrive-oauth.json"),
                ] {
                    if let Ok(raw) = fs::read_to_string(p) {
                        if let Ok(parsed) = serde_json::from_str::<BundledCreds>(&raw) {
                            bundled = parsed;
                            break;
                        }
                    }
                }
            }
        }
        if bundled.client_id.is_empty() {
            if let Ok(parsed) = serde_json::from_str::<BundledCreds>(BUNDLED_OAUTH_JSON) {
                bundled = parsed;
            }
        }
        let cid = if !st.client_id.is_empty() {
            st.client_id.clone()
        } else if !bundled.client_id.is_empty() {
            bundled.client_id
        } else {
            std::env::var("POMO_GDRIVE_CLIENT_ID").unwrap_or_default()
        };
        let csec = if !st.client_secret.is_empty() {
            st.client_secret.clone()
        } else if !bundled.client_secret.is_empty() {
            bundled.client_secret
        } else {
            std::env::var("POMO_GDRIVE_CLIENT_SECRET").unwrap_or_default()
        };
        (cid, csec)
    }

    fn status_from_state(st: &AuthState, syncing: bool) -> DriveStatus {
        let connected = !st.refresh_token.is_empty();
        let tasks_authorized = if !connected {
            false
        } else if st.granted_scope.is_empty() {
            true
        } else {
            st.granted_scope.contains("https://www.googleapis.com/auth/tasks")
        };
        DriveStatus {
            connected,
            tasks_authorized,
            email: st.email.clone(),
            auto_sync: st.auto_sync,
            last_sync_at: st.last_sync_at.clone(),
            last_sync_error: st.last_sync_error.clone(),
            syncing,
            folder_id: st.folder_id.clone(),
            folder_name: FOLDER_NAME.to_string(),
            file_name: REMOTE_FILE_NAME.to_string(),
        }
    }

    pub fn get_status(&self) -> DriveStatus {
        let st = self.state.lock().unwrap();
        let syncing = *self.sync_in_flight.lock().unwrap();
        Self::status_from_state(&st, syncing)
    }

    pub fn is_connected(&self) -> bool {
        !self.state.lock().unwrap().refresh_token.is_empty()
    }

    pub fn set_auto_sync(&self, enabled: bool) -> DriveStatus {
        let mut st = self.state.lock().unwrap();
        st.auto_sync = enabled;
        self.save_state(&st);
        let syncing = *self.sync_in_flight.lock().unwrap();
        Self::status_from_state(&st, syncing)
    }

    pub fn disconnect(&self) -> DriveStatus {
        let mut st = self.state.lock().unwrap();
        st.access_token.clear();
        st.refresh_token.clear();
        st.expires_at = 0;
        st.email.clear();
        st.folder_id.clear();
        st.file_id.clear();
        st.granted_scope.clear();
        st.last_sync_error.clear();
        self.save_state(&st);
        let syncing = *self.sync_in_flight.lock().unwrap();
        Self::status_from_state(&st, syncing)
    }

    pub fn open_drive_folder_in_browser(&self) {
        let folder_id = self.state.lock().unwrap().folder_id.clone();
        let url = if folder_id.is_empty() {
            "https://drive.google.com".to_string()
        } else {
            format!(
                "https://drive.google.com/drive/folders/{}",
                urlencoding::encode(&folder_id)
            )
        };
        let _ = open_url_in_browser(&url);
    }

    pub fn connect(&self) -> Result<DriveStatus, String> {
        let res = self.connect_inner();
        if let Err(ref err) = res {
            let mut st = self.state.lock().unwrap();
            st.last_sync_error = err.clone();
        }
        res
    }

    fn connect_inner(&self) -> Result<DriveStatus, String> {
        let (client_id, client_secret) = {
            let st = self.state.lock().unwrap();
            self.effective_credentials(&st)
        };
        if client_id.is_empty() {
            return Err("Google Drive OAuth credentials are missing.".to_string());
        }

        let verifier = B64_URL.encode(random_bytes(32));
        let challenge_hash = Sha256::digest(verifier.as_bytes());
        let challenge = B64_URL.encode(challenge_hash);
        let expected_state = B64_URL.encode(random_bytes(16));

        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed starting local OAuth callback listener: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed getting callback port: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Listener config error: {e}"))?;

        let redirect_uri = format!("http://127.0.0.1:{port}/oauth2callback");
        let auth_url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=select_account%20consent&code_challenge={}&code_challenge_method=S256&state={}",
            urlencoding::encode(&client_id),
            urlencoding::encode(&redirect_uri),
            urlencoding::encode(DRIVE_SCOPE),
            urlencoding::encode(&challenge),
            urlencoding::encode(&expected_state),
        );
        open_url_in_browser(&auth_url)?;

        let deadline = Instant::now() + Duration::from_secs(180);
        let mut auth_code: Option<String> = None;

        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let req = read_loopback_http_request(&mut stream);
                    let first_line = req.lines().next().unwrap_or("");
                    if first_line.trim().is_empty() {
                        continue;
                    }
                    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("/");
                    let (req_path, raw_query) = match path_and_query.split_once('?') {
                        Some((p, q)) => (p, q),
                        None => (path_and_query, ""),
                    };

                    if req_path == "/favicon.ico" {
                        write_http_response(&mut stream, "204 No Content", "text/plain", "");
                        continue;
                    }

                    if req_path != "/oauth2callback" {
                        write_http_response(&mut stream, "404 Not Found", "text/plain", "Not found");
                        continue;
                    }

                    let params = parse_query_params(raw_query);
                    let find_param = |name: &str| -> Option<String> {
                        params.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
                    };

                    if let Some(err) = find_param("error") {
                        let html = render_oauth_callback_html(
                            false,
                            &format!("Google sign-in was cancelled or denied ({err})."),
                        );
                        write_http_response(
                            &mut stream,
                            "400 Bad Request",
                            "text/html; charset=utf-8",
                            &html,
                        );
                        return Err(format!("Google authorization failed: {err}"));
                    }

                    let state = find_param("state").unwrap_or_default();
                    let code = find_param("code").unwrap_or_default();
                    if code.is_empty() || state != expected_state {
                        let html = render_oauth_callback_html(
                            false,
                            "Invalid authorization state. Please try connecting again.",
                        );
                        write_http_response(
                            &mut stream,
                            "400 Bad Request",
                            "text/html; charset=utf-8",
                            &html,
                        );
                        return Err("Invalid OAuth state received.".to_string());
                    }

                    let html = render_oauth_callback_html(
                        true,
                        "Pomo Pomo now has access to its \"Pomo Pomo\" folder in your Google Drive. You can close this tab and return to the app.",
                    );
                    write_http_response(
                        &mut stream,
                        "200 OK",
                        "text/html; charset=utf-8",
                        &html,
                    );
                    auth_code = Some(code);
                    break;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(60));
                }
                Err(e) => return Err(format!("OAuth listener error: {e}")),
            }
        }

        let code = auth_code.ok_or_else(|| "Google sign-in timed out after 3 minutes.".to_string())?;

        let mut form: Vec<(&str, &str)> = vec![
            ("code", &code),
            ("client_id", &client_id),
            ("redirect_uri", &redirect_uri),
            ("grant_type", "authorization_code"),
            ("code_verifier", &verifier),
        ];
        if !client_secret.is_empty() {
            form.push(("client_secret", &client_secret));
        }

        let agent = build_http_agent(20)?;
        let token_json: serde_json::Value = match agent
            .post("https://oauth2.googleapis.com/token")
            .send_form(&form)
        {
            Ok(resp) => resp
                .into_json()
                .map_err(|e| format!("Invalid OAuth token JSON: {e}"))?,
            Err(ureq::Error::Status(_, resp)) => {
                let txt = resp.into_string().unwrap_or_default();
                let msg = serde_json::from_str::<serde_json::Value>(&txt)
                    .ok()
                    .and_then(|v| {
                        v.get("error_description")
                            .or_else(|| v.get("error"))
                            .and_then(|x| x.as_str())
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| "Failed to exchange authorization code.".to_string());
                return Err(msg);
            }
            Err(e) => return Err(format!("Token request failed: {e}")),
        };

        let access_token = token_json
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "No access_token returned by Google.".to_string())?
            .to_string();
        let refresh_token = token_json
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let granted_scope = token_json
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or(DRIVE_SCOPE)
            .to_string();
        let expires_in = token_json
            .get("expires_in")
            .and_then(|v| v.as_i64())
            .unwrap_or(3600);

        let mut email = String::new();
        if let Ok(info_resp) = agent
            .get("https://www.googleapis.com/oauth2/v2/userinfo")
            .set("Authorization", &format!("Bearer {access_token}"))
            .call()
        {
            if let Ok(info_json) = info_resp.into_json::<serde_json::Value>() {
                if let Some(em) = info_json.get("email").and_then(|v| v.as_str()) {
                    email = em.to_string();
                }
            }
        }

        let mut st = self.state.lock().unwrap();
        st.access_token = access_token;
        if let Some(rt) = refresh_token {
            st.refresh_token = rt;
        }
        st.granted_scope = granted_scope;
        st.expires_at = now_epoch_ms() + (expires_in - 60).max(60) * 1000;
        st.last_sync_error.clear();
        if !email.is_empty() {
            st.email = email;
        }
        self.save_state(&st);
        let syncing = *self.sync_in_flight.lock().unwrap();
        Ok(Self::status_from_state(&st, syncing))
    }

    pub fn get_valid_access_token(&self) -> Result<String, String> {
        let (refresh_token, access_token, expires_at, client_id, client_secret) = {
            let st = self.state.lock().unwrap();
            let (cid, csec) = self.effective_credentials(&st);
            (
                st.refresh_token.clone(),
                st.access_token.clone(),
                st.expires_at,
                cid,
                csec,
            )
        };
        if refresh_token.is_empty() {
            return Err("Google Drive is not connected.".to_string());
        }
        if !access_token.is_empty() && now_epoch_ms() < expires_at {
            return Ok(access_token);
        }
        if client_id.is_empty() {
            return Err("Missing Google OAuth Client ID.".to_string());
        }

        let mut form: Vec<(&str, &str)> = vec![
            ("client_id", &client_id),
            ("refresh_token", &refresh_token),
            ("grant_type", "refresh_token"),
        ];
        if !client_secret.is_empty() {
            form.push(("client_secret", &client_secret));
        }

        let agent = build_http_agent(20)?;
        let json: serde_json::Value = match agent
            .post("https://oauth2.googleapis.com/token")
            .send_form(&form)
        {
            Ok(resp) => resp
                .into_json()
                .map_err(|e| format!("Invalid token refresh JSON: {e}"))?,
            Err(ureq::Error::Status(_, resp)) => {
                let txt = resp.into_string().unwrap_or_default();
                let parsed = serde_json::from_str::<serde_json::Value>(&txt).ok();
                let err_code = parsed
                    .as_ref()
                    .and_then(|v| v.get("error"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if err_code == "invalid_grant" {
                    self.disconnect();
                    return Err(
                        "Google Drive authorization expired or was revoked. Please reconnect."
                            .to_string(),
                    );
                }
                let msg = parsed
                    .as_ref()
                    .and_then(|v| {
                        v.get("error_description")
                            .or_else(|| v.get("error"))
                            .and_then(|x| x.as_str())
                    })
                    .unwrap_or("Failed to refresh Google Drive access token.")
                    .to_string();
                return Err(msg);
            }
            Err(e) => return Err(format!("Token refresh network error: {e}")),
        };

        let new_token = json
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Failed to refresh Google Drive access token.".to_string())?
            .to_string();
        let expires_in = json
            .get("expires_in")
            .and_then(|v| v.as_i64())
            .unwrap_or(3600);

        let mut st = self.state.lock().unwrap();
        st.access_token = new_token.clone();
        st.expires_at = now_epoch_ms() + (expires_in - 60).max(60) * 1000;
        self.save_state(&st);
        Ok(new_token)
    }

    fn drive_json(
        url: &str,
        token: &str,
        method: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<(u16, Option<serde_json::Value>), String> {
        let agent = build_http_agent(20)?;
        let mut req = agent
            .request(method, url)
            .set("Authorization", &format!("Bearer {token}"));

        let resp_res = if let Some(b) = body {
            req = req.set("Content-Type", "application/json; charset=utf-8");
            req.send_json(b.clone())
        } else {
            req.call()
        };

        match resp_res {
            Ok(resp) => {
                let status = resp.status();
                let txt = resp.into_string().unwrap_or_default();
                let json = serde_json::from_str::<serde_json::Value>(&txt).ok();
                Ok((status, json))
            }
            Err(ureq::Error::Status(status, resp)) => {
                let txt = resp.into_string().unwrap_or_default();
                let json = serde_json::from_str::<serde_json::Value>(&txt).ok();
                Ok((status, json))
            }
            Err(e) => Err(format!("Network error: {e}")),
        }
    }

    fn ensure_app_folder(&self, token: &str) -> Result<String, String> {
        let saved_folder = self.state.lock().unwrap().folder_id.clone();
        if !saved_folder.is_empty() {
            let url = format!(
                "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,trashed",
                urlencoding::encode(&saved_folder)
            );
            if let Ok((200, Some(v))) = Self::drive_json(&url, token, "GET", None) {
                if !v.get("trashed").and_then(|x| x.as_bool()).unwrap_or(false) {
                    return Ok(saved_folder);
                }
            }
            let mut st = self.state.lock().unwrap();
            st.folder_id.clear();
            st.file_id.clear();
            self.save_state(&st);
        }

        let q = format!(
            "name = '{}' and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
            escape_drive_query(FOLDER_NAME)
        );
        let list_url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)&spaces=drive&pageSize=1",
            urlencoding::encode(&q)
        );
        if let Ok((200, Some(v))) = Self::drive_json(&list_url, token, "GET", None) {
            if let Some(id) = v
                .get("files")
                .and_then(|f| f.as_array())
                .and_then(|arr| arr.first())
                .and_then(|x| x.get("id"))
                .and_then(|x| x.as_str())
            {
                let mut st = self.state.lock().unwrap();
                st.folder_id = id.to_string();
                self.save_state(&st);
                return Ok(id.to_string());
            }
        }

        let body = serde_json::json!({
            "name": FOLDER_NAME,
            "mimeType": "application/vnd.google-apps.folder"
        });
        let (status, json) = Self::drive_json(
            "https://www.googleapis.com/drive/v3/files?fields=id,name",
            token,
            "POST",
            Some(&body),
        )?;
        if !(200..300).contains(&status) {
            let msg = json
                .as_ref()
                .and_then(|v| v.get("error"))
                .and_then(|v| v.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("Could not create \"Pomo Pomo\" folder in Google Drive.");
            return Err(msg.to_string());
        }
        let id = json
            .as_ref()
            .and_then(|v| v.get("id"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Folder ID missing from Drive response.".to_string())?
            .to_string();

        let mut st = self.state.lock().unwrap();
        st.folder_id = id.clone();
        self.save_state(&st);
        Ok(id)
    }

    fn find_remote_db_file(&self, token: &str, folder_id: &str) -> Result<Option<String>, String> {
        let saved_file = self.state.lock().unwrap().file_id.clone();
        if !saved_file.is_empty() {
            let url = format!(
                "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,trashed",
                urlencoding::encode(&saved_file)
            );
            if let Ok((200, Some(v))) = Self::drive_json(&url, token, "GET", None) {
                if !v.get("trashed").and_then(|x| x.as_bool()).unwrap_or(false) {
                    return Ok(Some(saved_file));
                }
            }
            let mut st = self.state.lock().unwrap();
            st.file_id.clear();
            self.save_state(&st);
        }

        let q = format!(
            "name = '{}' and '{}' in parents and trashed = false",
            escape_drive_query(REMOTE_FILE_NAME),
            escape_drive_query(folder_id)
        );
        let list_url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,modifiedTime,size)&spaces=drive&orderBy=modifiedTime%20desc&pageSize=1",
            urlencoding::encode(&q)
        );
        let (status, json) = Self::drive_json(&list_url, token, "GET", None)?;
        if status == 200 {
            if let Some(id) = json
                .as_ref()
                .and_then(|v| v.get("files"))
                .and_then(|f| f.as_array())
                .and_then(|arr| arr.first())
                .and_then(|x| x.get("id"))
                .and_then(|x| x.as_str())
            {
                let mut st = self.state.lock().unwrap();
                st.file_id = id.to_string();
                self.save_state(&st);
                return Ok(Some(id.to_string()));
            }
        }
        Ok(None)
    }

    pub fn sync_up_bytes(&self, db_bytes: &[u8], local_has_data: bool) -> Result<bool, String> {
        {
            let mut guard = self.sync_in_flight.lock().unwrap();
            if *guard {
                return Ok(false);
            }
            *guard = true;
        }

        let res = (|| -> Result<bool, String> {
            let token = self.get_valid_access_token()?;
            let folder_id = self.ensure_app_folder(&token)?;
            let existing = self.find_remote_db_file(&token, &folder_id)?;
            if existing.is_some() && !local_has_data {
                return Err(
                    "Local database is empty while a backup exists on Google Drive. Use Restore first."
                        .to_string(),
                );
            }

            let boundary_bytes = random_bytes(12);
            let mut boundary = String::from("pomo_pomo_");
            for b in boundary_bytes {
                boundary.push_str(&format!("{b:02x}"));
            }

            let metadata = if existing.is_some() {
                serde_json::json!({ "name": REMOTE_FILE_NAME })
            } else {
                serde_json::json!({ "name": REMOTE_FILE_NAME, "parents": [folder_id] })
            };
            let meta_str = serde_json::to_string(&metadata).unwrap();

            let mut body = Vec::with_capacity(db_bytes.len() + 512);
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta_str}\r\n--{boundary}\r\nContent-Type: application/x-sqlite3\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(db_bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

            let (method, upload_url) = if let Some(ref fid) = existing {
                (
                    "PATCH",
                    format!(
                        "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=multipart&fields=id,name,modifiedTime,size",
                        urlencoding::encode(fid)
                    ),
                )
            } else {
                (
                    "POST",
                    "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,modifiedTime,size".to_string(),
                )
            };

            let agent = build_http_agent(30)?;
            let resp_res = agent
                .request(method, &upload_url)
                .set("Authorization", &format!("Bearer {token}"))
                .set(
                    "Content-Type",
                    &format!("multipart/related; boundary={boundary}"),
                )
                .send_bytes(&body);

            let (status, json) = match resp_res {
                Ok(r) => {
                    let s = r.status();
                    let t = r.into_string().unwrap_or_default();
                    (s, serde_json::from_str::<serde_json::Value>(&t).ok())
                }
                Err(ureq::Error::Status(s, r)) => {
                    let t = r.into_string().unwrap_or_default();
                    (s, serde_json::from_str::<serde_json::Value>(&t).ok())
                }
                Err(e) => return Err(format!("Upload error: {e}")),
            };

            if !(200..300).contains(&status) {
                let msg = json
                    .as_ref()
                    .and_then(|v| v.get("error"))
                    .and_then(|v| v.get("message"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("Google Drive upload failed (HTTP {status})."));
                return Err(msg);
            }

            let file_id = json
                .as_ref()
                .and_then(|v| v.get("id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Google Drive upload returned no file ID.".to_string())?
                .to_string();

            let mut st = self.state.lock().unwrap();
            st.file_id = file_id;
            st.last_sync_at = Some(
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            );
            st.last_sync_error.clear();
            self.save_state(&st);
            Ok(true)
        })();

        *self.sync_in_flight.lock().unwrap() = false;
        if let Err(ref err) = res {
            let mut st = self.state.lock().unwrap();
            st.last_sync_error = err.clone();
            self.save_state(&st);
        }
        res
    }

    pub fn sync_down_to_file(&self, temp_target: &Path) -> Result<bool, String> {
        {
            let mut guard = self.sync_in_flight.lock().unwrap();
            if *guard {
                return Ok(false);
            }
            *guard = true;
        }

        let res = (|| -> Result<bool, String> {
            let token = self.get_valid_access_token()?;
            let folder_id = self.ensure_app_folder(&token)?;
            let Some(file_id) = self.find_remote_db_file(&token, &folder_id)? else {
                return Ok(false);
            };

            let agent = build_http_agent(30)?;
            let dl_url = format!(
                "https://www.googleapis.com/drive/v3/files/{}?alt=media",
                urlencoding::encode(&file_id)
            );
            let resp = agent
                .get(&dl_url)
                .set("Authorization", &format!("Bearer {token}"))
                .call()
                .map_err(|e| format!("Failed downloading study.db from Google Drive: {e}"))?;

            let mut bytes = Vec::new();
            resp.into_reader()
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Failed reading Drive stream: {e}"))?;

            if !bytes.starts_with(b"SQLite format 3") {
                return Err(
                    "Downloaded file from Google Drive is not a valid SQLite database.".to_string(),
                );
            }

            if let Some(parent) = temp_target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(temp_target, &bytes)
                .map_err(|e| format!("Failed saving downloaded study.db: {e}"))?;

            let mut st = self.state.lock().unwrap();
            st.last_sync_at = Some(
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            );
            st.last_sync_error.clear();
            self.save_state(&st);
            Ok(true)
        })();

        *self.sync_in_flight.lock().unwrap() = false;
        if let Err(ref err) = res {
            let mut st = self.state.lock().unwrap();
            st.last_sync_error = err.clone();
            self.save_state(&st);
        }
        res
    }

    fn tasks_request(
        &self,
        path_suffix: &str,
        method: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, String> {
        let token = self.get_valid_access_token()?;
        let url = format!("{TASKS_API_BASE}{path_suffix}");
        let (status, json) = Self::drive_json(&url, &token, method, body)?;
        if (200..300).contains(&status) {
            return Ok(json.unwrap_or(serde_json::Value::Object(Default::default())));
        }
        let msg = json
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(|v| v.get("message"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Google Tasks HTTP {status}"));
        let lower = msg.to_lowercase();
        if status == 403
            && (lower.contains("scope") || lower.contains("permission") || lower.contains("insufficient"))
        {
            let mut st = self.state.lock().unwrap();
            st.granted_scope = "https://www.googleapis.com/auth/drive.file".to_string();
            self.save_state(&st);
            return Err(
                "Google Tasks permission is missing on this connection. Click Reconnect to authorize Tasks."
                    .to_string(),
            );
        }
        Err(msg)
    }

    pub fn get_task_lists(&self) -> Result<Vec<TaskListItem>, String> {
        let data = self.tasks_request("/users/@me/lists?maxResults=50", "GET", None)?;
        let items = data
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(items
            .into_iter()
            .filter_map(|it| {
                let id = it.get("id")?.as_str()?.to_string();
                let title = it
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("Untitled List")
                    .to_string();
                Some(TaskListItem { id, title })
            })
            .collect())
    }

    pub fn get_tasks(&self, list_id: &str, show_completed: bool) -> Result<Vec<GoogleTaskItem>, String> {
        let clean_list = if list_id.is_empty() { "@default" } else { list_id };
        let path = format!(
            "/lists/{}/tasks?showCompleted={}&showHidden=false&maxResults=100",
            urlencoding::encode(clean_list),
            if show_completed { "true" } else { "false" }
        );
        let data = self.tasks_request(&path, "GET", None)?;
        let items = data
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(items
            .into_iter()
            .filter_map(|t| {
                if t.get("deleted").and_then(|d| d.as_bool()).unwrap_or(false) {
                    return None;
                }
                let title = t.get("title").and_then(|v| v.as_str())?.to_string();
                if title.is_empty() {
                    return None;
                }
                let id = t.get("id").and_then(|v| v.as_str())?.to_string();
                let notes = t
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let status = t
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("needsAction");
                let due = t
                    .get("due")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                Some(GoogleTaskItem {
                    id,
                    title,
                    notes,
                    completed: status == "completed",
                    due,
                })
            })
            .collect())
    }

    pub fn create_task(&self, list_id: &str, title: &str) -> Result<GoogleTaskItem, String> {
        let clean_title = title.trim();
        if clean_title.is_empty() {
            return Err("Task title cannot be empty.".to_string());
        }
        let clean_list = if list_id.is_empty() { "@default" } else { list_id };
        let path = format!("/lists/{}/tasks", urlencoding::encode(clean_list));
        let body = serde_json::json!({ "title": clean_title });
        let t = self.tasks_request(&path, "POST", Some(&body))?;
        Ok(GoogleTaskItem {
            id: t
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            title: t
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(clean_title)
                .to_string(),
            notes: t
                .get("notes")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            completed: t
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("needsAction")
                == "completed",
            due: t
                .get("due")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
    }

    pub fn update_task_status(
        &self,
        list_id: &str,
        task_id: &str,
        completed: bool,
    ) -> Result<GoogleTaskItem, String> {
        if task_id.is_empty() {
            return Err("Missing task id.".to_string());
        }
        let clean_list = if list_id.is_empty() { "@default" } else { list_id };
        let path = format!(
            "/lists/{}/tasks/{}",
            urlencoding::encode(clean_list),
            urlencoding::encode(task_id)
        );
        let body = if completed {
            serde_json::json!({
                "status": "completed",
                "completed": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            })
        } else {
            serde_json::json!({
                "status": "needsAction",
                "completed": serde_json::Value::Null
            })
        };
        let t = self.tasks_request(&path, "PATCH", Some(&body))?;
        Ok(GoogleTaskItem {
            id: t
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or(task_id)
                .to_string(),
            title: t
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            notes: t
                .get("notes")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            completed: t
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or(if completed { "completed" } else { "needsAction" })
                == "completed",
            due: t
                .get("due")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_http_agent_and_html_escape() {
        assert!(build_http_agent(10).is_ok());
        let html = render_oauth_callback_html(false, "<script>alert('x')</script>");
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn test_loopback_handles_nonblocking_preconnect_favicon_and_delayed_get() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).expect("set nonblocking");

        let client = std::thread::spawn(move || {
            // 1. Speculative 0-byte preconnect socket closed immediately
            let _ = TcpStream::connect(("127.0.0.1", port)).unwrap();

            // 2. Favicon request
            let mut s2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s2.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .unwrap();
            let mut r2 = String::new();
            let _ = s2.read_to_string(&mut r2);
            assert!(r2.starts_with("HTTP/1.1 204 No Content"));

            // 3. Delayed + split OAuth callback GET (exposes Winsock inherited nonblocking bug)
            let mut s3 = TcpStream::connect(("127.0.0.1", port)).unwrap();
            std::thread::sleep(Duration::from_millis(80));
            s3.write_all(b"GET /oauth2callback?code=ok_123").unwrap();
            s3.flush().unwrap();
            std::thread::sleep(Duration::from_millis(40));
            s3.write_all(b"&state=st_xyz HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .unwrap();
            s3.flush().unwrap();
            let mut r3 = String::new();
            let _ = s3.read_to_string(&mut r3);
            assert!(r3.starts_with("HTTP/1.1 200 OK"));
        });

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut got = None;
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let req = read_loopback_http_request(&mut stream);
                    let first = req.lines().next().unwrap_or("");
                    if first.trim().is_empty() {
                        continue;
                    }
                    let path_q = first.split_whitespace().nth(1).unwrap_or("/");
                    let (p, q) = path_q.split_once('?').unwrap_or((path_q, ""));
                    if p == "/favicon.ico" {
                        write_http_response(&mut stream, "204 No Content", "text/plain", "");
                        continue;
                    }
                    if p == "/oauth2callback" {
                        let params = parse_query_params(q);
                        write_http_response(&mut stream, "200 OK", "text/html", "ok");
                        got = Some(params);
                        break;
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("accept failed: {e}"),
            }
        }

        client.join().unwrap();
        let params = got.expect("expected oauth2callback params");
        assert!(params.iter().any(|(k, v)| k == "code" && v == "ok_123"));
        assert!(params.iter().any(|(k, v)| k == "state" && v == "st_xyz"));
    }
}
