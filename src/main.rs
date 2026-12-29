#![windows_subsystem = "windows"]

mod db;
mod dialogs;
mod gdrive;
mod gfx;
mod pill;
mod sound;
mod studio;
mod state;

use crate::db::{resolve_database_path, StudyDB};
use crate::gdrive::GoogleDriveSync;
use crate::gfx::GfxDevice;
use crate::pill::{
    get_initial_widget_pos, reset_widget_position, PillAction, PillHit, PillState,
    TIMER_ANIM_ID, TIMER_AUTOSYNC_ID, TIMER_TICK_ID, WIDGET_HEIGHT_DIP, WIDGET_WIDTH_DIP,
};
use crate::state::{
    AppController, BgEvent, WM_APP_BG_EVENT, WM_APP_OPEN_STUDIO, WM_APP_TOGGLE_STUDIO,
};
use crate::studio::{
    studio_window_bounds, ActiveTextField, HitId, StudioOutcome, StudioState, StudioTab,
    STUDIO_MIN_H, STUDIO_MIN_W, TIMER_STUDIO_BANNER_ID, TIMER_STUDIO_BLINK_ID,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, GetWindowRect,
    IsWindowVisible, KillTimer, LoadCursorW, LoadImageW, MessageBoxW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, CS_DBLCLKS, EVENT_SYSTEM_FOREGROUND, HICON, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEALL,
    IMAGE_ICON, LR_DEFAULTCOLOR, LR_DEFAULTSIZE, MB_ICONERROR, MB_OK, MF_SEPARATOR, MF_STRING,
    MINMAXINFO, MSG, NCCALCSIZE_PARAMS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    WINEVENT_OUTOFCONTEXT, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCHITTEST, WM_NULL, WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE,
    WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_THICKFRAME,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_TRAY: u32 = WM_APP + 1;
const IDM_TRAY_OPEN_STUDIO: usize = 1001;
const IDM_TRAY_RESET_POS: usize = 1002;
const IDM_TRAY_EXPORT: usize = 1003;
const IDM_TRAY_IMPORT: usize = 1004;
const IDM_TRAY_OPEN_DB: usize = 1005;
const IDM_TRAY_EXIT: usize = 1006;

const PILL_CLASS: &str = "PomoPomoPillWindow";
const STUDIO_CLASS: &str = "PomoPomoStudioWindow";

struct Runtime {
    gfx: GfxDevice,
    ctrl: AppController,
    pill: Option<PillState>,
    studio: Option<StudioState>,
    tray_icon: Option<HICON>,
    win_hook: Option<HWINEVENTHOOK>,
    exiting: bool,
    last_wake_popup_ms: u64,
}

thread_local! {
    static RT: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

fn wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

fn parse_cli_args() -> (Option<PathBuf>, bool) {
    let mut db_dir = None;
    let mut is_startup = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--db-dir" {
            if let Some(dir) = args.next() {
                if !dir.trim().is_empty() {
                    db_dir = Some(PathBuf::from(dir));
                }
            }
        } else if a == "--startup" {
            is_startup = true;
        }
    }
    (db_dir, is_startup)
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let (db_override, is_startup) = parse_cli_args();

    // Single-instance lock (skip conflict if running with isolated --db-dir test)
    let _mutex_guard = if db_override.is_none() {
        let m_name = wide_str("Local\\PomoPomoNativeSingleInstance");
        unsafe {
            let h = CreateMutexW(None, false, PCWSTR(m_name.as_ptr()));
            if let Ok(handle) = h {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let cls = wide_str(PILL_CLASS);
                    if let Ok(existing) = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) {
                        if !existing.0.is_null() {
                            let _ = PostMessageW(existing, WM_APP_OPEN_STUDIO, WPARAM(0), LPARAM(0));
                        }
                    }
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                    return;
                }
                Some(handle)
            } else {
                None
            }
        }
    } else {
        None
    };

    let db_path = resolve_database_path(db_override.as_deref());
    let db = match StudyDB::open(db_path) {
        Ok(d) => d,
        Err(e) => {
            show_fatal_error(&format!("Failed opening study database:\n{e}"));
            return;
        }
    };
    let drive = Arc::new(GoogleDriveSync::new());
    let ctrl = AppController::new(db, drive);
    let open_tasks_now = is_startup && ctrl.last_summary.open_tasks_on_startup;

    let gfx = match GfxDevice::new() {
        Ok(g) => g,
        Err(e) => {
            show_fatal_error(&format!("Failed initializing Direct2D/DirectComposition:\n{e}"));
            return;
        }
    };

    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    register_window_classes(hinst);

    let last_mode = ctrl.last_summary.last_mode.clone();

    RT.with(|cell| {
        *cell.borrow_mut() = Some(Runtime {
            gfx,
            ctrl,
            pill: None,
            studio: None,
            tray_icon: None,
            win_hook: None,
            exiting: false,
            last_wake_popup_ms: 0,
        });
    });

    let pill_hwnd = match create_pill_window(hinst, &last_mode) {
        Ok(h) => h,
        Err(e) => {
            show_fatal_error(&format!("Failed creating floating widget window:\n{e}"));
            return;
        }
    };

    RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ctrl.notify_hwnd = pill_hwnd;
            rt.tray_icon = setup_tray_icon(hinst, pill_hwnd);
            rt.win_hook = unsafe {
                let hook = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(foreground_event_hook),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if !hook.0.is_null() {
                    Some(hook)
                } else {
                    None
                }
            };
            if let (Some(p), app) = (&mut rt.pill, &rt.ctrl.last_summary.appearance.clone()) {
                p.render(&rt.gfx, app);
            }
            rt.ctrl.spawn_startup_cloud_merge(pill_hwnd);
        }
    });

    unsafe {
        let _ = ShowWindow(pill_hwnd, SW_SHOW);
        let _ = SetWindowPos(
            pill_hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    if open_tasks_now {
        open_studio_on_tab(Some(StudioTab::Tasks), true);
        unsafe {
            let _ = SetWindowPos(
                pill_hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Final cleanup
    RT.with(|cell| {
        if let Some(mut rt) = cell.borrow_mut().take() {
            if let Some(hook) = rt.win_hook.take() {
                unsafe {
                    let _ = UnhookWinEvent(hook);
                }
            }
            remove_tray_icon(pill_hwnd);
            if let Some(ico) = rt.tray_icon.take() {
                unsafe {
                    let _ = DestroyIcon(ico);
                }
            }
            rt.ctrl.db.checkpoint_truncate();
        }
    });
}

fn show_fatal_error(msg: &str) {
    let wmsg = wide_str(msg);
    let wtitle = wide_str("Pomo Pomo Error");
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(wmsg.as_ptr()),
            PCWSTR(wtitle.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn register_window_classes(hinst: windows::Win32::Foundation::HMODULE) {
    let pill_cls = wide_str(PILL_CLASS);
    let studio_cls = wide_str(STUDIO_CLASS);
    unsafe {
        let arrow = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let app_ico = LoadImageW(
            hinst,
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            32,
            32,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default();
        let app_ico_sm = LoadImageW(
            hinst,
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default();

        let wc_pill = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(pill_wnd_proc),
            hInstance: hinst.into(),
            hIcon: app_ico,
            hIconSm: app_ico_sm,
            hCursor: arrow,
            lpszClassName: PCWSTR(pill_cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc_pill);

        let wc_studio = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(studio_wnd_proc),
            hInstance: hinst.into(),
            hIcon: app_ico,
            hIconSm: app_ico_sm,
            hCursor: arrow,
            hbrBackground: HBRUSH::default(),
            lpszClassName: PCWSTR(studio_cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc_studio);
    }
}

fn create_pill_window(
    hinst: windows::Win32::Foundation::HMODULE,
    last_mode: &str,
) -> Result<HWND, String> {
    let cls = wide_str(PILL_CLASS);
    let title = wide_str("Pomo Pomo");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            100,
            10,
            WIDGET_WIDTH_DIP as i32,
            WIDGET_HEIGHT_DIP as i32,
            None,
            None,
            hinst,
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW failed for pill window: {e}"))?;
    if hwnd.0.is_null() {
        return Err("CreateWindowExW returned null for pill window".to_string());
    }

    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    let phys_w = (WIDGET_WIDTH_DIP * scale).round() as i32;
    let phys_h = (WIDGET_HEIGHT_DIP * scale).round() as i32;

    RT.with(|cell| -> Result<(), String> {
        let mut guard = cell.borrow_mut();
        let rt = guard.as_mut().unwrap();
        let (x, y) = get_initial_widget_pos(&rt.ctrl.db, phys_w, phys_h, scale);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                phys_w,
                phys_h,
                SWP_NOACTIVATE,
            );
        }
        let pill_state = PillState::new(hwnd, &rt.gfx, last_mode)?;
        rt.pill = Some(pill_state);
        Ok(())
    })?;

    Ok(hwnd)
}

fn open_or_focus_studio() {
    open_studio_on_tab(None, false);
}

fn open_studio_on_tab(target_tab: Option<StudioTab>, network_retry: bool) {
    let existing = RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|rt| rt.studio.as_ref().map(|s| s.hwnd))
    });
    if let Some(hwnd) = existing {
        if let Some(tab) = target_tab {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                if let Some(rt) = guard.as_mut() {
                    if let Some(s) = rt.studio.as_mut() {
                        s.tab = tab;
                        s.dropdown_open = false;
                        if tab == StudioTab::Tasks
                            && rt.ctrl.drive_status.connected
                            && rt.ctrl.drive_status.tasks_authorized
                            && !s.tasks_loading
                        {
                            s.spawn_load_tasks_with_retry(&rt.ctrl, if network_retry { 3 } else { 0 });
                        }
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                }
            });
        }
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }

    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = wide_str(STUDIO_CLASS);
    let title = wide_str("Pomo Pomo — Focus Studio");
    let (ix, iy, iw, ih) = studio_window_bounds(HWND::default());
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX,
            ix,
            iy,
            iw,
            ih,
            None,
            None,
            hinst,
            None,
        )
    }) else {
        return;
    };
    if hwnd.0.is_null() {
        return;
    }

    // Recompute DPI-aware centered size after HWND creation
    let (fx, fy, fw, fh) = studio_window_bounds(hwnd);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            fx,
            fy,
            fw,
            fh,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }

    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else {
            return;
        };
        if let Ok(mut st) = StudioState::new(hwnd, &rt.gfx, &rt.ctrl.last_summary) {
            if let Some(tab) = target_tab {
                st.tab = tab;
            }
            if st.tab == StudioTab::Tasks
                && rt.ctrl.drive_status.connected
                && rt.ctrl.drive_status.tasks_authorized
            {
                st.spawn_load_tasks_with_retry(&rt.ctrl, if network_retry { 3 } else { 0 });
            }
            st.render(&rt.gfx, &mut rt.ctrl);
            rt.studio = Some(st);
        }
    });

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
    }
}

