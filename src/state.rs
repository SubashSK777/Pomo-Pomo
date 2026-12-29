use crate::db::{
    ActiveTaskConfig, AppearanceConfig, ImportResult, ProgressPayload, StudyDB, StudySummary,
};
use crate::gdrive::{DriveStatus, GoogleDriveSync, GoogleTaskItem, TaskListItem};
use crate::sound;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_BG_EVENT: u32 = WM_APP + 10;
pub const WM_APP_OPEN_STUDIO: u32 = WM_APP + 11;
pub const WM_APP_TOGGLE_STUDIO: u32 = WM_APP + 12;

pub fn post_bg_wake(hwnd_raw: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as _), WM_APP_BG_EVENT, WPARAM(0), LPARAM(0));
        }
    }
}

pub enum BgEvent {
    DriveConnected(Result<DriveStatus, String>),
    DriveSynced(Result<bool, String>),
    DriveDownloadReady(Result<Option<PathBuf>, String>),
    StartupCloudDownloadReady(Option<PathBuf>),
    TaskListsLoaded(Result<Vec<TaskListItem>, String>),
    TasksLoaded(Result<Vec<GoogleTaskItem>, String>),
    TaskCreated(Result<GoogleTaskItem, String>),
    TaskToggled(Result<(String, bool), String>),
}

pub struct AppController {
    pub db: StudyDB,
    pub drive: Arc<GoogleDriveSync>,
    pub bg_events: Arc<Mutex<VecDeque<BgEvent>>>,
    pub notify_hwnd: HWND,
    pub has_pending_drive_upload: bool,
    pub drive_autosync_due_ms: Option<u64>,
    pub last_summary: StudySummary,
    pub drive_status: DriveStatus,
}

impl AppController {
    pub fn new(db: StudyDB, drive: Arc<GoogleDriveSync>) -> Self {
        let last_summary = db.get_summary(14, 182);
        let drive_status = drive.get_status();
        Self {
            db,
            drive,
            bg_events: Arc::new(Mutex::new(VecDeque::new())),
            notify_hwnd: HWND::default(),
            has_pending_drive_upload: false,
            drive_autosync_due_ms: None,
            last_summary,
            drive_status,
        }
    }

    pub fn refresh_summary(&mut self, days: i64, heatmap_days: i64) -> &StudySummary {
        self.last_summary = self.db.get_summary(days, heatmap_days);
        &self.last_summary
    }

    pub fn appearance(&self) -> &AppearanceConfig {
        &self.last_summary.appearance
    }

    pub fn active_task(&self) -> &ActiveTaskConfig {
        &self.last_summary.active_task
    }

    pub fn record_progress(
        &mut self,
        payload: ProgressPayload,
        completed_or_ended: bool,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) -> Option<i64> {
        let delta = payload.delta_seconds;
        let completed = payload.completed_pomodoro;
        let res = self.db.record_progress(payload).ok();
        if delta > 0 || completed {
            self.has_pending_drive_upload = true;
        }
        if completed_or_ended {
            self.schedule_drive_autosync(now_ms);
        }
        self.refresh_summary(chart_days, heatmap_days);
        res.and_then(|(sid, _)| sid)
    }

    pub fn set_setting(&mut self, key: &str, value: &str, chart_days: i64, heatmap_days: i64) {
        self.db.set_setting(key, value);
        self.refresh_summary(chart_days, heatmap_days);
    }

    pub fn play_end_chime(&self, phase: &str) {
        let app = &self.last_summary.appearance;
        if app.sound_enabled {
            sound::play_chime(&app.sound_preset, app.sound_volume, phase);
        }
    }

    pub fn schedule_drive_autosync(&mut self, now_ms: u64) {
        self.has_pending_drive_upload = true;
        if self.drive.is_connected() && self.drive.get_status().auto_sync {
            self.drive_autosync_due_ms = Some(now_ms + 600);
        }
    }

    pub fn has_local_data(&self) -> bool {
        self.last_summary.total_all_time_seconds > 0
            || self.last_summary.total_days_studied > 0
            || self.last_summary.total_pomodoros > 0
            || !self.last_summary.recent_sessions.is_empty()
    }

    pub fn spawn_drive_upload(&mut self, bg_sender_hwnd: HWND) {
        if !self.drive.is_connected() {
            return;
        }
        let local_has_data = self.has_local_data();
        let temp_path = std::env::temp_dir().join(format!(
            "pomo-pomo-upload-{}.db",
            chrono::Utc::now().timestamp_millis()
        ));
        if self.db.write_clean_sqlite_snapshot(&temp_path).is_err() {
            return;
        }
        let Ok(bytes) = std::fs::read(&temp_path) else {
            let _ = std::fs::remove_file(&temp_path);
            return;
        };
        let _ = std::fs::remove_file(&temp_path);
        self.has_pending_drive_upload = false;

        let drive = self.drive.clone();
        let queue = self.bg_events.clone();
        let mut st = self.drive.get_status();
        st.syncing = true;
        self.drive_status = st;

        let notify_raw = bg_sender_hwnd.0 as usize;

        std::thread::spawn(move || {
            let res = drive.sync_up_bytes(&bytes, local_has_data);
            queue.lock().unwrap().push_back(BgEvent::DriveSynced(res));
            post_bg_wake(notify_raw);
        });
    }

    pub fn blocking_quit_upload(&self) {
        if !self.has_pending_drive_upload || !self.has_local_data() {
            return;
        }
        let st = self.drive.get_status();
        if !st.connected || !st.auto_sync {
            return;
        }
        let temp_path = std::env::temp_dir().join(format!(
            "pomo-pomo-quit-{}.db",
            chrono::Utc::now().timestamp_millis()
        ));
        if self.db.write_clean_sqlite_snapshot(&temp_path).is_err() {
            return;
        }
        let Ok(bytes) = std::fs::read(&temp_path) else {
            let _ = std::fs::remove_file(&temp_path);
            return;
        };
        let _ = std::fs::remove_file(&temp_path);

        let drive = self.drive.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = drive.sync_up_bytes(&bytes, true);
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(std::time::Duration::from_secs(4));
    }

    pub fn spawn_startup_cloud_merge(&self, bg_sender_hwnd: HWND) {
        let st = self.drive.get_status();
        if !st.connected || !st.auto_sync {
            return;
        }
        let drive = self.drive.clone();
        let queue = self.bg_events.clone();
        let notify_raw = bg_sender_hwnd.0 as usize;
        std::thread::spawn(move || {
            let temp_path = std::env::temp_dir().join(format!(
                "pomo-pomo-startup-{}.db",
                chrono::Utc::now().timestamp_millis()
            ));
            let res = drive.sync_down_to_file(&temp_path);
            let out = match res {
                Ok(true) => Some(temp_path),
                _ => {
                    let _ = std::fs::remove_file(&temp_path);
                    None
                }
            };
            queue
                .lock()
                .unwrap()
                .push_back(BgEvent::StartupCloudDownloadReady(out));
            post_bg_wake(notify_raw);
        });
    }

    pub fn apply_imported_file(
        &mut self,
        path: &std::path::Path,
        strategy: &str,
        chart_days: i64,
        heatmap_days: i64,
    ) -> Result<ImportResult, String> {
        let res = self.db.import_from_file(path, strategy)?;
        self.refresh_summary(chart_days, heatmap_days);
        Ok(res)
    }
}
