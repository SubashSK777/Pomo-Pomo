use std::path::{Path, PathBuf};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HGLOBAL, HWND, LPARAM};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::UI::Controls::Dialogs::{
    ChooseColorW, GetOpenFileNameW, GetSaveFileNameW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
    OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::{ILCreateFromPathW, SHOpenFolderAndSelectItems};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDNO, IDYES, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNOCANCEL,
};

pub fn pick_color_dialog(owner: HWND, initial_rgb_colorref: u32) -> Option<u32> {
    unsafe {
        let mut custom = [COLORREF(0x00221611); 16];
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: owner,
            hInstance: HWND::default(),
            rgbResult: COLORREF(initial_rgb_colorref),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_FULLOPEN | CC_RGBINIT,
            lCustData: LPARAM(0),
            lpfnHook: None,
            lpTemplateName: PCWSTR::null(),
        };
        if ChooseColorW(&mut cc).as_bool() {
            Some(cc.rgbResult.0)
        } else {
            None
        }
    }
}

pub fn save_backup_dialog(owner: HWND, default_name: &str) -> Option<PathBuf> {
    unsafe {
        let mut file_buf = vec![0_u16; 1024];
        for (i, ch) in default_name.encode_utf16().take(500).enumerate() {
            file_buf[i] = ch;
        }
        let filter: Vec<u16> = "Pomo Pomo JSON Backup (*.json)\0*.json\0SQLite Database (*.db)\0*.db\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Export Pomo Pomo Study Data\0".encode_utf16().collect();
        let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
        let docs = get_documents_dir();
        let docs_w: Vec<u16> = docs
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrInitialDir: PCWSTR(docs_w.as_ptr()),
            lpstrTitle: PCWSTR(title.as_ptr()),
            lpstrDefExt: PCWSTR(def_ext.as_ptr()),
            Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR,
            ..Default::default()
        };

        if GetSaveFileNameW(&mut ofn).as_bool() {
            let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..end]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }
}

pub fn open_backup_dialog(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let mut file_buf = vec![0_u16; 1024];
        let filter: Vec<u16> =
            "Pomo Pomo Backup or SQLite DB (*.json;*.db)\0*.json;*.db\0\0"
                .encode_utf16()
                .collect();
        let title: Vec<u16> = "Import Pomo Pomo Study Data\0".encode_utf16().collect();
        let docs = get_documents_dir();
        let docs_w: Vec<u16> = docs
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrInitialDir: PCWSTR(docs_w.as_ptr()),
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };

        if GetOpenFileNameW(&mut ofn).as_bool() {
            let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..end]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }
}

pub fn ask_merge_or_replace(owner: HWND, title: &str, detail: &str) -> Option<&'static str> {
    let text = format!("{detail}\n\nYes = Merge (keep existing history & add missing sessions)\nNo = Replace (overwrite local history; backup saved first)\nCancel = Abort");
    let text_w: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let title_w: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let res = MessageBoxW(
            owner,
            PCWSTR(text_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            MB_YESNOCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST,
        );
        if res == IDYES {
            Some("merge")
        } else if res == IDNO {
            Some("replace")
        } else {
            None
        }
    }
}

pub fn copy_text_to_clipboard(owner: HWND, text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let bytes_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(owner).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem): Result<HGLOBAL, _> = GlobalAlloc(GMEM_MOVEABLE, bytes_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        const CF_UNICODETEXT: u32 = 13;
        let ok = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

pub fn reveal_file_in_explorer(path: &Path) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let pidl = ILCreateFromPathW(PCWSTR(wide.as_ptr()));
        if !pidl.is_null() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl as *const _));
        }
        CoUninitialize();
    }
}

fn get_documents_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let docs = PathBuf::from(profile).join("Documents");
        if docs.exists() {
            return docs;
        }
    }
    PathBuf::from(".")
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const STARTUP_VAL_NAME: &str = "Pomo Pomo";

pub fn is_startup_enabled() -> bool {
    let sub: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(Some(0)).collect();
    let name: Vec<u16> = STARTUP_VAL_NAME.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            None,
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn set_startup_enabled(enable: bool) -> Result<bool, String> {
    let sub: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(Some(0)).collect();
    let name: Vec<u16> = STARTUP_VAL_NAME.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("Failed opening Windows startup registry key: {e}"))?;

        let res = if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed locating Pomo Pomo.exe: {e}"))?;
            let cmd = format!("\"{}\" --startup", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(
                wide.as_ptr() as *const u8,
                wide.len() * std::mem::size_of::<u16>(),
            );
            RegSetValueExW(hkey, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(bytes))
                .ok()
                .map(|_| true)
                .map_err(|e| format!("Failed enabling startup launch: {e}"))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            Ok(false)
        };
        let _ = RegCloseKey(hkey);
        res
    }
}
