use crate::db::{DailyStudyRow, StudySummary};
use crate::dialogs;
use crate::gdrive::{DriveStatus, GoogleTaskItem, TaskListItem};
use crate::gfx::{rect_f, Color, DCompSurface, Draw, GfxDevice, TextAlignH, TextAlignV};
use crate::sound;
use crate::state::{post_bg_wake, AppController, BgEvent};
use chrono::{DateTime, Local, NaiveDate};
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_BACK, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IsZoomed, KillTimer, SetTimer, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
};

pub const STUDIO_DEFAULT_W: f32 = 848.0;
pub const STUDIO_DEFAULT_H: f32 = 640.0;
pub const STUDIO_MIN_W: f32 = 720.0;
pub const STUDIO_MIN_H: f32 = 570.0;

pub const TIMER_STUDIO_BLINK_ID: usize = 201;
pub const TIMER_STUDIO_BANNER_ID: usize = 202;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Overview,
    Tasks,
    Streak,
    Appearance,
    Backup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTextField {
    None,
    NewTask,
    GoalMinutes,
}

#[derive(Clone, PartialEq, Eq)]
pub enum HitId {
    WinMin,
    WinMax,
    WinClose,
    Tab(StudioTab),
    RangeDays(i64),
    ChartBar(usize),
    HeatmapCell(usize),
    TasksConnect,
    TasksListDropdown,
    TasksListOption(String),
    TasksShowCompleted,
    TasksRefresh,
    ActiveFocusDone,
    ActiveFocusClear,
    NewTaskInput,
    AddTaskBtn,
    TaskCheck(String),
    TaskFocus(String),
    TasksScrollTrack,
    SessionsScrollTrack,
    AppearanceScrollTrack,
    StreakDriveAction,
    FocusSwatch(String),
    FocusCustomColor,
    BreakSwatch(String),
    BreakCustomColor,
    FlowSwatch(String),
    FlowCustomColor,
    AccentChip(String),
    SoundEnabledChk,
    SoundPresetChip(String),
    SoundVolumeSlider,
    SoundTestBtn,
    DriveConnectBtn,
    DriveAutoSyncChk,
    DriveSyncNowBtn,
    DriveRestoreBtn,
    DriveDisconnectBtn,
    DriveOpenFolderLink,
    GoalDecBtn,
    GoalIncBtn,
    GoalInput,
    SaveGoalBtn,
    ExportBtn,
    ImportBtn,
    CopyDbPathBtn,
    OpenDbFolderBtn,
    ResetPosBtn,
    StartupRunChk,
    OpenTasksStartupChk,
}

#[derive(Clone)]
pub struct HitZone {
    pub rect: D2D_RECT_F,
    pub id: HitId,
}

#[derive(Clone)]
pub struct ChartBarRect {
    idx: usize,
    x: f32,
    w: f32,
    day: DailyStudyRow,
}

pub enum StudioOutcome {
    None,
    Redraw,
    ResetPillPosition,
    AppearanceChanged,
    RunExport(HWND),
    RunImport(HWND),
    RevealDbPath,
    PickCustomColor {
        hwnd: HWND,
        setting_key: &'static str,
        init_colorref: u32,
    },
}

struct ThemePair {
    pomo_top: Color,
    pomo_bot: Color,
    pomo_border: Color,
    unlim_top: Color,
    unlim_bot: Color,
    unlim_border: Color,
}

fn bar_palette(accent_hex: &str) -> ThemePair {
    match accent_hex.trim().to_ascii_lowercase().as_str() {
        "#38bdf8" => ThemePair {
            pomo_top: Color::from_hex("#38bdf8"),
            pomo_bot: Color::from_hex("#0369a1"),
            pomo_border: Color::from_hex("#7dd3fc"),
            unlim_top: Color::from_hex("#f5f5f4"),
            unlim_bot: Color::from_hex("#78716c"),
            unlim_border: Color::from_hex("#ffffff"),
        },
        "#a855f7" => ThemePair {
            pomo_top: Color::from_hex("#c084fc"),
            pomo_bot: Color::from_hex("#7e22ce"),
            pomo_border: Color::from_hex("#e9d5ff"),
            unlim_top: Color::from_hex("#f1f5f9"),
            unlim_bot: Color::from_hex("#64748b"),
            unlim_border: Color::from_hex("#ffffff"),
        },
        "#22c55e" => ThemePair {
            pomo_top: Color::from_hex("#4ade80"),
            pomo_bot: Color::from_hex("#15803d"),
            pomo_border: Color::from_hex("#86efac"),
            unlim_top: Color::from_hex("#e2e8f0"),
            unlim_bot: Color::from_hex("#64748b"),
            unlim_border: Color::from_hex("#f8fafc"),
        },
        "#f59e0b" => ThemePair {
            pomo_top: Color::from_hex("#fbbf24"),
            pomo_bot: Color::from_hex("#b45309"),
            pomo_border: Color::from_hex("#fde68a"),
            unlim_top: Color::from_hex("#cbd5e1"),
            unlim_bot: Color::from_hex("#475569"),
            unlim_border: Color::from_hex("#f1f5f9"),
        },
        "#f43f5e" => ThemePair {
            pomo_top: Color::from_hex("#fb7185"),
            pomo_bot: Color::from_hex("#be123c"),
            pomo_border: Color::from_hex("#fda4af"),
            unlim_top: Color::from_hex("#f1f5f9"),
            unlim_bot: Color::from_hex("#64748b"),
            unlim_border: Color::from_hex("#ffffff"),
        },
        _ => {
            let base = Color::from_hex(accent_hex);
            let dark = Color::rgb(15, 23, 42);
            let white = Color::rgb(248, 250, 252);
            ThemePair {
                pomo_top: base,
                pomo_bot: base.mix(dark, 0.48),
                pomo_border: base.mix(white, 0.42),
                unlim_top: Color::from_hex("#f1f5f9"),
                unlim_bot: Color::from_hex("#64748b"),
                unlim_border: Color::from_hex("#ffffff"),
            }
        }
    }
}

pub fn format_human(total_seconds: i64) -> String {
    let sec = total_seconds.max(0);
    let h = sec / 3600;
    let m = (sec % 3600) / 60;
    let s = sec % 60;
    if h > 0 {
        if m > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{h}h")
        }
    } else if m > 0 {
        format!("{m}m")
    } else if sec > 0 {
        format!("{s}s")
    } else {
        "0m".to_string()
    }
}

fn format_axis_label(minutes: f32) -> String {
    let mins = minutes.round() as i64;
    if mins >= 60 {
        let h = mins as f32 / 60.0;
        if (h - h.round()).abs() < 0.05 {
            format!("{}h", h.round() as i64)
        } else {
            format!("{h:.1}h")
        }
    } else {
        format!("{mins}m")
    }
}

fn short_date_label(date_str: &str) -> String {
    if let Ok(dt) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
        return dt.format("%b %-d").to_string();
    }
    date_str.to_string()
}

fn format_time_range(start_iso: &str, end_iso: &str) -> String {
    let fmt_one = |iso: &str| -> Option<String> {
        let dt = DateTime::parse_from_rfc3339(iso).ok()?;
        let local: DateTime<Local> = dt.with_timezone(&Local);
        Some(local.format("%I:%M %p").to_string())
    };
    match (fmt_one(start_iso), fmt_one(end_iso)) {
        (Some(s), Some(e)) => format!("{s} - {e}"),
        _ => "-".to_string(),
    }
}

fn format_drive_sync_time(iso: Option<&str>) -> String {
    let Some(s) = iso else {
        return "Not synced yet".to_string();
    };
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        return format!("Last synced: {}", local.format("%b %-d, %I:%M %p"));
    }
    "Synced".to_string()
}

fn format_due_date(iso: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    let date_part = &iso[..10.min(iso.len())];
    if let Ok(nd) = NaiveDate::parse_from_str(date_part, "%Y-%m-%d") {
        let today = Local::now().date_naive();
        if nd == today {
            return "Due Today".to_string();
        }
        if nd == today + chrono::Duration::days(1) {
            return "Due Tomorrow".to_string();
        }
        if nd < today {
            return format!("Overdue ({})", nd.format("%b %-d"));
        }
        return format!("Due {}", nd.format("%b %-d"));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        return format!("Due {}", local.format("%b %-d"));
    }
    String::new()
}

pub struct StudioState {
    pub hwnd: HWND,
    pub surface: DCompSurface,
    pub tab: StudioTab,
    pub selected_days: i64,
    pub desired_heatmap_weeks: i64,
    pub hovered_bar_idx: Option<usize>,
    pub hovered_heatmap_idx: Option<usize>,
    pub hot_id: Option<HitId>,
    pub pressed_id: Option<HitId>,
    pub hit_zones: Vec<HitZone>,
    pub chart_bars: Vec<ChartBarRect>,
    pub titlebar_rect: D2D_RECT_F,
    pub controls_rect: D2D_RECT_F,
    pub tracking_leave: bool,

    // Status banner
    pub banner_text: String,
    pub banner_is_error: bool,
    pub banner_visible: bool,

    // Google Tasks UI state
    pub task_lists: Vec<TaskListItem>,
    pub selected_list_id: String,
    pub tasks: Vec<GoogleTaskItem>,
    pub tasks_loaded_once: bool,
    pub tasks_loading: bool,
    pub tasks_error: String,
    pub tasks_show_completed: bool,
    pub dropdown_open: bool,
    pub tasks_scroll: f32,
    pub tasks_max_scroll: f32,

    // Other scrolls
    pub sessions_scroll: f32,
    pub sessions_max_scroll: f32,
    pub appearance_scroll: f32,
    pub appearance_max_scroll: f32,
    pub backup_scroll: f32,
    pub backup_max_scroll: f32,

    // Text editing fields
    pub active_field: ActiveTextField,
    pub new_task_text: String,
    pub new_task_caret: usize,
    pub goal_text: String,
    pub goal_caret: usize,
    pub caret_visible: bool,

    // Dragging volume slider
    pub dragging_slider: bool,
    pub slider_rect: D2D_RECT_F,
    pub connecting_oauth: bool,
    pub launch_on_startup: bool,
}

impl StudioState {
    pub fn new(hwnd: HWND, gfx: &GfxDevice, summary: &StudySummary) -> Result<Self, String> {
        let surface = DCompSurface::new(gfx, hwnd)?;
        Ok(Self {
            hwnd,
            surface,
            tab: StudioTab::Overview,
            selected_days: 14,
            desired_heatmap_weeks: 26,
            hovered_bar_idx: None,
            hovered_heatmap_idx: None,
            hot_id: None,
            pressed_id: None,
            hit_zones: Vec::with_capacity(256),
            chart_bars: Vec::new(),
            titlebar_rect: rect_f(0.0, 0.0, 0.0, 0.0),
            controls_rect: rect_f(0.0, 0.0, 0.0, 0.0),
            tracking_leave: false,
            banner_text: String::new(),
            banner_is_error: false,
            banner_visible: false,
            task_lists: Vec::new(),
            selected_list_id: if summary.active_task.list_id.is_empty() {
                "@default".to_string()
            } else {
                summary.active_task.list_id.clone()
            },
            tasks: Vec::new(),
            tasks_loaded_once: false,
            tasks_loading: false,
            tasks_error: String::new(),
            tasks_show_completed: true,
            dropdown_open: false,
            tasks_scroll: 0.0,
            tasks_max_scroll: 0.0,
            sessions_scroll: 0.0,
            sessions_max_scroll: 0.0,
            appearance_scroll: 0.0,
            appearance_max_scroll: 0.0,
            backup_scroll: 0.0,
            backup_max_scroll: 0.0,
            active_field: ActiveTextField::None,
            new_task_text: String::new(),
            new_task_caret: 0,
            goal_text: summary.daily_goal_minutes.to_string(),
            goal_caret: summary.daily_goal_minutes.to_string().chars().count(),
            caret_visible: true,
            dragging_slider: false,
            slider_rect: rect_f(0.0, 0.0, 0.0, 0.0),
            connecting_oauth: false,
            launch_on_startup: dialogs::is_startup_enabled(),
        })
    }

