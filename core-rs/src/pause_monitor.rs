use crate::desktop_host::{MonitorDesc, MonitorMode};
use crate::logging::log_info;
use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetLayeredWindowAttributes, GetWindowLongW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    IsZoomed, PostMessageW, CHILDID_SELF, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, GWL_EXSTYLE, GWL_STYLE, LWA_ALPHA, OBJID_WINDOW,
    PBT_APMPOWERSTATUSCHANGE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WS_CAPTION, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

pub mod pause_flags {
    pub const NONE: u32 = 0;
    pub const MANUAL: u32 = 1 << 0;
    pub const FULLSCREEN_OR_MAX: u32 = 1 << 1;
    pub const BATTERY: u32 = 1 << 2;
    pub const SESSION_LOCKED: u32 = 1 << 3;
}

pub const WM_PAUSE_EVAL_REQUEST: u32 = WM_APP + 12;
pub const OCCLUSION_TIMER_ID: usize = 9001;
#[allow(dead_code)]
pub const PREVIEW_GRACE_TIMER_ID: usize = 9008;

static HOOK_CONTROLLER_HWND: AtomicIsize = AtomicIsize::new(0);
static PAUSE_EVAL_PENDING: AtomicBool = AtomicBool::new(false);
static LAST_LOCATION_POST_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AutoPauseMode {
    AnyWindow,
    MaximizedOrFullscreen,
    FullscreenOnly,
}

impl AutoPauseMode {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "maximized_or_fullscreen" | "maximized" => Self::MaximizedOrFullscreen,
            "fullscreen_only" | "fullscreen" => Self::FullscreenOnly,
            _ => Self::AnyWindow,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AnyWindow => "any_window",
            Self::MaximizedOrFullscreen => "maximized_or_fullscreen",
            Self::FullscreenOnly => "fullscreen_only",
        }
    }
}

pub struct PauseMonitor {
    controller_hwnd: HWND,
    flags: u32,
    pause_on_fullscreen: bool,
    auto_pause_mode: AutoPauseMode,
    pause_on_battery: bool,
    occluded_monitors: HashSet<String>,
    occluded_hmonitors: HashSet<isize>,
    primary_occluded: bool,
    primary_fullscreen_strict: bool,
    primary_top_bezel_covered: bool,
    primary_any_app_active: bool,
    occlusion_reason: String,
    apply_grace_until: Option<Instant>,
    foreground_hook: Option<HWINEVENTHOOK>,
    minimize_hook: Option<HWINEVENTHOOK>,
    movesize_hook: Option<HWINEVENTHOOK>,
    show_hide_hook: Option<HWINEVENTHOOK>,
    location_hook: Option<HWINEVENTHOOK>,
}

impl Default for PauseMonitor {
    fn default() -> Self {
        Self::new()
    }
}

fn post_eval_coalesced(force: bool) {
    let raw = HOOK_CONTROLLER_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    if !force && PAUSE_EVAL_PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    PAUSE_EVAL_PENDING.store(true, Ordering::Release);
    unsafe {
        let _ = PostMessageW(
            HWND(raw as *mut c_void),
            WM_PAUSE_EVAL_REQUEST,
            WPARAM(if force { 1 } else { 0 }),
            LPARAM(0),
        );
    }
}

fn mono_ms() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    match event {
        EVENT_SYSTEM_FOREGROUND
        | EVENT_SYSTEM_MINIMIZESTART
        | EVENT_SYSTEM_MINIMIZEEND
        | EVENT_SYSTEM_MOVESIZEEND => {
            post_eval_coalesced(true);
        }
        EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE => {
            if id_object == OBJID_WINDOW.0 && id_child == CHILDID_SELF as i32 {
                post_eval_coalesced(false);
            }
        }
        EVENT_OBJECT_LOCATIONCHANGE => {
            if id_object == OBJID_WINDOW.0 && id_child == CHILDID_SELF as i32 {
                let now = mono_ms();
                let prev = LAST_LOCATION_POST_MS.load(Ordering::Relaxed);
                if now.saturating_sub(prev) >= 60 {
                    LAST_LOCATION_POST_MS.store(now, Ordering::Relaxed);
                    post_eval_coalesced(false);
                }
            }
        }
        _ => {}
    }
}

fn get_window_rect_precise(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            return Some(r);
        }
        if GetWindowRect(hwnd, &mut r).is_ok() {
            return Some(r);
        }
    }
    None
}

