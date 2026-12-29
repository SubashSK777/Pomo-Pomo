use crate::db::{AppearanceConfig, ProgressPayload, StudyDB};
use crate::gfx::{
    cubic_bezier_ease_out, rect_f, Color, DCompSurface, Draw, GfxDevice, TextAlignH, TextAlignV,
};
use crate::state::AppController;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, SetTimer, SetWindowPos, KillTimer, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOSIZE,
};

pub const WIDGET_WIDTH_DIP: f32 = 368.0;
pub const WIDGET_HEIGHT_DIP: f32 = 48.0;

pub const TOUR_TIME: i64 = 25 * 60;
pub const SM_BREAK_TIME: i64 = 5 * 60;
pub const LG_BREAK_TIME: i64 = 15 * 60;
pub const MAX_TOUR: i32 = 4;
pub const FLUSH_INTERVAL_SECONDS: i64 = 5;

pub const TIMER_TICK_ID: usize = 101;
pub const TIMER_ANIM_ID: usize = 102;
pub const TIMER_AUTOSYNC_ID: usize = 103;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TimerMode {
    Pomodoro,
    Unlimited,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PomoPhase {
    Focus,
    Break,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillHit {
    None,
    LeftStudioBtn,
    RightExitBtn,
    PlayPauseBtn,
    ResetBtn,
    SkipBtn,
    ModePomoBtn,
    ModeFlowBtn,
    PillDrag,
}

#[derive(Clone, Copy)]
struct PillLayout {
    pill_x: f32,
    pill_y: f32,
    pill_w: f32,
    pill_h: f32,
    act_cx: f32,
    act_cy: f32,
    reset_cx: f32,
    reset_cy: f32,
    skip_cx: Option<f32>,
    skip_cy: f32,
    time_rect: (f32, f32, f32, f32),
    badge_rect: (f32, f32, f32, f32),
    switch_x: f32,
    switch_y: f32,
    switch_w: f32,
    switch_h: f32,
    pomo_btn_rect: (f32, f32, f32, f32),
    flow_btn_rect: (f32, f32, f32, f32),
    left_circle_cx: f32,
    right_circle_cx: f32,
    circle_cy: f32,
}

pub enum PillAction {
    None,
    OpenStudio,
    ExitApp,
}

pub struct PillState {
    pub hwnd: HWND,
    pub surface: DCompSurface,
    pub mode: TimerMode,
    pub pomo_phase: PomoPhase,
    pub playing: bool,
    pub pomo_elapsed: i64,
    pub unlimited_elapsed: i64,
    pub cur_tour: i32,
    pub unsaved_seconds: i64,
    pub active_session_id: Option<i64>,
    pub session_started_at: Option<String>,
    pub last_tick: Instant,
    pub ms_accum: u128,

    // Visual animations (only ticks timer while animating!)
    pub hovered: bool,
    pub hover_t: f32,
    pub hover_last_frame: Instant,
    pub hot_item: PillHit,
    pub pressed_item: PillHit,
    pub bar_target_pct: f32,
    pub bar_display_pct: f32,
    pub bar_anim_start_pct: f32,
    pub bar_anim_start: Instant,
    pub bar_anim_dur_ms: f32,
    pub anim_running: bool,
    pub tracking_leave: bool,

    // Native smooth dragging
    pub dragging: bool,
    pub drag_start_cursor: POINT,
    pub drag_start_win: POINT,
    pub drag_moved: bool,
}

impl PillState {
    pub fn new(
        hwnd: HWND,
        gfx: &GfxDevice,
        last_mode: &str,
    ) -> Result<Self, String> {
        let surface = DCompSurface::new(gfx, hwnd)?;
        let mode = if last_mode == "unlimited" {
            TimerMode::Unlimited
        } else {
            TimerMode::Pomodoro
        };
        let now = Instant::now();
        let (bar_start, bar_target, anim_dur, anim_running) = if mode == TimerMode::Pomodoro {
            (1.0, 0.0, 450.0, true)
        } else {
            (0.0, 0.0, 0.0, false)
        };
        if anim_running {
            unsafe {
                let _ = SetTimer(hwnd, TIMER_ANIM_ID, 8, None);
            }
        }
        Ok(Self {
            hwnd,
            surface,
            mode,
            pomo_phase: PomoPhase::Focus,
            playing: false,
            pomo_elapsed: 0,
            unlimited_elapsed: 0,
            cur_tour: 1,
            unsaved_seconds: 0,
            active_session_id: None,
            session_started_at: None,
            last_tick: now,
            ms_accum: 0,
            hovered: false,
            hover_t: 0.0,
            hover_last_frame: now,
            hot_item: PillHit::None,
            pressed_item: PillHit::None,
            bar_target_pct: bar_target,
            bar_display_pct: bar_start,
            bar_anim_start_pct: bar_start,
            bar_anim_start: now,
            bar_anim_dur_ms: anim_dur,
            anim_running,
            tracking_leave: false,
            dragging: false,
            drag_start_cursor: POINT::default(),
            drag_start_win: POINT::default(),
            drag_moved: false,
        })
    }

    pub fn format_timer_text(&self) -> String {
        let sec = match self.mode {
            TimerMode::Pomodoro => {
                if self.pomo_phase == PomoPhase::Focus {
                    (TOUR_TIME - self.pomo_elapsed).max(0)
                } else {
                    let total = if self.cur_tour % MAX_TOUR == 0 {
                        LG_BREAK_TIME
                    } else {
                        SM_BREAK_TIME
                    };
                    (total - self.pomo_elapsed).max(0)
                }
            }
            TimerMode::Unlimited => self.unlimited_elapsed.max(0),
        };
        let h = sec / 3600;
        let m = (sec % 3600) / 60;
        let s = sec % 60;
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }
    }

    fn current_target_pct(&self) -> f32 {
        if self.mode == TimerMode::Unlimited {
            return 0.0;
        }
        let total = if self.pomo_phase == PomoPhase::Focus {
            TOUR_TIME
        } else if self.cur_tour % MAX_TOUR == 0 {
            LG_BREAK_TIME
        } else {
            SM_BREAK_TIME
        };
        ((self.pomo_elapsed as f32) / (total as f32)).clamp(0.0, 1.0)
    }

    fn set_bar_target(&mut self, next: f32, dur_ms: f32) {
        if (self.bar_target_pct - next).abs() < 0.0005 {
            return;
        }
        self.bar_anim_start_pct = self.bar_display_pct;
        self.bar_target_pct = next;
        self.bar_anim_start = Instant::now();
        self.bar_anim_dur_ms = dur_ms;
        self.ensure_anim_timer();
    }

    fn ensure_anim_timer(&mut self) {
        if !self.anim_running {
            self.anim_running = true;
            self.hover_last_frame = Instant::now();
            unsafe {
                let _ = SetTimer(self.hwnd, TIMER_ANIM_ID, 8, None);
            }
        }
    }

    pub fn step_animations(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.hover_last_frame).as_secs_f32().min(0.05);
        self.hover_last_frame = now;

        let mut still_active = false;
        let hover_target = if self.hovered || self.dragging { 1.0 } else { 0.0 };
        if (self.hover_t - hover_target).abs() > 0.002 {
            let step = dt / 0.30;
            if hover_target > self.hover_t {
                self.hover_t = (self.hover_t + step).min(1.0);
            } else {
                self.hover_t = (self.hover_t - step).max(0.0);
            }
            still_active = true;
        } else {
            self.hover_t = hover_target;
        }

        if (self.bar_display_pct - self.bar_target_pct).abs() > 0.0005 && self.bar_anim_dur_ms > 0.0
        {
            let elapsed_ms = now.duration_since(self.bar_anim_start).as_secs_f32() * 1000.0;
            let frac = (elapsed_ms / self.bar_anim_dur_ms).clamp(0.0, 1.0);
            self.bar_display_pct =
                self.bar_anim_start_pct + (self.bar_target_pct - self.bar_anim_start_pct) * frac;
            if frac < 1.0 {
                still_active = true;
            } else {
                self.bar_display_pct = self.bar_target_pct;
            }
        } else {
            self.bar_display_pct = self.bar_target_pct;
        }

        if !still_active && self.anim_running {
            self.anim_running = false;
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_ANIM_ID);
            }
        }
        true
    }

    pub fn start_timer(&mut self) {
        if self.playing {
            return;
        }
        self.playing = true;
        self.last_tick = Instant::now();
        self.ms_accum = 0;
        if self.session_started_at.is_none()
            && (self.mode == TimerMode::Unlimited || self.pomo_phase == PomoPhase::Focus)
        {
            self.session_started_at =
                Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
        }
        unsafe {
            let _ = SetTimer(self.hwnd, TIMER_TICK_ID, 250, None);
        }
    }

    pub fn pause_timer(&mut self, ctrl: &mut AppController, now_ms: u64, chart_days: i64, heatmap_days: i64) {
        if !self.playing {
            return;
        }
        self.playing = false;
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_TICK_ID);
        }
        self.ms_accum = 0;
        self.flush_progress(ctrl, false, true, now_ms, chart_days, heatmap_days);
    }

    pub fn reset_timer(&mut self, ctrl: &mut AppController, now_ms: u64, chart_days: i64, heatmap_days: i64) {
        self.pause_timer(ctrl, now_ms, chart_days, heatmap_days);
        self.active_session_id = None;
        self.session_started_at = None;
        if self.mode == TimerMode::Pomodoro {
            self.pomo_phase = PomoPhase::Focus;
            self.pomo_elapsed = 0;
        } else {
            self.unlimited_elapsed = 0;
        }
        let target = self.current_target_pct();
        self.set_bar_target(target, 220.0);
    }

    pub fn skip_phase(&mut self) {
        if self.mode != TimerMode::Pomodoro || self.pomo_phase != PomoPhase::Break {
            return;
        }
        self.pomo_phase = PomoPhase::Focus;
        self.pomo_elapsed = 0;
        self.active_session_id = None;
        self.session_started_at = if self.playing {
            Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        } else {
            None
        };
        if self.playing {
            self.last_tick = Instant::now();
            self.ms_accum = 0;
        }
        let target = self.current_target_pct();
        self.set_bar_target(target, 220.0);
    }

    pub fn switch_mode(
        &mut self,
        next: TimerMode,
        ctrl: &mut AppController,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) {
        if next == self.mode {
            return;
        }
        self.pause_timer(ctrl, now_ms, chart_days, heatmap_days);
        self.active_session_id = None;
        self.session_started_at = None;
        self.mode = next;
        let mode_str = match next {
            TimerMode::Pomodoro => "pomodoro",
            TimerMode::Unlimited => "unlimited",
        };
        ctrl.set_setting("last_mode", mode_str, chart_days, heatmap_days);
        let target = self.current_target_pct();
        self.set_bar_target(target, 220.0);
    }

    pub fn flush_progress(
        &mut self,
        ctrl: &mut AppController,
        completed_pomodoro: bool,
        session_ended: bool,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) {
        if self.unsaved_seconds <= 0 && !completed_pomodoro && !session_ended {
            return;
        }
        if self.mode == TimerMode::Pomodoro
            && self.pomo_phase == PomoPhase::Break
            && !completed_pomodoro
        {
            return;
        }
        let delta = self.unsaved_seconds;
        self.unsaved_seconds = 0;
        let mode_str = match self.mode {
            TimerMode::Pomodoro => "pomodoro".to_string(),
            TimerMode::Unlimited => "unlimited".to_string(),
        };
        let payload = ProgressPayload {
            session_id: self.active_session_id,
            mode: mode_str,
            delta_seconds: delta,
            completed_pomodoro,
            started_at: self.session_started_at.clone(),
        };
        if let Some(sid) = ctrl.record_progress(
            payload,
            completed_pomodoro || session_ended,
            now_ms,
            chart_days,
            heatmap_days,
        ) {
            if self.active_session_id.is_none() {
                self.active_session_id = Some(sid);
            }
        }
    }

    pub fn on_tick(
        &mut self,
        ctrl: &mut AppController,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) -> bool {
        if !self.playing {
            return false;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_millis();
        self.last_tick = now;
        self.ms_accum += dt;
        let mut changed = false;

        while self.ms_accum >= 1000 {
            self.ms_accum -= 1000;
            self.advance_one_second(ctrl, now_ms, chart_days, heatmap_days);
            changed = true;
        }

        if changed {
            let target = self.current_target_pct();
            self.set_bar_target(target, 260.0);
        }
        changed
    }

    fn advance_one_second(
        &mut self,
        ctrl: &mut AppController,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) {
        match self.mode {
            TimerMode::Pomodoro => {
                if self.pomo_phase == PomoPhase::Focus {
                    self.pomo_elapsed += 1;
                    self.unsaved_seconds += 1;
                    if self.pomo_elapsed >= TOUR_TIME {
                        ctrl.play_end_chime("focus");
                        self.cur_tour += 1;
                        self.pomo_phase = PomoPhase::Break;
                        self.pomo_elapsed = 0;
                        self.flush_progress(ctrl, true, true, now_ms, chart_days, heatmap_days);
                        self.active_session_id = None;
                        self.session_started_at = None;
                    } else if self.unsaved_seconds >= FLUSH_INTERVAL_SECONDS {
                        self.flush_progress(ctrl, false, false, now_ms, chart_days, heatmap_days);
                    }
                } else {
                    let break_total = if self.cur_tour % MAX_TOUR == 0 {
                        LG_BREAK_TIME
                    } else {
                        SM_BREAK_TIME
                    };
                    self.pomo_elapsed += 1;
                    if self.pomo_elapsed >= break_total {
                        ctrl.play_end_chime("break");
                        self.pomo_phase = PomoPhase::Focus;
                        self.pomo_elapsed = 0;
                        self.active_session_id = None;
                        self.session_started_at = Some(
                            chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                        );
                    }
                }
            }
            TimerMode::Unlimited => {
                self.unlimited_elapsed += 1;
                self.unsaved_seconds += 1;
                if self.unsaved_seconds >= FLUSH_INTERVAL_SECONDS {
                    self.flush_progress(ctrl, false, false, now_ms, chart_days, heatmap_days);
                }
            }
        }
    }

    fn compute_layout(&self, gfx: &GfxDevice) -> PillLayout {
        let time_str = self.format_timer_text();
        let draw = Draw {
            gfx,
            dc: &self.surface.dc,
        };
        let (tw, _) = draw.measure_text("Plus Jakarta Sans", &time_str, 15.0, 600);
        let min_tw = draw.measure_text("Plus Jakarta Sans", "88:88", 15.0, 600).0;
        let time_w = tw.max(min_tw);

        let badge_text = match self.mode {
            TimerMode::Unlimited => "FLOW",
            TimerMode::Pomodoro => {
                if self.pomo_phase == PomoPhase::Break {
                    "RELAX"
                } else {
                    "FOCUS"
                }
            }
        };
        let (bw, _) = draw.measure_text("Plus Jakarta Sans", badge_text, 8.5, 700);
        let badge_w = bw + 14.0;

        let is_break = self.mode == TimerMode::Pomodoro && self.pomo_phase == PomoPhase::Break;
        let controls_w = if is_break { 24.0 * 3.0 + 10.0 } else { 24.0 * 2.0 + 5.0 };
        let center_w = time_w + 7.0 + badge_w + 4.0;
        let switch_w = 56.0_f32;
        let pill_w = 7.0 + controls_w + 11.0 + center_w + 11.0 + switch_w + 7.0;
        let pill_h = 36.0;
        let pill_x = ((WIDGET_WIDTH_DIP - pill_w) * 0.5).round();
        let pill_y = 6.0;
        let cy = pill_y + pill_h * 0.5;

        let mut x = pill_x + 7.0;
        let act_cx = x + 12.0;
        x += 24.0 + 5.0;
        let reset_cx = x + 12.0;
        x += 24.0;
        let skip_cx = if is_break {
            x += 5.0;
            let c = x + 12.0;
            x += 24.0;
            Some(c)
        } else {
            None
        };

        x += 11.0 + 2.0;
        let time_rect = (x, pill_y, time_w + 1.0, pill_h);
        x += time_w + 7.0;
        let badge_rect = (x, cy - 8.5, badge_w, 17.0);
        x += badge_w + 2.0 + 11.0;

        let switch_x = x;
        let switch_h = 26.0;
        let switch_y = cy - switch_h * 0.5;
        let pomo_btn_rect = (switch_x + 2.5, switch_y + 2.5, 24.0, 21.0);
        let flow_btn_rect = (switch_x + 2.5 + 24.0 + 3.0, switch_y + 2.5, 24.0, 21.0);

        let e = cubic_bezier_ease_out(self.hover_t);
        let left_circle_cx = (pill_x - 8.0 - 13.0) + 14.0 * (1.0 - e);
        let right_circle_cx = (pill_x + pill_w + 8.0 + 13.0) - 14.0 * (1.0 - e);

        PillLayout {
            pill_x,
            pill_y,
            pill_w,
            pill_h,
            act_cx,
            act_cy: cy,
            reset_cx,
            reset_cy: cy,
            skip_cx,
            skip_cy: cy,
            time_rect,
            badge_rect,
            switch_x,
            switch_y,
            switch_w,
            switch_h,
            pomo_btn_rect,
            flow_btn_rect,
            left_circle_cx,
            right_circle_cx,
            circle_cy: cy,
        }
    }

    pub fn hit_test(&self, gfx: &GfxDevice, x_dip: f32, y_dip: f32) -> PillHit {
        let lay = self.compute_layout(gfx);

        let in_circle = |cx: f32, cy: f32, r: f32| -> bool {
            let dx = x_dip - cx;
            let dy = y_dip - cy;
            dx * dx + dy * dy <= r * r
        };
        let in_rect = |r: (f32, f32, f32, f32)| -> bool {
            x_dip >= r.0 && x_dip <= r.0 + r.2 && y_dip >= r.1 && y_dip <= r.1 + r.3
        };

        if self.hover_t > 0.35 {
            if in_circle(lay.left_circle_cx, lay.circle_cy, 13.5) {
                return PillHit::LeftStudioBtn;
            }
            if in_circle(lay.right_circle_cx, lay.circle_cy, 13.5) {
                return PillHit::RightExitBtn;
            }
        }

        if x_dip >= lay.pill_x
            && x_dip <= lay.pill_x + lay.pill_w
            && y_dip >= lay.pill_y
            && y_dip <= lay.pill_y + lay.pill_h
        {
            if in_circle(lay.act_cx, lay.act_cy, 12.5) {
                return PillHit::PlayPauseBtn;
            }
            if in_circle(lay.reset_cx, lay.reset_cy, 12.5) {
                return PillHit::ResetBtn;
            }
            if let Some(sx) = lay.skip_cx {
                if in_circle(sx, lay.skip_cy, 12.5) {
                    return PillHit::SkipBtn;
                }
            }
            if in_rect(lay.pomo_btn_rect) {
                return PillHit::ModePomoBtn;
            }
            if in_rect(lay.flow_btn_rect) {
                return PillHit::ModeFlowBtn;
            }
            return PillHit::PillDrag;
        }

        PillHit::None
    }

    pub fn is_in_hover_bridge(&self, gfx: &GfxDevice, x_dip: f32, y_dip: f32) -> bool {
        let lay = self.compute_layout(gfx);
        let pad_x = if self.hovered || self.hover_t > 0.05 { 40.0 } else { 0.0 };
        x_dip >= lay.pill_x - pad_x
            && x_dip <= lay.pill_x + lay.pill_w + pad_x
            && y_dip >= 0.0
            && y_dip <= WIDGET_HEIGHT_DIP
    }

    pub fn on_mouse_move(&mut self, gfx: &GfxDevice, x_dip: f32, y_dip: f32) -> bool {
        if self.dragging {
            let mut cur = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut cur);
            }
            let nx = self.drag_start_win.x + (cur.x - self.drag_start_cursor.x);
            let ny = self.drag_start_win.y + (cur.y - self.drag_start_cursor.y);
            if (cur.x - self.drag_start_cursor.x).abs() > 2
                || (cur.y - self.drag_start_cursor.y).abs() > 2
            {
                self.drag_moved = true;
            }
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            return false;
        }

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

        let in_bridge = self.is_in_hover_bridge(gfx, x_dip, y_dip);
        let prev_hover = self.hovered;
        if in_bridge != self.hovered {
            self.hovered = in_bridge;
            self.ensure_anim_timer();
        }
        let next_hot = self.hit_test(gfx, x_dip, y_dip);
        let hot_changed = next_hot != self.hot_item;
        self.hot_item = next_hot;
        hot_changed || (prev_hover != self.hovered)
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        self.tracking_leave = false;
        if self.dragging {
            return false;
        }
        let changed = self.hovered || self.hot_item != PillHit::None;
        self.hovered = false;
        self.hot_item = PillHit::None;
        self.pressed_item = PillHit::None;
        if changed {
            self.ensure_anim_timer();
        }
        changed
    }

    pub fn on_lbutton_down(&mut self, gfx: &GfxDevice, x_dip: f32, y_dip: f32) -> bool {
        let hit = self.hit_test(gfx, x_dip, y_dip);
        self.pressed_item = hit;
        if hit == PillHit::PillDrag {
            let mut cur = POINT::default();
            let mut wrc = RECT::default();
            unsafe {
                let _ = GetCursorPos(&mut cur);
                let _ = GetWindowRect(self.hwnd, &mut wrc);
                SetCapture(self.hwnd);
            }
            self.dragging = true;
            self.drag_moved = false;
            self.drag_start_cursor = cur;
            self.drag_start_win = POINT {
                x: wrc.left,
                y: wrc.top,
            };
        } else if hit != PillHit::None {
            unsafe {
                SetCapture(self.hwnd);
            }
        }
        hit != PillHit::None
    }

    pub fn on_lbutton_up(
        &mut self,
        gfx: &GfxDevice,
        x_dip: f32,
        y_dip: f32,
        ctrl: &mut AppController,
        now_ms: u64,
        chart_days: i64,
        heatmap_days: i64,
    ) -> (PillAction, bool) {
        let pressed = self.pressed_item;
        self.pressed_item = PillHit::None;
        unsafe {
            let _ = ReleaseCapture();
        }

        if self.dragging {
            self.dragging = false;
            if self.drag_moved {
                let mut wrc = RECT::default();
                unsafe {
                    let _ = GetWindowRect(self.hwnd, &mut wrc);
                }
                ctrl.set_setting("widget_x", &wrc.left.to_string(), chart_days, heatmap_days);
                ctrl.set_setting("widget_y", &wrc.top.to_string(), chart_days, heatmap_days);
            }
            return (PillAction::None, true);
        }

        let released_hit = self.hit_test(gfx, x_dip, y_dip);
        if pressed == PillHit::None || pressed != released_hit {
            return (PillAction::None, true);
        }

        match pressed {
            PillHit::PlayPauseBtn => {
                if self.playing {
                    self.pause_timer(ctrl, now_ms, chart_days, heatmap_days);
                } else {
                    self.start_timer();
                }
                (PillAction::None, true)
            }
            PillHit::ResetBtn => {
                self.reset_timer(ctrl, now_ms, chart_days, heatmap_days);
                (PillAction::None, true)
            }
            PillHit::SkipBtn => {
                self.skip_phase();
                (PillAction::None, true)
            }
            PillHit::ModePomoBtn => {
                self.switch_mode(TimerMode::Pomodoro, ctrl, now_ms, chart_days, heatmap_days);
                (PillAction::None, true)
            }
            PillHit::ModeFlowBtn => {
                self.switch_mode(TimerMode::Unlimited, ctrl, now_ms, chart_days, heatmap_days);
                (PillAction::None, true)
            }
            PillHit::LeftStudioBtn => (PillAction::OpenStudio, true),
            PillHit::RightExitBtn => (PillAction::ExitApp, true),
            PillHit::PillDrag | PillHit::None => (PillAction::None, false),
        }
    }

    pub fn render(&mut self, gfx: &GfxDevice, appearance: &AppearanceConfig) {
        let _ = self.surface.resize_if_needed();
        let lay = self.compute_layout(gfx);

        let active_hex = match self.mode {
            TimerMode::Unlimited => &appearance.flow_neon_color,
            TimerMode::Pomodoro => {
                if self.pomo_phase == PomoPhase::Break {
                    &appearance.break_neon_color
                } else {
                    &appearance.neon_color
                }
            }
        };
        let active_col = Color::from_hex(active_hex);
        let active_ink = active_col.contrast_ink();

        self.surface.begin();
        {
            let d = Draw {
                gfx,
                dc: &self.surface.dc,
            };

            // 1. Detached Hover Circles (rendered behind pill z-index: 1)
            if self.hover_t > 0.005 {
                let e = cubic_bezier_ease_out(self.hover_t);
                let scale = 0.72 + 0.28 * e;
                let alpha = self.hover_t;

                // Left circle: Open Focus Studio
                let left_press = if self.pressed_item == PillHit::LeftStudioBtn {
                    0.92
                } else {
                    1.0
                };
                let lr = 13.0 * scale * left_press;
                let left_hover = self.hot_item == PillHit::LeftStudioBtn;
                d.fill_circle_glossy_accent(
                    lay.left_circle_cx,
                    lay.circle_cy,
                    lr,
                    active_col.mul_alpha(alpha),
                    left_hover,
                );
                d.draw_svg_stroke(
                    "M4 7L20 7 M4 12L20 12 M4 17L20 17",
                    lay.left_circle_cx,
                    lay.circle_cy,
                    24.0,
                    12.0 * scale * left_press,
                    2.0,
                    active_ink.mul_alpha(alpha),
                );

                // Right circle: Exit Pomo Pomo
                let right_press = if self.pressed_item == PillHit::RightExitBtn {
                    0.92
                } else {
                    1.0
                };
                let rr = 13.0 * scale * right_press;
                let right_hover = self.hot_item == PillHit::RightExitBtn;
                d.fill_circle_glossy_accent(
                    lay.right_circle_cx,
                    lay.circle_cy,
                    rr,
                    active_col.mul_alpha(alpha),
                    right_hover,
                );
                d.draw_svg_stroke(
                    "M6 6L18 18 M18 6L6 18",
                    lay.right_circle_cx,
                    lay.circle_cy,
                    24.0,
                    11.0 * scale * right_press,
                    2.2,
                    active_ink.mul_alpha(alpha),
                );
            }

            // 2. Matte Dark Liquid Capsule (z-index: 2)
            let pill_rect = rect_f(lay.pill_x, lay.pill_y, lay.pill_w, lay.pill_h);
            let pill_grad = d.linear_grad(
                lay.pill_x,
                lay.pill_y,
                lay.pill_x,
                lay.pill_y + lay.pill_h,
                &[
                    (0.0, Color::rgb(29, 32, 40)),
                    (0.55, Color::rgb(21, 23, 29)),
                    (1.0, Color::rgb(16, 18, 23)),
                ],
            );
            d.fill_rrect_grad(pill_rect, 18.0, &pill_grad);

            let clipped = d.push_rounded_clip(pill_rect, 18.0);

            // Play / Pause Accent Button
            let act_hover = self.hot_item == PillHit::PlayPauseBtn;
            let act_scale = if self.pressed_item == PillHit::PlayPauseBtn {
                0.92
            } else if act_hover {
                1.04
            } else {
                1.0
            };
            d.fill_circle_glossy_accent(
                lay.act_cx,
                lay.act_cy,
                12.0 * act_scale,
                active_col,
                act_hover,
            );
            if self.playing {
                d.draw_pause_icon(lay.act_cx, lay.act_cy, 10.5 * act_scale, active_ink);
            } else {
                d.draw_play_icon(lay.act_cx, lay.act_cy, 10.5 * act_scale, active_ink);
            }

            // Reset Glass Button
            let reset_hover = self.hot_item == PillHit::ResetBtn;
            let reset_scale = if self.pressed_item == PillHit::ResetBtn {
                0.92
            } else {
                1.0
            };
            let (rt, rb) = if reset_hover {
                (Color::rgb(48, 53, 64), Color::rgb(31, 34, 43))
            } else {
                (Color::rgb(39, 43, 52), Color::rgb(25, 27, 34))
            };
            d.fill_circle_linear(lay.reset_cx, lay.reset_cy, 12.0 * reset_scale, rt, rb);
            d.stroke_circle(
                lay.reset_cx,
                lay.reset_cy,
                12.0 * reset_scale,
                1.0,
                Color::rgb(19, 21, 27),
            );
            let reset_ico_col = if reset_hover {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgba(226, 232, 240, 0.85)
            };
            d.draw_reset_icon(lay.reset_cx, lay.reset_cy, 11.5 * reset_scale, reset_ico_col);

            // Optional Skip Break Glass Button
            if let Some(sx) = lay.skip_cx {
                let skip_hover = self.hot_item == PillHit::SkipBtn;
                let skip_scale = if self.pressed_item == PillHit::SkipBtn {
                    0.92
                } else {
                    1.0
                };
                let (st, sb) = if skip_hover {
                    (Color::rgb(48, 53, 64), Color::rgb(31, 34, 43))
                } else {
                    (Color::rgb(39, 43, 52), Color::rgb(25, 27, 34))
                };
                d.fill_circle_linear(sx, lay.skip_cy, 12.0 * skip_scale, st, sb);
                d.stroke_circle(
                    sx,
                    lay.skip_cy,
                    12.0 * skip_scale,
                    1.0,
                    Color::rgb(19, 21, 27),
                );
                let skip_ico_col = if skip_hover {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::rgba(226, 232, 240, 0.85)
                };
                d.draw_skip_icon(sx, lay.skip_cy, 11.5 * skip_scale, skip_ico_col);
            }

            // Center Timer Digits & State Badge
            let time_str = self.format_timer_text();
            d.draw_text(
                &time_str,
                rect_f(
                    lay.time_rect.0,
                    lay.time_rect.1,
                    lay.time_rect.2,
                    lay.time_rect.3,
                ),
                15.0,
                600,
                Color::rgb(248, 250, 252),
                TextAlignH::Center,
                TextAlignV::Center,
            );

            let badge_text = match self.mode {
                TimerMode::Unlimited => "FLOW",
                TimerMode::Pomodoro => {
                    if self.pomo_phase == PomoPhase::Break {
                        "RELAX"
                    } else {
                        "FOCUS"
                    }
                }
            };
            let br = rect_f(
                lay.badge_rect.0,
                lay.badge_rect.1,
                lay.badge_rect.2,
                lay.badge_rect.3,
            );
            d.fill_rrect(br, 8.5, active_col.with_alpha(0.14));
            d.stroke_rrect(br, 8.5, 1.0, active_col.with_alpha(0.30));
            d.draw_text(
                badge_text,
                br,
                8.5,
                700,
                active_col,
                TextAlignH::Center,
                TextAlignV::Center,
            );

            // Recessed Mode Toggle [Hippo | Infinity]
            let sw_rect = rect_f(lay.switch_x, lay.switch_y, lay.switch_w, lay.switch_h);
            let sw_grad = d.linear_grad(
                lay.switch_x,
                lay.switch_y,
                lay.switch_x,
                lay.switch_y + lay.switch_h,
                &[
                    (0.0, Color::rgb(19, 21, 27)),
                    (1.0, Color::rgb(25, 28, 36)),
                ],
            );
            d.fill_rrect_grad(sw_rect, 13.0, &sw_grad);
            d.stroke_rrect(sw_rect, 13.0, 1.0, Color::rgb(14, 16, 21));

            let pomo_active = self.mode == TimerMode::Pomodoro;
            let pr = rect_f(
                lay.pomo_btn_rect.0,
                lay.pomo_btn_rect.1,
                lay.pomo_btn_rect.2,
                lay.pomo_btn_rect.3,
            );
            if pomo_active {
                let g = d.linear_grad(
                    pr.left,
                    pr.top,
                    pr.left,
                    pr.bottom,
                    &[
                        (0.0, Color::rgb(45, 50, 62)),
                        (1.0, Color::rgb(32, 36, 45)),
                    ],
                );
                d.fill_rrect_grad(pr, 10.5, &g);
                d.stroke_rrect(pr, 10.5, 1.0, Color::rgb(22, 25, 32));
            }
            let hippo_col = if pomo_active {
                Color::rgb(248, 250, 252)
            } else if self.hot_item == PillHit::ModePomoBtn {
                Color::rgba(241, 245, 249, 0.90)
            } else {
                Color::rgba(203, 213, 225, 0.55)
            };
            d.draw_hippo_icon(
                pr.left + 12.0,
                pr.top + 10.5,
                14.5,
                hippo_col,
            );

            let flow_active = self.mode == TimerMode::Unlimited;
            let fr = rect_f(
                lay.flow_btn_rect.0,
                lay.flow_btn_rect.1,
                lay.flow_btn_rect.2,
                lay.flow_btn_rect.3,
            );
            if flow_active {
                let g = d.linear_grad(
                    fr.left,
                    fr.top,
                    fr.left,
                    fr.bottom,
                    &[
                        (0.0, Color::rgb(45, 50, 62)),
                        (1.0, Color::rgb(32, 36, 45)),
                    ],
                );
                d.fill_rrect_grad(fr, 10.5, &g);
                d.stroke_rrect(fr, 10.5, 1.0, Color::rgb(22, 25, 32));
            }
            let inf_col = if flow_active {
                Color::rgb(248, 250, 252)
            } else if self.hot_item == PillHit::ModeFlowBtn {
                Color::rgba(241, 245, 249, 0.90)
            } else {
                Color::rgba(203, 213, 225, 0.55)
            };
            d.draw_infinity_icon(
                fr.left + 12.0,
                fr.top + 10.5,
                15.0,
                inf_col,
            );

            // Inset Neon Progress Edge Line (Pomodoro mode)
            if self.mode == TimerMode::Pomodoro {
                let tx = lay.pill_x + 22.0;
                let tw = (lay.pill_w - 44.0).max(10.0);
                let ty = lay.pill_y + lay.pill_h - 2.5;
                d.fill_rrect(rect_f(tx, ty, tw, 2.5), 1.25, Color::rgba(0, 0, 0, 0.35));
                let fill_w = tw * self.bar_display_pct.clamp(0.0, 1.0);
                d.draw_neon_glow_bar(tx, ty, fill_w, 2.5, 1.25, active_col);
            }

            if clipped {
                d.pop_layer();
            }

            // Outer Pill Tint Outline
            d.stroke_rrect(pill_rect, 18.0, 1.0, active_col.with_alpha(0.36));
        }
        self.surface.end();
    }
}