fn toggle_studio_window() {
    let existing = RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|rt| rt.studio.as_ref().map(|s| s.hwnd))
    });
    if let Some(hwnd) = existing {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
        }
    }
    open_or_focus_studio();
}

fn perform_clean_exit() {
    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else {
            return;
        };
        if rt.exiting {
            return;
        }
        rt.exiting = true;

        let now = now_ms();
        let (cdays, hdays) = rt
            .studio
            .as_ref()
            .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
            .unwrap_or((14, 182));

        if let Some(p) = rt.pill.as_mut() {
            p.pause_timer(&mut rt.ctrl, now, cdays, hdays);
            p.flush_progress(&mut rt.ctrl, false, true, now, cdays, hdays);
        }
        if let Some(st) = rt.studio.take() {
            unsafe {
                let _ = DestroyWindow(st.hwnd);
            }
        }
        rt.ctrl.blocking_quit_upload();
        rt.ctrl.db.checkpoint_truncate();
        if let Some(p) = rt.pill.take() {
            unsafe {
                let _ = DestroyWindow(p.hwnd);
            }
        }
    });
    unsafe {
        PostQuitMessage(0);
    }
}

fn redraw_both() {
    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else {
            return;
        };
        let app = rt.ctrl.last_summary.appearance.clone();
        if let Some(p) = rt.pill.as_mut() {
            p.render(&rt.gfx, &app);
        }
        if let Some(s) = rt.studio.as_mut() {
            s.render(&rt.gfx, &mut rt.ctrl);
        }
    });
}