fn is_excluded_window(hwnd: HWND, current_pid: u32) -> (bool, String, bool) {
    unsafe {
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return (true, String::new(), false);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == current_pid {
            return (true, String::new(), false);
        }

        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 {
            return (true, String::new(), false);
        }
        if (ex & WS_EX_LAYERED.0) != 0 {
            let mut alpha = 255u8;
            let mut flags = windows::Win32::UI::WindowsAndMessaging::LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
            if GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), Some(&mut flags)).is_ok() {
                if (flags.0 & LWA_ALPHA.0) != 0 && alpha == 0 {
                    return (true, String::new(), false);
                }
            }
        }

        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return (true, String::new(), false);
        }

        let mut cls_buf = [0u16; 128];
        let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
        if cls_len == 0 {
            return (true, String::new(), false);
        }
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
        if cls.starts_with("Drop")
            || matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "NotifyIconOverflowWindow"
                    | "TaskListThumbnailWnd"
                    | "MultitaskingViewFrame"
                    | "ForegroundStaging"
                    | "DummyDWMListenerWindow"
                    | "EdgeUiInputTopWndClass"
                    | "Windows.UI.Core.CoreWindow"
            )
        {
            return (true, String::new(), false);
        }

        let mut title_buf = [0u16; 128];
        let t_len = GetWindowTextW(hwnd, &mut title_buf) as usize;
        let title = if t_len > 0 {
            String::from_utf16_lossy(&title_buf[..t_len])
        } else {
            cls
        };
        let is_drop_studio = title == "Drop" || title.starts_with("Drop Studio");
        (false, title, is_drop_studio)
    }
}

struct EvalScanCtx<'a> {
    monitors: &'a [MonitorDesc],
    mode: AutoPauseMode,
    current_pid: u32,
    fg_hwnd: HWND,
    studio_grace_active: bool,
    occluded_ids: HashSet<String>,
    primary_fullscreen_strict: bool,
    primary_top_bezel_covered: bool,
    primary_reason: Option<String>,
}

fn rect_intersects(a: &RECT, b: &RECT) -> bool {
    a.right > b.left && a.left < b.right && a.bottom > b.top && a.top < b.bottom
}

fn rect_covers_monitor(r: &RECT, m: &RECT) -> bool {
    const TOL: i32 = 10;
    r.left <= m.left + TOL
        && r.top <= m.top + TOL
        && r.right >= m.right - TOL
        && r.bottom >= m.bottom - TOL
}

unsafe extern "system" fn occlusion_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EvalScanCtx<'_>);
    let (excluded, _title, is_drop_studio) = is_excluded_window(hwnd, ctx.current_pid);
    if excluded {
        return BOOL(1);
    }

    let Some(r) = get_window_rect_precise(hwnd) else {
        return BOOL(1);
    };
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if w <= 120 || h <= 120 {
        return BOOL(1);
    }

    let zoomed = IsZoomed(hwnd).as_bool();

    // Check top-bezel overlap on primary monitor for Smart Dodge
    if hwnd == ctx.fg_hwnd || zoomed {
        if let Some(prim) = ctx
            .monitors
            .iter()
            .find(|m| m.info.is_primary)
            .or_else(|| ctx.monitors.first())
        {
            let mrect = &prim.info;
            let mon_cx = mrect.x + (mrect.width as i32) / 2;
            let overlaps_center_band =
                r.right > mon_cx - 160 && r.left < mon_cx + 160 && r.bottom > mrect.y + 4;
            if overlaps_center_band && r.top <= mrect.y + 48 {
                ctx.primary_top_bezel_covered = true;
            }
        }
    }

    for mon in ctx.monitors {
        let mr = RECT {
            left: mon.info.x,
            top: mon.info.y,
            right: mon.info.x + mon.info.width as i32,
            bottom: mon.info.y + mon.info.height as i32,
        };
        if !rect_intersects(&r, &mr) {
            continue;
        }
        let covers = rect_covers_monitor(&r, &mr);
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;
        // Maximized windows with a titlebar (e.g. Chrome/VS Code when taskbar auto-hide is ON)
        // cover the full monitor rect but are NOT exclusive/F11 fullscreen games or videos.
        let true_fullscreen = covers && !(zoomed && has_caption);
        if mon.info.is_primary && true_fullscreen {
            ctx.primary_fullscreen_strict = true;
        }

        // Studio Apply/Play 3s preview grace for non-maximized Drop Studio
        if ctx.studio_grace_active && is_drop_studio && !zoomed && !covers {
            continue;
        }

        let inter_w = (r.right.min(mr.right) - r.left.max(mr.left)).max(0);
        let inter_h = (r.bottom.min(mr.bottom) - r.top.max(mr.top)).max(0);
        if inter_w <= 120 || inter_h <= 120 {
            continue;
        }

        let trigger = match ctx.mode {
            AutoPauseMode::FullscreenOnly => covers,
            AutoPauseMode::MaximizedOrFullscreen => covers || zoomed,
            AutoPauseMode::AnyWindow => true,
        };
        if trigger {
            ctx.occluded_ids.insert(mon.info.id.clone());
            if mon.info.is_primary || ctx.monitors.len() == 1 {
                let kind = if covers {
                    "fullscreen"
                } else if zoomed {
                    "maximized"
                } else {
                    "window_open"
                };
                if ctx.primary_reason.is_none()
                    || kind == "fullscreen"
                    || (kind == "maximized" && ctx.primary_reason.as_deref() == Some("window_open"))
                {
                    ctx.primary_reason = Some(kind.to_string());
                }
            }
        }
    }

    BOOL(1)
}