pub fn get_monitor_work_areas() -> Vec<RECT> {
    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprect: *mut RECT,
        lparam: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::BOOL {
        let vec = &mut *(lparam.0 as *mut Vec<RECT>);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            vec.push(mi.rcWork);
        }
        true.into()
    }

    let mut areas = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_proc),
            windows::Win32::Foundation::LPARAM(&mut areas as *mut _ as isize),
        );
    }
    if areas.is_empty() {
        areas.push(RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        });
    }
    areas
}

pub fn get_default_widget_pos(phys_w: i32, scale: f32) -> (i32, i32) {
    let areas = get_monitor_work_areas();
    let wa = areas[0];
    let x = wa.left + ((wa.right - wa.left) - phys_w) / 2;
    let y = wa.top + (10.0 * scale).round() as i32;
    (x, y)
}

pub fn get_initial_widget_pos(db: &StudyDB, phys_w: i32, phys_h: i32, scale: f32) -> (i32, i32) {
    let defaults = get_default_widget_pos(phys_w, scale);
    if db.get_setting("widget_top_center_v120", "").is_empty() {
        db.set_setting("widget_top_center_v120", "1");
        db.set_setting("widget_x", &defaults.0.to_string());
        db.set_setting("widget_y", &defaults.1.to_string());
        return defaults;
    }

    let Ok(sx) = db.get_setting("widget_x", "").parse::<i32>() else {
        return defaults;
    };
    let Ok(sy) = db.get_setting("widget_y", "").parse::<i32>() else {
        return defaults;
    };

    let areas = get_monitor_work_areas();
    let center_x = sx + phys_w / 2;
    let matching = areas.iter().find(|b| {
        center_x >= b.left && center_x <= b.right && sy >= b.top - 8 && sy <= b.bottom
    });
    let Some(b) = matching else {
        return defaults;
    };
    let mx = (8.0 * scale).round() as i32;
    let my = (6.0 * scale).round() as i32;
    let cx = sx.clamp(b.left + mx, (b.right - phys_w - mx).max(b.left + mx));
    let cy = sy.clamp(b.top + my, (b.bottom - phys_h - my).max(b.top + my));
    (cx, cy)
}

pub fn reset_widget_position(hwnd: HWND, db: &StudyDB) {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    let phys_w = (WIDGET_WIDTH_DIP * scale).round() as i32;
    let (x, y) = get_default_widget_pos(phys_w, scale);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    db.set_setting("widget_x", &x.to_string());
    db.set_setting("widget_y", &y.to_string());
}
