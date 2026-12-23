use crate::data_providers::DataProviders;
use crate::desktop_host::MonitorDesc;
use crate::gif_player::GifFrame;
use crate::island_icons::{draw_bgra_thumb_rounded, DecodedThumb};
use crate::logging::{log_info, log_warn};
use drop_shared::{PinnedApp, TaskbarConfig};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    BOOL, CloseHandle, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHGetFileInfoW, ShellExecuteW, ABM_REMOVE, APPBARDATA, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, EnumWindows, FindWindowW, GetClassLongPtrW,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, RegisterClassExW,
    SendMessageTimeoutW, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu, UnregisterClassW,
    UpdateLayeredWindow, ASFW_ANY, CREATESTRUCTW, GET_CLASS_LONG_INDEX, GWL_EXSTYLE, GWLP_USERDATA,
    GW_OWNER, HICON, HWND_TOPMOST, IDC_HAND, LWA_ALPHA, MF_STRING, SMTO_ABORTIFHUNG, SWP_NOACTIVATE,
    SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SW_SHOWNOACTIVATE, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, ULW_ALPHA, WM_APP, WM_CLOSE, WM_GETICON, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCCREATE, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub const WM_TASKBAR_ACTION: u32 = WM_APP + 220;
pub const WM_TASKBAR_REFRESH: u32 = WM_APP + 221;
pub const WM_TASKBAR_RCLICK: u32 = WM_APP + 223;
pub const WM_TASKBAR_ANIM: u32 = WM_APP + 224;
pub const WM_TASKBAR_PREVIEW: u32 = WM_APP + 227;
pub const WM_TASKBAR_PREVIEW_HIDE: u32 = WM_APP + 228;
pub const TASKBAR_REFRESH_TIMER_ID: usize = 3030;
const TIMER_DOCK_ANIM: usize = 3031;
const TIMER_HOVER_PREVIEW: usize = 3032;
const TIMER_AUTO_HIDE: usize = 3033;

const WM_MOUSELEAVE: u32 = 0x02A3;
const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_OBJECT_CREATE: u32 = 0x8000;
const EVENT_OBJECT_DESTROY: u32 = 0x8001;
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
const ABM_NEW: u32 = 0;
const ABM_QUERYPOS: u32 = 2;
const ABM_SETPOS: u32 = 3;
const ABE_LEFT: u32 = 0;
const ABE_RIGHT: u32 = 2;
const ABE_BOTTOM: u32 = 3;

const TASKBAR_CLASS: PCWSTR = w!("DropTaskbarDockWindow");
const TRIGGER_CLASS: PCWSTR = w!("DropTaskbarEdgeTrigger");

static ACTIVE_APPBARS: OnceLock<Mutex<Vec<isize>>> = OnceLock::new();
static TASKBAR_CONTROLLER_HWND: OnceLock<Mutex<isize>> = OnceLock::new();

fn appbars_lock() -> &'static Mutex<Vec<isize>> {
    ACTIVE_APPBARS.get_or_init(|| Mutex::new(Vec::new()))
}

fn controller_lock() -> &'static Mutex<isize> {
    TASKBAR_CONTROLLER_HWND.get_or_init(|| Mutex::new(0))
}

/// Fail-safe recovery called on disable, exit, emergency hotkey (Ctrl+Alt+Shift+T),
/// Rust panic hook, and SEH unhandled exception filter.
pub fn restore_native_windows_taskbar() {
    unsafe {
        if let Ok(mut bars) = appbars_lock().lock() {
            for raw in bars.drain(..) {
                if raw != 0 {
                    let mut abd = APPBARDATA {
                        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                        hWnd: HWND(raw as *mut c_void),
                        ..Default::default()
                    };
                    let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
                }
            }
        }

        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.0.is_null() {
                let _ = ShowWindow(primary, SW_SHOW);
            }
        }

        unsafe extern "system" fn show_secondary_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
            let mut cls = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut cls) as usize;
            if len > 0 {
                let name = String::from_utf16_lossy(&cls[..len]);
                if name == "Shell_SecondaryTrayWnd" {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(show_secondary_proc), LPARAM(0));
    }
}