fn run_export_with_dialog(owner: HWND) {
    let default_name = format!("pomo-pomo-backup-{}.json", crate::db::format_local_date_now());
    let Some(path) = dialogs::save_backup_dialog(owner, &default_name) else {
        return;
    };
    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else { return };
        let res = rt.ctrl.db.export_to_file(&path);
        if let Some(s) = rt.studio.as_mut() {
            match res {
                Ok(ok) => s.show_status(
                    &format!(
                        "Exported {} days and {} sessions to {}",
                        ok.days_count,
                        ok.sessions_count,
                        ok.file_path.display()
                    ),
                    false,
                ),
                Err(e) => s.show_status(&format!("Export failed: {e}"), true),
            }
            s.render(&rt.gfx, &mut rt.ctrl);
        }
    });
}

fn run_import_with_dialog(owner: HWND) {
    let Some(path) = dialogs::open_backup_dialog(owner) else {
        return;
    };
    let detail = format!("File: {}", path.display());
    let Some(strategy) = dialogs::ask_merge_or_replace(owner, "Import Mode", &detail) else {
        return;
    };
    let mut changed = false;
    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else { return };
        let (cdays, hdays) = rt
            .studio
            .as_ref()
            .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
            .unwrap_or((14, 182));
        let res = rt.ctrl.apply_imported_file(&path, strategy, cdays, hdays);
        if let Some(s) = rt.studio.as_mut() {
            match res {
                Ok(r) => {
                    s.goal_text = rt.ctrl.last_summary.daily_goal_minutes.to_string();
                    s.goal_caret = s.goal_text.chars().count();
                    s.show_status(
                        &format!(
                            "Imported ({}): {} new sessions, {} updated across {} days.",
                            r.strategy,
                            r.sessions_imported,
                            r.sessions_updated,
                            r.days_affected
                        ),
                        false,
                    );
                    changed = true;
                }
                Err(e) => s.show_status(&format!("Import failed: {e}"), true),
            }
        }
    });
    if changed {
        redraw_both();
    } else {
        redraw_studio_only();
    }
}