impl PauseMonitor {
    pub fn new() -> Self {
        Self {
            controller_hwnd: HWND::default(),
            flags: pause_flags::NONE,
            pause_on_fullscreen: true,
            auto_pause_mode: AutoPauseMode::AnyWindow,
            pause_on_battery: true,
            occluded_monitors: HashSet::new(),
            occluded_hmonitors: HashSet::new(),
            primary_occluded: false,
            primary_fullscreen_strict: false,
            primary_top_bezel_covered: false,
            primary_any_app_active: false,
            occlusion_reason: "none".to_string(),
            apply_grace_until: None,
            foreground_hook: None,
            minimize_hook: None,
            movesize_hook: None,
            show_hide_hook: None,
            location_hook: None,
        }
    }

    pub fn initialize(
        &mut self,
        controller_hwnd: HWND,
        pause_on_fullscreen: bool,
        auto_pause_mode: &str,
        pause_on_battery: bool,
        monitors: &[MonitorDesc],
    ) {
        self.controller_hwnd = controller_hwnd;
        self.pause_on_fullscreen = pause_on_fullscreen;
        self.auto_pause_mode = AutoPauseMode::from_str(auto_pause_mode);
        self.pause_on_battery = pause_on_battery;
        HOOK_CONTROLLER_HWND.store(controller_hwnd.0 as isize, Ordering::SeqCst);

        unsafe {
            self.foreground_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
            .into();
            self.minimize_hook = SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
            .into();
            self.movesize_hook = SetWinEventHook(
                EVENT_SYSTEM_MOVESIZEEND,
                EVENT_SYSTEM_MOVESIZEEND,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
            .into();
            self.show_hide_hook = SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_HIDE,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
            .into();
            self.location_hook = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
            .into();
        }

        let _ = self.evaluate_all(monitors);
        log_info(&format!(
            "PauseMonitor initialized: mode={} flags={}",
            self.auto_pause_mode.as_str(),
            self.flags
        ));
    }

    pub fn shutdown(&mut self) {
        HOOK_CONTROLLER_HWND.store(0, Ordering::SeqCst);
        unsafe {
            for hook in [
                self.foreground_hook.take(),
                self.minimize_hook.take(),
                self.movesize_hook.take(),
                self.show_hide_hook.take(),
                self.location_hook.take(),
            ]
            .into_iter()
            .flatten()
            {
                if !hook.is_invalid() {
                    let _ = UnhookWinEvent(hook);
                }
            }
        }
    }

    pub fn set_manual_paused(&mut self, paused: bool) {
        if paused {
            self.flags |= pause_flags::MANUAL;
        } else {
            self.flags &= !pause_flags::MANUAL;
        }
    }

    pub fn is_manual_paused(&self) -> bool {
        (self.flags & pause_flags::MANUAL) != 0
    }

    pub fn set_pause_on_fullscreen(&mut self, enabled: bool, monitors: &[MonitorDesc]) {
        self.pause_on_fullscreen = enabled;
        let _ = self.evaluate_occlusion(monitors);
    }

    pub fn set_auto_pause_mode(&mut self, mode: &str, monitors: &[MonitorDesc]) -> bool {
        self.auto_pause_mode = AutoPauseMode::from_str(mode);
        self.evaluate_occlusion(monitors)
    }

    pub fn auto_pause_mode(&self) -> &'static str {
        self.auto_pause_mode.as_str()
    }