    pub fn is_maximized(&self) -> bool {
        unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    pub fn show_status(&mut self, msg: &str, is_error: bool) {
        self.banner_text = msg.to_string();
        self.banner_is_error = is_error;
        self.banner_visible = true;
        unsafe {
            let _ = SetTimer(
                self.hwnd,
                TIMER_STUDIO_BANNER_ID,
                if is_error { 10000 } else { 5000 },
                None,
            );
        }
    }

    pub fn hide_status(&mut self) {
        self.banner_visible = false;
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_STUDIO_BANNER_ID);
        }
    }

    fn set_active_field(&mut self, f: ActiveTextField) {
        if self.active_field == f {
            return;
        }
        self.active_field = f;
        self.caret_visible = true;
        unsafe {
            if f != ActiveTextField::None {
                let _ = SetTimer(self.hwnd, TIMER_STUDIO_BLINK_ID, 530, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_STUDIO_BLINK_ID);
            }
        }
    }

    pub fn hit_test_caption_or_controls(&self, x_dip: f32, y_dip: f32) -> (bool, bool) {
        let in_r = |r: D2D_RECT_F| -> bool {
            x_dip >= r.left && x_dip <= r.right && y_dip >= r.top && y_dip <= r.bottom
        };
        if in_r(self.controls_rect) {
            return (false, true);
        }
        if in_r(self.titlebar_rect) {
            return (true, false);
        }
        (false, false)
    }

    fn hit_at(&self, x_dip: f32, y_dip: f32) -> Option<HitId> {
        for z in self.hit_zones.iter().rev() {
            if x_dip >= z.rect.left
                && x_dip <= z.rect.right
                && y_dip >= z.rect.top
                && y_dip <= z.rect.bottom
            {
                return Some(z.id.clone());
            }
        }
        None
    }

    fn push_hit(&mut self, r: D2D_RECT_F, id: HitId) {
        self.hit_zones.push(HitZone { rect: r, id });
    }

    pub fn on_mouse_move(&mut self, x_dip: f32, y_dip: f32, ctrl: &mut AppController) -> StudioOutcome {
        if !self.tracking_leave {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                if TrackMouseEvent(&mut tme).is_ok() {
                    self.tracking_leave = true;
                }
            }
        }

        if self.dragging_slider {
            let w = (self.slider_rect.right - self.slider_rect.left).max(1.0);
            let frac = ((x_dip - self.slider_rect.left) / w).clamp(0.0, 1.0);
            let vol = (frac * 100.0).round() as i32;
            if vol != ctrl.appearance().sound_volume {
                ctrl.set_setting(
                    "sound_volume",
                    &vol.to_string(),
                    self.selected_days,
                    self.desired_heatmap_weeks * 7,
                );
                return StudioOutcome::AppearanceChanged;
            }
            return StudioOutcome::None;
        }

        let next_hot = self.hit_at(x_dip, y_dip);
        let mut redraw = next_hot != self.hot_id;
        self.hot_id = next_hot.clone();

        if self.tab == StudioTab::Overview {
            let bar_hit = self
                .chart_bars
                .iter()
                .find(|b| x_dip >= b.x && x_dip <= b.x + b.w)
                .and_then(|b| {
                    if let Some(HitId::ChartBar(_)) = next_hot {
                        Some(b.idx)
                    } else {
                        None
                    }
                });
            if bar_hit != self.hovered_bar_idx {
                self.hovered_bar_idx = bar_hit;
                redraw = true;
            }
        } else if self.tab == StudioTab::Streak {
            let hm_hit = match &next_hot {
                Some(HitId::HeatmapCell(i)) => Some(*i),
                _ => None,
            };
            if hm_hit != self.hovered_heatmap_idx {
                self.hovered_heatmap_idx = hm_hit;
                redraw = true;
            }
        }

        if redraw {
            StudioOutcome::Redraw
        } else {
            StudioOutcome::None
        }
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        self.tracking_leave = false;
        let changed = self.hot_id.is_some()
            || self.hovered_bar_idx.is_some()
            || self.hovered_heatmap_idx.is_some();
        self.hot_id = None;
        self.hovered_bar_idx = None;
        self.hovered_heatmap_idx = None;
        changed
    }

    pub fn on_mouse_wheel(&mut self, delta: i16) -> bool {
        let step = -(delta as f32 / 120.0) * 42.0;
        match self.tab {
            StudioTab::Tasks => {
                let next = (self.tasks_scroll + step).clamp(0.0, self.tasks_max_scroll);
                if (next - self.tasks_scroll).abs() > 0.1 {
                    self.tasks_scroll = next;
                    return true;
                }
            }
            StudioTab::Streak => {
                let next = (self.sessions_scroll + step).clamp(0.0, self.sessions_max_scroll);
                if (next - self.sessions_scroll).abs() > 0.1 {
                    self.sessions_scroll = next;
                    return true;
                }
            }
            StudioTab::Appearance => {
                let next = (self.appearance_scroll + step).clamp(0.0, self.appearance_max_scroll);
                if (next - self.appearance_scroll).abs() > 0.1 {
                    self.appearance_scroll = next;
                    return true;
                }
            }
            StudioTab::Backup => {
                let next = (self.backup_scroll + step).clamp(0.0, self.backup_max_scroll);
                if (next - self.backup_scroll).abs() > 0.1 {
                    self.backup_scroll = next;
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    pub fn on_lbutton_down(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        ctrl: &mut AppController,
    ) -> StudioOutcome {
        let hit = self.hit_at(x_dip, y_dip);
        self.pressed_id = hit.clone();

        match hit {
            Some(HitId::NewTaskInput) => {
                self.set_active_field(ActiveTextField::NewTask);
                self.new_task_caret = self.new_task_text.chars().count();
                return StudioOutcome::Redraw;
            }
            Some(HitId::GoalInput) => {
                self.set_active_field(ActiveTextField::GoalMinutes);
                self.goal_caret = self.goal_text.chars().count();
                return StudioOutcome::Redraw;
            }
            Some(HitId::SoundVolumeSlider) => {
                self.set_active_field(ActiveTextField::None);
                self.dragging_slider = true;
                unsafe {
                    SetCapture(self.hwnd);
                }
                let w = (self.slider_rect.right - self.slider_rect.left).max(1.0);
                let frac = ((x_dip - self.slider_rect.left) / w).clamp(0.0, 1.0);
                let vol = (frac * 100.0).round() as i32;
                ctrl.set_setting(
                    "sound_volume",
                    &vol.to_string(),
                    self.selected_days,
                    self.desired_heatmap_weeks * 7,
                );
                return StudioOutcome::AppearanceChanged;
            }
            _ => {
                if self.active_field != ActiveTextField::None {
                    self.set_active_field(ActiveTextField::None);
                    return StudioOutcome::Redraw;
                }
            }
        }

        if self.dropdown_open {
            if !matches!(
                hit,
                Some(HitId::TasksListDropdown) | Some(HitId::TasksListOption(_))
            ) {
                self.dropdown_open = false;
                return StudioOutcome::Redraw;
            }
        }

        if hit.is_some() {
            StudioOutcome::Redraw
        } else {
            StudioOutcome::None
        }
    }

    pub fn on_lbutton_up(
        &mut self,
        x_dip: f32,
        y_dip: f32,
        ctrl: &mut AppController,
    ) -> StudioOutcome {
        if self.dragging_slider {
            self.dragging_slider = false;
            unsafe {
                let _ = ReleaseCapture();
            }
            return StudioOutcome::Redraw;
        }

        let pressed = self.pressed_id.take();
        let released = self.hit_at(x_dip, y_dip);
        if pressed.is_none() || pressed != released {
            return StudioOutcome::Redraw;
        }
        let id = pressed.unwrap();

        let hm_days = self.desired_heatmap_weeks * 7;

        match id {
            HitId::WinMin => {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                }
                StudioOutcome::None
            }
            HitId::WinMax => {
                unsafe {
                    if IsZoomed(self.hwnd).as_bool() {
                        let _ = ShowWindow(self.hwnd, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(self.hwnd, SW_MAXIMIZE);
                    }
                }
                StudioOutcome::Redraw
            }
            HitId::WinClose => {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        self.hwnd,
                        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    );
                }
                StudioOutcome::None
            }
            HitId::Tab(next_tab) => {
                self.switch_to_tab(next_tab, ctrl);
                StudioOutcome::Redraw
            }
            HitId::RangeDays(days) => {
                self.selected_days = days;
                ctrl.refresh_summary(self.selected_days, hm_days);
                StudioOutcome::Redraw
            }
            HitId::TasksConnect | HitId::DriveConnectBtn => {
                self.spawn_connect_oauth(ctrl);
                StudioOutcome::Redraw
            }
            HitId::TasksListDropdown => {
                self.dropdown_open = !self.dropdown_open;
                StudioOutcome::Redraw
            }
            HitId::TasksListOption(lid) => {
                self.dropdown_open = false;
                self.selected_list_id = lid;
                self.tasks_scroll = 0.0;
                self.spawn_load_tasks(ctrl);
                StudioOutcome::Redraw
            }
            HitId::TasksShowCompleted => {
                self.tasks_show_completed = !self.tasks_show_completed;
                self.tasks_scroll = 0.0;
                self.spawn_load_tasks(ctrl);
                StudioOutcome::Redraw
            }
            HitId::TasksRefresh => {
                self.spawn_load_tasks(ctrl);
                StudioOutcome::Redraw
            }
            HitId::AddTaskBtn => {
                self.submit_new_task(ctrl);
                StudioOutcome::Redraw
            }
            HitId::TaskCheck(tid) => {
                if let Some(t) = self.tasks.iter_mut().find(|x| x.id == tid) {
                    let next_done = !t.completed;
                    t.completed = next_done;
                    if next_done && ctrl.active_task().id == tid {
                        ctrl.set_setting("active_task_id", "", self.selected_days, hm_days);
                        ctrl.set_setting("active_task_title", "", self.selected_days, hm_days);
                    }
                    self.spawn_toggle_task(ctrl, tid, next_done);
                }
                StudioOutcome::Redraw
            }
            HitId::TaskFocus(tid) => {
                if let Some(t) = self.tasks.iter().find(|x| x.id == tid).cloned() {
                    let already = ctrl.active_task().id == tid;
                    if already {
                        ctrl.set_setting("active_task_id", "", self.selected_days, hm_days);
                        ctrl.set_setting("active_task_title", "", self.selected_days, hm_days);
                        self.show_status("Cleared active focus task.", false);
                    } else {
                        ctrl.set_setting(
                            "active_task_list_id",
                            &self.selected_list_id,
                            self.selected_days,
                            hm_days,
                        );
                        ctrl.set_setting("active_task_id", &t.id, self.selected_days, hm_days);
                        ctrl.set_setting(
                            "active_task_title",
                            &t.title,
                            self.selected_days,
                            hm_days,
                        );
                        self.show_status(&format!("Active focus task: {}", t.title), false);
                    }
                }
                StudioOutcome::AppearanceChanged
            }
            HitId::ActiveFocusDone => {
                let active = ctrl.active_task().clone();
                if !active.id.is_empty() {
                    let list_id = if active.list_id.is_empty() {
                        self.selected_list_id.clone()
                    } else {
                        active.list_id
                    };
                    if let Some(t) = self.tasks.iter_mut().find(|x| x.id == active.id) {
                        t.completed = true;
                    }
                    ctrl.set_setting("active_task_id", "", self.selected_days, hm_days);
                    ctrl.set_setting("active_task_title", "", self.selected_days, hm_days);
                    let drive = ctrl.drive.clone();
                    let queue = ctrl.bg_events.clone();
                    let notify_raw = ctrl.notify_hwnd.0 as usize;
                    let tid = active.id.clone();
                    std::thread::spawn(move || {
                        let res = drive
                            .update_task_status(&list_id, &tid, true)
                            .map(|item| (item.id, item.completed));
                        queue.lock().unwrap().push_back(BgEvent::TaskToggled(res));
                        post_bg_wake(notify_raw);
                    });
                    self.show_status("Completed task synced to Google Tasks!", false);
                }
                StudioOutcome::AppearanceChanged
            }
            HitId::ActiveFocusClear => {
                ctrl.set_setting("active_task_id", "", self.selected_days, hm_days);
                ctrl.set_setting("active_task_title", "", self.selected_days, hm_days);
                StudioOutcome::AppearanceChanged
            }
            HitId::StreakDriveAction => {
                if !ctrl.drive_status.connected {
                    self.tab = StudioTab::Backup;
                    StudioOutcome::Redraw
                } else {
                    ctrl.spawn_drive_upload(ctrl.notify_hwnd);
                    StudioOutcome::Redraw
                }
            }
            HitId::FocusSwatch(c) => {
                ctrl.set_setting("neon_color", &c, self.selected_days, hm_days);
                StudioOutcome::AppearanceChanged
            }
            HitId::FocusCustomColor => {
                let init = Color::from_hex(&ctrl.appearance().neon_color).to_colorref();
                StudioOutcome::PickCustomColor {
                    hwnd: self.hwnd,
                    setting_key: "neon_color",
                    init_colorref: init,
                }
            }
            HitId::BreakSwatch(c) => {
                ctrl.set_setting("break_neon_color", &c, self.selected_days, hm_days);
                StudioOutcome::AppearanceChanged
            }
            HitId::BreakCustomColor => {
                let init = Color::from_hex(&ctrl.appearance().break_neon_color).to_colorref();
                StudioOutcome::PickCustomColor {
                    hwnd: self.hwnd,
                    setting_key: "break_neon_color",
                    init_colorref: init,
                }
            }
            HitId::FlowSwatch(c) => {
                ctrl.set_setting("flow_neon_color", &c, self.selected_days, hm_days);
                StudioOutcome::AppearanceChanged
            }
            HitId::FlowCustomColor => {
                let init = Color::from_hex(&ctrl.appearance().flow_neon_color).to_colorref();
                StudioOutcome::PickCustomColor {
                    hwnd: self.hwnd,
                    setting_key: "flow_neon_color",
                    init_colorref: init,
                }
            }
            HitId::AccentChip(c) => {
                ctrl.set_setting("theme_accent", &c, self.selected_days, hm_days);
                StudioOutcome::AppearanceChanged
            }
            HitId::SoundEnabledChk => {
                let next = !ctrl.appearance().sound_enabled;
                ctrl.set_setting(
                    "sound_enabled",
                    if next { "true" } else { "false" },
                    self.selected_days,
                    hm_days,
                );
                StudioOutcome::AppearanceChanged
            }
            HitId::SoundPresetChip(preset) => {
                ctrl.set_setting("sound_preset", &preset, self.selected_days, hm_days);
                sound::play_preview(&preset, ctrl.appearance().sound_volume);
                StudioOutcome::AppearanceChanged
            }
            HitId::SoundTestBtn => {
                sound::play_preview(
                    &ctrl.appearance().sound_preset,
                    ctrl.appearance().sound_volume,
                );
                StudioOutcome::None
            }
            HitId::DriveAutoSyncChk => {
                let next = !ctrl.drive_status.auto_sync;
                ctrl.drive_status = ctrl.drive.set_auto_sync(next);
                self.show_status(
                    if next {
                        "Auto-sync after every session enabled."
                    } else {
                        "Auto-sync paused."
                    },
                    false,
                );
                StudioOutcome::Redraw
            }
            HitId::DriveSyncNowBtn => {
                ctrl.spawn_drive_upload(ctrl.notify_hwnd);
                StudioOutcome::Redraw
            }
            HitId::DriveRestoreBtn => {
                self.spawn_drive_restore(ctrl);
                StudioOutcome::Redraw
            }
            HitId::DriveDisconnectBtn => {
                ctrl.drive_status = ctrl.drive.disconnect();
                self.tasks_loaded_once = false;
                self.tasks.clear();
                self.task_lists.clear();
                self.show_status(
                    "Disconnected from Google Drive. Your local study.db stays saved on this laptop.",
                    false,
                );
                StudioOutcome::Redraw
            }
            HitId::DriveOpenFolderLink => {
                ctrl.drive.open_drive_folder_in_browser();
                StudioOutcome::None
            }
            HitId::GoalDecBtn => {
                let cur = self.parse_clamped_goal();
                let next = (cur - 15).clamp(5, 720);
                self.save_goal(next, ctrl);
                StudioOutcome::Redraw
            }
            HitId::GoalIncBtn => {
                let cur = self.parse_clamped_goal();
                let next = (cur + 15).clamp(5, 720);
                self.save_goal(next, ctrl);
                StudioOutcome::Redraw
            }
            HitId::SaveGoalBtn => {
                let next = self.parse_clamped_goal();
                self.save_goal(next, ctrl);
                StudioOutcome::Redraw
            }
            HitId::ExportBtn => StudioOutcome::RunExport(self.hwnd),
            HitId::ImportBtn => StudioOutcome::RunImport(self.hwnd),
            HitId::CopyDbPathBtn => {
                let p = ctrl.last_summary.db_path.to_string_lossy().to_string();
                if dialogs::copy_text_to_clipboard(self.hwnd, &p) {
                    self.show_status("Database path copied to clipboard.", false);
                }
                StudioOutcome::Redraw
            }
            HitId::OpenDbFolderBtn => StudioOutcome::RevealDbPath,
            HitId::ResetPosBtn => {
                self.show_status("Floating timer snapped back to top-center.", false);
                StudioOutcome::ResetPillPosition
            }
            HitId::StartupRunChk => {
                match dialogs::set_startup_enabled(!self.launch_on_startup) {
                    Ok(enabled) => {
                        self.launch_on_startup = enabled;
                        self.show_status(
                            if enabled {
                                "Added Pomo Pomo to Windows startup."
                            } else {
                                "Removed Pomo Pomo from Windows startup."
                            },
                            false,
                        );
                    }
                    Err(e) => self.show_status(&e, true),
                }
                StudioOutcome::Redraw
            }
            HitId::OpenTasksStartupChk => {
                let next = !ctrl.last_summary.open_tasks_on_startup;
                ctrl.set_setting(
                    "open_tasks_on_startup",
                    if next { "true" } else { "false" },
                    self.selected_days,
                    hm_days,
                );
                self.show_status(
                    if next {
                        "Will open Tasks & To-Do list on startup / laptop wake."
                    } else {
                        "Will start with floating timer only."
                    },
                    false,
                );
                StudioOutcome::Redraw
            }
            _ => StudioOutcome::None,
        }
    }

    fn parse_clamped_goal(&self) -> i64 {
        let digits: String = self.goal_text.chars().filter(|c| c.is_ascii_digit()).collect();
        let parsed = digits.parse::<i64>().unwrap_or(120);
        parsed.clamp(5, 720)
    }

    fn save_goal(&mut self, minutes: i64, ctrl: &mut AppController) {
        self.goal_text = minutes.to_string();
        self.goal_caret = self.goal_text.chars().count();
        ctrl.set_setting(
            "daily_goal_minutes",
            &self.goal_text,
            self.selected_days,
            self.desired_heatmap_weeks * 7,
        );
        self.show_status(
            &format!("Daily study goal updated to {minutes} minutes."),
            false,
        );
    }

    pub fn on_char(&mut self, ch: char, ctrl: &mut AppController) -> bool {
        if self.active_field == ActiveTextField::None || ch.is_control() {
            return false;
        }
        match self.active_field {
            ActiveTextField::NewTask => {
                if self.new_task_text.chars().count() < 240 {
                    let b_idx = char_to_byte_idx(&self.new_task_text, self.new_task_caret);
                    self.new_task_text.insert(b_idx, ch);
                    self.new_task_caret += 1;
                    self.caret_visible = true;
                    return true;
                }
            }
            ActiveTextField::GoalMinutes => {
                if ch.is_ascii_digit() && self.goal_text.chars().count() < 4 {
                    let b_idx = char_to_byte_idx(&self.goal_text, self.goal_caret);
                    self.goal_text.insert(b_idx, ch);
                    self.goal_caret += 1;
                    self.caret_visible = true;
                    return true;
                }
                let _ = ctrl;
            }
            ActiveTextField::None => {}
        }
        false
    }

    pub fn on_key_down(&mut self, vk: u16, ctrl: &mut AppController) -> bool {
        if self.active_field == ActiveTextField::None {
            if vk == VK_ESCAPE.0 && self.dropdown_open {
                self.dropdown_open = false;
                return true;
            }
            return false;
        }

        let ctrl_held = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
        if ctrl_held && (vk == b'V' as u16) {
            if let Some(pasted) = read_clipboard_text(self.hwnd) {
                let clean: String = pasted
                    .chars()
                    .filter(|c| !c.is_control())
                    .filter(|c| {
                        self.active_field != ActiveTextField::GoalMinutes || c.is_ascii_digit()
                    })
                    .collect();
                for c in clean.chars() {
                    self.on_char(c, ctrl);
                }
                return true;
            }
        }
        if ctrl_held && (vk == b'C' as u16) {
            let txt = match self.active_field {
                ActiveTextField::NewTask => &self.new_task_text,
                ActiveTextField::GoalMinutes => &self.goal_text,
                ActiveTextField::None => "",
            };
            dialogs::copy_text_to_clipboard(self.hwnd, txt);
            return false;
        }
        if ctrl_held && (vk == b'A' as u16) {
            // Move caret to end cleanly
            match self.active_field {
                ActiveTextField::NewTask => self.new_task_caret = self.new_task_text.chars().count(),
                ActiveTextField::GoalMinutes => self.goal_caret = self.goal_text.chars().count(),
                ActiveTextField::None => {}
            }
            return true;
        }

        let (text_ref, caret_ref) = match self.active_field {
            ActiveTextField::NewTask => (&mut self.new_task_text, &mut self.new_task_caret),
            ActiveTextField::GoalMinutes => (&mut self.goal_text, &mut self.goal_caret),
            ActiveTextField::None => return false,
        };
        let char_len = text_ref.chars().count();

        if vk == VK_BACK.0 {
            if *caret_ref > 0 {
                let start = char_to_byte_idx(text_ref, *caret_ref - 1);
                let end = char_to_byte_idx(text_ref, *caret_ref);
                text_ref.replace_range(start..end, "");
                *caret_ref -= 1;
                self.caret_visible = true;
                return true;
            }
        } else if vk == VK_DELETE.0 {
            if *caret_ref < char_len {
                let start = char_to_byte_idx(text_ref, *caret_ref);
                let end = char_to_byte_idx(text_ref, *caret_ref + 1);
                text_ref.replace_range(start..end, "");
                self.caret_visible = true;
                return true;
            }
        } else if vk == VK_LEFT.0 {
            if *caret_ref > 0 {
                *caret_ref -= 1;
                self.caret_visible = true;
                return true;
            }
        } else if vk == VK_RIGHT.0 {
            if *caret_ref < char_len {
                *caret_ref += 1;
                self.caret_visible = true;
                return true;
            }
        } else if vk == VK_HOME.0 {
            *caret_ref = 0;
            self.caret_visible = true;
            return true;
        } else if vk == VK_END.0 {
            *caret_ref = char_len;
            self.caret_visible = true;
            return true;
        } else if vk == VK_RETURN.0 {
            match self.active_field {
                ActiveTextField::NewTask => self.submit_new_task(ctrl),
                ActiveTextField::GoalMinutes => {
                    let g = self.parse_clamped_goal();
                    self.save_goal(g, ctrl);
                }
                ActiveTextField::None => {}
            }
            return true;
        } else if vk == VK_ESCAPE.0 {
            self.set_active_field(ActiveTextField::None);
            return true;
        }

        false
    }

    pub fn spawn_connect_oauth(&mut self, ctrl: &AppController) {
        if self.connecting_oauth {
            return;
        }
        self.connecting_oauth = true;
        let drive = ctrl.drive.clone();
        let queue = ctrl.bg_events.clone();
        let notify_raw = ctrl.notify_hwnd.0 as usize;
        std::thread::spawn(move || {
            let res = drive.connect();
            queue
                .lock()
                .unwrap()
                .push_back(BgEvent::DriveConnected(res));
            post_bg_wake(notify_raw);
        });
    }

    pub fn switch_to_tab(&mut self, next_tab: StudioTab, ctrl: &AppController) {
        self.tab = next_tab;
        self.dropdown_open = false;
        self.set_active_field(ActiveTextField::None);
        if next_tab == StudioTab::Tasks
            && ctrl.drive_status.connected
            && ctrl.drive_status.tasks_authorized
            && !self.tasks_loaded_once
            && !self.tasks_loading
        {
            self.spawn_load_tasks(ctrl);
        }
    }

    pub fn spawn_load_tasks(&mut self, ctrl: &AppController) {
        self.spawn_load_tasks_with_retry(ctrl, 0);
    }

    pub fn spawn_load_tasks_with_retry(&mut self, ctrl: &AppController, retries: u32) {
        self.tasks_loading = true;
        self.tasks_error.clear();
        let drive = ctrl.drive.clone();
        let queue = ctrl.bg_events.clone();
        let notify_raw = ctrl.notify_hwnd.0 as usize;
        let list_id = self.selected_list_id.clone();
        let show_completed = self.tasks_show_completed;
        std::thread::spawn(move || {
            let mut lists_res = drive.get_task_lists();
            for _ in 0..retries {
                let is_net_err = matches!(
                    &lists_res,
                    Err(e) if e.contains("Network error") || e.contains("network error")
                );
                if !is_net_err {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1500));
                lists_res = drive.get_task_lists();
            }
            match lists_res {
                Ok(lists) => {
                    let target_list = if lists.iter().any(|l| l.id == list_id) {
                        list_id
                    } else if let Some(first) = lists.first() {
                        first.id.clone()
                    } else {
                        "@default".to_string()
                    };
                    let tasks_res = drive.get_tasks(&target_list, show_completed);
                    let mut q = queue.lock().unwrap();
                    q.push_back(BgEvent::TaskListsLoaded(Ok(lists)));
                    q.push_back(BgEvent::TasksLoaded(tasks_res));
                }
                Err(e) => {
                    queue
                        .lock()
                        .unwrap()
                        .push_back(BgEvent::TaskListsLoaded(Err(e)));
                }
            }
            post_bg_wake(notify_raw);
        });
    }

    fn submit_new_task(&mut self, ctrl: &AppController) {
        let title = self.new_task_text.trim().to_string();
        if title.is_empty() {
            return;
        }
        self.new_task_text.clear();
        self.new_task_caret = 0;
        let drive = ctrl.drive.clone();
        let queue = ctrl.bg_events.clone();
        let notify_raw = ctrl.notify_hwnd.0 as usize;
        let list_id = self.selected_list_id.clone();
        std::thread::spawn(move || {
            let res = drive.create_task(&list_id, &title);
            queue.lock().unwrap().push_back(BgEvent::TaskCreated(res));
            post_bg_wake(notify_raw);
        });
    }

    fn spawn_toggle_task(&self, ctrl: &AppController, task_id: String, completed: bool) {
        let drive = ctrl.drive.clone();
        let queue = ctrl.bg_events.clone();
        let notify_raw = ctrl.notify_hwnd.0 as usize;
        let list_id = self.selected_list_id.clone();
        std::thread::spawn(move || {
            let res = drive
                .update_task_status(&list_id, &task_id, completed)
                .map(|it| (it.id, it.completed));
            queue.lock().unwrap().push_back(BgEvent::TaskToggled(res));
            post_bg_wake(notify_raw);
        });
    }

    fn spawn_drive_restore(&self, ctrl: &mut AppController) {
        let drive = ctrl.drive.clone();
        let queue = ctrl.bg_events.clone();
        let notify_raw = ctrl.notify_hwnd.0 as usize;
        let mut st = ctrl.drive.get_status();
        st.syncing = true;
        ctrl.drive_status = st;

        std::thread::spawn(move || {
            let temp_path = std::env::temp_dir().join(format!(
                "pomo-pomo-drive-{}.db",
                chrono::Utc::now().timestamp_millis()
            ));
            let res = match drive.sync_down_to_file(&temp_path) {
                Ok(true) => Ok(Some(temp_path)),
                Ok(false) => {
                    let _ = std::fs::remove_file(&temp_path);
                    Ok(None)
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&temp_path);
                    Err(e)
                }
            };
            queue
                .lock()
                .unwrap()
                .push_back(BgEvent::DriveDownloadReady(res));
            post_bg_wake(notify_raw);
        });
    }

    pub fn render(&mut self, gfx: &GfxDevice, ctrl: &mut AppController) {
        let Ok((w, h)) = self.surface.resize_if_needed() else {
            return;
        };
        let is_max = self.is_maximized();
        let pad = if is_max { 0.0 } else { 6.0 };
        let win_rect = rect_f(pad, pad, (w - pad * 2.0).max(100.0), (h - pad * 2.0).max(100.0));
        let win_rad = if is_max { 0.0 } else { 18.0 };

        // Check desired heatmap weeks dynamically when width changes
        let hm_inner_w = (win_rect.right - win_rect.left) - 32.0 - 30.0 - 24.0;
        let desired_weeks = (((hm_inner_w + 4.0) / 21.0).floor() as i64).clamp(14, 104);
        if desired_weeks != self.desired_heatmap_weeks {
            self.desired_heatmap_weeks = desired_weeks;
            ctrl.refresh_summary(self.selected_days, desired_weeks * 7);
        }

        let summary = ctrl.last_summary.clone();
        let drive_st = ctrl.drive_status.clone();
        let accent = Color::from_hex(&summary.appearance.theme_accent);

        self.hit_zones.clear();
        self.chart_bars.clear();

        self.surface.begin();
        {
            let dc_ref = self.surface.dc.clone();
            let d = Draw {
                gfx,
                dc: &dc_ref,
            };

            // Outer window shadow when floating
            if !is_max {
                for (expand, alpha) in [(5.0, 0.08), (3.0, 0.14), (1.5, 0.22)] {
                    d.fill_rrect(
                        rect_f(
                            win_rect.left - expand,
                            win_rect.top - expand + 2.0,
                            (win_rect.right - win_rect.left) + expand * 2.0,
                            (win_rect.bottom - win_rect.top) + expand * 2.0,
                        ),
                        win_rad + expand,
                        Color::rgba(0, 0, 0, alpha),
                    );
                }
            }

            // Rounded App Window Background
            let bg_grad = d.linear_grad(
                win_rect.left,
                win_rect.top,
                win_rect.right,
                win_rect.bottom,
                &[
                    (0.0, Color::rgb(17, 22, 34)),
                    (0.54, Color::rgb(11, 14, 22)),
                    (1.0, Color::rgb(8, 10, 16)),
                ],
            );
            d.fill_rrect_grad(win_rect, win_rad, &bg_grad);

            let clipped = if win_rad > 0.0 {
                d.push_rounded_clip(win_rect, win_rad)
            } else {
                d.push_clip(win_rect);
                false
            };

            // Subtle top radial sheen
            let sheen_cx = (win_rect.left + win_rect.right) * 0.5;
            let sheen_cy = win_rect.top;
            let sheen_rx = (win_rect.right - win_rect.left) * 0.45;
            let sheen_ry = (win_rect.bottom - win_rect.top) * 0.26;
            let rad_b = d.radial_grad(
                sheen_cx,
                sheen_cy,
                sheen_rx,
                sheen_ry,
                &[
                    (0.0, Color::rgba(148, 163, 184, 0.085)),
                    (1.0, Color::rgba(148, 163, 184, 0.0)),
                ],
            );
            unsafe {
                let b: windows::Win32::Graphics::Direct2D::ID2D1Brush = rad_b.cast().unwrap();
                d.dc.FillRectangle(&win_rect, &b);
            }

            // 1. Header / Titlebar (44px)
            let tb_rect = rect_f(
                win_rect.left,
                win_rect.top,
                win_rect.right - win_rect.left,
                44.0,
            );
            self.titlebar_rect = tb_rect;
            self.render_header(&d, tb_rect, accent, is_max);

            // 2. Shell padding & Capsule Nav
            let shell_x = win_rect.left + 16.0;
            let shell_w = (win_rect.right - win_rect.left) - 32.0;
            let mut cur_y = tb_rect.bottom + 12.0;

            let nav_rect = rect_f(shell_x, cur_y, shell_w, 38.0);
            self.render_nav(&d, nav_rect, accent);
            cur_y = nav_rect.bottom + 11.0;

            // Optional status banner
            if self.banner_visible {
                let b_rect = rect_f(shell_x, cur_y, shell_w, 30.0);
                let (bg, border, fg) = if self.banner_is_error {
                    (
                        Color::rgba(244, 63, 94, 0.12),
                        Color::rgba(244, 63, 94, 0.42),
                        Color::from_hex("#fda4af"),
                    )
                } else {
                    (
                        Color::rgba(34, 197, 94, 0.12),
                        Color::rgba(34, 197, 94, 0.35),
                        Color::from_hex("#86efac"),
                    )
                };
                d.fill_rrect(b_rect, 10.0, bg);
                d.stroke_rrect(b_rect, 10.0, 1.0, border);
                d.draw_text(
                    &self.banner_text,
                    rect_f(b_rect.left + 12.0, b_rect.top, shell_w - 24.0, 30.0),
                    11.5,
                    500,
                    fg,
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                cur_y = b_rect.bottom + 11.0;
            }

            let content_rect = rect_f(
                shell_x,
                cur_y,
                shell_w,
                (win_rect.bottom - 14.0 - cur_y).max(100.0),
            );

            match self.tab {
                StudioTab::Overview => self.render_overview(&d, content_rect, &summary, accent),
                StudioTab::Tasks => self.render_tasks(&d, content_rect, &summary, &drive_st, accent),
                StudioTab::Streak => {
                    self.render_streak(&d, content_rect, &summary, &drive_st, accent)
                }
                StudioTab::Appearance => {
                    self.render_appearance(&d, content_rect, &summary, accent)
                }
                StudioTab::Backup => {
                    self.render_backup(&d, content_rect, &summary, &drive_st, accent)
                }
            }

            if win_rad > 0.0 {
                if clipped {
                    d.pop_layer();
                }
                d.stroke_rrect(win_rect, win_rad, 1.0, Color::rgba(255, 255, 255, 0.13));
            } else {
                d.pop_clip();
            }
        }
        self.surface.end();
    }

    fn render_header(&mut self, d: &Draw, tb: D2D_RECT_F, accent: Color, is_max: bool) {
        let tb_grad = d.linear_grad(
            tb.left,
            tb.top,
            tb.left,
            tb.bottom,
            &[
                (0.0, Color::rgba(255, 255, 255, 0.035)),
                (1.0, Color::rgba(255, 255, 255, 0.008)),
            ],
        );
        d.fill_rect_grad(tb, &tb_grad);
        d.line(
            tb.left,
            tb.bottom - 0.5,
            tb.right,
            tb.bottom - 0.5,
            1.0,
            Color::rgba(255, 255, 255, 0.07),
            false,
        );

        let cy = (tb.top + tb.bottom) * 0.5;
        // Left crest
        let crest_cx = tb.left + 16.0 + 13.0;
        d.fill_circle_linear(
            crest_cx,
            cy,
            13.0,
            accent.with_alpha(0.24),
            accent.with_alpha(0.08),
        );
        d.stroke_circle(crest_cx, cy, 13.0, 1.5, accent.with_alpha(0.78));
        d.draw_hippo_icon(crest_cx, cy, 14.0, Color::from_hex("#f8fafc"));

        // Title + Badge
        let title_x = crest_cx + 13.0 + 10.0;
        d.draw_text(
            "Pomo Pomo",
            rect_f(title_x, tb.top, 110.0, 44.0),
            13.0,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        let tw = d.measure_text("Plus Jakarta Sans", "Pomo Pomo", 13.0, 700).0;
        let badge_x = title_x + tw + 10.0;
        let badge_w = d.measure_text("Plus Jakarta Sans", "FOCUS STUDIO", 9.5, 700).0 + 16.0;
        let badge_r = rect_f(badge_x, cy - 9.0, badge_w, 18.0);
        d.fill_rrect(badge_r, 9.0, Color::rgba(255, 255, 255, 0.045));
        d.stroke_rrect(badge_r, 9.0, 1.0, Color::rgba(255, 255, 255, 0.08));
        d.draw_text(
            "FOCUS STUDIO",
            badge_r,
            9.5,
            700,
            Color::from_hex("#94a3b8"),
            TextAlignH::Center,
            TextAlignV::Center,
        );

        // Right sculpted pill controls
        let ctrl_w = 96.0;
        let ctrl_h = 32.0;
        let ctrl_x = tb.right - 12.0 - ctrl_w;
        let ctrl_y = cy - ctrl_h * 0.5;
        let cr = rect_f(ctrl_x, ctrl_y, ctrl_w, ctrl_h);
        self.controls_rect = cr;
        d.fill_rrect(cr, 16.0, Color::rgba(8, 10, 16, 0.65));
        d.stroke_rrect(cr, 16.0, 1.0, Color::rgba(255, 255, 255, 0.09));

        let min_cx = ctrl_x + 6.0 + 12.0;
        let max_cx = min_cx + 24.0 + 6.0;
        let cls_cx = max_cx + 24.0 + 6.0;

        for (cx, id, is_close) in [
            (min_cx, HitId::WinMin, false),
            (max_cx, HitId::WinMax, false),
            (cls_cx, HitId::WinClose, true),
        ] {
            let hot = self.hot_id.as_ref() == Some(&id);
            let br = rect_f(cx - 12.0, cy - 12.0, 24.0, 24.0);
            if is_close {
                if hot {
                    let g = d.linear_grad(
                        cx,
                        cy - 12.0,
                        cx,
                        cy + 12.0,
                        &[
                            (0.0, Color::from_hex("#fb7185")),
                            (1.0, Color::from_hex("#e11d48")),
                        ],
                    );
                    d.fill_rrect_grad(br, 12.0, &g);
                    d.stroke_circle(cx, cy, 12.0, 1.0, Color::rgba(255, 255, 255, 0.25));
                } else {
                    d.fill_circle(cx, cy, 12.0, Color::rgba(244, 63, 94, 0.16));
                    d.stroke_circle(cx, cy, 12.0, 1.0, Color::rgba(244, 63, 94, 0.38));
                }
                let ico = if hot {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::from_hex("#fda4af")
                };
                d.draw_svg_stroke("M7 7L17 17 M17 7L7 17", cx, cy, 24.0, 10.0, 2.3, ico);
            } else {
                let bg = if hot {
                    Color::rgba(255, 255, 255, 0.14)
                } else {
                    Color::rgba(255, 255, 255, 0.05)
                };
                let bdr = if hot {
                    Color::rgba(255, 255, 255, 0.22)
                } else {
                    Color::rgba(255, 255, 255, 0.08)
                };
                let fg = if hot {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::from_hex("#cbd5e1")
                };
                d.fill_circle(cx, cy, 12.0, bg);
                d.stroke_circle(cx, cy, 12.0, 1.0, bdr);
                if id == HitId::WinMin {
                    d.draw_svg_stroke("M6 12L18 12", cx, cy, 24.0, 11.0, 2.2, fg);
                } else if is_max {
                    d.draw_svg_stroke("M8 5H18V15", cx, cy, 24.0, 10.0, 2.0, fg);
                    d.stroke_rrect(rect_f(cx - 2.9, cy - 1.7, 4.6, 4.6), 1.0, 1.2, fg);
                } else {
                    d.stroke_rrect(rect_f(cx - 3.2, cy - 3.2, 6.4, 6.4), 1.4, 1.2, fg);
                }
            }
            self.push_hit(br, id);
        }
    }

    fn render_nav(&mut self, d: &Draw, nav: D2D_RECT_F, accent: Color) {
        d.fill_rrect(nav, 19.0, Color::rgba(11, 14, 21, 0.78));
        d.stroke_rrect(nav, 19.0, 1.0, Color::rgba(255, 255, 255, 0.08));

        let tabs = [
            (StudioTab::Overview, "Overview"),
            (StudioTab::Tasks, "Tasks"),
            (StudioTab::Streak, "Streak & History"),
            (StudioTab::Appearance, "Appearance"),
            (StudioTab::Backup, "Backup & Cloud"),
        ];
        let inner_w = (nav.right - nav.left) - 8.0;
        let gap = 5.0;
        let tab_w = (inner_w - gap * 4.0) / 5.0;

        for (i, (tab, label)) in tabs.iter().enumerate() {
            let x = nav.left + 4.0 + i as f32 * (tab_w + gap);
            let tr = rect_f(x, nav.top + 4.0, tab_w, 30.0);
            let active = self.tab == *tab;
            let hit_id = HitId::Tab(*tab);
            let hot = self.hot_id.as_ref() == Some(&hit_id);

            if active {
                let g = d.linear_grad(
                    tr.left,
                    tr.top,
                    tr.left,
                    tr.bottom,
                    &[
                        (0.0, accent.with_alpha(0.22)),
                        (1.0, accent.with_alpha(0.09)),
                    ],
                );
                d.fill_rrect_grad(tr, 15.0, &g);
                d.stroke_rrect(tr, 15.0, 1.0, accent.with_alpha(0.46));
            } else if hot {
                d.fill_rrect(tr, 15.0, Color::rgba(255, 255, 255, 0.04));
            }

            let fg = if active {
                Color::rgb(255, 255, 255)
            } else if hot {
                Color::from_hex("#e2e8f0")
            } else {
                Color::from_hex("#94a3b8")
            };

            let tw = d.measure_text("Plus Jakarta Sans", label, 11.0, 600).0;
            let total_content = 13.0 + 5.0 + tw;
            let start_x = tr.left + (tab_w - total_content) * 0.5;
            let icon_cx = start_x + 6.5;
            let icon_cy = tr.top + 15.0;

            match tab {
                StudioTab::Overview => {
                    d.stroke_rrect(rect_f(icon_cx - 4.8, icon_cy + 0.0, 2.2, 4.8), 0.5, 1.2, fg);
                    d.stroke_rrect(rect_f(icon_cx - 1.1, icon_cy - 2.6, 2.2, 7.4), 0.5, 1.2, fg);
                    d.stroke_rrect(rect_f(icon_cx + 2.6, icon_cy - 4.8, 2.2, 9.6), 0.5, 1.2, fg);
                }
                StudioTab::Tasks => {
                    d.draw_svg_stroke(
                        "M9 11l3 3L22 4 M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11",
                        icon_cx,
                        icon_cy,
                        24.0,
                        13.0,
                        2.0,
                        fg,
                    );
                }
                StudioTab::Streak => {
                    d.draw_svg_stroke(
                        "M12 2c.6 3.5 3.2 5.4 4.5 7.7A6.5 6.5 0 1 1 6 13.5c0-2.1 1-4.1 2.6-5.5 0 1.8.8 3 2.1 3.7C10.2 8.7 10.7 5.5 12 2z",
                        icon_cx,
                        icon_cy,
                        24.0,
                        13.0,
                        2.0,
                        fg,
                    );
                }
                StudioTab::Appearance => {
                    d.draw_svg_stroke(
                        "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.9 0 1.7-.7 1.7-1.6 0-.4-.2-.8-.4-1.1-.3-.3-.4-.7-.4-1.1 0-.9.7-1.6 1.6-1.6H17c2.8 0 5-2.2 5-5 0-5-4.5-9.6-10-9.6z",
                        icon_cx,
                        icon_cy,
                        24.0,
                        13.0,
                        2.0,
                        fg,
                    );
                }
                StudioTab::Backup => {
                    d.draw_svg_stroke(
                        "M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z",
                        icon_cx,
                        icon_cy,
                        24.0,
                        13.0,
                        2.0,
                        fg,
                    );
                }
            }

            d.draw_text(
                label,
                rect_f(start_x + 18.0, tr.top, tw + 4.0, 30.0),
                11.0,
                600,
                fg,
                TextAlignH::Left,
                TextAlignV::Center,
            );
            self.push_hit(tr, hit_id);
        }
    }

    fn draw_panel(&self, d: &Draw, r: D2D_RECT_F, rad: f32, border: Option<Color>) {
        let g = d.linear_grad(
            r.left,
            r.top,
            r.left,
            r.bottom,
            &[
                (0.0, Color::rgba(20, 25, 36, 0.78)),
                (1.0, Color::rgba(13, 17, 25, 0.90)),
            ],
        );
        d.fill_rrect_grad(r, rad, &g);
        d.stroke_rrect(
            r,
            rad,
            1.0,
            border.unwrap_or(Color::rgba(255, 255, 255, 0.085)),
        );
    }

    fn render_overview(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        accent: Color,
    ) {
        let w = area.right - area.left;
        let gap = 10.0;
        let card_w = (w - gap * 3.0) / 4.0;
        let card_h = 84.0;

        // 4 KPI Cards
        for i in 0..4 {
            let cx = area.left + i as f32 * (card_w + gap);
            let cr = rect_f(cx, area.top, card_w, card_h);
            if i == 0 {
                let g = d.linear_grad(
                    cr.left,
                    cr.top,
                    cr.right,
                    cr.bottom,
                    &[
                        (0.0, Color::rgba(251, 191, 36, 0.08)),
                        (0.65, Color::rgba(13, 17, 25, 0.94)),
                        (1.0, Color::rgba(13, 17, 25, 0.94)),
                    ],
                );
                d.fill_rrect_grad(cr, 14.0, &g);
                d.stroke_rrect(cr, 14.0, 1.0, Color::rgba(251, 191, 36, 0.28));
            } else {
                let g = d.linear_grad(
                    cr.left,
                    cr.top,
                    cr.left,
                    cr.bottom,
                    &[
                        (0.0, Color::rgba(22, 27, 39, 0.78)),
                        (1.0, Color::rgba(13, 17, 25, 0.92)),
                    ],
                );
                d.fill_rrect_grad(cr, 14.0, &g);
                d.stroke_rrect(cr, 14.0, 1.0, Color::rgba(255, 255, 255, 0.085));
            }

            let ix = cr.left + 12.0;
            let iw = card_w - 24.0;
            let ico_cx = cr.right - 12.0 - 11.0;
            let ico_cy = cr.top + 10.0 + 11.0;
            d.fill_circle(ico_cx, ico_cy, 11.0, Color::rgba(255, 255, 255, 0.05));

            match i {
                0 => {
                    d.draw_text(
                        "CURRENT STREAK",
                        rect_f(ix, cr.top + 10.0, iw - 26.0, 22.0),
                        10.0,
                        700,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_svg_fill(
                        "M12 2c.4 3.2-1.8 4.9-2.8 6.8-.9 1.7-.4 3.7 1.1 4.8.2-1.4 1.1-2.5 2.2-3.2.5 1.8 2.2 2.8 2.2 5a4.7 4.7 0 0 1-9.4 0c0-3.8 2.7-6.8 6.7-13.4z",
                        ico_cx,
                        ico_cy,
                        24.0,
                        12.0,
                        Color::from_hex("#fbbf24"),
                    );
                    let st_txt = format!(
                        "{} {}",
                        summary.current_streak,
                        if summary.current_streak == 1 { "day" } else { "days" }
                    );
                    d.draw_text(
                        &st_txt,
                        rect_f(ix, cr.top + 31.0, iw, 24.0),
                        19.0,
                        800,
                        Color::from_hex("#fbbf24"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_text(
                        &format!("Longest: {} days", summary.longest_streak),
                        rect_f(ix, cr.top + 56.0, iw, 16.0),
                        10.5,
                        400,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                }
                1 => {
                    d.draw_text(
                        "TODAY'S STUDY",
                        rect_f(ix, cr.top + 10.0, iw - 26.0, 22.0),
                        10.0,
                        700,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    let c_acc = accent.mix(Color::rgb(255, 255, 255), 0.28);
                    d.stroke_circle(ico_cx, ico_cy, 4.5, 1.2, c_acc);
                    d.draw_svg_stroke("M12 7v5l3 2", ico_cx, ico_cy, 24.0, 12.0, 2.0, c_acc);
                    d.draw_text(
                        &format_human(summary.today.total_seconds),
                        rect_f(ix, cr.top + 31.0, iw, 24.0),
                        19.0,
                        800,
                        Color::from_hex("#f8fafc"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_text(
                        &format!(
                            "Pomo {} • ∞ {}",
                            format_human(summary.today.pomodoro_seconds),
                            format_human(summary.today.unlimited_seconds)
                        ),
                        rect_f(ix, cr.top + 55.0, iw, 15.0),
                        10.5,
                        400,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    let track = rect_f(ix, cr.bottom - 10.0, iw, 4.0);
                    d.fill_rrect(track, 2.0, Color::rgba(255, 255, 255, 0.08));
                    let goal_sec = (summary.daily_goal_minutes * 60).max(60) as f32;
                    let pct = (summary.today.total_seconds as f32 / goal_sec).clamp(0.0, 1.0);
                    if pct > 0.01 {
                        let fill_r = rect_f(ix, track.top, (iw * pct).max(4.0), 4.0);
                        let g = d.linear_grad(
                            fill_r.left,
                            fill_r.top,
                            fill_r.right,
                            fill_r.top,
                            &[(0.0, accent), (1.0, Color::from_hex("#22c55e"))],
                        );
                        d.fill_rrect_grad(fill_r, 2.0, &g);
                    }
                }
                2 => {
                    d.draw_text(
                        "LAST 7 DAYS",
                        rect_f(ix, cr.top + 10.0, iw - 26.0, 22.0),
                        10.0,
                        700,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_svg_stroke(
                        "M4 18V9 M10 18V5 M16 18v-7 M20 18V8",
                        ico_cx,
                        ico_cy,
                        24.0,
                        12.0,
                        2.0,
                        Color::from_hex("#e2e8f0"),
                    );
                    d.draw_text(
                        &format_human(summary.week_seconds),
                        rect_f(ix, cr.top + 31.0, iw, 24.0),
                        19.0,
                        800,
                        Color::from_hex("#f8fafc"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_text(
                        &format!("Avg: {} / day", format_human(summary.week_seconds / 7)),
                        rect_f(ix, cr.top + 56.0, iw, 16.0),
                        10.5,
                        400,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                }
                _ => {
                    d.draw_text(
                        "ALL-TIME TOTAL",
                        rect_f(ix, cr.top + 10.0, iw - 26.0, 22.0),
                        10.0,
                        700,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_svg_stroke(
                        "M9 13l-1 8 4-2 4 2-1-8",
                        ico_cx,
                        ico_cy,
                        24.0,
                        12.0,
                        2.0,
                        Color::from_hex("#94a3b8"),
                    );
                    d.stroke_circle(ico_cx, ico_cy - 2.0, 2.5, 1.1, Color::from_hex("#94a3b8"));
                    d.draw_text(
                        &format_human(summary.total_all_time_seconds),
                        rect_f(ix, cr.top + 31.0, iw, 24.0),
                        19.0,
                        800,
                        Color::from_hex("#f8fafc"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                    d.draw_text(
                        &format!(
                            "{} active days • {} pomodoros",
                            summary.total_days_studied, summary.total_pomodoros
                        ),
                        rect_f(ix, cr.top + 56.0, iw, 16.0),
                        10.5,
                        400,
                        Color::from_hex("#94a3b8"),
                        TextAlignH::Left,
                        TextAlignV::Center,
                    );
                }
            }
        }

        // Chart Panel
        let panel_y = area.top + card_h + 11.0;
        let panel_r = rect_f(
            area.left,
            panel_y,
            w,
            (area.bottom - panel_y).max(200.0),
        );
        self.draw_panel(d, panel_r, 15.0, None);

        let header_x = panel_r.left + 15.0;
        let header_y = panel_r.top + 12.0;
        d.draw_text(
            "Daily Study Time",
            rect_f(header_x, header_y, 200.0, 18.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        let pal = bar_palette(&summary.appearance.theme_accent);
        // Legend
        let leg_y = header_y + 23.0;
        d.fill_circle_linear(
            header_x + 5.0,
            leg_y + 6.0,
            5.0,
            pal.pomo_top,
            pal.pomo_bot,
        );
        d.draw_text(
            "Pomodoro",
            rect_f(header_x + 15.0, leg_y, 65.0, 13.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.fill_circle_linear(
            header_x + 86.0,
            leg_y + 6.0,
            5.0,
            pal.unlim_top,
            pal.unlim_bot,
        );
        d.draw_text(
            "Unlimited",
            rect_f(header_x + 96.0, leg_y, 65.0, 13.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.line(
            header_x + 162.0,
            leg_y + 6.0,
            header_x + 174.0,
            leg_y + 6.0,
            2.0,
            Color::from_hex("#22c55e"),
            true,
        );
        d.draw_text(
            "Daily Goal",
            rect_f(header_x + 179.0, leg_y, 65.0, 13.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        // Range tabs (7D / 14D / 30D)
        let rt_w = 126.0;
        let rt_h = 28.0;
        let rt_x = panel_r.right - 15.0 - rt_w;
        let rt_y = header_y + 3.0;
        d.fill_rrect(rect_f(rt_x, rt_y, rt_w, rt_h), 14.0, Color::from_hex("#0a0d14"));
        d.stroke_rrect(
            rect_f(rt_x, rt_y, rt_w, rt_h),
            14.0,
            1.0,
            Color::rgba(255, 255, 255, 0.08),
        );
        for (i, (days, lbl)) in [(7_i64, "7D"), (14_i64, "14D"), (30_i64, "30D")]
            .iter()
            .enumerate()
        {
            let bx = rt_x + 3.0 + i as f32 * 40.0;
            let br = rect_f(bx, rt_y + 3.0, 38.0, 22.0);
            let act = self.selected_days == *days;
            let id = HitId::RangeDays(*days);
            let hot = self.hot_id.as_ref() == Some(&id);
            if act {
                let g = d.linear_grad(
                    br.left,
                    br.top,
                    br.left,
                    br.bottom,
                    &[
                        (0.0, accent.mix(Color::rgb(255, 255, 255), 0.22)),
                        (1.0, accent.mix(Color::rgb(0, 0, 0), 0.12)),
                    ],
                );
                d.fill_rrect_grad(br, 11.0, &g);
            }
            let fc = if act {
                Color::rgb(255, 255, 255)
            } else if hot {
                Color::from_hex("#e2e8f0")
            } else {
                Color::from_hex("#94a3b8")
            };
            d.draw_text(
                lbl,
                br,
                10.5,
                700,
                fc,
                TextAlignH::Center,
                TextAlignV::Center,
            );
            self.push_hit(br, id);
        }

        // Stacked Bar Chart Plot
        let chart_r = rect_f(
            panel_r.left + 15.0,
            leg_y + 24.0,
            (panel_r.right - panel_r.left) - 30.0,
            (panel_r.bottom - 14.0 - (leg_y + 24.0)).max(120.0),
        );
        self.render_chart_canvas(d, chart_r, summary, &pal);
    }

    fn render_chart_canvas(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        pal: &ThemePair,
    ) {
        let series = &summary.daily_series;
        let goal_minutes = summary.daily_goal_minutes.max(5) as f32;
        let max_data_min = series
            .iter()
            .map(|r| r.total_seconds as f32 / 60.0)
            .fold(0.0_f32, f32::max);
        let raw_max = (goal_minutes * 1.1).max(max_data_min * 1.15).max(30.0);

        let tick_step: f32 = if raw_max <= 60.0 {
            15.0
        } else if raw_max <= 180.0 {
            30.0
        } else if raw_max <= 360.0 {
            60.0
        } else {
            120.0
        };
        let grid_steps = ((raw_max / tick_step).ceil() as i32).max(3);
        let max_minutes = grid_steps as f32 * tick_step;

        let pad_left = 42.0;
        let pad_right = 12.0;
        let pad_top = 10.0;
        let pad_bottom = 24.0;
        let plot_x = area.left + pad_left;
        let plot_y = area.top + pad_top;
        let plot_w = ((area.right - area.left) - pad_left - pad_right).max(50.0);
        let plot_h = ((area.bottom - area.top) - pad_top - pad_bottom).max(50.0);
        let base_y = plot_y + plot_h;

        for i in 0..=grid_steps {
            let val_min = tick_step * i as f32;
            let y = plot_y + plot_h - (val_min / max_minutes) * plot_h;
            d.line(
                plot_x,
                y,
                plot_x + plot_w,
                y,
                1.0,
                Color::rgba(255, 255, 255, 0.06),
                false,
            );
            d.draw_text(
                &format_axis_label(val_min),
                rect_f(area.left, y - 8.0, pad_left - 6.0, 16.0),
                11.0,
                400,
                Color::from_hex("#64748b"),
                TextAlignH::Right,
                TextAlignV::Center,
            );
        }

        let goal_y = plot_y + plot_h - (goal_minutes / max_minutes) * plot_h;
        if goal_y >= plot_y && goal_y <= base_y {
            d.line(
                plot_x,
                goal_y,
                plot_x + plot_w,
                goal_y,
                1.2,
                Color::rgba(34, 197, 94, 0.7),
                true,
            );
        }

        let count = series.len().max(1);
        let slot_w = plot_w / count as f32;
        let bar_w = (slot_w * 0.62).clamp(6.0, 28.0);
        let label_every = if count > 20 { 5 } else if count > 10 { 2 } else { 1 };

        for (idx, day) in series.iter().enumerate() {
            let pomo_min = day.pomodoro_seconds as f32 / 60.0;
            let unlim_min = day.unlimited_seconds as f32 / 60.0;
            let total_min = pomo_min + unlim_min;

            let slot_x = plot_x + idx as f32 * slot_w;
            let x = slot_x + (slot_w - bar_w) * 0.5;
            let total_h = (total_min / max_minutes) * plot_h;
            let pomo_h = (pomo_min / max_minutes) * plot_h;
            let unlim_h = (unlim_min / max_minutes) * plot_h;
            let is_today = idx == count - 1;
            let is_hovered = self.hovered_bar_idx == Some(idx);
            let bar_rad = (bar_w * 0.36).min(6.0);

            self.push_hit(rect_f(slot_x, plot_y, slot_w, plot_h), HitId::ChartBar(idx));
            self.chart_bars.push(ChartBarRect {
                idx,
                x: slot_x,
                w: slot_w,
                day: day.clone(),
            });

            // Soft track pillar
            if let Ok(pillar_geom) = d.gfx.top_rounded_rect_path(x, plot_y, bar_w, plot_h, bar_rad) {
                unsafe {
                    let b: windows::Win32::Graphics::Direct2D::ID2D1Brush = d
                        .solid(if is_hovered {
                            Color::rgba(255, 255, 255, 0.045)
                        } else {
                            Color::rgba(255, 255, 255, 0.02)
                        })
                        .cast()
                        .unwrap();
                    d.dc.FillGeometry(&pillar_geom, &b, None);
                }
            }

            if total_h > 0.5 {
                let render_h = total_h.max(4.0);
                let top_y = base_y - render_h;
                let has_pomo = pomo_h > 0.0;
                let has_unlim = unlim_h > 0.0;
                let both = has_pomo && has_unlim;
                let pomo_draw_h = if both {
                    pomo_h.clamp(3.0, (render_h - 3.0).max(3.0))
                } else if has_pomo {
                    render_h
                } else {
                    0.0
                };
                let unlim_draw_h = if both {
                    (render_h - pomo_draw_h).max(3.0)
                } else if has_unlim {
                    render_h
                } else {
                    0.0
                };
                let split_y = base_y - pomo_draw_h;

                if let Ok(bar_geom) = d.gfx.top_rounded_rect_path(x, top_y, bar_w, render_h, bar_rad) {
                    let clipped = d.push_geom_clip(&bar_geom, rect_f(x, top_y, bar_w, render_h));
                    if has_pomo {
                        let pg = d.linear_grad(
                            0.0,
                            split_y,
                            0.0,
                            base_y,
                            &[
                                (0.0, pal.pomo_top.with_alpha(if is_hovered { 0.94 } else { 0.82 })),
                                (1.0, pal.pomo_bot.with_alpha(if is_hovered { 0.74 } else { 0.54 })),
                            ],
                        );
                        d.fill_rect_grad(rect_f(x, split_y, bar_w, pomo_draw_h), &pg);
                    }
                    if has_unlim {
                        let ug = d.linear_grad(
                            0.0,
                            top_y,
                            0.0,
                            top_y + unlim_draw_h,
                            &[
                                (0.0, pal.unlim_top.with_alpha(if is_hovered { 0.94 } else { 0.84 })),
                                (1.0, pal.unlim_bot.with_alpha(if is_hovered { 0.74 } else { 0.54 })),
                            ],
                        );
                        d.fill_rect_grad(rect_f(x, top_y, bar_w, unlim_draw_h), &ug);
                    }

                    // Diagonal frosted micro-texture
                    let mut ty = top_y - bar_w;
                    while ty < base_y + bar_w {
                        d.line(
                            x - 2.0,
                            ty,
                            x + bar_w + 2.0,
                            ty - bar_w,
                            1.0,
                            Color::rgba(255, 255, 255, 0.045),
                            false,
                        );
                        ty += 6.0;
                    }

                    // Soft inner top sheen
                    let sh_h = render_h.min(8.0);
                    let sh = d.linear_grad(
                        0.0,
                        top_y,
                        0.0,
                        top_y + sh_h,
                        &[
                            (0.0, Color::rgba(255, 255, 255, 0.24)),
                            (1.0, Color::rgba(255, 255, 255, 0.0)),
                        ],
                    );
                    d.fill_rect_grad(rect_f(x, top_y, bar_w, sh_h), &sh);

                    if clipped {
                        d.pop_layer();
                    }
                }

                if both {
                    d.fill_rect(rect_f(x, split_y - 1.0, bar_w, 2.0), Color::from_hex("#0e131d"));
                }

                if is_hovered {
                    if both {
                        unsafe {
                            let pb: windows::Win32::Graphics::Direct2D::ID2D1Brush =
                                d.solid(pal.pomo_border.with_alpha(0.95)).cast().unwrap();
                            let pr = rect_f(
                                x + 0.7,
                                split_y + 1.2,
                                (bar_w - 1.4).max(1.0),
                                (pomo_draw_h - 1.9).max(1.0),
                            );
                            d.dc.DrawRectangle(&pr, &pb, 1.4, None);
                            if let Ok(ug) = d.gfx.top_rounded_rect_path(
                                x + 0.7,
                                top_y + 0.7,
                                (bar_w - 1.4).max(1.0),
                                (unlim_draw_h - 1.9).max(1.0),
                                (bar_rad - 0.5).max(1.0),
                            ) {
                                let ub: windows::Win32::Graphics::Direct2D::ID2D1Brush =
                                    d.solid(pal.unlim_border.with_alpha(0.95)).cast().unwrap();
                                d.dc.DrawGeometry(&ug, &ub, 1.4, None);
                            }
                        }
                    } else {
                        let col = if has_pomo {
                            pal.pomo_border
                        } else {
                            pal.unlim_border
                        };
                        if let Ok(bg) = d.gfx.top_rounded_rect_path(
                            x + 0.7,
                            top_y + 0.7,
                            (bar_w - 1.4).max(1.0),
                            (render_h - 1.4).max(1.0),
                            (bar_rad - 0.5).max(1.0),
                        ) {
                            unsafe {
                                let bb: windows::Win32::Graphics::Direct2D::ID2D1Brush =
                                    d.solid(col.with_alpha(0.95)).cast().unwrap();
                                d.dc.DrawGeometry(&bg, &bb, 1.4, None);
                            }
                        }
                    }
                }
            }

            if idx % label_every == 0 || is_today {
                let lbl = short_date_label(&day.date);
                d.draw_text(
                    &lbl,
                    rect_f(x + bar_w * 0.5 - 24.0, base_y + 6.0, 48.0, 16.0),
                    11.0,
                    if is_today { 700 } else { 500 },
                    if is_today {
                        Color::from_hex("#f8fafc")
                    } else {
                        Color::from_hex("#94a3b8")
                    },
                    TextAlignH::Center,
                    TextAlignV::Top,
                );
            }
        }

        // Floating Tooltip
        if let Some(h_idx) = self.hovered_bar_idx {
            if let Some(bar) = self.chart_bars.iter().find(|b| b.idx == h_idx) {
                let d_row = &bar.day;
                let l1 = format!("{} ({})", short_date_label(&d_row.date), d_row.date);
                let l2 = format!("Total: {}", format_human(d_row.total_seconds));
                let l3 = format!(
                    "Pomodoro: {} • ∞: {}",
                    format_human(d_row.pomodoro_seconds),
                    format_human(d_row.unlimited_seconds)
                );
                let w1 = d.measure_text("Plus Jakarta Sans", &l1, 11.0, 700).0;
                let w2 = d.measure_text("Plus Jakarta Sans", &l2, 11.0, 600).0;
                let w3 = d.measure_text("Plus Jakarta Sans", &l3, 11.0, 400).0;
                let tip_w = w1.max(w2).max(w3) + 22.0;
                let tip_h = 56.0;
                let center_x = bar.x + bar.w * 0.5;
                let tip_x = (center_x - tip_w * 0.5)
                    .clamp(area.left + 6.0, (area.right - tip_w - 6.0).max(area.left + 6.0));
                let tip_y = area.top + 8.0;
                let tr = rect_f(tip_x, tip_y, tip_w, tip_h);
                d.fill_rrect(tr, 8.0, Color::rgba(11, 14, 22, 0.96));
                d.stroke_rrect(tr, 8.0, 1.0, Color::rgba(255, 255, 255, 0.16));
                d.draw_text(
                    &l1,
                    rect_f(tip_x + 10.0, tip_y + 6.0, tip_w - 20.0, 14.0),
                    11.0,
                    700,
                    Color::from_hex("#f8fafc"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                d.draw_text(
                    &l2,
                    rect_f(tip_x + 10.0, tip_y + 21.0, tip_w - 20.0, 14.0),
                    11.0,
                    600,
                    Color::from_hex("#f8fafc"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                d.draw_text(
                    &l3,
                    rect_f(tip_x + 10.0, tip_y + 36.0, tip_w - 20.0, 14.0),
                    11.0,
                    400,
                    Color::from_hex("#cbd5e1"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
            }
        }
    }

    fn draw_primary_btn(&mut self, d: &Draw, r: D2D_RECT_F, text: &str, id: HitId, accent: Color, disabled: bool) {
        let hot = self.hot_id.as_ref() == Some(&id);
        let top = accent.mix(Color::rgb(255, 255, 255), if hot { 0.30 } else { 0.22 });
        let bot = accent.mix(Color::rgb(0, 0, 0), if hot { 0.04 } else { 0.12 });
        let alpha = if disabled { 0.6 } else { 1.0 };
        let g = d.linear_grad(
            r.left,
            r.top,
            r.left,
            r.bottom,
            &[(0.0, top.with_alpha(alpha)), (1.0, bot.with_alpha(alpha))],
        );
        d.fill_rrect_grad(r, (r.bottom - r.top) * 0.5, &g);
        d.stroke_rrect(
            r,
            (r.bottom - r.top) * 0.5,
            1.0,
            Color::rgba(255, 255, 255, 0.18 * alpha),
        );
        d.draw_text(
            text,
            r,
            11.5,
            700,
            Color::rgba(255, 255, 255, alpha),
            TextAlignH::Center,
            TextAlignV::Center,
        );
        if !disabled {
            self.push_hit(r, id);
        }
    }

    fn draw_action_btn(&mut self, d: &Draw, r: D2D_RECT_F, text: &str, id: HitId, disabled: bool) {
        let hot = self.hot_id.as_ref() == Some(&id);
        let alpha = if disabled { 0.55 } else { 1.0 };
        d.fill_rrect(
            r,
            (r.bottom - r.top) * 0.5,
            Color::rgba(255, 255, 255, if hot && !disabled { 0.12 } else { 0.06 }),
        );
        d.stroke_rrect(
            r,
            (r.bottom - r.top) * 0.5,
            1.0,
            Color::rgba(255, 255, 255, if hot && !disabled { 0.24 } else { 0.12 }),
        );
        d.draw_text(
            text,
            r,
            11.5,
            700,
            Color::from_hex("#e2e8f0").with_alpha(alpha),
            TextAlignH::Center,
            TextAlignV::Center,
        );
        if !disabled {
            self.push_hit(r, id);
        }
    }

    fn draw_checkbox(&mut self, d: &Draw, x: f32, cy: f32, checked: bool, label: &str, id: HitId, accent: Color) -> f32 {
        let lw = d.measure_text("Plus Jakarta Sans", label, 11.5, 500).0;
        let hit_r = rect_f(x, cy - 12.0, 15.0 + 6.0 + lw + 4.0, 24.0);
        let hot = self.hot_id.as_ref() == Some(&id);
        let box_r = rect_f(x, cy - 7.5, 15.0, 15.0);
        if checked {
            d.fill_rrect(box_r, 4.5, accent);
            d.stroke_rrect(box_r, 4.5, 1.5, accent);
            d.draw_svg_stroke(
                "M5 12.5l4.2 4.2L19 7",
                x + 7.5,
                cy,
                24.0,
                11.0,
                2.5,
                Color::rgb(255, 255, 255),
            );
        } else {
            d.fill_rrect(
                box_r,
                4.5,
                if hot { accent.with_alpha(0.14) } else { Color::from_hex("#0b0f17") },
            );
            d.stroke_rrect(
                box_r,
                4.5,
                1.5,
                if hot { accent } else { accent.with_alpha(0.48) },
            );
        }
        d.draw_text(
            label,
            rect_f(x + 21.0, cy - 10.0, lw + 6.0, 20.0),
            11.5,
            400,
            Color::from_hex("#e2e8f0"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        self.push_hit(hit_r, id);
        hit_r.right
    }

    fn render_tasks(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        drive_st: &DriveStatus,
        accent: Color,
    ) {
        self.draw_panel(d, area, 15.0, None);
        if !drive_st.connected || !drive_st.tasks_authorized {
            let cx = (area.left + area.right) * 0.5;
            let cy = (area.top + area.bottom) * 0.5;
            let ico_r = rect_f(cx - 22.0, cy - 86.0, 44.0, 44.0);
            d.fill_rrect(ico_r, 12.0, accent.mix(Color::from_hex("#0f141e"), 0.86));
            d.stroke_rrect(
                ico_r,
                12.0,
                1.0,
                accent.mix(Color::rgba(255, 255, 255, 0.08), 0.68),
            );
            d.draw_svg_stroke(
                "M9 11l3 3L22 4 M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11",
                cx,
                cy - 64.0,
                24.0,
                22.0,
                2.0,
                accent,
            );

            let (title, sub, btn_lbl) = if drive_st.connected && !drive_st.tasks_authorized {
                (
                    "Reconnect for Google Tasks",
                    "Your Google Drive account is linked, but needs one-time permission for Google Tasks.",
                    if self.connecting_oauth { "Choose account in browser..." } else { "Reconnect Google Account" },
                )
            } else {
                (
                    "Connect Google Tasks",
                    "Pick a task to study, check it off when finished, and sync updates directly back to your Google Tasks.",
                    if self.connecting_oauth { "Choose account in browser..." } else { "Connect Google Account" },
                )
            };
            d.draw_text(
                title,
                rect_f(cx - 195.0, cy - 32.0, 390.0, 22.0),
                14.5,
                700,
                Color::from_hex("#f8fafc"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
            d.draw_text_wrapped(
                sub,
                rect_f(cx - 195.0, cy - 4.0, 390.0, 42.0),
                11.5,
                400,
                Color::from_hex("#94a3b8"),
                TextAlignH::Center,
                TextAlignV::Top,
            );
            let bw = if self.connecting_oauth { 210.0 } else { 188.0 };
            self.draw_primary_btn(
                d,
                rect_f(cx - bw * 0.5, cy + 44.0, bw, 34.0),
                btn_lbl,
                HitId::TasksConnect,
                accent,
                self.connecting_oauth,
            );
            if !drive_st.last_sync_error.is_empty() && !self.connecting_oauth {
                d.draw_text_wrapped(
                    &drive_st.last_sync_error,
                    rect_f(cx - 220.0, cy + 88.0, 440.0, 38.0),
                    11.0,
                    500,
                    Color::from_hex("#fda4af"),
                    TextAlignH::Center,
                    TextAlignV::Top,
                );
            }
            return;
        }

        let ix = area.left + 15.0;
        let iw = (area.right - area.left) - 30.0;
        let mut cy = area.top + 14.0;

        // Toolbar
        d.draw_text(
            "Google Tasks",
            rect_f(ix, cy, 100.0, 29.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        let cur_list_title = self
            .task_lists
            .iter()
            .find(|l| l.id == self.selected_list_id)
            .map(|l| l.title.as_str())
            .unwrap_or("My Tasks");
        let sel_w = (d.measure_text("Plus Jakarta Sans", cur_list_title, 11.5, 600).0 + 36.0)
            .clamp(110.0, 210.0);
        let sel_r = rect_f(ix + 104.0, cy, sel_w, 29.0);
        d.fill_rrect(sel_r, 14.5, Color::from_hex("#0a0d14"));
        d.stroke_rrect(
            sel_r,
            14.5,
            1.0,
            if self.dropdown_open {
                accent
            } else {
                Color::rgba(255, 255, 255, 0.14)
            },
        );
        d.draw_text(
            cur_list_title,
            rect_f(sel_r.left + 12.0, sel_r.top, sel_w - 30.0, 29.0),
            11.5,
            600,
            Color::from_hex("#e2e8f0"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.draw_svg_stroke(
            "M6 9l6 6 6-6",
            sel_r.right - 14.0,
            cy + 14.5,
            24.0,
            12.0,
            2.0,
            Color::from_hex("#94a3b8"),
        );
        self.push_hit(sel_r, HitId::TasksListDropdown);

        let ref_r = rect_f(ix + iw - 72.0, cy + 0.5, 72.0, 28.0);
        self.draw_action_btn(d, ref_r, "Refresh", HitId::TasksRefresh, self.tasks_loading);
        self.draw_checkbox(
            d,
            ref_r.left - 132.0,
            cy + 14.5,
            self.tasks_show_completed,
            "Show completed",
            HitId::TasksShowCompleted,
            accent,
        );
        cy += 39.0;

        // Active Focus Strip
        if !summary.active_task.id.is_empty() && !summary.active_task.title.is_empty() {
            let strip = rect_f(ix, cy, iw, 40.0);
            d.fill_rrect(strip, 11.0, accent.mix(Color::from_hex("#0b0f18"), 0.88));
            d.stroke_rrect(strip, 11.0, 1.0, accent.with_alpha(0.36));
            d.fill_circle(ix + 16.0, cy + 20.0, 4.0, accent);
            d.draw_text(
                "FOCUSING ON",
                rect_f(ix + 28.0, cy, 88.0, 40.0),
                10.0,
                700,
                Color::from_hex("#94a3b8"),
                TextAlignH::Left,
                TextAlignV::Center,
            );
            let done_r = rect_f(strip.right - 156.0, cy + 6.0, 84.0, 28.0);
            let clr_r = rect_f(strip.right - 66.0, cy + 6.0, 56.0, 28.0);
            d.draw_text(
                &summary.active_task.title,
                rect_f(ix + 116.0, cy, (done_r.left - (ix + 124.0)).max(60.0), 40.0),
                12.5,
                700,
                Color::from_hex("#f8fafc"),
                TextAlignH::Left,
                TextAlignV::Center,
            );
            self.draw_primary_btn(d, done_r, "Mark Done", HitId::ActiveFocusDone, accent, false);
            self.draw_action_btn(d, clr_r, "Clear", HitId::ActiveFocusClear, false);
            cy += 50.0;
        }

        // Add task row
        let add_btn_r = rect_f(ix + iw - 86.0, cy + 2.0, 86.0, 28.0);
        let inp_r = rect_f(ix, cy, (iw - 94.0).max(120.0), 32.0);
        let inp_active = self.active_field == ActiveTextField::NewTask;
        d.fill_rrect(inp_r, 16.0, Color::from_hex("#0a0d14"));
        d.stroke_rrect(
            inp_r,
            16.0,
            1.0,
            if inp_active {
                accent
            } else {
                Color::rgba(255, 255, 255, 0.13)
            },
        );
        self.push_hit(inp_r, HitId::NewTaskInput);

        if self.new_task_text.is_empty() && !inp_active {
            d.draw_text(
                "Add a study task to Google Tasks...",
                rect_f(inp_r.left + 13.0, inp_r.top, inp_r.right - inp_r.left - 24.0, 32.0),
                12.0,
                400,
                Color::from_hex("#64748b"),
                TextAlignH::Left,
                TextAlignV::Center,
            );
        } else {
            let text_box = rect_f(inp_r.left + 13.0, inp_r.top, inp_r.right - inp_r.left - 24.0, 32.0);
            d.draw_text(
                &self.new_task_text,
                text_box,
                12.0,
                400,
                Color::from_hex("#f8fafc"),
                TextAlignH::Left,
                TextAlignV::Center,
            );
            if inp_active && self.caret_visible {
                let prefix = take_chars(&self.new_task_text, self.new_task_caret);
                let pw = d.measure_text("Plus Jakarta Sans", &prefix, 12.0, 400).0;
                let cx = (text_box.left + pw).min(text_box.right - 2.0);
                d.line(cx, inp_r.top + 8.0, cx, inp_r.bottom - 8.0, 1.4, Color::from_hex("#f8fafc"), false);
            }
        }
        self.draw_primary_btn(d, add_btn_r, "Add Task", HitId::AddTaskBtn, accent, false);
        cy += 42.0;

        // Task list area
        let list_r = rect_f(ix, cy, iw, (area.bottom - 12.0 - cy).max(60.0));
        let list_h = list_r.bottom - list_r.top;

        if self.tasks_loading && !self.tasks_loaded_once {
            d.draw_text(
                "Loading Google Tasks...",
                list_r,
                12.0,
                400,
                Color::from_hex("#64748b"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
        } else if !self.tasks_error.is_empty() {
            d.draw_text(
                &self.tasks_error,
                list_r,
                12.0,
                400,
                Color::from_hex("#fda4af"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
        } else {
            let mut ordered: Vec<GoogleTaskItem> = self
                .tasks
                .iter()
                .filter(|t| !t.completed)
                .cloned()
                .collect();
            ordered.extend(self.tasks.iter().filter(|t| t.completed).cloned());

            if ordered.is_empty() {
                d.draw_text(
                    "No tasks in this list yet. Add one above!",
                    list_r,
                    12.0,
                    400,
                    Color::from_hex("#64748b"),
                    TextAlignH::Center,
                    TextAlignV::Center,
                );
                self.tasks_max_scroll = 0.0;
            } else {
                let row_h = 44.0;
                let row_gap = 6.0;
                let total_h = ordered.len() as f32 * (row_h + row_gap) - row_gap;
                self.tasks_max_scroll = (total_h - list_h).max(0.0);
                self.tasks_scroll = self.tasks_scroll.clamp(0.0, self.tasks_max_scroll);

                d.push_clip(list_r);
                let row_w = if self.tasks_max_scroll > 0.5 {
                    iw - 12.0
                } else {
                    iw
                };

                for (i, t) in ordered.iter().enumerate() {
                    let ry = list_r.top + i as f32 * (row_h + row_gap) - self.tasks_scroll;
                    if ry + row_h < list_r.top || ry > list_r.bottom {
                        continue;
                    }
                    let rr = rect_f(list_r.left, ry, row_w, row_h);
                    let is_focused = !t.completed && summary.active_task.id == t.id;
                    let bg = if is_focused {
                        accent.mix(Color::rgba(255, 255, 255, 0.03), 0.90)
                    } else {
                        Color::rgba(255, 255, 255, 0.025)
                    };
                    let bdr = if is_focused {
                        accent.with_alpha(0.42)
                    } else {
                        Color::rgba(255, 255, 255, 0.055)
                    };
                    d.fill_rrect(rr, 11.0, bg);
                    d.stroke_rrect(rr, 11.0, 1.0, bdr);

                    // Checkbox
                    let chk_r = rect_f(rr.left + 12.0, ry + 13.5, 17.0, 17.0);
                    let chk_id = HitId::TaskCheck(t.id.clone());
                    if t.completed {
                        d.fill_rrect(chk_r, 5.5, accent);
                        d.draw_svg_stroke(
                            "M5 12.5l4.2 4.2L19 7",
                            chk_r.left + 8.5,
                            chk_r.top + 8.5,
                            24.0,
                            12.0,
                            2.5,
                            Color::rgb(255, 255, 255),
                        );
                    } else {
                        d.fill_rrect(chk_r, 5.5, Color::from_hex("#0b0f17"));
                        d.stroke_rrect(chk_r, 5.5, 1.5, accent.with_alpha(0.48));
                    }
                    self.push_hit(chk_r, chk_id);

                    let focus_w = if !t.completed { 74.0 } else { 0.0 };
                    let text_x = chk_r.right + 10.0;
                    let text_w = (rr.right - 12.0 - focus_w - text_x).max(40.0);

                    let due = format_due_date(&t.due);
                    let meta = match (due.is_empty(), t.notes.is_empty()) {
                        (true, true) => String::new(),
                        (false, true) => due,
                        (true, false) => t.notes.clone(),
                        (false, false) => format!("{due} • {}", t.notes),
                    };

                    let title_col = if t.completed {
                        Color::from_hex("#64748b")
                    } else {
                        Color::from_hex("#f1f5f9")
                    };
                    if meta.is_empty() {
                        d.draw_text(
                            &t.title,
                            rect_f(text_x, ry, text_w, row_h),
                            12.5,
                            600,
                            title_col,
                            TextAlignH::Left,
                            TextAlignV::Center,
                        );
                    } else {
                        d.draw_text(
                            &t.title,
                            rect_f(text_x, ry + 5.0, text_w, 18.0),
                            12.5,
                            600,
                            title_col,
                            TextAlignH::Left,
                            TextAlignV::Center,
                        );
                        d.draw_text(
                            &meta,
                            rect_f(text_x, ry + 23.0, text_w, 15.0),
                            10.5,
                            400,
                            Color::from_hex("#64748b"),
                            TextAlignH::Left,
                            TextAlignV::Center,
                        );
                    }

                    if t.completed {
                        let tw = d
                            .measure_text("Plus Jakarta Sans", &t.title, 12.5, 600)
                            .0
                            .min(text_w);
                        let line_y = if meta.is_empty() { ry + row_h * 0.5 } else { ry + 14.0 };
                        d.line(text_x, line_y, text_x + tw, line_y, 1.2, title_col, false);
                    } else {
                        let f_id = HitId::TaskFocus(t.id.clone());
                        let f_r = rect_f(rr.right - 78.0, ry + 9.5, 66.0, 25.0);
                        if is_focused {
                            self.draw_primary_btn(d, f_r, "Focusing", f_id, accent, false);
                        } else {
                            self.draw_action_btn(d, f_r, "Focus", f_id, false);
                        }
                    }
                }
                d.pop_clip();

                if self.tasks_max_scroll > 0.5 {
                    self.draw_scrollbar(
                        d,
                        list_r.right - 7.0,
                        list_r.top,
                        list_h,
                        self.tasks_scroll,
                        self.tasks_max_scroll,
                        total_h,
                        accent,
                        HitId::TasksScrollTrack,
                    );
                }
            }
        }

        // Dropdown overlay if open
        if self.dropdown_open && !self.task_lists.is_empty() {
            let item_h = 30.0;
            let drop_h = (self.task_lists.len() as f32 * item_h + 8.0).min(240.0);
            let dr = rect_f(sel_r.left, sel_r.bottom + 4.0, sel_r.right - sel_r.left, drop_h);
            d.fill_rrect(dr, 12.0, Color::from_hex("#0d111a"));
            d.stroke_rrect(dr, 12.0, 1.0, Color::rgba(255, 255, 255, 0.16));
            let lists_snapshot = self.task_lists.clone();
            for (idx, list) in lists_snapshot.iter().enumerate() {
                let ir = rect_f(
                    dr.left + 4.0,
                    dr.top + 4.0 + idx as f32 * item_h,
                    (dr.right - dr.left) - 8.0,
                    item_h,
                );
                if ir.bottom > dr.bottom {
                    break;
                }
                let opt_id = HitId::TasksListOption(list.id.clone());
                let hot = self.hot_id.as_ref() == Some(&opt_id);
                let act = list.id == self.selected_list_id;
                if act || hot {
                    d.fill_rrect(
                        ir,
                        8.0,
                        if act {
                            accent.with_alpha(0.20)
                        } else {
                            Color::rgba(255, 255, 255, 0.06)
                        },
                    );
                }
                d.draw_text(
                    &list.title,
                    rect_f(ir.left + 10.0, ir.top, (ir.right - ir.left) - 16.0, item_h),
                    11.5,
                    if act { 700 } else { 500 },
                    Color::from_hex("#f8fafc"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                self.push_hit(ir, opt_id);
            }
        }
    }

    fn render_streak(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        drive_st: &DriveStatus,
        accent: Color,
    ) {
        let w = area.right - area.left;
        // Panel 1: Heatmap
        let hm_panel_h = 236.0;
        let hm_panel = rect_f(area.left, area.top, w, hm_panel_h);
        self.draw_panel(d, hm_panel, 15.0, None);

        let ix = hm_panel.left + 15.0;
        let iw = w - 30.0;
        let weeks = self.desired_heatmap_weeks;
        let target_days = (weeks * 7) as usize;
        let full = &summary.heatmap_series;
        let slice = if full.len() > target_days {
            &full[full.len() - target_days..]
        } else {
            &full[..]
        };
        let disp_weeks = (slice.len() as f32 / 7.0).round().max(1.0) as i64;

        d.draw_text(
            &format!("Study Streak Heatmap ({disp_weeks} Weeks)"),
            rect_f(ix, hm_panel.top + 12.0, 320.0, 18.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.draw_text(
            &format!(
                "Current streak: {}d • Longest: {}d • Active days: {}",
                summary.current_streak, summary.longest_streak, summary.total_days_studied
            ),
            rect_f(ix, hm_panel.top + 31.0, 420.0, 15.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        // Legend (Less [5 cells] More)
        let lvls = ["#1c2230", "#14532d", "#15803d", "#22c55e", "#86efac"];
        let leg_r = hm_panel.right - 15.0;
        d.draw_text(
            "More",
            rect_f(leg_r - 30.0, hm_panel.top + 14.0, 30.0, 16.0),
            11.0,
            500,
            Color::from_hex("#94a3b8"),
            TextAlignH::Right,
            TextAlignV::Center,
        );
        for (i, hex) in lvls.iter().enumerate() {
            let cx = leg_r - 36.0 - (4 - i) as f32 * 19.0 - 13.0;
            let cr = rect_f(cx, hm_panel.top + 15.5, 13.0, 13.0);
            d.fill_rrect(cr, 4.0, Color::from_hex(hex));
            d.stroke_rrect(cr, 4.0, 1.0, Color::rgba(255, 255, 255, 0.04));
        }
        d.draw_text(
            "Less",
            rect_f(leg_r - 36.0 - 5.0 * 19.0 - 30.0, hm_panel.top + 14.0, 28.0, 16.0),
            11.0,
            500,
            Color::from_hex("#94a3b8"),
            TextAlignH::Right,
            TextAlignV::Center,
        );

        let grid_box = rect_f(ix, hm_panel.top + 54.0, iw, 7.0 * 17.0 + 6.0 * 4.0 + 20.0);
        d.fill_rrect(grid_box, 12.0, Color::rgba(7, 9, 14, 0.72));
        d.stroke_rrect(grid_box, 12.0, 1.0, Color::rgba(255, 255, 255, 0.06));

        let cols = ((slice.len() + 6) / 7).max(1);
        let grid_w = cols as f32 * 17.0 + (cols - 1) as f32 * 4.0;
        let gx0 = grid_box.left + (iw - grid_w) * 0.5;
        let gy0 = grid_box.top + 10.0;
        let goal_sec = (summary.daily_goal_minutes * 60).max(60) as f32;

        for (idx, day) in slice.iter().enumerate() {
            let col = idx / 7;
            let row = idx % 7;
            let cx = gx0 + col as f32 * 21.0;
            let cy = gy0 + row as f32 * 21.0;
            let cr = rect_f(cx, cy, 17.0, 17.0);
            let sec = day.total_seconds;
            let lvl = if sec <= 0 {
                0
            } else {
                let ratio = sec as f32 / goal_sec;
                if ratio >= 1.0 {
                    4
                } else if ratio >= 0.6 {
                    3
                } else if ratio >= 0.25 {
                    2
                } else {
                    1
                }
            };
            d.fill_rrect(cr, 4.0, Color::from_hex(lvls[lvl]));
            if day.date == summary.today.date {
                d.stroke_rrect(
                    rect_f(cx - 0.5, cy - 0.5, 18.0, 18.0),
                    4.5,
                    1.5,
                    Color::from_hex("#fbbf24"),
                );
            } else {
                d.stroke_rrect(cr, 4.0, 1.0, Color::rgba(255, 255, 255, 0.04));
            }
            self.push_hit(cr, HitId::HeatmapCell(idx));
        }

        let hover_info = if let Some(idx) = self.hovered_heatmap_idx {
            if let Some(d_row) = slice.get(idx) {
                format!(
                    "{} ({}): {} — Pomo {}, Unlimited {}",
                    short_date_label(&d_row.date),
                    d_row.date,
                    format_human(d_row.total_seconds),
                    format_human(d_row.pomodoro_seconds),
                    format_human(d_row.unlimited_seconds)
                )
            } else {
                "Hover a square to inspect exact daily breakdown".to_string()
            }
        } else {
            "Hover a square to inspect exact daily breakdown".to_string()
        };
        d.draw_text(
            &hover_info,
            rect_f(ix, grid_box.bottom + 7.0, iw, 16.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        // Quick Sync Strip
        let strip_y = hm_panel.bottom + 11.0;
        let strip = rect_f(area.left, strip_y, w, 54.0);
        d.fill_rrect(strip, 14.0, Color::rgba(16, 20, 30, 0.85));
        d.stroke_rrect(strip, 14.0, 1.0, Color::rgba(255, 255, 255, 0.085));

        let badge_cx = strip.left + 14.0 + 16.0;
        let badge_cy = strip.top + 27.0;
        d.fill_circle(badge_cx, badge_cy, 16.0, accent.with_alpha(0.16));
        d.stroke_circle(badge_cx, badge_cy, 16.0, 1.0, accent.with_alpha(0.34));
        d.draw_svg_stroke(
            "M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z",
            badge_cx,
            badge_cy,
            24.0,
            15.0,
            2.0,
            accent.mix(Color::rgb(255, 255, 255), 0.28),
        );

        d.draw_text(
            "Google Drive Sync",
            rect_f(strip.left + 56.0, strip.top + 10.0, 200.0, 16.0),
            12.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        let meta_txt = if !drive_st.last_sync_error.is_empty() {
            format!("Sync notice: {}", drive_st.last_sync_error)
        } else if drive_st.connected {
            if drive_st.syncing {
                "Syncing with Google Drive...".to_string()
            } else {
                format_drive_sync_time(drive_st.last_sync_at.as_deref())
            }
        } else {
            "Connect your account in Backup & Cloud to sync".to_string()
        };
        let sync_btn_r = rect_f(strip.right - 14.0 - 84.0, strip.top + 12.0, 84.0, 30.0);
        let email_left = if drive_st.connected && !drive_st.email.is_empty() {
            let ew = (d.measure_text("Plus Jakarta Sans", &drive_st.email, 11.0, 700).0 + 22.0)
                .min(220.0);
            let er = rect_f(sync_btn_r.left - 8.0 - ew, strip.top + 13.0, ew, 28.0);
            d.fill_rrect(er, 14.0, Color::rgba(34, 197, 94, 0.12));
            d.stroke_rrect(er, 14.0, 1.0, Color::rgba(34, 197, 94, 0.35));
            d.draw_text(
                &drive_st.email,
                er,
                11.0,
                700,
                Color::from_hex("#86efac"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
            er.left
        } else {
            sync_btn_r.left
        };
        d.draw_text(
            &meta_txt,
            rect_f(
                strip.left + 56.0,
                strip.top + 27.0,
                (email_left - (strip.left + 56.0) - 12.0).max(120.0),
                15.0,
            ),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        let sync_btn_lbl = if !drive_st.connected {
            "Connect"
        } else if drive_st.syncing {
            "Syncing..."
        } else {
            "Sync"
        };
        self.draw_primary_btn(
            d,
            sync_btn_r,
            sync_btn_lbl,
            HitId::StreakDriveAction,
            accent,
            drive_st.connected && drive_st.syncing,
        );

        // Sessions Panel
        let sess_y = strip.bottom + 11.0;
        let sess_panel = rect_f(
            area.left,
            sess_y,
            w,
            (area.bottom - sess_y).max(90.0),
        );
        self.draw_panel(d, sess_panel, 15.0, None);
        d.draw_text(
            "Recent Study Sessions",
            rect_f(ix, sess_panel.top + 12.0, 220.0, 18.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.draw_text(
            &format!("{} shown", summary.recent_sessions.len()),
            rect_f(sess_panel.right - 115.0, sess_panel.top + 12.0, 100.0, 18.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Right,
            TextAlignV::Center,
        );

        let tbl_top = sess_panel.top + 38.0;
        let col_w = iw - 12.0;
        d.fill_rect(rect_f(ix, tbl_top, iw, 24.0), Color::from_hex("#121722"));
        d.draw_text("DATE", rect_f(ix + 10.0, tbl_top, 110.0, 24.0), 10.5, 700, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("MODE", rect_f(ix + col_w * 0.24, tbl_top, 120.0, 24.0), 10.5, 700, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("WINDOW", rect_f(ix + col_w * 0.48, tbl_top, 180.0, 24.0), 10.5, 700, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("DURATION", rect_f(ix + col_w - 100.0, tbl_top, 90.0, 24.0), 10.5, 700, Color::from_hex("#94a3b8"), TextAlignH::Right, TextAlignV::Center);

        let rows_r = rect_f(
            ix,
            tbl_top + 26.0,
            iw,
            (sess_panel.bottom - 10.0 - (tbl_top + 26.0)).max(24.0),
        );
        if summary.recent_sessions.is_empty() {
            d.draw_text(
                "No study sessions recorded yet. Start a timer!",
                rows_r,
                11.5,
                400,
                Color::from_hex("#64748b"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
            self.sessions_max_scroll = 0.0;
        } else {
            let row_h = 30.0;
            let row_gap = 4.0;
            let total_h = summary.recent_sessions.len() as f32 * (row_h + row_gap) - row_gap;
            let view_h = rows_r.bottom - rows_r.top;
            self.sessions_max_scroll = (total_h - view_h).max(0.0);
            self.sessions_scroll = self.sessions_scroll.clamp(0.0, self.sessions_max_scroll);

            let pal = bar_palette(&summary.appearance.theme_accent);
            d.push_clip(rows_r);
            for (i, s) in summary.recent_sessions.iter().enumerate() {
                let ry = rows_r.top + i as f32 * (row_h + row_gap) - self.sessions_scroll;
                if ry + row_h < rows_r.top || ry > rows_r.bottom {
                    continue;
                }
                let rr = rect_f(rows_r.left, ry, col_w, row_h);
                d.fill_rrect(rr, 10.0, Color::rgba(255, 255, 255, 0.025));
                d.draw_text(
                    &short_date_label(&s.date),
                    rect_f(rr.left + 10.0, ry, 110.0, row_h),
                    11.5,
                    400,
                    Color::from_hex("#e2e8f0"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                let is_pomo = s.mode == "pomodoro";
                let (m_bg, m_bdr, m_fg, m_lbl) = if is_pomo {
                    (
                        pal.pomo_top.with_alpha(0.18),
                        pal.pomo_top.with_alpha(0.36),
                        pal.pomo_border,
                        "POMODORO",
                    )
                } else {
                    (
                        pal.unlim_top.with_alpha(0.14),
                        pal.unlim_top.with_alpha(0.30),
                        pal.unlim_border,
                        "UNLIMITED",
                    )
                };
                let mr = rect_f(rr.left + col_w * 0.24, ry + 5.5, 82.0, 19.0);
                d.fill_rrect(mr, 9.5, m_bg);
                d.stroke_rrect(mr, 9.5, 1.0, m_bdr);
                d.draw_text(m_lbl, mr, 10.0, 700, m_fg, TextAlignH::Center, TextAlignV::Center);

                d.draw_text(
                    &format_time_range(&s.started_at, &s.ended_at),
                    rect_f(rr.left + col_w * 0.48, ry, 190.0, row_h),
                    11.5,
                    400,
                    Color::from_hex("#e2e8f0"),
                    TextAlignH::Left,
                    TextAlignV::Center,
                );
                d.draw_mono(
                    &format_human(s.duration_seconds),
                    rect_f(rr.right - 100.0, ry, 90.0, row_h),
                    11.5,
                    700,
                    Color::from_hex("#e2e8f0"),
                    TextAlignH::Right,
                    TextAlignV::Center,
                );
            }
            d.pop_clip();
            if self.sessions_max_scroll > 0.5 {
                self.draw_scrollbar(
                    d,
                    rows_r.right - 7.0,
                    rows_r.top,
                    view_h,
                    self.sessions_scroll,
                    self.sessions_max_scroll,
                    total_h,
                    accent,
                    HitId::SessionsScrollTrack,
                );
            }
        }
    }

    fn render_appearance(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        accent: Color,
    ) {
        self.draw_panel(d, area, 15.0, None);
        let view_r = rect_f(area.left + 15.0, area.top + 12.0, (area.right - area.left) - 30.0, (area.bottom - area.top) - 24.0);
        let view_h = view_r.bottom - view_r.top;
        let content_h = 448.0;
        self.appearance_max_scroll = (content_h - view_h).max(0.0);
        self.appearance_scroll = self.appearance_scroll.clamp(0.0, self.appearance_max_scroll);

        d.push_clip(view_r);
        let ix = view_r.left;
        let iw = if self.appearance_max_scroll > 0.5 {
            (view_r.right - view_r.left) - 12.0
        } else {
            view_r.right - view_r.left
        };
        let mut cy = view_r.top - self.appearance_scroll;

        d.draw_text(
            "Pomodoro Glow, Sound & Accent Studio",
            rect_f(ix, cy, iw, 18.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        d.draw_text(
            "Customize your capsule edge glow, timer-end sound chimes, and dashboard theme colors",
            rect_f(ix, cy + 20.0, iw, 16.0),
            11.0,
            400,
            Color::from_hex("#94a3b8"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        cy += 44.0;

        // 3 Live Mini Timer Previews
        let prev_w = (iw - 18.0) / 3.0;
        let f_col = Color::from_hex(&summary.appearance.neon_color);
        let b_col = Color::from_hex(&summary.appearance.break_neon_color);
        let fl_col = Color::from_hex(&summary.appearance.flow_neon_color);
        for (i, (time_txt, badge_txt, col, has_bar, bar_pct)) in [
            ("18:42", "FOCUS", f_col, true, 0.68),
            ("04:12", "RELAX", b_col, true, 0.65),
            ("42:18", "FLOW", fl_col, false, 0.0),
        ]
        .iter()
        .enumerate()
        {
            let px = ix + i as f32 * (prev_w + 9.0);
            let pr = rect_f(px, cy, prev_w, 34.0);
            let g = d.linear_grad(
                px,
                cy,
                px,
                cy + 34.0,
                &[
                    (0.0, Color::from_hex("#1f222a")),
                    (0.54, Color::from_hex("#16181f")),
                    (1.0, Color::from_hex("#111318")),
                ],
            );
            d.fill_rrect_grad(pr, 17.0, &g);
            d.stroke_rrect(
                pr,
                17.0,
                1.0,
                col.mix(Color::from_hex("#181a20"), 0.68),
            );
            let p_clip = d.push_rounded_clip(pr, 17.0);
            d.fill_circle_glossy_accent(px + 16.5, cy + 17.0, 10.5, *col, false);
            if *badge_txt == "FOCUS" {
                d.draw_play_icon(px + 16.5, cy + 17.0, 9.5, col.contrast_ink());
            } else {
                d.draw_pause_icon(px + 16.5, cy + 17.0, 9.5, col.contrast_ink());
            }
            d.fill_circle_linear(
                px + 41.5,
                cy + 17.0,
                10.5,
                Color::rgb(39, 43, 52),
                Color::rgb(25, 27, 34),
            );
            d.draw_reset_icon(px + 41.5, cy + 17.0, 10.0, Color::rgba(226, 232, 240, 0.85));

            d.draw_text(
                time_txt,
                rect_f(px + 60.0, cy, 48.0, 34.0),
                13.0,
                600,
                Color::from_hex("#f8fafc"),
                TextAlignH::Center,
                TextAlignV::Center,
            );
            let bp = rect_f(px + 112.0, cy + 9.5, 42.0, 15.0);
            d.fill_rrect(bp, 7.5, col.mix(Color::from_hex("#14161c"), 0.84));
            d.stroke_rrect(bp, 7.5, 1.0, col.mix(Color::from_hex("#181a22"), 0.68));
            d.draw_text(
                badge_txt,
                bp,
                7.8,
                700,
                col.mix(Color::rgb(255, 255, 255), 0.14),
                TextAlignH::Center,
                TextAlignV::Center,
            );

            // Mini mode toggle on right
            let mtr = rect_f(pr.right - 52.0, cy + 5.0, 46.0, 24.0);
            d.fill_rrect(mtr, 12.0, Color::from_hex("#15171e"));
            let is_flow = *badge_txt == "FLOW";
            let act_r = if is_flow {
                rect_f(mtr.left + 23.0, mtr.top + 2.5, 20.5, 19.0)
            } else {
                rect_f(mtr.left + 2.5, mtr.top + 2.5, 20.5, 19.0)
            };
            d.fill_rrect(act_r, 9.5, Color::from_hex("#272b36"));
            d.draw_hippo_icon(
                mtr.left + 12.5,
                cy + 17.0,
                12.5,
                if !is_flow {
                    Color::from_hex("#f8fafc")
                } else {
                    Color::rgba(203, 213, 225, 0.55)
                },
            );
            d.draw_infinity_icon(
                mtr.left + 33.0,
                cy + 17.0,
                13.0,
                if is_flow {
                    Color::from_hex("#f8fafc")
                } else {
                    Color::rgba(203, 213, 225, 0.55)
                },
            );

            if *has_bar {
                let tx = px + 20.0;
                let tw = (prev_w - 40.0).max(10.0);
                d.fill_rrect(rect_f(tx, cy + 31.5, tw, 2.5), 1.25, Color::rgba(0, 0, 0, 0.35));
                d.draw_neon_glow_bar(tx, cy + 31.5, tw * *bar_pct, 2.5, 1.25, *col);
            }
            if p_clip {
                d.pop_layer();
            }
        }
        cy += 46.0;

        // Swatch Rows
        cy = self.draw_swatch_group(
            d,
            ix,
            cy,
            "Focus Neon Color",
            &["#f43f5e", "#38bdf8", "#a855f7", "#22c55e", "#f59e0b", "#ec4899", "#e2e8f0"],
            &summary.appearance.neon_color,
            |hex| HitId::FocusSwatch(hex.to_string()),
            HitId::FocusCustomColor,
        );
        cy = self.draw_swatch_group(
            d,
            ix,
            cy,
            "Break Neon Color",
            &["#22c55e", "#14b8a6", "#38bdf8", "#84cc16", "#a78bfa", "#fb923c"],
            &summary.appearance.break_neon_color,
            |hex| HitId::BreakSwatch(hex.to_string()),
            HitId::BreakCustomColor,
        );
        cy = self.draw_swatch_group(
            d,
            ix,
            cy,
            "Flow Neon Color",
            &["#facc15", "#f59e0b", "#38bdf8", "#a855f7", "#22c55e", "#f43f5e", "#e2e8f0"],
            &summary.appearance.flow_neon_color,
            |hex| HitId::FlowSwatch(hex.to_string()),
            HitId::FlowCustomColor,
        );

        // Dashboard Accent Theme
        d.draw_text("Dashboard Accent Theme", rect_f(ix, cy, 240.0, 16.0), 11.0, 700, Color::from_hex("#cbd5e1"), TextAlignH::Left, TextAlignV::Center);
        cy += 21.0;
        let mut sx = ix;
        for (hex, lbl) in [
            ("#f43f5e", "Crimson"),
            ("#38bdf8", "Cyan"),
            ("#a855f7", "Violet"),
            ("#22c55e", "Emerald"),
            ("#f59e0b", "Amber"),
        ] {
            let lw = d.measure_text("Plus Jakarta Sans", lbl, 11.5, 600).0;
            let cw = 12.0 + 9.0 + 6.0 + lw + 12.0;
            let cr = rect_f(sx, cy, cw, 30.0);
            let act = summary.appearance.theme_accent.eq_ignore_ascii_case(hex);
            let id = HitId::AccentChip(hex.to_string());
            d.fill_rrect(
                cr,
                15.0,
                if act {
                    accent.mix(Color::from_hex("#0a0d14"), 0.82)
                } else {
                    Color::from_hex("#0a0d14")
                },
            );
            d.stroke_rrect(
                cr,
                15.0,
                1.0,
                if act { accent } else { Color::rgba(255, 255, 255, 0.12) },
            );
            d.fill_circle(sx + 16.5, cy + 15.0, 4.5, Color::from_hex(hex));
            d.draw_text(
                lbl,
                rect_f(sx + 27.0, cy, lw + 4.0, 30.0),
                11.5,
                600,
                if act { Color::rgb(255, 255, 255) } else { Color::from_hex("#cbd5e1") },
                TextAlignH::Left,
                TextAlignV::Center,
            );
            self.push_hit(cr, id);
            sx += cw + 7.0;
        }
        cy += 42.0;

        // Timer-End Sound Effects
        d.draw_text("Timer-End Sound Effects", rect_f(ix, cy, 220.0, 20.0), 11.0, 700, Color::from_hex("#cbd5e1"), TextAlignH::Left, TextAlignV::Center);
        self.draw_checkbox(
            d,
            ix + iw - 150.0,
            cy + 10.0,
            summary.appearance.sound_enabled,
            "Play chime on finish",
            HitId::SoundEnabledChk,
            accent,
        );
        cy += 26.0;

        let mut px = ix;
        for (preset, lbl) in [
            ("crystal", "Crystal Chime"),
            ("bell", "Soft Bell"),
            ("zen", "Zen Tone"),
        ] {
            let lw = d.measure_text("Plus Jakarta Sans", lbl, 11.5, 600).0;
            let cw = lw + 24.0;
            let cr = rect_f(px, cy, cw, 30.0);
            let act = summary.appearance.sound_preset == preset;
            let id = HitId::SoundPresetChip(preset.to_string());
            d.fill_rrect(
                cr,
                15.0,
                if act {
                    accent.mix(Color::from_hex("#0a0d14"), 0.82)
                } else {
                    Color::from_hex("#0a0d14")
                },
            );
            d.stroke_rrect(
                cr,
                15.0,
                1.0,
                if act { accent } else { Color::rgba(255, 255, 255, 0.12) },
            );
            d.draw_text(
                lbl,
                cr,
                11.5,
                600,
                if act { Color::rgb(255, 255, 255) } else { Color::from_hex("#cbd5e1") },
                TextAlignH::Center,
                TextAlignV::Center,
            );
            self.push_hit(cr, id);
            px += cw + 7.0;
        }

        // Volume Slider + % + Test Button on right
        let test_r = rect_f(ix + iw - 54.0, cy + 1.0, 54.0, 28.0);
        self.draw_action_btn(d, test_r, "Test", HitId::SoundTestBtn, false);
        let pct_r = rect_f(test_r.left - 40.0, cy, 34.0, 30.0);
        d.draw_text(
            &format!("{}%", summary.appearance.sound_volume),
            pct_r,
            11.0,
            600,
            Color::from_hex("#cbd5e1"),
            TextAlignH::Right,
            TextAlignV::Center,
        );
        let sl_x = pct_r.left - 104.0;
        let sl_w = 96.0;
        let sl_y = cy + 15.0;
        self.slider_rect = rect_f(sl_x, cy + 4.0, sl_w, 22.0);
        d.fill_rrect(rect_f(sl_x, sl_y - 2.5, sl_w, 5.0), 2.5, Color::rgba(255, 255, 255, 0.12));
        let frac = (summary.appearance.sound_volume as f32 / 100.0).clamp(0.0, 1.0);
        d.fill_rrect(rect_f(sl_x, sl_y - 2.5, (sl_w * frac).max(4.0), 5.0), 2.5, accent);
        let thumb_x = sl_x + sl_w * frac;
        d.fill_circle(thumb_x, sl_y, 7.0, accent);
        d.stroke_circle(thumb_x, sl_y, 7.0, 1.5, Color::rgb(255, 255, 255));
        self.push_hit(self.slider_rect, HitId::SoundVolumeSlider);

        d.pop_clip();

        if self.appearance_max_scroll > 0.5 {
            self.draw_scrollbar(
                d,
                view_r.right - 7.0,
                view_r.top,
                view_h,
                self.appearance_scroll,
                self.appearance_max_scroll,
                content_h,
                accent,
                HitId::AppearanceScrollTrack,
            );
        }
    }

    fn draw_swatch_group<F>(
        &mut self,
        d: &Draw,
        ix: f32,
        cy: f32,
        title: &str,
        swatches: &[&str],
        active_hex: &str,
        make_id: F,
        custom_id: HitId,
    ) -> f32
    where
        F: Fn(&str) -> HitId,
    {
        d.draw_text(
            title,
            rect_f(ix, cy, 240.0, 16.0),
            11.0,
            700,
            Color::from_hex("#cbd5e1"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        let row_y = cy + 21.0;
        let mut sx = ix;
        for &hex in swatches {
            let col = Color::from_hex(hex);
            let act = active_hex.eq_ignore_ascii_case(hex);
            let scx = sx + 11.5;
            let scy = row_y + 14.0;
            if act {
                d.fill_circle(scx, scy, 14.5, col.with_alpha(0.28));
            }
            d.fill_circle(scx, scy, 11.5, col);
            d.stroke_circle(
                scx,
                scy,
                11.5,
                2.0,
                if act {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::rgba(255, 255, 255, 0.18)
                },
            );
            self.push_hit(rect_f(sx, row_y + 2.5, 23.0, 23.0), make_id(hex));
            sx += 30.0;
        }

        // Custom color pill
        let cust_r = rect_f(sx, row_y, 86.0, 28.0);
        d.fill_rrect(cust_r, 14.0, Color::from_hex("#0a0d14"));
        d.stroke_rrect(cust_r, 14.0, 1.0, Color::rgba(255, 255, 255, 0.14));
        d.fill_rrect(
            rect_f(cust_r.left + 10.0, cust_r.top + 6.0, 16.0, 16.0),
            4.0,
            Color::from_hex(active_hex),
        );
        d.draw_text(
            "Custom",
            rect_f(cust_r.left + 31.0, cust_r.top, 48.0, 28.0),
            11.0,
            600,
            Color::from_hex("#cbd5e1"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        self.push_hit(cust_r, custom_id);
        row_y + 39.0
    }

    fn render_backup(
        &mut self,
        d: &Draw,
        area: D2D_RECT_F,
        summary: &StudySummary,
        drive_st: &DriveStatus,
        accent: Color,
    ) {
        let w = area.right - area.left;
        let view_h = area.bottom - area.top;
        let total_h = 469.0;
        self.backup_max_scroll = (total_h - view_h).max(0.0);
        self.backup_scroll = self.backup_scroll.clamp(0.0, self.backup_max_scroll);

        d.push_clip(area);
        let pw = if self.backup_max_scroll > 0.5 { w - 12.0 } else { w };
        let mut cy = area.top - self.backup_scroll;

        // 1. Google Drive Cloud Sync Panel
        let gp = rect_f(area.left, cy, pw, 108.0);
        self.draw_panel(
            d,
            gp,
            15.0,
            Some(accent.mix(Color::rgba(255, 255, 255, 0.085), 0.74)),
        );
        let gix = gp.left + 15.0;
        d.draw_text(
            "Google Drive Cloud Sync",
            rect_f(gix, gp.top + 12.0, 260.0, 18.0),
            13.5,
            700,
            Color::from_hex("#f8fafc"),
            TextAlignH::Left,
            TextAlignV::Center,
        );
        let sub_txt = if !drive_st.last_sync_error.is_empty() {
            format!("Sync notice: {}", drive_st.last_sync_error)
        } else if drive_st.connected {
            format!(
                "Synced folder: My Drive / {} / {}",
                drive_st.folder_name, drive_st.file_name
            )
        } else {
            "Sync your local study.db with My Drive / Pomo Pomo after every session".to_string()
        };
        let sub_col = if !drive_st.last_sync_error.is_empty() {
            Color::from_hex("#fda4af")
        } else {
            Color::from_hex("#94a3b8")
        };
        let sub_r = rect_f(gix, gp.top + 32.0, pw - 190.0, 22.0);
        d.draw_text(
            &sub_txt,
            sub_r,
            11.0,
            400,
            sub_col,
            TextAlignH::Left,
            TextAlignV::Center,
        );
        if drive_st.connected {
            self.push_hit(sub_r, HitId::DriveOpenFolderLink);
        }

        if drive_st.connected {
            self.draw_checkbox(
                d,
                gp.right - 15.0 - 134.0,
                gp.top + 24.0,
                drive_st.auto_sync,
                "Auto-sync sessions",
                HitId::DriveAutoSyncChk,
                accent,
            );
            let row_y = gp.top + 60.0;
            let email_lbl = if drive_st.email.is_empty() {
                "Connected to Google Drive"
            } else {
                &drive_st.email
            };
            let ew = (d.measure_text("Plus Jakarta Sans", email_lbl, 11.5, 700).0 + 24.0)
                .min(220.0);
            let ep = rect_f(gix, row_y, ew, 32.0);
            d.fill_rrect(ep, 16.0, Color::rgba(34, 197, 94, 0.12));
            d.stroke_rrect(ep, 16.0, 1.0, Color::rgba(34, 197, 94, 0.35));
            d.draw_text(
                email_lbl,
                ep,
                11.5,
                700,
                Color::from_hex("#86efac"),
                TextAlignH::Center,
                TextAlignV::Center,
            );

            let sync_r = rect_f(ep.right + 8.0, row_y, 72.0, 32.0);
            self.draw_primary_btn(
                d,
                sync_r,
                if drive_st.syncing { "Syncing..." } else { "Sync" },
                HitId::DriveSyncNowBtn,
                accent,
                drive_st.syncing,
            );
            let rest_r = rect_f(sync_r.right + 8.0, row_y, 78.0, 32.0);
            self.draw_action_btn(d, rest_r, "Restore", HitId::DriveRestoreBtn, drive_st.syncing);

            let meta_lbl = if drive_st.syncing {
                "Syncing with Google Drive...".to_string()
            } else {
                format_drive_sync_time(drive_st.last_sync_at.as_deref())
            };
            let disc_r = rect_f(gp.right - 15.0 - 94.0, row_y, 94.0, 32.0);
            d.draw_text(
                &meta_lbl,
                rect_f(rest_r.right + 8.0, row_y, (disc_r.left - rest_r.right - 16.0).max(40.0), 32.0),
                11.0,
                400,
                Color::from_hex("#94a3b8"),
                TextAlignH::Left,
                TextAlignV::Center,
            );

            // Disconnect button (tinted crimson)
            let hot_disc = self.hot_id.as_ref() == Some(&HitId::DriveDisconnectBtn);
            d.fill_rrect(
                disc_r,
                16.0,
                Color::rgba(244, 63, 94, if hot_disc { 0.22 } else { 0.10 }),
            );
            d.stroke_rrect(
                disc_r,
                16.0,
                1.0,
                Color::rgba(244, 63, 94, if hot_disc { 0.55 } else { 0.34 }),
            );
            d.draw_text(
                "Disconnect",
                disc_r,
                11.5,
                700,
                if hot_disc {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::from_hex("#fda4af")
                },
                TextAlignH::Center,
                TextAlignV::Center,
            );
            self.push_hit(disc_r, HitId::DriveDisconnectBtn);
        } else {
            let conn_r = rect_f(gix, gp.top + 60.0, 196.0, 32.0);
            let lbl = if self.connecting_oauth {
                "Choose account in browser..."
            } else {
                "Connect to Google Drive"
            };
            self.draw_primary_btn(
                d,
                conn_r,
                lbl,
                HitId::DriveConnectBtn,
                accent,
                self.connecting_oauth,
            );
        }

        cy = gp.bottom + 11.0;

        // 2. Two-column Grid: Daily Study Goal + Export & Import
        let col_w = (pw - 11.0) * 0.5;
        let goal_p = rect_f(area.left, cy, col_w, 114.0);
        let data_p = rect_f(area.left + col_w + 11.0, cy, col_w, 114.0);
        self.draw_panel(d, goal_p, 15.0, None);
        self.draw_panel(d, data_p, 15.0, None);

        // Goal Panel
        d.draw_text("Daily Study Goal", rect_f(goal_p.left + 15.0, goal_p.top + 12.0, col_w - 30.0, 18.0), 13.5, 700, Color::from_hex("#f8fafc"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("Target used for your daily progress bar & chart goal line", rect_f(goal_p.left + 15.0, goal_p.top + 32.0, col_w - 30.0, 16.0), 11.0, 400, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);

        let stp_r = rect_f(goal_p.left + 15.0, goal_p.top + 64.0, 154.0, 32.0);
        d.fill_rrect(stp_r, 16.0, Color::from_hex("#090c12"));
        d.stroke_rrect(
            stp_r,
            16.0,
            1.0,
            if self.active_field == ActiveTextField::GoalMinutes {
                accent
            } else {
                Color::rgba(255, 255, 255, 0.12)
            },
        );
        let dec_r = rect_f(stp_r.left + 3.0, stp_r.top + 3.0, 26.0, 26.0);
        let inc_r = rect_f(stp_r.right - 29.0, stp_r.top + 3.0, 26.0, 26.0);
        let dec_hot = self.hot_id.as_ref() == Some(&HitId::GoalDecBtn);
        let inc_hot = self.hot_id.as_ref() == Some(&HitId::GoalIncBtn);
        d.fill_circle(dec_r.left + 13.0, dec_r.top + 13.0, 13.0, Color::rgba(255, 255, 255, if dec_hot { 0.18 } else { 0.07 }));
        d.draw_text("−", dec_r, 14.0, 700, Color::from_hex("#cbd5e1"), TextAlignH::Center, TextAlignV::Center);
        self.push_hit(dec_r, HitId::GoalDecBtn);

        d.fill_circle(inc_r.left + 13.0, inc_r.top + 13.0, 13.0, Color::rgba(255, 255, 255, if inc_hot { 0.18 } else { 0.07 }));
        d.draw_text("+", inc_r, 14.0, 700, Color::from_hex("#cbd5e1"), TextAlignH::Center, TextAlignV::Center);
        self.push_hit(inc_r, HitId::GoalIncBtn);

        let g_inp_r = rect_f(dec_r.right + 4.0, stp_r.top, 44.0, 32.0);
        d.draw_mono(&self.goal_text, g_inp_r, 13.0, 700, Color::from_hex("#f8fafc"), TextAlignH::Right, TextAlignV::Center);
        if self.active_field == ActiveTextField::GoalMinutes && self.caret_visible {
            d.line(g_inp_r.right + 1.0, stp_r.top + 8.0, g_inp_r.right + 1.0, stp_r.bottom - 8.0, 1.4, Color::from_hex("#f8fafc"), false);
        }
        self.push_hit(g_inp_r, HitId::GoalInput);
        d.draw_text("min", rect_f(g_inp_r.right + 4.0, stp_r.top, 26.0, 32.0), 11.0, 400, Color::from_hex("#64748b"), TextAlignH::Left, TextAlignV::Center);

        self.draw_primary_btn(
            d,
            rect_f(stp_r.right + 9.0, stp_r.top, 88.0, 32.0),
            "Save Goal",
            HitId::SaveGoalBtn,
            accent,
            false,
        );

        // Export & Import Panel
        d.draw_text("Export & Import Data", rect_f(data_p.left + 15.0, data_p.top + 12.0, col_w - 30.0, 18.0), 13.5, 700, Color::from_hex("#f8fafc"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("Save or restore your sessions as JSON or .db backups", rect_f(data_p.left + 15.0, data_p.top + 32.0, col_w - 30.0, 16.0), 11.0, 400, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);
        self.draw_action_btn(d, rect_f(data_p.left + 15.0, data_p.top + 64.0, 118.0, 32.0), "Export Backup", HitId::ExportBtn, false);
        self.draw_action_btn(d, rect_f(data_p.left + 141.0, data_p.top + 64.0, 118.0, 32.0), "Import Backup", HitId::ImportBtn, false);

        cy = goal_p.bottom + 11.0;

        // 3. Save Location & Floating Bar Panel
        let loc_p = rect_f(area.left, cy, pw, 138.0);
        self.draw_panel(d, loc_p, 15.0, None);
        d.draw_text("Save Location & Floating Bar", rect_f(loc_p.left + 15.0, loc_p.top + 12.0, pw - 30.0, 18.0), 13.5, 700, Color::from_hex("#f8fafc"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("Your local focus history stays safe even when disconnecting Google Drive", rect_f(loc_p.left + 15.0, loc_p.top + 32.0, pw - 30.0, 16.0), 11.0, 400, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);

        let path_r = rect_f(loc_p.left + 15.0, loc_p.top + 56.0, pw - 30.0, 32.0);
        d.fill_rrect(path_r, 10.0, Color::from_hex("#090c12"));
        d.stroke_rrect(path_r, 10.0, 1.0, Color::rgba(255, 255, 255, 0.08));
        d.draw_mono(
            &summary.db_path.to_string_lossy(),
            rect_f(path_r.left + 11.0, path_r.top, (path_r.right - path_r.left) - 22.0, 32.0),
            11.0,
            500,
            Color::from_hex("#cbd5e1"),
            TextAlignH::Left,
            TextAlignV::Center,
        );

        let btn_y = loc_p.top + 96.0;
        self.draw_action_btn(d, rect_f(loc_p.left + 15.0, btn_y, 94.0, 32.0), "Copy Path", HitId::CopyDbPathBtn, false);
        self.draw_action_btn(d, rect_f(loc_p.left + 117.0, btn_y, 106.0, 32.0), "Open Folder", HitId::OpenDbFolderBtn, false);
        self.draw_action_btn(d, rect_f(loc_p.left + 231.0, btn_y, 160.0, 32.0), "Reset Timer Position", HitId::ResetPosBtn, false);

        cy = loc_p.bottom + 11.0;

        // 4. Windows Startup & Launch Behavior Panel
        let st_p = rect_f(area.left, cy, pw, 86.0);
        self.draw_panel(d, st_p, 15.0, None);
        d.draw_text("Windows Startup & Laptop Wake", rect_f(st_p.left + 15.0, st_p.top + 12.0, pw - 30.0, 18.0), 13.5, 700, Color::from_hex("#f8fafc"), TextAlignH::Left, TextAlignV::Center);
        d.draw_text("Automatically display the timer and open today's Tasks when you open your laptop", rect_f(st_p.left + 15.0, st_p.top + 32.0, pw - 30.0, 16.0), 11.0, 400, Color::from_hex("#94a3b8"), TextAlignH::Left, TextAlignV::Center);
        let chk_cy = st_p.top + 64.0;
        let r1 = self.draw_checkbox(
            d,
            st_p.left + 15.0,
            chk_cy,
            self.launch_on_startup,
            "Start on Windows login",
            HitId::StartupRunChk,
            accent,
        );
        self.draw_checkbox(
            d,
            (r1 + 26.0).max(st_p.left + 250.0),
            chk_cy,
            summary.open_tasks_on_startup,
            "Open Tasks & To-Do list automatically",
            HitId::OpenTasksStartupChk,
            accent,
        );

        d.pop_clip();
        if self.backup_max_scroll > 0.5 {
            self.draw_scrollbar(
                d,
                area.right - 7.0,
                area.top,
                view_h,
                self.backup_scroll,
                self.backup_max_scroll,
                total_h,
                accent,
                HitId::SessionsScrollTrack,
            );
        }
    }

    fn draw_scrollbar(
        &mut self,
        d: &Draw,
        x: f32,
        y: f32,
        h: f32,
        scroll: f32,
        max_scroll: f32,
        total_h: f32,
        accent: Color,
        id: HitId,
    ) {
        let track = rect_f(x, y, 6.0, h);
        d.fill_rrect(track, 3.0, Color::rgba(8, 10, 16, 0.72));
        let thumb_h = ((h / total_h.max(1.0)) * h).clamp(24.0, h);
        let frac = if max_scroll > 0.0 {
            scroll / max_scroll
        } else {
            0.0
        };
        let thumb_y = y + (h - thumb_h) * frac;
        let thumb = rect_f(x, thumb_y, 6.0, thumb_h);
        let g = d.linear_grad(
            x,
            thumb_y,
            x,
            thumb_y + thumb_h,
            &[
                (0.0, accent.mix(Color::rgba(255, 255, 255, 0.16), 0.48)),
                (1.0, accent.mix(Color::rgba(148, 163, 184, 0.25), 0.72)),
            ],
        );
        d.fill_rrect_grad(thumb, 3.0, &g);
        self.push_hit(track, id);
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn take_chars(s: &str, count: usize) -> String {
    s.chars().take(count).collect()
}

fn read_clipboard_text(owner: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(owner).is_err() {
            return None;
        }
        const CF_UNICODETEXT: u32 = 13;
        let out = if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
            let hglobal = windows::Win32::Foundation::HGLOBAL(h.0 as _);
            let ptr = windows::Win32::System::Memory::GlobalLock(hglobal) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                let _ = windows::Win32::System::Memory::GlobalUnlock(hglobal);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        let _ = CloseClipboard();
        out
    }
}

pub fn studio_window_bounds(hwnd_ref: HWND) -> (i32, i32, i32, i32) {
    let areas = crate::pill::get_monitor_work_areas();
    let wa = areas[0];
    let dpi = if !hwnd_ref.0.is_null() {
        unsafe { GetDpiForWindow(hwnd_ref) }
    } else {
        96
    };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    let sw = wa.right - wa.left;
    let sh = wa.bottom - wa.top;
    let w = (STUDIO_DEFAULT_W * scale)
        .round()
        .clamp(STUDIO_MIN_W * scale, (sw as f32 - 40.0 * scale).max(STUDIO_MIN_W * scale)) as i32;
    let h = (STUDIO_DEFAULT_H * scale)
        .round()
        .clamp(STUDIO_MIN_H * scale, (sh as f32 - 50.0 * scale).max(STUDIO_MIN_H * scale)) as i32;
    let x = wa.left + ((sw - w) / 2).max(16);
    let y = wa.top + ((sh - h) / 2).max(16);
    (x, y, w, h)
}