fn handle_bg_events() {
    let events: Vec<BgEvent> = RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else {
            return Vec::new();
        };
        let drained = rt.ctrl.bg_events.lock().unwrap().drain(..).collect();
        drained
    });
    if events.is_empty() {
        return;
    }

    let mut need_redraw_studio = false;
    let mut need_redraw_pill = false;

    for ev in events {
        match ev {
            BgEvent::DriveConnected(res) => {
                let mut connected_notify: Option<HWND> = None;
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    if let Some(s) = rt.studio.as_mut() {
                        s.connecting_oauth = false;
                    }
                    match res {
                        Ok(st) => {
                            rt.ctrl.drive_status = st.clone();
                            if st.auto_sync {
                                connected_notify = Some(rt.ctrl.notify_hwnd);
                            }
                            if let Some(s) = rt.studio.as_mut() {
                                s.tasks_loaded_once = false;
                                let msg = if st.email.is_empty() {
                                    "Connected Google account.".to_string()
                                } else {
                                    format!("Connected Google account ({}).", st.email)
                                };
                                s.show_status(&msg, false);
                                if s.tab == StudioTab::Tasks && st.tasks_authorized {
                                    s.spawn_load_tasks(&rt.ctrl);
                                }
                            }
                        }
                        Err(e) => {
                            rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                            if let Some(s) = rt.studio.as_mut() {
                                s.show_status(&e, true);
                            }
                        }
                    }
                });
                if let Some(hwnd) = connected_notify {
                    RT.with(|cell| {
                        if let Some(rt) = cell.borrow().as_ref() {
                            rt.ctrl.spawn_startup_cloud_merge(hwnd);
                        }
                    });
                }
                need_redraw_studio = true;
            }
            BgEvent::DriveSynced(res) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                    if let Some(s) = rt.studio.as_mut() {
                        match res {
                            Ok(true) => s.show_status("Synced study.db to Google Drive.", false),
                            Ok(false) => s.show_status("Sync is already in progress.", false),
                            Err(e) => s.show_status(&format!("Google Drive sync failed: {e}"), true),
                        }
                    }
                });
                need_redraw_studio = true;
            }
            BgEvent::DriveDownloadReady(res) => {
                let owner_hwnd = RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else {
                        return HWND::default();
                    };
                    rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                    rt.studio.as_ref().map(|s| s.hwnd).unwrap_or_default()
                });
                match res {
                    Ok(None) => {
                        RT.with(|cell| {
                            if let Some(rt) = cell.borrow_mut().as_mut() {
                                if let Some(s) = rt.studio.as_mut() {
                                    s.show_status(
                                        "No study.db backup found in My Drive / Pomo Pomo yet.",
                                        true,
                                    );
                                }
                            }
                        });
                    }
                    Ok(Some(temp_path)) => {
                        // Show modal prompt with RT unborrowed so re-entrant WM_TIMER / WM_MOUSEMOVE never panic
                        if let Some(strategy) = dialogs::ask_merge_or_replace(
                            owner_hwnd,
                            "Restore from Google Drive",
                            "How should the Google Drive database be applied?",
                        ) {
                            RT.with(|cell| {
                                let mut guard = cell.borrow_mut();
                                let Some(rt) = guard.as_mut() else { return };
                                let (cdays, hdays) = rt
                                    .studio
                                    .as_ref()
                                    .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
                                    .unwrap_or((14, 182));
                                let imp = rt.ctrl.apply_imported_file(
                                    &temp_path,
                                    strategy,
                                    cdays,
                                    hdays,
                                );
                                if let Some(s) = rt.studio.as_mut() {
                                    match imp {
                                        Ok(r) => {
                                            s.goal_text =
                                                rt.ctrl.last_summary.daily_goal_minutes.to_string();
                                            s.goal_caret = s.goal_text.chars().count();
                                            s.show_status(
                                                &format!(
                                                    "Restored from Google Drive: {} new sessions, {} updated.",
                                                    r.sessions_imported, r.sessions_updated
                                                ),
                                                false,
                                            );
                                            need_redraw_pill = true;
                                        }
                                        Err(e) => s.show_status(
                                            &format!("Google Drive restore failed: {e}"),
                                            true,
                                        ),
                                    }
                                }
                            });
                        }
                        let _ = std::fs::remove_file(&temp_path);
                    }
                    Err(e) => {
                        RT.with(|cell| {
                            if let Some(rt) = cell.borrow_mut().as_mut() {
                                if let Some(s) = rt.studio.as_mut() {
                                    s.show_status(&format!("Google Drive restore failed: {e}"), true);
                                }
                            }
                        });
                    }
                }
                need_redraw_studio = true;
            }
            BgEvent::StartupCloudDownloadReady(maybe_path) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                    if let Some(temp_path) = maybe_path {
                        let (cdays, hdays) = rt
                            .studio
                            .as_ref()
                            .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
                            .unwrap_or((14, 182));
                        if let Ok(r) = rt.ctrl.apply_imported_file(&temp_path, "merge", cdays, hdays)
                        {
                            if r.sessions_imported > 0 || r.sessions_updated > 0 || r.days_affected > 0
                            {
                                if let Some(s) = rt.studio.as_mut() {
                                    s.goal_text =
                                        rt.ctrl.last_summary.daily_goal_minutes.to_string();
                                    s.goal_caret = s.goal_text.chars().count();
                                    s.show_status(
                                        &format!(
                                            "Synced from Google Drive: {} new sessions, {} updated.",
                                            r.sessions_imported, r.sessions_updated
                                        ),
                                        false,
                                    );
                                }
                                need_redraw_pill = true;
                                need_redraw_studio = true;
                            }
                        }
                        let _ = std::fs::remove_file(&temp_path);
                    }
                });
            }
            BgEvent::TaskListsLoaded(res) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    match res {
                        Ok(lists) => {
                            if let Some(s) = rt.studio.as_mut() {
                                if !lists.iter().any(|l| l.id == s.selected_list_id) {
                                    if let Some(first) = lists.first() {
                                        s.selected_list_id = first.id.clone();
                                    }
                                }
                                s.task_lists = lists;
                                if s.task_lists.is_empty() {
                                    s.tasks_loading = false;
                                    s.tasks_error =
                                        "No task lists found on this Google account.".to_string();
                                }
                            }
                        }
                        Err(e) => {
                            rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                            if let Some(s) = rt.studio.as_mut() {
                                s.tasks_loading = false;
                                s.tasks_error = e.clone();
                                s.show_status(&e, true);
                            }
                        }
                    }
                });
                need_redraw_studio = true;
            }
            BgEvent::TasksLoaded(res) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    if let Some(s) = rt.studio.as_mut() {
                        s.tasks_loading = false;
                        match res {
                            Ok(list) => {
                                s.tasks = list;
                                s.tasks_loaded_once = true;
                                s.tasks_error.clear();
                            }
                            Err(e) => {
                                rt.ctrl.drive_status = rt.ctrl.drive.get_status();
                                s.tasks_error = e.clone();
                                s.show_status(&e, true);
                            }
                        }
                    }
                });
                need_redraw_studio = true;
            }
            BgEvent::TaskCreated(res) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    match res {
                        Ok(_) => {
                            if let Some(s) = rt.studio.as_mut() {
                                s.spawn_load_tasks(&rt.ctrl);
                            }
                        }
                        Err(e) => {
                            if let Some(s) = rt.studio.as_mut() {
                                s.show_status(&format!("Failed to add task: {e}"), true);
                            }
                        }
                    }
                });
                need_redraw_studio = true;
            }
            BgEvent::TaskToggled(res) => {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    match res {
                        Ok(_) => {
                            if let Some(s) = rt.studio.as_mut() {
                                s.spawn_load_tasks(&rt.ctrl);
                            }
                        }
                        Err(e) => {
                            if let Some(s) = rt.studio.as_mut() {
                                s.show_status(&format!("Failed to update task: {e}"), true);
                            }
                        }
                    }
                });
                need_redraw_studio = true;
            }
        }
    }

    if need_redraw_pill && need_redraw_studio {
        redraw_both();
    } else if need_redraw_pill {
        RT.with(|cell| {
            let mut guard = cell.borrow_mut();
            if let Some(rt) = guard.as_mut() {
                let app = rt.ctrl.last_summary.appearance.clone();
                if let Some(p) = rt.pill.as_mut() {
                    p.render(&rt.gfx, &app);
                }
            }
        });
    } else if need_redraw_studio {
        redraw_studio_only();
    }
}