    pub fn is_pause_on_fullscreen(&self) -> bool {
        self.pause_on_fullscreen
    }

    pub fn set_pause_on_battery(&mut self, enabled: bool) {
        self.pause_on_battery = enabled;
        let _ = self.evaluate_battery();
    }

    pub fn is_pause_on_battery(&self) -> bool {
        self.pause_on_battery
    }

    pub fn grant_preview_grace(&mut self, monitors: &[MonitorDesc]) {
        self.apply_grace_until = Some(Instant::now() + Duration::from_secs(3));
        let _ = self.evaluate_occlusion(monitors);
    }

    pub fn on_foreground_changed_check_grace(&mut self) {
        if let Some(until) = self.apply_grace_until {
            if Instant::now() >= until {
                self.apply_grace_until = None;
                return;
            }
            unsafe {
                let fg = GetForegroundWindow();
                let current_pid = GetCurrentProcessId();
                let (_, _, is_drop_studio) = is_excluded_window(fg, current_pid);
                if !is_drop_studio {
                    // User switched away from Drop Studio: end 3s preview grace immediately.
                    self.apply_grace_until = None;
                }
            }
        }
    }

    pub fn is_paused(&self) -> bool {
        self.flags != pause_flags::NONE
    }

    pub fn is_monitor_paused(&self, hmonitor: isize, mode: MonitorMode) -> bool {
        let non_occ = self.flags & !pause_flags::FULLSCREEN_OR_MAX;
        if non_occ != 0 {
            return true;
        }
        if !self.pause_on_fullscreen {
            return false;
        }
        match mode {
            MonitorMode::PerMonitor => {
                if hmonitor == 0 {
                    self.primary_occluded
                } else {
                    self.occluded_hmonitors.contains(&hmonitor)
                }
            }
            _ => self.primary_occluded || (self.flags & pause_flags::FULLSCREEN_OR_MAX) != 0,
        }
    }

    #[allow(dead_code)]
    pub fn is_paused_for_monitor(&self, monitor_id: &str) -> bool {
        let non_occ = self.flags & !pause_flags::FULLSCREEN_OR_MAX;
        if non_occ != 0 {
            return true;
        }
        self.pause_on_fullscreen && self.occluded_monitors.contains(monitor_id)
    }

    pub fn is_primary_occluded(&self) -> bool {
        self.primary_occluded
    }

    pub fn occluded_monitors(&self) -> &HashSet<String> {
        &self.occluded_monitors
    }

    pub fn is_primary_fullscreen(&self) -> bool {
        self.primary_fullscreen_strict
    }

    pub fn is_primary_top_bezel_covered(&self) -> bool {
        self.primary_top_bezel_covered
    }