fn set_native_taskbar_visible(visible: bool) {
    if visible {
        restore_native_windows_taskbar();
        return;
    }
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.0.is_null() {
                let _ = ShowWindow(primary, SW_HIDE);
            }
        }
        unsafe extern "system" fn hide_secondary_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
            let mut cls = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut cls) as usize;
            if len > 0 {
                let name = String::from_utf16_lossy(&cls[..len]);
                if name == "Shell_SecondaryTrayWnd" {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(hide_secondary_proc), LPARAM(0));
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskbarAppItem {
    pub key: String,
    pub name: String,
    pub exe_path: String,
    pub args: String,
    pub pinned: bool,
    pub running: bool,
    pub active: bool,
    pub hwnd: isize,
}

#[derive(Debug, Clone)]
pub enum TaskbarAction {
    ToggleStartMenu(RECT),
    OpenStudio,
    RestoreNativeTaskbar,
    PinApp(PinnedApp),
    UnpinApp(String),
    LiquidMinimize(isize, RECT),
}

#[derive(Debug, Clone)]
struct CachedIcon {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

#[derive(Debug, Clone)]
enum DockHit {
    StartButton(D2D_RECT_F),
    AppSlot(usize, D2D_RECT_F),
}

struct DockWndUserData {
    controller_hwnd: HWND,
    trigger_hwnd: HWND,
    horizontal: bool,
    magnification: bool,
    window_previews: bool,
    auto_hide_idle: bool,
    auto_hidden: bool,
    hover_pos: Option<(f32, f32)>,
    hover_slot: Option<usize>,
    hover_blend: f32,
    animating: bool,
    tracking_mouse: bool,
    win_w: i32,
    win_h: i32,
    hits: Vec<DockHit>,
}

struct DockWindow {
    hwnd: HWND,
    trigger_hwnd: HWND,
    is_appbar: bool,
    user_data_ptr: *mut DockWndUserData,
    backdrop: crate::glass_material::BackdropCache,
    wda_excluded: bool,
}

struct TriggerUserData {
    dock_hwnd: HWND,
}

pub struct TaskbarManager {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    class_registered: bool,
    config: TaskbarConfig,
    fullscreen_hidden: bool,
    d2d: Option<ID2D1Factory>,
    wic: Option<IWICImagingFactory>,
    dwrite: Option<IDWriteFactory>,

    docks: Vec<DockWindow>,
    monitors: Vec<MonitorDesc>,
    apps: Vec<TaskbarAppItem>,
    icon_cache: HashMap<String, CachedIcon>,
    pending_actions: Vec<TaskbarAction>,

    fg_hook: Option<HWINEVENTHOOK>,
    obj_hook: Option<HWINEVENTHOOK>,
}

impl TaskbarManager {
    pub fn new(config: TaskbarConfig) -> Self {
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            class_registered: false,
            config,
            fullscreen_hidden: false,
            d2d: None,
            wic: None,
            dwrite: None,
            docks: Vec::new(),
            monitors: Vec::new(),
            apps: Vec::new(),
            icon_cache: HashMap::new(),
            pending_actions: Vec::new(),
            fg_hook: None,
            obj_hook: None,
        }
    }

    pub fn initialize(
        &mut self,
        instance: HINSTANCE,
        controller_hwnd: HWND,
        d2d: Option<ID2D1Factory>,
        wic: Option<IWICImagingFactory>,
        dwrite: Option<IDWriteFactory>,
        monitors: Vec<MonitorDesc>,
    ) {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
        self.d2d = d2d;
        self.wic = wic;
        self.dwrite = dwrite;
        self.monitors = monitors;
        if let Ok(mut c) = controller_lock().lock() {
            *c = controller_hwnd.0 as isize;
        }
        // Phase E default is taskbar.enabled = false (0 windows, 0 hooks)
        if self.config.enabled {
            self.rebuild_docks();
        }
    }

    pub fn config(&self) -> TaskbarConfig {
        self.config.clone()
    }

    pub fn window_count(&self) -> usize {
        self.docks.len()
    }

    pub fn apps(&self) -> &[TaskbarAppItem] {
        &self.apps
    }

    pub fn subscribed_providers(&self) -> Vec<String> {
        if !self.config.enabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        for w in self.config.widgets.iter().take(3) {
            match w.as_str() {
                "clock" => out.push("clock".to_string()),
                "vitals" => out.push("system".to_string()),
                "media" => out.push("media".to_string()),
                "battery" => out.push("battery".to_string()),
                "weather" => out.push("weather".to_string()),
                "gif" => out.push("gif".to_string()),
                "social" => out.push("social".to_string()),
                _ => {}
            }
        }
        out
    }

    pub fn apply_config(
        &mut self,
        mut cfg: TaskbarConfig,
        monitors: Vec<MonitorDesc>,
        providers: &DataProviders,
    ) {
        if cfg.widgets.len() > 3 {
            cfg.widgets.truncate(3);
        }
        self.config = cfg;
        self.monitors = monitors;

        if !self.config.enabled {
            self.teardown_docks();
            restore_native_windows_taskbar();
            return;
        }

        self.rebuild_docks();
        self.refresh_apps(providers);
    }

    pub fn update_monitors(&mut self, monitors: Vec<MonitorDesc>, providers: &DataProviders) {
        self.monitors = monitors;
        if self.config.enabled {
            self.rebuild_docks();
            self.refresh_apps(providers);
        }
    }

    pub fn set_fullscreen_hidden(&mut self, occluded: bool, providers: &DataProviders) {
        let should_hide = self.config.enabled && self.config.auto_hide_fullscreen && occluded;
        if self.fullscreen_hidden != should_hide {
            self.fullscreen_hidden = should_hide;
            if self.config.enabled {
                for d in &self.docks {
                    unsafe {
                        let _ = ShowWindow(
                            d.hwnd,
                            if should_hide { SW_HIDE } else { SW_SHOWNOACTIVATE },
                        );
                    }
                }
                if !should_hide {
                    self.render_all(providers);
                }
            }
        }
    }

    pub fn pin_app(&mut self, app: PinnedApp, providers: &DataProviders) {
        let norm_exe = app.exe_path.trim().to_ascii_lowercase();
        if norm_exe.is_empty() {
            return;
        }
        if !self
            .config
            .pinned_apps
            .iter()
            .any(|p| p.exe_path.trim().to_ascii_lowercase() == norm_exe)
        {
            self.config.pinned_apps.push(app);
            if self.config.enabled {
                self.refresh_apps(providers);
            }
        }
    }

    pub fn unpin_app(&mut self, exe_or_name: &str, providers: &DataProviders) -> bool {
        let needle = exe_or_name.trim().to_ascii_lowercase();
        let before = self.config.pinned_apps.len();
        self.config.pinned_apps.retain(|p| {
            p.exe_path.trim().to_ascii_lowercase() != needle
                && p.name.trim().to_ascii_lowercase() != needle
        });
        let changed = self.config.pinned_apps.len() != before;
        if changed && self.config.enabled {
            self.refresh_apps(providers);
        }
        changed
    }

    pub fn restore_native(&mut self, providers: &DataProviders) {
        self.config.hide_native_taskbar = false;
        restore_native_windows_taskbar();
        crate::translucent_tb::restore_native_tb_appearance();
        if self.config.enabled {
            self.rebuild_docks();
            self.refresh_apps(providers);
        }
    }

    pub fn drain_actions(&mut self) -> Vec<TaskbarAction> {
        std::mem::take(&mut self.pending_actions)
    }

    pub fn refresh_apps(&mut self, providers: &DataProviders) {
        if !self.config.enabled {
            return;
        }
        let running = enumerate_user_windows();
        let fg_hwnd = unsafe { GetForegroundWindow() }.0 as isize;

        let mut list: Vec<TaskbarAppItem> = Vec::new();
        let mut matched_running: HashSet<usize> = HashSet::new();

        let pinned_apps = self.config.pinned_apps.clone();
        for pinned in &pinned_apps {
            let p_low = pinned.exe_path.to_ascii_lowercase();
            let mut found_idx = None;
            for (idx, rw) in running.iter().enumerate() {
                if rw.exe_path.to_ascii_lowercase() == p_low && !matched_running.contains(&idx) {
                    found_idx = Some(idx);
                    break;
                }
            }
            if let Some(idx) = found_idx {
                matched_running.insert(idx);
                let rw = &running[idx];
                self.ensure_icon_cached(&rw.exe_path, rw.hwnd);
                list.push(TaskbarAppItem {
                    key: p_low,
                    name: if pinned.name.is_empty() {
                        rw.title.clone()
                    } else {
                        pinned.name.clone()
                    },
                    exe_path: rw.exe_path.clone(),
                    args: pinned.args.clone(),
                    pinned: true,
                    running: true,
                    active: rw.hwnd == fg_hwnd,
                    hwnd: rw.hwnd,
                });
            } else {
                self.ensure_icon_cached(&pinned.exe_path, 0);
                list.push(TaskbarAppItem {
                    key: p_low,
                    name: pinned.name.clone(),
                    exe_path: pinned.exe_path.clone(),
                    args: pinned.args.clone(),
                    pinned: true,
                    running: false,
                    active: false,
                    hwnd: 0,
                });
            }
        }

        for (idx, rw) in running.iter().enumerate() {
            if matched_running.contains(&idx) {
                continue;
            }
            let exe_low = rw.exe_path.to_ascii_lowercase();
            self.ensure_icon_cached(&rw.exe_path, rw.hwnd);
            list.push(TaskbarAppItem {
                key: format!("{}:{}", exe_low, rw.hwnd),
                name: rw.title.clone(),
                exe_path: rw.exe_path.clone(),
                args: String::new(),
                pinned: false,
                running: true,
                active: rw.hwnd == fg_hwnd,
                hwnd: rw.hwnd,
            });
        }

        self.apps = list;
        self.render_all(providers);
    }

    pub fn render_all(&mut self, providers: &DataProviders) {
        self.render_all_with_gif(providers, None);
    }

    pub fn render_all_with_gif(&mut self, providers: &DataProviders, gif_frame: Option<&GifFrame>) {
        if !self.config.enabled || self.fullscreen_hidden {
            return;
        }
        let (Some(d2d), Some(wic), Some(dwrite)) =
            (self.d2d.as_ref(), self.wic.as_ref(), self.dwrite.as_ref())
        else {
            return;
        };

        for idx in 0..self.docks.len() {
            render_dock(
                d2d,
                wic,
                dwrite,
                &mut self.docks[idx],
                &self.config,
                &self.apps,
                &self.icon_cache,
                providers,
                gif_frame,
            );
        }
    }

    pub fn has_gif_slot(&self) -> bool {
        self.config.enabled && self.config.widgets.iter().take(3).any(|w| w == "gif")
    }

    pub fn hover_preview_info(&self, dock_hwnd_raw: isize) -> Option<(isize, String, i32, i32, RECT)> {
        if !self.config.enabled || !self.config.window_previews {
            return None;
        }
        let dock = self.docks.iter().find(|d| d.hwnd.0 as isize == dock_hwnd_raw)?;
        let ud = unsafe { &*dock.user_data_ptr };
        let slot_idx = ud.hover_slot?;
        let app = self.apps.get(slot_idx)?;
        if !app.running || app.hwnd == 0 {
            return None;
        }
        let hit_r = ud.hits.iter().find_map(|h| match h {
            DockHit::AppSlot(i, r) if *i == slot_idx => Some(*r),
            _ => None,
        })?;
        let mut win_rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(dock.hwnd, &mut win_rc);
        }
        let cx = win_rc.left + ((hit_r.left + hit_r.right) * 0.5).round() as i32;
        let top = win_rc.top;
        let mon = self
            .monitors
            .iter()
            .find(|m| {
                cx >= m.info.x
                    && cx < m.info.x + m.info.width as i32
                    && top >= m.info.y
                    && top <= m.info.y + m.info.height as i32
            })
            .or_else(|| self.monitors.iter().find(|m| m.info.is_primary))
            .map(|m| RECT {
                left: m.info.x,
                top: m.info.y,
                right: m.info.x + m.info.width as i32,
                bottom: m.info.y + m.info.height as i32,
            })
            .unwrap_or(RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            });
        Some((app.hwnd, app.name.clone(), cx, top, mon))
    }

    pub fn icon_rect_for_hwnd(&self, target_hwnd: isize) -> RECT {
        if let Some(idx) = self.apps.iter().position(|a| a.hwnd == target_hwnd) {
            for dock in &self.docks {
                let ud = unsafe { &*dock.user_data_ptr };
                if let Some(r) = ud.hits.iter().find_map(|h| match h {
                    DockHit::AppSlot(i, r) if *i == idx => Some(*r),
                    _ => None,
                }) {
                    let mut win_rc = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(dock.hwnd, &mut win_rc);
                    }
                    return RECT {
                        left: win_rc.left + r.left as i32,
                        top: win_rc.top + r.top as i32,
                        right: win_rc.left + r.right as i32,
                        bottom: win_rc.top + r.bottom as i32,
                    };
                }
            }
        }
        if let Some(dock) = self.docks.first() {
            let mut win_rc = RECT::default();
            unsafe {
                let _ = GetWindowRect(dock.hwnd, &mut win_rc);
            }
            let cx = (win_rc.left + win_rc.right) / 2;
            let cy = (win_rc.top + win_rc.bottom) / 2;
            return RECT {
                left: cx - 18,
                top: cy - 18,
                right: cx + 18,
                bottom: cy + 18,
            };
        }
        RECT {
            left: 940,
            top: 1020,
            right: 980,
            bottom: 1060,
        }
    }

    pub fn shutdown(&mut self) {
        self.teardown_docks();
        restore_native_windows_taskbar();
        crate::translucent_tb::restore_native_tb_appearance();
        if let Ok(mut c) = controller_lock().lock() {
            *c = 0;
        }
        self.controller_hwnd = HWND::default();
    }

    fn teardown_docks(&mut self) {
        unsafe {
            if let Some(h) = self.fg_hook.take() {
                let _ = UnhookWinEvent(h);
            }
            if let Some(h) = self.obj_hook.take() {
                let _ = UnhookWinEvent(h);
            }
        }
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, TASKBAR_REFRESH_TIMER_ID);
            }
        }

        for dock in self.docks.drain(..) {
            if dock.is_appbar && !dock.hwnd.0.is_null() {
                unsafe {
                    let mut abd = APPBARDATA {
                        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                        hWnd: dock.hwnd,
                        ..Default::default()
                    };
                    let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
                }
                if let Ok(mut bars) = appbars_lock().lock() {
                    let raw = dock.hwnd.0 as isize;
                    bars.retain(|&x| x != raw);
                }
            }
            if !dock.trigger_hwnd.0.is_null() {
                unsafe {
                    let _ = DestroyWindow(dock.trigger_hwnd);
                }
            }
            if !dock.hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(dock.hwnd, TIMER_DOCK_ANIM);
                    let _ = KillTimer(dock.hwnd, TIMER_HOVER_PREVIEW);
                    let _ = KillTimer(dock.hwnd, TIMER_AUTO_HIDE);
                    let _ = DestroyWindow(dock.hwnd);
                }
            }
        }

        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(TASKBAR_CLASS, self.instance);
                let _ = UnregisterClassW(TRIGGER_CLASS, self.instance);
            }
            self.class_registered = false;
        }
    }

    fn rebuild_docks(&mut self) {
        self.teardown_docks();
        if !self.config.enabled {
            return;
        }

        set_native_taskbar_visible(!self.config.hide_native_taskbar);

        if !self.class_registered {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(Self::dock_wnd_proc),
                hInstance: self.instance,
                hCursor: unsafe { LoadCursorW(None, IDC_HAND).unwrap_or_default() },
                lpszClassName: TASKBAR_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&wc) } == 0 {
                log_warn("TaskbarManager: RegisterClassExW failed");
                return;
            }
            let twc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(Self::trigger_wnd_proc),
                hInstance: self.instance,
                lpszClassName: TRIGGER_CLASS,
                ..Default::default()
            };
            let _ = unsafe { RegisterClassExW(&twc) };
            self.class_registered = true;
        }

        let target_monitors: Vec<RECT> = if self.monitors.is_empty() {
            vec![RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }]
        } else if self.config.multi_monitor {
            self.monitors
                .iter()
                .map(|m| RECT {
                    left: m.info.x,
                    top: m.info.y,
                    right: m.info.x + m.info.width as i32,
                    bottom: m.info.y + m.info.height as i32,
                })
                .collect()
        } else {
            let prim = self
                .monitors
                .iter()
                .find(|m| m.info.is_primary)
                .or_else(|| self.monitors.first())
                .map(|m| RECT {
                    left: m.info.x,
                    top: m.info.y,
                    right: m.info.x + m.info.width as i32,
                    bottom: m.info.y + m.info.height as i32,
                })
                .unwrap_or(RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                });
            vec![prim]
        };

        let horizontal = self.config.position != "left" && self.config.position != "right";
        let is_edge = self.config.layout == "edge";

        for mon_rc in target_monitors.into_iter() {
            let (x, y, w, h) = compute_dock_rect(
                mon_rc,
                &self.config.position,
                &self.config.layout,
                self.config.hide_native_taskbar,
            );

            let user_data = Box::new(DockWndUserData {
                controller_hwnd: self.controller_hwnd,
                trigger_hwnd: HWND::default(),
                horizontal,
                magnification: self.config.magnification,
                window_previews: self.config.window_previews,
                auto_hide_idle: self.config.auto_hide_idle,
                auto_hidden: false,
                hover_pos: None,
                hover_slot: None,
                hover_blend: 0.0,
                animating: false,
                tracking_mouse: false,
                win_w: w,
                win_h: h,
                hits: Vec::new(),
            });
            let data_ptr = Box::into_raw(user_data);

            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    TASKBAR_CLASS,
                    w!("DropTaskbarDock"),
                    WS_POPUP,
                    x,
                    y,
                    w,
                    h,
                    None,
                    None,
                    self.instance,
                    Some(data_ptr as *const c_void),
                )
            };

            let Ok(hwnd) = hwnd else {
                unsafe {
                    drop(Box::from_raw(data_ptr));
                }
                continue;
            };

            let mut trigger_hwnd = HWND::default();
            if self.config.auto_hide_idle {
                let (tx, ty, tw, th) = match self.config.position.as_str() {
                    "left" => (mon_rc.left, mon_rc.top, 4, mon_rc.bottom - mon_rc.top),
                    "right" => (mon_rc.right - 4, mon_rc.top, 4, mon_rc.bottom - mon_rc.top),
                    _ => (mon_rc.left, mon_rc.bottom - 4, mon_rc.right - mon_rc.left, 4),
                };
                let tdata = Box::into_raw(Box::new(TriggerUserData { dock_hwnd: hwnd }));
                if let Ok(thwnd) = unsafe {
                    CreateWindowExW(
                        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                        TRIGGER_CLASS,
                        w!("DropEdgeTrigger"),
                        WS_POPUP,
                        tx,
                        ty,
                        tw,
                        th,
                        None,
                        None,
                        self.instance,
                        Some(tdata as *const c_void),
                    )
                } {
                    unsafe {
                        let _ = SetLayeredWindowAttributes(thwnd, COLORREF(0), 1, LWA_ALPHA);
                        (*data_ptr).trigger_hwnd = thwnd;
                    }
                    trigger_hwnd = thwnd;
                } else {
                    unsafe {
                        drop(Box::from_raw(tdata));
                    }
                }
            }

            let mut is_appbar = false;
            if is_edge && self.config.hide_native_taskbar {
                let edge = match self.config.position.as_str() {
                    "left" => ABE_LEFT,
                    "right" => ABE_RIGHT,
                    _ => ABE_BOTTOM,
                };
                unsafe {
                    let mut abd = APPBARDATA {
                        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                        hWnd: hwnd,
                        uEdge: edge,
                        rc: RECT {
                            left: x,
                            top: y,
                            right: x + w,
                            bottom: y + h,
                        },
                        ..Default::default()
                    };
                    if SHAppBarMessage(ABM_NEW, &mut abd) != 0 {
                        let _ = SHAppBarMessage(ABM_QUERYPOS, &mut abd);
                        let _ = SHAppBarMessage(ABM_SETPOS, &mut abd);
                        is_appbar = true;
                        if let Ok(mut bars) = appbars_lock().lock() {
                            bars.push(hwnd.0 as isize);
                        }
                    }
                }
            }

            unsafe {
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
                if !self.fullscreen_hidden {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    if self.config.auto_hide_idle {
                        let _ = SetTimer(hwnd, TIMER_AUTO_HIDE, 1800, None);
                    }
                }
            }

            self.docks.push(DockWindow {
                hwnd,
                trigger_hwnd,
                is_appbar,
                user_data_ptr: data_ptr,
                backdrop: crate::glass_material::BackdropCache::new(),
                wda_excluded: false,
            });
        }

        // Arm event-driven window hooks (only while enabled)
        unsafe {
            let fg_h = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(taskbar_winevent_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if !fg_h.is_invalid() {
                self.fg_hook = Some(fg_h);
            }
            let obj_h = SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_DESTROY,
                None,
                Some(taskbar_winevent_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            if !obj_h.is_invalid() {
                self.obj_hook = Some(obj_h);
            }
        }

        log_info(&format!(
            "TaskbarManager: built {} dock window(s) [{} / {}]",
            self.docks.len(),
            self.config.position,
            self.config.layout
        ));
    }

    fn ensure_icon_cached(&mut self, exe_path: &str, hwnd_raw: isize) {
        let key = exe_path.to_ascii_lowercase();
        if key.is_empty() || self.icon_cache.contains_key(&key) {
            return;
        }
        let Some(ref wic) = self.wic else {
            return;
        };

        // Keep cache bounded cleanly
        if self.icon_cache.len() >= 64 {
            if let Some(k) = self.icon_cache.keys().next().cloned() {
                self.icon_cache.remove(&k);
            }
        }

        if let Some(ico) = extract_exe_or_hwnd_icon_bgra(wic, exe_path, hwnd_raw, 40) {
            self.icon_cache.insert(key, ico);
        }
    }

    pub fn handle_dock_click(&mut self, dock_hwnd_raw: isize, x: f32, y: f32, right_click: bool) {
        let Some(dock) = self
            .docks
            .iter()
            .find(|d| d.hwnd.0 as isize == dock_hwnd_raw)
        else {
            return;
        };
        let hit = unsafe {
            let ud = &*dock.user_data_ptr;
            ud.hits.iter().find(|h| {
                let r = match h {
                    DockHit::StartButton(r) => r,
                    DockHit::AppSlot(_, r) => r,
                };
                x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
            }).cloned()
        };

        let Some(hit) = hit else { return };

        match hit {
            DockHit::StartButton(local_r) => {
                if right_click {
                    self.show_context_menu(dock.hwnd, None);
                } else {
                    let mut win_rc = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(dock.hwnd, &mut win_rc);
                    }
                    let anchor = RECT {
                        left: win_rc.left + local_r.left as i32,
                        top: win_rc.top + local_r.top as i32,
                        right: win_rc.left + local_r.right as i32,
                        bottom: win_rc.top + local_r.bottom as i32,
                    };
                    self.pending_actions
                        .push(TaskbarAction::ToggleStartMenu(anchor));
                }
            }
            DockHit::AppSlot(idx, box_r) => {
                let Some(app) = self.apps.get(idx).cloned() else {
                    return;
                };
                if right_click {
                    self.show_context_menu(dock.hwnd, Some(&app));
                } else if app.running && app.hwnd != 0 {
                    unsafe {
                        let target = HWND(app.hwnd as *mut c_void);
                        let fg = GetForegroundWindow();
                        if fg == target && !IsIconic(target).as_bool() {
                            if self.config.mac_minimize {
                                let mut win_rc = RECT::default();
                                let _ = GetWindowRect(dock.hwnd, &mut win_rc);
                                let icon_rc = RECT {
                                    left: win_rc.left + box_r.left as i32,
                                    top: win_rc.top + box_r.top as i32,
                                    right: win_rc.left + box_r.right as i32,
                                    bottom: win_rc.top + box_r.bottom as i32,
                                };
                                self.pending_actions
                                    .push(TaskbarAction::LiquidMinimize(app.hwnd, icon_rc));
                            } else {
                                let _ = ShowWindow(target, SW_MINIMIZE);
                            }
                        } else {
                            let _ = AllowSetForegroundWindow(ASFW_ANY);
                            if IsIconic(target).as_bool() {
                                let _ = ShowWindow(target, SW_RESTORE);
                            }
                            let _ = SetForegroundWindow(target);
                        }
                    }
                } else if !app.exe_path.is_empty() {
                    launch_exe(&app.exe_path, &app.args);
                }
            }
        }
    }

    fn show_context_menu(&mut self, dock_hwnd: HWND, app: Option<&TaskbarAppItem>) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let cmd_pin = 101u32;
            let cmd_close = 102u32;
            let cmd_studio = 103u32;
            let cmd_restore = 104u32;

            if let Some(a) = app {
                let pin_lbl: Vec<u16> = if a.pinned { "Unpin from Dock\0" } else { "Pin to Dock\0" }
                    .encode_utf16()
                    .collect();
                let _ = AppendMenuW(menu, MF_STRING, cmd_pin as usize, PCWSTR(pin_lbl.as_ptr()));
                if a.running && a.hwnd != 0 {
                    let _ = AppendMenuW(menu, MF_STRING, cmd_close as usize, w!("Close Window"));
                }
            }
            let _ = AppendMenuW(menu, MF_STRING, cmd_studio as usize, w!("Open Drop Studio"));
            let _ = AppendMenuW(menu, MF_STRING, cmd_restore as usize, w!("Restore Windows Taskbar"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(dock_hwnd);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                dock_hwnd,
                None,
            )
            .0 as u32;
            let _ = DestroyMenu(menu);

            match chosen {
                101 => {
                    if let Some(a) = app {
                        if a.pinned {
                            self.pending_actions
                                .push(TaskbarAction::UnpinApp(a.exe_path.clone()));
                        } else {
                            self.pending_actions.push(TaskbarAction::PinApp(PinnedApp {
                                name: a.name.clone(),
                                exe_path: a.exe_path.clone(),
                                args: a.args.clone(),
                            }));
                        }
                    }
                }
                102 => {
                    if let Some(a) = app {
                        if a.hwnd != 0 {
                            let _ = PostMessageW(
                                HWND(a.hwnd as *mut c_void),
                                WM_CLOSE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
                103 => self.pending_actions.push(TaskbarAction::OpenStudio),
                104 => self.pending_actions.push(TaskbarAction::RestoreNativeTaskbar),
                _ => {}
            }
        }
    }

    pub fn on_dock_anim_step(
        &mut self,
        dock_hwnd_raw: isize,
        providers: &DataProviders,
        gif_frame: Option<&GifFrame>,
    ) {
        let Some(idx) = self
            .docks
            .iter()
            .position(|d| d.hwnd.0 as isize == dock_hwnd_raw)
        else {
            return;
        };

        let stop = unsafe {
            let ud = &mut *self.docks[idx].user_data_ptr;
            let target = if ud.hover_pos.is_some() && ud.magnification {
                1.0_f32
            } else {
                0.0_f32
            };
            let diff = target - ud.hover_blend;
            if diff.abs() < 0.03 {
                ud.hover_blend = target;
                ud.animating = false;
                true
            } else {
                ud.hover_blend += diff * 0.28;
                false
            }
        };

        if stop {
            unsafe {
                let _ = KillTimer(self.docks[idx].hwnd, TIMER_DOCK_ANIM);
            }
        }

        if let (Some(d2d), Some(wic), Some(dwrite)) =
            (self.d2d.as_ref(), self.wic.as_ref(), self.dwrite.as_ref())
        {
            render_dock(
                d2d,
                wic,
                dwrite,
                &mut self.docks[idx],
                &self.config,
                &self.apps,
                &self.icon_cache,
                providers,
                gif_frame,
            );
        }
    }

    unsafe extern "system" fn trigger_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return LRESULT(1);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TriggerUserData;
        match msg {
            WM_MOUSEMOVE => {
                if !ptr.is_null() && !(*ptr).dock_hwnd.0.is_null() {
                    let dock = (*ptr).dock_hwnd;
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = ShowWindow(dock, SW_SHOWNOACTIVATE);
                    let dock_ud = GetWindowLongPtrW(dock, GWLP_USERDATA) as *mut DockWndUserData;
                    if !dock_ud.is_null() {
                        (*dock_ud).auto_hidden = false;
                    }
                    let _ = SetTimer(dock, TIMER_AUTO_HIDE, 2200, None);
                }
                LRESULT(0)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe extern "system" fn dock_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return LRESULT(1);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DockWndUserData;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let ud = &mut *ptr;

        match msg {
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                ud.hover_pos = Some((x, y));
                if ud.auto_hide_idle {
                    let _ = KillTimer(hwnd, TIMER_AUTO_HIDE);
                }
                if !ud.tracking_mouse {
                    ud.tracking_mouse = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                if ud.window_previews {
                    let new_slot = ud.hits.iter().find_map(|h| match h {
                        DockHit::AppSlot(i, r)
                            if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom =>
                        {
                            Some(*i)
                        }
                        _ => None,
                    });
                    if new_slot != ud.hover_slot {
                        ud.hover_slot = new_slot;
                        let _ = KillTimer(hwnd, TIMER_HOVER_PREVIEW);
                        if new_slot.is_some() {
                            let _ = SetTimer(hwnd, TIMER_HOVER_PREVIEW, 220, None);
                        } else if !ud.controller_hwnd.0.is_null() {
                            let _ = PostMessageW(
                                ud.controller_hwnd,
                                WM_TASKBAR_PREVIEW_HIDE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
                if ud.magnification {
                    if !ud.animating {
                        ud.animating = true;
                        let _ = SetTimer(hwnd, TIMER_DOCK_ANIM, 16, None);
                    }
                    if !ud.controller_hwnd.0.is_null() {
                        let _ = PostMessageW(
                            ud.controller_hwnd,
                            WM_TASKBAR_ANIM,
                            WPARAM(hwnd.0 as usize),
                            LPARAM(0),
                        );
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                ud.tracking_mouse = false;
                ud.hover_pos = None;
                ud.hover_slot = None;
                let _ = KillTimer(hwnd, TIMER_HOVER_PREVIEW);
                if !ud.controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ud.controller_hwnd,
                        WM_TASKBAR_PREVIEW_HIDE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                if ud.auto_hide_idle {
                    let _ = SetTimer(hwnd, TIMER_AUTO_HIDE, 1800, None);
                }
                if ud.magnification && ud.hover_blend > 0.0 {
                    ud.animating = true;
                    let _ = SetTimer(hwnd, TIMER_DOCK_ANIM, 16, None);
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_DOCK_ANIM && !ud.controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ud.controller_hwnd,
                        WM_TASKBAR_ANIM,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(0),
                    );
                } else if wparam.0 == TIMER_HOVER_PREVIEW {
                    let _ = KillTimer(hwnd, TIMER_HOVER_PREVIEW);
                    if !ud.controller_hwnd.0.is_null() {
                        let _ = PostMessageW(
                            ud.controller_hwnd,
                            WM_TASKBAR_PREVIEW,
                            WPARAM(hwnd.0 as usize),
                            LPARAM(0),
                        );
                    }
                } else if wparam.0 == TIMER_AUTO_HIDE {
                    let _ = KillTimer(hwnd, TIMER_AUTO_HIDE);
                    if ud.auto_hide_idle && ud.hover_pos.is_none() {
                        ud.auto_hidden = true;
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        if !ud.trigger_hwnd.0.is_null() {
                            let _ = ShowWindow(ud.trigger_hwnd, SW_SHOWNOACTIVATE);
                        }
                        if !ud.controller_hwnd.0.is_null() {
                            let _ = PostMessageW(
                                ud.controller_hwnd,
                                WM_TASKBAR_PREVIEW_HIDE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = ((lparam.0 & 0xFFFF) as i16 as i32) & 0xFFFF;
                let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as i32) & 0xFFFF;
                let packed_xy = ((y << 16) | x) as isize;
                if !ud.controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ud.controller_hwnd,
                        WM_TASKBAR_ACTION,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(packed_xy),
                    );
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let x = ((lparam.0 & 0xFFFF) as i16 as i32) & 0xFFFF;
                let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as i32) & 0xFFFF;
                let packed_xy = ((y << 16) | x) as isize;
                if !ud.controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ud.controller_hwnd,
                        WM_TASKBAR_RCLICK,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(packed_xy),
                    );
                }
                LRESULT(0)
            }
            windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe extern "system" fn taskbar_winevent_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != 0 {
        return;
    }
    if let Ok(c) = controller_lock().lock() {
        let raw = *c;
        if raw != 0 {
            let ctrl = HWND(raw as *mut c_void);
            let _ = SetTimer(ctrl, TASKBAR_REFRESH_TIMER_ID, 120, None);
        }
    }
}

fn compute_dock_rect(
    mon: RECT,
    position: &str,
    layout: &str,
    hide_native: bool,
) -> (i32, i32, i32, i32) {
    let mw = (mon.right - mon.left).max(640);
    let mh = (mon.bottom - mon.top).max(480);
    let is_edge = layout == "edge";

    match position {
        "left" => {
            let w = if is_edge { 58 } else { 64 };
            if is_edge {
                (mon.left, mon.top, w, mh)
            } else {
                let h = (mh - 140).clamp(320, 760);
                (mon.left + 10, mon.top + (mh - h) / 2, w, h)
            }
        }
        "right" => {
            let w = if is_edge { 58 } else { 64 };
            if is_edge {
                (mon.right - w, mon.top, w, mh)
            } else {
                let h = (mh - 140).clamp(320, 760);
                (mon.right - w - 10, mon.top + (mh - h) / 2, w, h)
            }
        }
        _ => {
            let h = if is_edge { 52 } else { 62 };
            let bottom_offset = if is_edge {
                0
            } else if hide_native {
                10
            } else {
                56
            };
            if is_edge {
                (mon.left, mon.bottom - h - bottom_offset, mw, h)
            } else {
                let w = (mw - 120).clamp(480, 980);
                (mon.left + (mw - w) / 2, mon.bottom - h - bottom_offset, w, h)
            }
        }
    }
}

struct RunningWin {
    hwnd: isize,
    title: String,
    exe_path: String,
}

fn enumerate_user_windows() -> Vec<RunningWin> {
    struct Ctx {
        own_pid: u32,
        out: Vec<RunningWin>,
    }
    let mut ctx = Ctx {
        own_pid: unsafe { GetCurrentProcessId() },
        out: Vec::new(),
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 {
            return BOOL(1);
        }
        let has_owner = GetWindow(hwnd, GW_OWNER)
            .map(|o| !o.0.is_null())
            .unwrap_or(false);
        let is_app_win = (ex & 0x0004_0000) != 0; // WS_EX_APPWINDOW
        if has_owner && !is_app_win {
            return BOOL(1);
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
            return BOOL(1);
        }

        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.own_pid {
            return BOOL(1);
        }

        let mut t_buf = [0u16; 128];
        let t_len = GetWindowTextW(hwnd, &mut t_buf) as usize;
        if t_len == 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&t_buf[..t_len]);

        let mut cls_buf = [0u16; 64];
        let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
        ) {
            return BOOL(1);
        }

        let exe_path = query_process_path(pid).unwrap_or_default();
        if exe_path.is_empty() {
            return BOOL(1);
        }

        ctx.out.push(RunningWin {
            hwnd: hwnd.0 as isize,
            title,
            exe_path,
        });
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

pub fn list_running_windows_summary() -> Vec<(isize, String)> {
    enumerate_user_windows()
        .into_iter()
        .map(|rw| (rw.hwnd, rw.title))
        .collect()
}

unsafe fn query_process_path(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        h,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(h);
    if ok && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    } else {
        None
    }
}

fn extract_exe_or_hwnd_icon_bgra(
    wic: &IWICImagingFactory,
    exe_path: &str,
    hwnd_raw: isize,
    size: u32,
) -> Option<CachedIcon> {
    unsafe {
        let mut owned_hicon: Option<HICON> = None;
        let mut hicon = HICON::default();

        if hwnd_raw != 0 {
            let hwnd = HWND(hwnd_raw as *mut c_void);
            for icon_kind in [1usize, 2usize, 0usize] {
                let mut res = 0usize;
                if SendMessageTimeoutW(
                    hwnd,
                    WM_GETICON,
                    WPARAM(icon_kind),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    100,
                    Some(&mut res),
                )
                .0 != 0
                    && res != 0
                {
                    hicon = HICON(res as *mut c_void);
                    break;
                }
            }
            if hicon.0.is_null() {
                let cls_h = GetClassLongPtrW(hwnd, GET_CLASS_LONG_INDEX(-14));
                if cls_h != 0 {
                    hicon = HICON(cls_h as *mut c_void);
                }
            }
        }

        if hicon.0.is_null() && !exe_path.is_empty() && Path::new(exe_path).exists() {
            let path_w: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
            let mut sfi = SHFILEINFOW::default();
            if SHGetFileInfoW(
                PCWSTR(path_w.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut sfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            ) != 0
                && !sfi.hIcon.0.is_null()
            {
                hicon = sfi.hIcon;
                owned_hicon = Some(sfi.hIcon);
            }
        }

        if hicon.0.is_null() {
            return None;
        }

        let res = (|| -> Option<CachedIcon> {
            let wic_bmp = wic.CreateBitmapFromHICON(hicon).ok()?;
            let conv = wic.CreateFormatConverter().ok()?;
            conv.Initialize(
                &wic_bmp,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
            let scaler = wic.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&conv, size, size, WICBitmapInterpolationModeFant)
                .ok()?;
            let stride = size * 4;
            let mut bgra = vec![0u8; (stride * size) as usize];
            scaler.CopyPixels(std::ptr::null(), stride, &mut bgra).ok()?;
            Some(CachedIcon {
                w: size,
                h: size,
                bgra,
            })
        })();

        if let Some(ico) = owned_hicon {
            let _ = DestroyIcon(ico);
        }
        res
    }
}

pub fn launch_exe(path: &str, args: &str) {
    let p_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let a_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(p_w.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(a_w.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_dock(
    d2d: &ID2D1Factory,
    wic: &IWICImagingFactory,
    dwrite: &IDWriteFactory,
    dock: &mut DockWindow,
    cfg: &TaskbarConfig,
    apps: &[TaskbarAppItem],
    icon_cache: &HashMap<String, CachedIcon>,
    providers: &DataProviders,
    gif_frame: Option<&GifFrame>,
) {
    if dock.hwnd.0.is_null() {
        return;
    }

    unsafe {
        let ud = &mut *dock.user_data_ptr;
        let w = ud.win_w.max(64) as u32;
        let h = ud.win_h.max(40) as u32;
        let horizontal = ud.horizontal;
        let hover_pos = ud.hover_pos;
        let hover_blend = ud.hover_blend;

        let is_glass = crate::glass_material::is_glass_surface(&cfg.surface);
        crate::glass_material::sync_capture_affinity(
            dock.hwnd,
            is_glass,
            &mut dock.wda_excluded,
        );
        let mut wr = RECT::default();
        let _ = GetWindowRect(dock.hwnd, &mut wr);
        if is_glass && !ud.auto_hidden {
            let _ = dock.backdrop.maybe_capture(
                wr.left,
                wr.top,
                w as i32,
                h as i32,
                ud.animating,
                ud.hover_pos.is_some(),
            );
        } else if !is_glass {
            dock.backdrop.clear();
        }

        let Ok(wic_bmp) = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad) else {
            return;
        };
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let Ok(rt) = d2d.CreateWicBitmapRenderTarget(&wic_bmp, &rt_props) else {
            return;
        };

        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        let (bg, fg, muted, accent, border) = resolve_taskbar_colors(cfg);
        let is_edge = cfg.layout == "edge";
        let pad = if is_edge { 0.0 } else { 4.0 };
        let bw = (w as f32) - pad * 2.0;
        let bh = (h as f32) - pad * 2.0;
        let r = if is_edge { 0.0 } else { 18.0 };

        let rect_f = D2D_RECT_F {
            left: pad,
            top: pad,
            right: pad + bw,
            bottom: pad + bh,
        };
        let surf_kind = crate::glass_material::parse_surface(&cfg.surface);
        if surf_kind == crate::glass_material::SurfaceKind::Obsidian {
            let rr = D2D1_ROUNDED_RECT {
                rect: rect_f,
                radiusX: r,
                radiusY: r,
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&bg, None) {
                rt.FillRoundedRectangle(&rr, &br);
            }
            if let Some(bc) = border {
                if let Ok(sb) = rt.CreateSolidColorBrush(&bc, None) {
                    rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
                }
            }
        } else {
            crate::glass_material::draw_software_glass_surface(
                &rt,
                d2d,
                Some(&dock.backdrop),
                surf_kind,
                rect_f,
                r.max(2.0),
                wr.left + pad as i32,
                wr.top + pad as i32,
                1.0,
                bg,
                border.unwrap_or(hex_c("#FFFFFF", 0.22)),
                1.0,
            );
        }

        ud.hits.clear();

        if horizontal {
            // Left: Drop Start Button
            let start_r = D2D_RECT_F {
                left: pad + 10.0,
                top: pad + (bh - 34.0) * 0.5,
                right: pad + 46.0,
                bottom: pad + (bh + 34.0) * 0.5,
            };
            let pill_col = D2D1_COLOR_F {
                r: fg.r,
                g: fg.g,
                b: fg.b,
                a: 0.12,
            };
            fill_rr(&rt, start_r, 10.0, pill_col);
            draw_txt(
                &rt,
                dwrite,
                "D",
                start_r,
                "Inter",
                14.0,
                700,
                accent,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            ud.hits.push(DockHit::StartButton(start_r));

            // Center/Left-Center: App Icons (with smooth Gaussian hover magnification)
            let max_apps = ((bw - 320.0).max(160.0) / 44.0).floor() as usize;
            let count = apps.len().min(max_apps);
            let mut ax = pad + 58.0;
            for (i, app) in apps.iter().take(count).enumerate() {
                let slot_cx = ax + 18.0;
                let slot_cy = pad + bh * 0.5;
                let scale = if cfg.magnification && hover_blend > 0.01 {
                    if let Some((hx, _)) = hover_pos {
                        let dist = (hx - slot_cx).abs();
                        let gauss = (-((dist / 52.0) * (dist / 52.0))).exp();
                        1.0 + 0.45 * gauss * hover_blend
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let icon_sz = 28.0 * scale;
                let box_r = D2D_RECT_F {
                    left: ax,
                    top: pad + 6.0,
                    right: ax + 38.0,
                    bottom: pad + bh - 6.0,
                };
                if app.active {
                    fill_rr(
                        &rt,
                        box_r,
                        10.0,
                        D2D1_COLOR_F {
                            r: fg.r,
                            g: fg.g,
                            b: fg.b,
                            a: 0.14,
                        },
                    );
                }

                let ico_r = D2D_RECT_F {
                    left: slot_cx - icon_sz * 0.5,
                    top: slot_cy - icon_sz * 0.5 - 2.0,
                    right: slot_cx + icon_sz * 0.5,
                    bottom: slot_cy + icon_sz * 0.5 - 2.0,
                };
                let key = app.exe_path.to_ascii_lowercase();
                if let Some(ico) = icon_cache.get(&key) {
                    draw_cached_icon(&rt, ico, ico_r);
                } else {
                    let letter = app.name.chars().next().unwrap_or('A').to_ascii_uppercase().to_string();
                    fill_rr(&rt, ico_r, 8.0, pill_col);
                    draw_txt(&rt, dwrite, &letter, ico_r, "JetBrains Mono", 11.0, 600, fg, DWRITE_TEXT_ALIGNMENT_CENTER);
                }

                if app.running {
                    let ind_w = if app.active { 12.0 } else { 4.0 };
                    let ind_col = if app.active { accent } else { muted };
                    fill_rr(
                        &rt,
                        D2D_RECT_F {
                            left: slot_cx - ind_w * 0.5,
                            top: pad + bh - 7.0,
                            right: slot_cx + ind_w * 0.5,
                            bottom: pad + bh - 4.5,
                        },
                        1.5,
                        ind_col,
                    );
                }

                ud.hits.push(DockHit::AppSlot(i, box_r));
                ax += 42.0;
            }

            // Right: Up to 3 Embedded Widgets
            let mut wx = pad + bw - 14.0;
            for wid_name in cfg.widgets.iter().take(3).rev() {
                if wid_name == "gif" {
                    let width = 34.0;
                    wx -= width;
                    if wx <= ax + 10.0 {
                        break;
                    }
                    let wr = D2D_RECT_F {
                        left: wx,
                        top: pad + (bh - 34.0) * 0.5,
                        right: wx + width,
                        bottom: pad + (bh + 34.0) * 0.5,
                    };
                    fill_rr(&rt, wr, 10.0, pill_col);
                    if let Some(gf) = gif_frame {
                        let thumb = DecodedThumb {
                            w: gf.w,
                            h: gf.h,
                            bgra: gf.bgra.clone(),
                        };
                        let inset = D2D_RECT_F {
                            left: wr.left + 2.0,
                            top: wr.top + 2.0,
                            right: wr.right - 2.0,
                            bottom: wr.bottom - 2.0,
                        };
                        draw_bgra_thumb_rounded(d2d, &rt, &thumb, inset, 8.0);
                    } else {
                        draw_txt(&rt, dwrite, "GIF", wr, "JetBrains Mono", 9.0, 600, muted, DWRITE_TEXT_ALIGNMENT_CENTER);
                    }
                    wx -= 6.0;
                    continue;
                }
                let (txt, width) = resolve_bar_widget_text(wid_name, providers);
                wx -= width;
                if wx <= ax + 10.0 {
                    break;
                }
                let wr = D2D_RECT_F {
                    left: wx,
                    top: pad + (bh - 28.0) * 0.5,
                    right: wx + width,
                    bottom: pad + (bh + 28.0) * 0.5,
                };
                fill_rr(&rt, wr, 10.0, pill_col);
                draw_txt(
                    &rt,
                    dwrite,
                    &txt,
                    wr,
                    "JetBrains Mono",
                    9.5,
                    600,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                wx -= 6.0;
            }
        } else {
            // Vertical Left/Right Dock
            let start_r = D2D_RECT_F {
                left: pad + (bw - 34.0) * 0.5,
                top: pad + 10.0,
                right: pad + (bw + 34.0) * 0.5,
                bottom: pad + 44.0,
            };
            let pill_col = D2D1_COLOR_F {
                r: fg.r,
                g: fg.g,
                b: fg.b,
                a: 0.12,
            };
            fill_rr(&rt, start_r, 10.0, pill_col);
            draw_txt(&rt, dwrite, "D", start_r, "Inter", 14.0, 700, accent, DWRITE_TEXT_ALIGNMENT_CENTER);
            ud.hits.push(DockHit::StartButton(start_r));

            let max_apps = ((bh - 150.0).max(120.0) / 42.0).floor() as usize;
            let mut ay = pad + 56.0;
            for (i, app) in apps.iter().take(max_apps).enumerate() {
                let slot_cx = pad + bw * 0.5;
                let slot_cy = ay + 18.0;
                let box_r = D2D_RECT_F {
                    left: pad + 6.0,
                    top: ay,
                    right: pad + bw - 6.0,
                    bottom: ay + 36.0,
                };
                if app.active {
                    fill_rr(&rt, box_r, 10.0, pill_col);
                }
                let ico_r = D2D_RECT_F {
                    left: slot_cx - 13.0,
                    top: slot_cy - 13.0,
                    right: slot_cx + 13.0,
                    bottom: slot_cy + 13.0,
                };
                let key = app.exe_path.to_ascii_lowercase();
                if let Some(ico) = icon_cache.get(&key) {
                    draw_cached_icon(&rt, ico, ico_r);
                } else {
                    let letter = app.name.chars().next().unwrap_or('A').to_ascii_uppercase().to_string();
                    fill_rr(&rt, ico_r, 8.0, pill_col);
                    draw_txt(&rt, dwrite, &letter, ico_r, "JetBrains Mono", 11.0, 600, fg, DWRITE_TEXT_ALIGNMENT_CENTER);
                }
                ud.hits.push(DockHit::AppSlot(i, box_r));
                ay += 40.0;
            }

            let lt = GetLocalTime();
            let clk = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
            let cr = D2D_RECT_F {
                left: pad + 4.0,
                top: pad + bh - 34.0,
                right: pad + bw - 4.0,
                bottom: pad + bh - 10.0,
            };
            draw_txt(&rt, dwrite, &clk, cr, "JetBrains Mono", 10.0, 600, fg, DWRITE_TEXT_ALIGNMENT_CENTER);
        }

        if rt.EndDraw(None, None).is_err() {
            return;
        }

        let stride = w * 4;
        let mut pixels = vec![0u8; (stride * h) as usize];
        if wic_bmp.CopyPixels(std::ptr::null(), stride, &mut pixels).is_err() {
            return;
        }
        commit_ulw(dock.hwnd, w, h, &pixels);
    }
}

fn resolve_bar_widget_text(kind: &str, providers: &DataProviders) -> (String, f32) {
    match kind {
        "clock" => (providers.resolve_text("clock.time_24h", true), 56.0),
        "battery" => (
            format!("BAT {}", providers.resolve_text("battery.pc_pct", true)),
            64.0,
        ),
        "vitals" => (
            format!("CPU {}", providers.resolve_text("system.cpu_pct", true)),
            68.0,
        ),
        "weather" => (providers.resolve_text("weather.temp", true), 56.0),
        "social" => (providers.resolve_text("social.badge", true), 78.0),
        "gif" => ("GIF".to_string(), 34.0),
        "media" => {
            let t = providers.resolve_text("media.title", true);
            let short = if t.len() > 14 {
                format!("{}…", &t[..13])
            } else {
                t
            };
            (short, 108.0)
        }
        _ => ("·".to_string(), 32.0),
    }
}

fn resolve_taskbar_colors(
    cfg: &TaskbarConfig,
) -> (
    D2D1_COLOR_F,
    D2D1_COLOR_F,
    D2D1_COLOR_F,
    D2D1_COLOR_F,
    Option<D2D1_COLOR_F>,
) {
    if cfg.skin == "play" {
        return (
            hex_c("#151518", 0.96),
            hex_c("#F3F2EC", 1.0),
            hex_c("#A1A1AA", 1.0),
            hex_c("#D2F345", 1.0),
            None,
        );
    }
    match cfg.surface.as_str() {
        "paper" => (
            hex_c("#F3F2EC", 0.96),
            hex_c("#0A0A0C", 1.0),
            hex_c("#52525B", 1.0),
            hex_c("#0A0A0C", 1.0),
            Some(hex_c("#000000", 0.12)),
        ),
        "clear_glass" => (
            hex_c("#121216", 0.48),
            hex_c("#FFFFFF", 1.0),
            hex_c("#B4B4BC", 1.0),
            hex_c("#FFFFFF", 1.0),
            Some(hex_c("#FFFFFF", 0.26)),
        ),
        "clear" => (
            hex_c("#101014", 0.28),
            hex_c("#FFFFFF", 1.0),
            hex_c("#D1D1D6", 1.0),
            hex_c("#FFFFFF", 1.0),
            Some(hex_c("#FFFFFF", 0.34)),
        ),
        "textured_glass" => (
            hex_c("#121216", 0.80),
            hex_c("#FFFFFF", 1.0),
            hex_c("#B4B4BC", 1.0),
            hex_c("#FFFFFF", 1.0),
            Some(hex_c("#FFFFFF", 0.20)),
        ),
        "acrylic" => (
            hex_c("#141418", 0.78),
            hex_c("#FFFFFF", 1.0),
            hex_c("#B4B4BC", 1.0),
            hex_c("#FFFFFF", 1.0),
            Some(hex_c("#FFFFFF", 0.22)),
        ),
        "aero" => (
            hex_c("#141E2B", 0.62),
            hex_c("#FFFFFF", 1.0),
            hex_c("#CFE0F5", 1.0),
            hex_c("#60A5FA", 1.0),
            Some(hex_c("#BFDBFE", 0.34)),
        ),
        "liquid_glass" | "glass" => (
            hex_c("#121216", 0.72),
            hex_c("#FFFFFF", 1.0),
            hex_c("#B4B4BC", 1.0),
            hex_c("#D2F345", 1.0),
            Some(hex_c("#FFFFFF", 0.22)),
        ),
        "midnight" => (
            hex_c("#0B1220", 0.94),
            hex_c("#F8FAFC", 1.0),
            hex_c("#94A3B8", 1.0),
            hex_c("#60A5FA", 1.0),
            Some(hex_c("#60A5FA", 0.22)),
        ),
        "titanium" => (
            hex_c("#262629", 0.95),
            hex_c("#FAFAFA", 1.0),
            hex_c("#A1A1AA", 1.0),
            hex_c("#E4E4E7", 1.0),
            Some(hex_c("#FFFFFF", 0.20)),
        ),
        "forest" => (
            hex_c("#0B1914", 0.95),
            hex_c("#ECFDF5", 1.0),
            hex_c("#6EE7B7", 0.85),
            hex_c("#34D399", 1.0),
            Some(hex_c("#34D399", 0.22)),
        ),
        "sunset" => (
            hex_c("#231215", 0.95),
            hex_c("#FFF7ED", 1.0),
            hex_c("#FDBA74", 0.88),
            hex_c("#FB923C", 1.0),
            Some(hex_c("#FB923C", 0.24)),
        ),
        "rose" => (
            hex_c("#2B1822", 0.96),
            hex_c("#FFF5F9", 1.0),
            hex_c("#D8B4C4", 1.0),
            hex_c("#FB7185", 1.0),
            Some(hex_c("#FB7185", 0.22)),
        ),
        "peach" => (
            hex_c("#2B1F18", 0.96),
            hex_c("#FFF7F0", 1.0),
            hex_c("#DFC3B0", 1.0),
            hex_c("#FB923C", 1.0),
            Some(hex_c("#FB923C", 0.22)),
        ),
        "sakura" => (
            hex_c("#2E1E28", 0.96),
            hex_c("#FFF4FA", 1.0),
            hex_c("#E2C2D4", 1.0),
            hex_c("#F472B6", 1.0),
            Some(hex_c("#F472B6", 0.22)),
        ),
        "play" => (
            hex_c("#151518", 0.96),
            hex_c("#F3F2EC", 1.0),
            hex_c("#A1A1AA", 1.0),
            hex_c("#D2F345", 1.0),
            Some(hex_c("#D2F345", 0.22)),
        ),
        "graphite" => (
            hex_c("#18181D", 0.94),
            hex_c("#FFFFFF", 1.0),
            hex_c("#A1A1AA", 1.0),
            hex_c("#FFFFFF", 1.0),
            Some(hex_c("#FFFFFF", 0.14)),
        ),
        _ => (
            hex_c("#0A0A0D", 0.95),
            hex_c("#FFFFFF", 1.0),
            hex_c("#A1A1AA", 1.0),
            hex_c("#D2F345", 1.0),
            Some(hex_c("#FFFFFF", 0.12)),
        ),
    }
}

fn hex_c(hex: &str, a: f32) -> D2D1_COLOR_F {
    let s = hex.trim().trim_start_matches('#');
    let r = u8::from_str_radix(s.get(0..2).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    let g = u8::from_str_radix(s.get(2..4).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    let b = u8::from_str_radix(s.get(4..6).unwrap_or("FF"), 16).unwrap_or(255) as f32 / 255.0;
    D2D1_COLOR_F { r, g, b, a }
}

unsafe fn fill_rr(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, r: f32, color: D2D1_COLOR_F) {
    if let Ok(br) = rt.CreateSolidColorBrush(&color, None) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: r,
            radiusY: r,
        };
        rt.FillRoundedRectangle(&rr, &br);
    }
}

unsafe fn draw_cached_icon(rt: &ID2D1RenderTarget, ico: &CachedIcon, dst: D2D_RECT_F) {
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    if let Ok(bmp) = rt.CreateBitmap(
        D2D_SIZE_U {
            width: ico.w,
            height: ico.h,
        },
        Some(ico.bgra.as_ptr() as *const c_void),
        ico.w * 4,
        &props,
    ) {
        rt.DrawBitmap(
            &bmp,
            Some(&dst),
            1.0,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
    }
}

unsafe fn draw_txt(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    rect: D2D_RECT_F,
    family: &str,
    size: f32,
    weight: u32,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) {
    let Ok(fmt) = crate::typography::create_text_format(
        dwrite,
        family,
        DWRITE_FONT_WEIGHT(weight as i32),
        DWRITE_FONT_STYLE_NORMAL,
        size,
    ) else {
        return;
    };
    let _ = fmt.SetTextAlignment(align);
    let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    let Ok(br) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };
    let utf16: Vec<u16> = text.encode_utf16().collect();
    rt.DrawText(
        &utf16,
        &fmt,
        &rect,
        &br,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
        DWRITE_MEASURING_MODE_NATURAL,
    );
}

unsafe fn commit_ulw(hwnd: HWND, w: u32, h: u32, pixels: &[u8]) {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen_dc);
    let mut dib_bits: *mut c_void = std::ptr::null_mut();
    let Ok(hbmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut dib_bits, None, 0) else {
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        return;
    };
    if !dib_bits.is_null() {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), dib_bits as *mut u8, pixels.len());
    }
    let old = SelectObject(mem_dc, hbmp);
    let mut rc = RECT::default();
    let _ = GetWindowRect(hwnd, &mut rc);
    let pt_dst = POINT { x: rc.left, y: rc.top };
    let size = SIZE {
        cx: w as i32,
        cy: h as i32,
    };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        screen_dc,
        Some(&pt_dst),
        Some(&size),
        mem_dc,
        Some(&pt_src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
    let _ = SelectObject(mem_dc, old);
    let _ = DeleteObject(hbmp);
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(None, screen_dc);
}