fn setup_tray_icon(
    hinst: windows::Win32::Foundation::HMODULE,
    hwnd: HWND,
) -> Option<HICON> {
    unsafe {
        let icon_res = PCWSTR(1 as *const u16);
        let ico = LoadImageW(hinst, icon_res, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR | LR_DEFAULTSIZE)
            .ok()
            .map(|h| HICON(h.0));

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY,
            hIcon: ico.unwrap_or_default(),
            ..Default::default()
        };
        let tip: Vec<u16> = "Pomo Pomo — Focus & Study Tracker".encode_utf16().collect();
        let copy_len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        ico
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };
        let add_item = |id: usize, txt: &str| {
            let w = wide_str(txt);
            let _ = AppendMenuW(hmenu, MF_STRING, id, PCWSTR(w.as_ptr()));
        };
        add_item(IDM_TRAY_OPEN_STUDIO, "Study Streak & Analytics");
        add_item(IDM_TRAY_RESET_POS, "Reset Timer Position");
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        add_item(IDM_TRAY_EXPORT, "Export Study Data...");
        add_item(IDM_TRAY_IMPORT, "Import Study Data...");
        add_item(IDM_TRAY_OPEN_DB, "Open Database Location");
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        add_item(IDM_TRAY_EXIT, "Exit Pomo Pomo");

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(hmenu);
    }
}