    pub fn is_primary_any_app_active(&self) -> bool {
        self.primary_any_app_active
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    pub fn pause_reason(&self) -> &str {
        if (self.flags & pause_flags::SESSION_LOCKED) != 0 {
            "session_locked"
        } else if (self.flags & pause_flags::MANUAL) != 0 {
            "manual"
        } else if (self.flags & pause_flags::BATTERY) != 0 {
            "battery"
        } else if (self.flags & pause_flags::FULLSCREEN_OR_MAX) != 0 {
            &self.occlusion_reason
        } else {
            "none"
        }
    }

    pub fn evaluate_occlusion(&mut self, monitors: &[MonitorDesc]) -> bool {
        PAUSE_EVAL_PENDING.store(false, Ordering::Release);
        let prev_flags = self.flags;
        let prev_primary = self.primary_occluded;
        let prev_fs = self.primary_fullscreen_strict;
        let prev_bezel = self.primary_top_bezel_covered;
        let prev_any_app = self.primary_any_app_active;
        let prev_set = self.occluded_monitors.clone();
        let prev_reason = self.occlusion_reason.clone();

        if let Some(until) = self.apply_grace_until {
            if Instant::now() >= until {
                self.apply_grace_until = None;
            }
        }
        let grace_active = self.apply_grace_until.is_some();

        let current_pid = unsafe { GetCurrentProcessId() };
        let fg_hwnd = unsafe { GetForegroundWindow() };
        let mut ctx = EvalScanCtx {
            monitors,
            mode: self.auto_pause_mode,
            current_pid,
            fg_hwnd,
            studio_grace_active: grace_active,
            occluded_ids: HashSet::new(),
            primary_fullscreen_strict: false,
            primary_top_bezel_covered: false,
            primary_reason: None,
        };

        unsafe {
            let _ = EnumWindows(
                Some(occlusion_enum_proc),
                LPARAM(&mut ctx as *mut EvalScanCtx<'_> as isize),
            );
        }

        self.primary_fullscreen_strict = ctx.primary_fullscreen_strict;
        self.primary_top_bezel_covered = ctx.primary_top_bezel_covered;
        // True when the foreground window on the primary monitor is any normal visible app
        // (excluding Drop, Progman, WorkerW, Shell_TrayWnd, taskbar flyouts, etc.).
        self.primary_any_app_active = {
            let (excluded, _, _) = is_excluded_window(fg_hwnd, current_pid);
            if excluded {
                false
            } else if let Some(r) = get_window_rect_precise(fg_hwnd) {
                let w = r.right - r.left;
                let h = r.bottom - r.top;
                if w <= 120 || h <= 120 {
                    false
                } else if let Some(prim) = monitors
                    .iter()
                    .find(|m| m.info.is_primary)
                    .or_else(|| monitors.first())
                {
                    let mr = RECT {
                        left: prim.info.x,
                        top: prim.info.y,
                        right: prim.info.x + prim.info.width as i32,
                        bottom: prim.info.y + prim.info.height as i32,
                    };
                    rect_intersects(&r, &mr)
                } else {
                    true
                }
            } else {
                false
            }
        };

        if !self.pause_on_fullscreen {
            self.occluded_monitors.clear();
            self.occluded_hmonitors.clear();
            self.primary_occluded = false;
            self.occlusion_reason = "none".to_string();
            self.flags &= !pause_flags::FULLSCREEN_OR_MAX;
        } else {
            self.occluded_monitors = ctx.occluded_ids;
            self.occluded_hmonitors = monitors
                .iter()
                .filter(|m| self.occluded_monitors.contains(&m.info.id))
                .map(|m| m.hmonitor)
                .collect();
            let primary_id = monitors
                .iter()
                .find(|m| m.info.is_primary)
                .or_else(|| monitors.first())
                .map(|m| m.info.id.as_str())
                .unwrap_or("");
            self.primary_occluded = if !primary_id.is_empty() {
                self.occluded_monitors.contains(primary_id)
            } else {
                !self.occluded_monitors.is_empty()
            };

            if !self.occluded_monitors.is_empty() {
                self.flags |= pause_flags::FULLSCREEN_OR_MAX;
                self.occlusion_reason = ctx
                    .primary_reason
                    .unwrap_or_else(|| "window_open".to_string());
            } else {
                self.flags &= !pause_flags::FULLSCREEN_OR_MAX;
                self.occlusion_reason = "none".to_string();
            }
        }

        self.flags != prev_flags
            || self.primary_occluded != prev_primary
            || self.primary_fullscreen_strict != prev_fs
            || self.primary_top_bezel_covered != prev_bezel
            || self.primary_any_app_active != prev_any_app
            || self.occluded_monitors != prev_set
            || self.occlusion_reason != prev_reason
    }

    pub fn evaluate_battery(&mut self) -> bool {
        let prev = self.flags;
        let on_battery = if self.pause_on_battery {
            unsafe {
                let mut sps = SYSTEM_POWER_STATUS::default();
                GetSystemPowerStatus(&mut sps).is_ok() && sps.ACLineStatus == 0
            }
        } else {
            false
        };
        if on_battery {
            self.flags |= pause_flags::BATTERY;
        } else {
            self.flags &= !pause_flags::BATTERY;
        }
        self.flags != prev
    }

    pub fn evaluate_all(&mut self, monitors: &[MonitorDesc]) -> bool {
        let a = self.evaluate_occlusion(monitors);
        let b = self.evaluate_battery();
        a || b
    }

    pub fn on_session_change(&mut self, wparam: WPARAM, _monitors: &[MonitorDesc]) -> bool {
        let prev = self.flags;
        match wparam.0 as u32 {
            WTS_SESSION_LOCK => self.flags |= pause_flags::SESSION_LOCKED,
            WTS_SESSION_UNLOCK => self.flags &= !pause_flags::SESSION_LOCKED,
            _ => {}
        }
        self.flags != prev
    }

    pub fn on_power_broadcast(&mut self, wparam: WPARAM, _monitors: &[MonitorDesc]) -> bool {
        if wparam.0 as u32 == PBT_APMPOWERSTATUSCHANGE {
            return self.evaluate_battery();
        }
        false
    }
}