unsafe extern "system" fn foreground_event_hook(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    RT.with(|cell| {
        if let Ok(guard) = cell.try_borrow() {
            if let Some(rt) = guard.as_ref() {
                if let Some(p) = rt.pill.as_ref() {
                    let studio_hwnd = rt.studio.as_ref().map(|s| s.hwnd).unwrap_or_default();
                    if hwnd != p.hwnd && hwnd != studio_hwnd {
                        let _ = SetWindowPos(
                            p.hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                }
            }
        }
    });
}

fn client_dip(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    (x / scale, y / scale)
}

unsafe extern "system" fn pill_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut wrc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wrc);
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            let x_dip = (sx - wrc.left) as f32 / scale;
            let y_dip = (sy - wrc.top) as f32 / scale;

            let hit_inside = RT.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return true;
                };
                let Some(rt) = guard.as_ref() else {
                    return true;
                };
                let Some(p) = rt.pill.as_ref() else {
                    return true;
                };
                p.is_in_hover_bridge(&rt.gfx, x_dip, y_dip)
            });
            return LRESULT(if hit_inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            });
        }
        WM_SETCURSOR => {
            let hot = RT.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().and_then(|rt| rt.pill.as_ref().map(|p| p.hot_item)))
                    .unwrap_or(PillHit::None)
            });
            let cid = match hot {
                PillHit::LeftStudioBtn
                | PillHit::RightExitBtn
                | PillHit::PlayPauseBtn
                | PillHit::ResetBtn
                | PillHit::SkipBtn
                | PillHit::ModePomoBtn
                | PillHit::ModeFlowBtn => IDC_HAND,
                PillHit::PillDrag => IDC_SIZEALL,
                PillHit::None => IDC_ARROW,
            };
            if let Ok(c) = LoadCursorW(None, cid) {
                windows::Win32::UI::WindowsAndMessaging::SetCursor(c);
            }
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let (xd, yd) = client_dip(hwnd, lparam);
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                let app = rt.ctrl.last_summary.appearance.clone();
                if let Some(p) = rt.pill.as_mut() {
                    if p.on_mouse_move(&rt.gfx, xd, yd) {
                        p.render(&rt.gfx, &app);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                let app = rt.ctrl.last_summary.appearance.clone();
                if let Some(p) = rt.pill.as_mut() {
                    if p.on_mouse_leave() {
                        p.render(&rt.gfx, &app);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (xd, yd) = client_dip(hwnd, lparam);
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                let app = rt.ctrl.last_summary.appearance.clone();
                if let Some(p) = rt.pill.as_mut() {
                    if p.on_lbutton_down(&rt.gfx, xd, yd) {
                        p.render(&rt.gfx, &app);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (xd, yd) = client_dip(hwnd, lparam);
            let now = now_ms();
            let action = RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else {
                    return PillAction::None;
                };
                let (cdays, hdays) = rt
                    .studio
                    .as_ref()
                    .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
                    .unwrap_or((14, 182));
                let had_due = rt.ctrl.drive_autosync_due_ms.is_some();
                let (act, redraw) = if let Some(p) = rt.pill.as_mut() {
                    p.on_lbutton_up(&rt.gfx, xd, yd, &mut rt.ctrl, now, cdays, hdays)
                } else {
                    (PillAction::None, false)
                };
                if !had_due && rt.ctrl.drive_autosync_due_ms.is_some() {
                    let _ = SetTimer(hwnd, TIMER_AUTOSYNC_ID, 600, None);
                }
                if redraw {
                    let app = rt.ctrl.last_summary.appearance.clone();
                    if let Some(p) = rt.pill.as_mut() {
                        p.render(&rt.gfx, &app);
                    }
                    if let Some(s) = rt.studio.as_mut() {
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                }
                act
            });
            match action {
                PillAction::OpenStudio => open_or_focus_studio(),
                PillAction::ExitApp => perform_clean_exit(),
                PillAction::None => {}
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            let id = wparam.0;
            if id == TIMER_TICK_ID {
                let now = now_ms();
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    let (cdays, hdays) = rt
                        .studio
                        .as_ref()
                        .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
                        .unwrap_or((14, 182));
                    let had_due = rt.ctrl.drive_autosync_due_ms.is_some();
                    let changed = if let Some(p) = rt.pill.as_mut() {
                        p.on_tick(&mut rt.ctrl, now, cdays, hdays)
                    } else {
                        false
                    };
                    if !had_due && rt.ctrl.drive_autosync_due_ms.is_some() {
                        let _ = SetTimer(hwnd, TIMER_AUTOSYNC_ID, 600, None);
                    }
                    if changed {
                        let app = rt.ctrl.last_summary.appearance.clone();
                        if let Some(p) = rt.pill.as_mut() {
                            p.render(&rt.gfx, &app);
                        }
                        if let Some(s) = rt.studio.as_mut() {
                            s.render(&rt.gfx, &mut rt.ctrl);
                        }
                    }
                });
            } else if id == TIMER_ANIM_ID {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    let app = rt.ctrl.last_summary.appearance.clone();
                    if let Some(p) = rt.pill.as_mut() {
                        if p.step_animations() {
                            p.render(&rt.gfx, &app);
                        }
                    }
                });
            } else if id == TIMER_AUTOSYNC_ID {
                let _ = KillTimer(hwnd, TIMER_AUTOSYNC_ID);
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    rt.ctrl.drive_autosync_due_ms = None;
                    rt.ctrl.spawn_drive_upload(hwnd);
                    if let Some(s) = rt.studio.as_mut() {
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                });
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOACTIVATE,
            );
            redraw_both();
            return LRESULT(0);
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                toggle_studio_window();
            } else if ev == WM_LBUTTONDBLCLK {
                open_or_focus_studio();
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            return LRESULT(0);
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as usize;
            match cmd {
                IDM_TRAY_OPEN_STUDIO => open_or_focus_studio(),
                IDM_TRAY_RESET_POS => {
                    RT.with(|cell| {
                        if let Some(rt) = cell.borrow().as_ref() {
                            reset_widget_position(hwnd, &rt.ctrl.db);
                        }
                    });
                }
                IDM_TRAY_EXPORT => run_export_with_dialog(hwnd),
                IDM_TRAY_IMPORT => run_import_with_dialog(hwnd),
                IDM_TRAY_OPEN_DB => {
                    let db_path = RT.with(|cell| {
                        cell.borrow().as_ref().map(|rt| rt.ctrl.db.db_path.clone())
                    });
                    if let Some(p) = db_path {
                        dialogs::reveal_file_in_explorer(&p);
                    }
                }
                IDM_TRAY_EXIT => perform_clean_exit(),
                _ => {}
            }
            return LRESULT(0);
        }
        WM_APP_BG_EVENT => {
            handle_bg_events();
            return LRESULT(0);
        }
        WM_APP_OPEN_STUDIO => {
            open_or_focus_studio();
            return LRESULT(0);
        }
        WM_APP_TOGGLE_STUDIO => {
            toggle_studio_window();
            return LRESULT(0);
        }
        0x0218 /* WM_POWERBROADCAST */ => {
            // PBT_APMRESUMESUSPEND (0x0007) / PBT_APMRESUMEAUTOMATIC (0x0012):
            // Laptop opened from sleep / modern standby -> show capsule + open Tasks
            if wparam.0 == 0x0007 || wparam.0 == 0x0012 {
                let should_wake_open = RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else {
                        return false;
                    };
                    if !rt.ctrl.last_summary.open_tasks_on_startup {
                        return false;
                    }
                    let now = now_ms();
                    if now.saturating_sub(rt.last_wake_popup_ms) < 15_000 {
                        return false;
                    }
                    rt.last_wake_popup_ms = now;
                    true
                });
                if should_wake_open {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    open_studio_on_tab(Some(StudioTab::Tasks), true);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            return LRESULT(1);
        }
        WM_CLOSE => {
            perform_clean_exit();
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn studio_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                let ncc = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                if windows::Win32::UI::WindowsAndMessaging::IsZoomed(hwnd).as_bool() {
                    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                        ncc.rgrc[0] = mi.rcWork;
                    }
                }
                return LRESULT(0);
            }
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            mmi.ptMinTrackSize.x = (STUDIO_MIN_W * scale).round() as i32;
            mmi.ptMinTrackSize.y = (STUDIO_MIN_H * scale).round() as i32;
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                mmi.ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
                mmi.ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
                mmi.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                mmi.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let sx = (lparam.0 & 0xFFFF) as i16 as i32;
            let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut wrc = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wrc);
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            let x_dip = (sx - wrc.left) as f32 / scale;
            let y_dip = (sy - wrc.top) as f32 / scale;
            let w_dip = (wrc.right - wrc.left) as f32 / scale;
            let h_dip = (wrc.bottom - wrc.top) as f32 / scale;

            let is_max = windows::Win32::UI::WindowsAndMessaging::IsZoomed(hwnd).as_bool();
            if !is_max {
                let b = 8.0_f32;
                let left = x_dip < b;
                let right = x_dip > w_dip - b;
                let top = y_dip < b;
                let bottom = y_dip > h_dip - b;
                if top && left {
                    return LRESULT(HTTOPLEFT as isize);
                }
                if top && right {
                    return LRESULT(HTTOPRIGHT as isize);
                }
                if bottom && left {
                    return LRESULT(HTBOTTOMLEFT as isize);
                }
                if bottom && right {
                    return LRESULT(HTBOTTOMRIGHT as isize);
                }
                if left {
                    return LRESULT(HTLEFT as isize);
                }
                if right {
                    return LRESULT(HTRIGHT as isize);
                }
                if top {
                    return LRESULT(HTTOP as isize);
                }
                if bottom {
                    return LRESULT(HTBOTTOM as isize);
                }
            }

            let is_cap = RT.with(|cell| {
                let Ok(guard) = cell.try_borrow() else {
                    return false;
                };
                let Some(rt) = guard.as_ref() else {
                    return false;
                };
                let Some(s) = rt.studio.as_ref() else {
                    return false;
                };
                let (cap, _ctrls) = s.hit_test_caption_or_controls(x_dip, y_dip);
                cap
            });
            if is_cap {
                return LRESULT(HTCAPTION as isize);
            }
            return LRESULT(HTCLIENT as isize);
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let hot = RT.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|g| g.as_ref().and_then(|rt| rt.studio.as_ref().and_then(|s| s.hot_id.clone())))
                });
                let cid = match hot {
                    Some(HitId::NewTaskInput) | Some(HitId::GoalInput) => IDC_IBEAM,
                    Some(HitId::ChartBar(_))
                    | Some(HitId::HeatmapCell(_))
                    | Some(HitId::TasksScrollTrack)
                    | Some(HitId::SessionsScrollTrack)
                    | Some(HitId::AppearanceScrollTrack)
                    | None => IDC_ARROW,
                    _ => IDC_HAND,
                };
                if let Ok(c) = LoadCursorW(None, cid) {
                    windows::Win32::UI::WindowsAndMessaging::SetCursor(c);
                }
                return LRESULT(1);
            }
        }
        WM_SIZE => {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                if let Some(s) = rt.studio.as_mut() {
                    s.render(&rt.gfx, &mut rt.ctrl);
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                if let Some(s) = rt.studio.as_mut() {
                    s.render(&rt.gfx, &mut rt.ctrl);
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (xd, yd) = client_dip(hwnd, lparam);
            let outcome = RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else {
                    return StudioOutcome::None;
                };
                let Some(s) = rt.studio.as_mut() else {
                    return StudioOutcome::None;
                };
                s.on_mouse_move(xd, yd, &mut rt.ctrl)
            });
            handle_studio_outcome(outcome);
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                if let Some(s) = rt.studio.as_mut() {
                    if s.on_mouse_leave() {
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                if let Some(s) = rt.studio.as_mut() {
                    if s.on_mouse_wheel(delta) {
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            if GetFocus() != hwnd {
                let _ = SetFocus(hwnd);
            }
            let (xd, yd) = client_dip(hwnd, lparam);
            let outcome = RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else {
                    return StudioOutcome::None;
                };
                let Some(s) = rt.studio.as_mut() else {
                    return StudioOutcome::None;
                };
                s.on_lbutton_down(xd, yd, &mut rt.ctrl)
            });
            handle_studio_outcome(outcome);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (xd, yd) = client_dip(hwnd, lparam);
            let outcome = RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else {
                    return StudioOutcome::None;
                };
                let Some(s) = rt.studio.as_mut() else {
                    return StudioOutcome::None;
                };
                s.on_lbutton_up(xd, yd, &mut rt.ctrl)
            });
            handle_studio_outcome(outcome);
            return LRESULT(0);
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let changed = RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return false };
                    let Some(s) = rt.studio.as_mut() else { return false };
                    s.on_char(ch, &mut rt.ctrl)
                });
                if changed {
                    redraw_studio_only();
                }
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let changed = RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return false };
                let Some(s) = rt.studio.as_mut() else { return false };
                s.on_key_down(vk, &mut rt.ctrl)
            });
            if changed {
                redraw_studio_only();
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            let id = wparam.0;
            if id == TIMER_STUDIO_BLINK_ID {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    if let Some(s) = rt.studio.as_mut() {
                        if s.active_field != ActiveTextField::None {
                            s.caret_visible = !s.caret_visible;
                            s.render(&rt.gfx, &mut rt.ctrl);
                        }
                    }
                });
            } else if id == TIMER_STUDIO_BANNER_ID {
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    if let Some(s) = rt.studio.as_mut() {
                        s.hide_status();
                        s.render(&rt.gfx, &mut rt.ctrl);
                    }
                });
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                if let Some(rt) = guard.as_mut() {
                    rt.studio = None;
                }
            });
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_STUDIO_BLINK_ID);
            let _ = KillTimer(hwnd, TIMER_STUDIO_BANNER_ID);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn redraw_studio_only() {
    RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(rt) = guard.as_mut() else { return };
        if let Some(s) = rt.studio.as_mut() {
            s.render(&rt.gfx, &mut rt.ctrl);
        }
    });
}

fn handle_studio_outcome(outcome: StudioOutcome) {
    match outcome {
        StudioOutcome::None => {}
        StudioOutcome::Redraw => redraw_studio_only(),
        StudioOutcome::AppearanceChanged => redraw_both(),
        StudioOutcome::ResetPillPosition => {
            RT.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(rt) = guard.as_mut() else { return };
                if let Some(p) = rt.pill.as_ref() {
                    reset_widget_position(p.hwnd, &rt.ctrl.db);
                }
                if let Some(s) = rt.studio.as_mut() {
                    s.render(&rt.gfx, &mut rt.ctrl);
                }
            });
        }
        StudioOutcome::RunExport(owner) => run_export_with_dialog(owner),
        StudioOutcome::RunImport(owner) => run_import_with_dialog(owner),
        StudioOutcome::RevealDbPath => {
            let db_path = RT.with(|cell| {
                cell.borrow().as_ref().map(|rt| rt.ctrl.db.db_path.clone())
            });
            if let Some(p) = db_path {
                dialogs::reveal_file_in_explorer(&p);
            }
        }
        StudioOutcome::PickCustomColor {
            hwnd,
            setting_key,
            init_colorref,
        } => {
            if let Some(cr) = dialogs::pick_color_dialog(hwnd, init_colorref) {
                let hex = crate::gfx::Color::from_colorref(cr).to_hex();
                RT.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(rt) = guard.as_mut() else { return };
                    let (cdays, hdays) = rt
                        .studio
                        .as_ref()
                        .map(|s| (s.selected_days, s.desired_heatmap_weeks * 7))
                        .unwrap_or((14, 182));
                    rt.ctrl.set_setting(setting_key, &hex, cdays, hdays);
                });
                redraw_both();
            }
        }
    }
}
