use crate::logging::{log_error, log_info, log_warn};
use drop_shared::MonitorInfo;
use std::ffi::c_void;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, BOOL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, EnumDisplayMonitors, GetMonitorInfoW, ScreenToClient, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW, PAINTSTRUCT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, FindWindowExW, FindWindowW,
    GetClassNameW, GetSystemMetrics, GetWindowLongPtrW, IsWindow, LoadCursorW, PostMessageW,
    RegisterClassExW, SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos,
    UnregisterClassW, CREATESTRUCTW, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA, HTTRANSPARENT,
    HWND_BOTTOM, HWND_TOP, IDC_ARROW, MA_NOACTIVATE, MONITORINFOF_PRIMARY, SMTO_NORMAL, SM_CXSCREEN,
    SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCCREATE, WM_NCHITTEST, WM_PAINT,
    WM_SIZE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

const HOST_CLASS_NAME: PCWSTR = w!("DropWallpaperHostWindow");
const WS_EX_NOREDIRECTIONBITMAP_VAL: usize = 0x0020_0000;
pub const WM_HOST_RESIZED: u32 = WM_APP + 201;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorMode {
    PerMonitor,
    Clone,
    Span,
}

impl MonitorMode {
    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("clone") {
            Self::Clone
        } else if s.eq_ignore_ascii_case("span") {
            Self::Span
        } else {
            Self::PerMonitor
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PerMonitor => "per_monitor",
            Self::Clone => "clone",
            Self::Span => "span",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopParentMode {
    None,
    RaisedProgman24H2,
    ClassicWorkerW,
    DetachedFallback,
}

#[derive(Debug, Clone)]
pub struct MonitorDesc {
    pub info: MonitorInfo,
    pub hmonitor: isize,
}

#[derive(Debug, Clone)]
pub struct HostEntry {
    pub monitor_id: String,
    pub hmonitor: isize,
    pub hwnd: HWND,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

struct WorkerWSearch {
    def_view_parent: HWND,
}

unsafe extern "system" fn find_defview_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam.0 as *mut WorkerWSearch);
    if let Ok(def_view) = FindWindowExW(hwnd, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null()) {
        if !def_view.0.is_null() {
            search.def_view_parent = hwnd;
            return BOOL(0);
        }
    }
    BOOL(1)
}

unsafe extern "system" fn enum_monitors_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _lprc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorDesc>);
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmon, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
        let end = mi
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(mi.szDevice.len());
        let dev = String::from_utf16_lossy(&mi.szDevice[..end]);
        let clean_id = dev
            .trim_start_matches(r"\\.\")
            .to_ascii_lowercase();
        let rc = mi.monitorInfo.rcMonitor;
        let is_primary = (mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        list.push(MonitorDesc {
            info: MonitorInfo {
                id: if clean_id.is_empty() {
                    format!("display-{}", list.len() + 1)
                } else {
                    clean_id
                },
                device_name: dev,
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
                x: rc.left,
                y: rc.top,
                is_primary,
            },
            hmonitor: hmon.0 as isize,
        });
    }
    BOOL(1)
}

pub fn enumerate_active_monitors() -> Vec<MonitorDesc> {
    let mut list: Vec<MonitorDesc> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut list as *mut Vec<MonitorDesc> as isize),
        );
    }

    if list.is_empty() {
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN).max(1280) } as u32;
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN).max(720) } as u32;
        list.push(MonitorDesc {
            info: MonitorInfo {
                id: "display1".to_string(),
                device_name: r"\\.\DISPLAY1".to_string(),
                width: w,
                height: h,
                x: 0,
                y: 0,
                is_primary: true,
            },
            hmonitor: 0,
        });
    } else {
        list.sort_by(|a, b| {
            b.info
                .is_primary
                .cmp(&a.info.is_primary)
                .then_with(|| a.info.x.cmp(&b.info.x))
                .then_with(|| a.info.y.cmp(&b.info.y))
        });
    }

    list
}

pub struct DesktopHost {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    parent_hwnd: HWND,
    mode: DesktopParentMode,
    monitor_mode: MonitorMode,
    monitors: Vec<MonitorDesc>,
    hosts: Vec<HostEntry>,
    class_registered: bool,
    last_fallback_retry: Option<Instant>,
}

impl DesktopHost {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            parent_hwnd: HWND::default(),
            mode: DesktopParentMode::None,
            monitor_mode: MonitorMode::PerMonitor,
            monitors: Vec::new(),
            hosts: Vec::new(),
            class_registered: false,
            last_fallback_retry: None,
        }
    }

    pub fn initialize(
        &mut self,
        instance: HINSTANCE,
        controller_hwnd: HWND,
        monitor_mode: MonitorMode,
    ) -> bool {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
        self.monitor_mode = monitor_mode;

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(Self::host_wnd_proc),
            hInstance: instance,
            lpszClassName: HOST_CLASS_NAME,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            ..Default::default()
        };

        let atom = unsafe { RegisterClassExW(&wc) };
        if atom == 0 {
            log_error("DesktopHost RegisterClassExW failed");
            return false;
        }
        self.class_registered = true;
        self.reattach()
    }

    pub fn shutdown(&mut self) {
        self.destroy_all_hosts();
        self.parent_hwnd = HWND::default();
        self.mode = DesktopParentMode::None;
        unsafe {
            if self.class_registered && !self.instance.0.is_null() {
                let _ = UnregisterClassW(HOST_CLASS_NAME, self.instance);
                self.class_registered = false;
            }
        }
    }

    pub fn set_monitor_mode(&mut self, mode: MonitorMode) -> bool {
        if self.monitor_mode == mode {
            return false;
        }
        self.monitor_mode = mode;
        self.reattach()
    }

    pub fn monitor_mode(&self) -> MonitorMode {
        self.monitor_mode
    }

    pub fn monitors(&self) -> &[MonitorDesc] {
        &self.monitors
    }

    pub fn monitor_infos(&self) -> Vec<MonitorInfo> {
        self.monitors.iter().map(|m| m.info.clone()).collect()
    }

    pub fn hosts(&self) -> &[HostEntry] {
        &self.hosts
    }

    pub fn primary_hwnd(&self) -> HWND {
        self.hosts.first().map(|h| h.hwnd).unwrap_or_default()
    }

    pub fn is_valid(&self) -> bool {
        if self.hosts.is_empty() {
            return false;
        }
        unsafe {
            for host in &self.hosts {
                if host.hwnd.0.is_null() || !IsWindow(host.hwnd).as_bool() {
                    return false;
                }
            }
            if self.mode == DesktopParentMode::DetachedFallback {
                if let Some(last) = self.last_fallback_retry {
                    if last.elapsed().as_secs() < 10 {
                        return true;
                    }
                }
                if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
                    if !progman.0.is_null() {
                        return false;
                    }
                }
                return true;
            }
            !self.parent_hwnd.0.is_null() && IsWindow(self.parent_hwnd).as_bool()
        }
    }

    pub fn reattach(&mut self) -> bool {
        self.monitors = enumerate_active_monitors();
        self.destroy_all_hosts();

        if let Some((parent, insert_after, mode)) = self.resolve_desktop_parent() {
            if self.create_hosts_for_parent(parent, insert_after, mode) {
                return true;
            }
        }

        if self.create_detached_fallback_hosts() {
            return true;
        }

        log_error("DesktopHost failed to create host windows");
        false
    }

    pub fn update_layout(&mut self) -> bool {
        let latest = enumerate_active_monitors();
        let topology_changed = latest.len() != self.monitors.len()
            || latest.iter().zip(self.monitors.iter()).any(|(a, b)| {
                a.info.id != b.info.id
                    || a.info.width != b.info.width
                    || a.info.height != b.info.height
                    || a.info.x != b.info.x
                    || a.info.y != b.info.y
            });

        if topology_changed || !self.is_valid() {
            return self.reattach();
        }

        let rects = self.desired_host_rects();
        let insert_after = self.resolve_insert_after();
        let parent_hwnd = self.parent_hwnd;
        let mode = self.mode;
        for (host, (_, _, rc)) in self.hosts.iter_mut().zip(rects.into_iter()) {
            let mut mapped = rc;
            if mode != DesktopParentMode::DetachedFallback && !parent_hwnd.0.is_null() {
                mapped = screen_rect_to_client(parent_hwnd, rc);
            }
            let new_w = (mapped.right - mapped.left).max(1) as u32;
            let new_h = (mapped.bottom - mapped.top).max(1) as u32;

            unsafe {
                let _ = SetWindowPos(
                    host.hwnd,
                    insert_after,
                    mapped.left,
                    mapped.top,
                    new_w as i32,
                    new_h as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            host.x = mapped.left;
            host.y = mapped.top;
            host.width = new_w;
            host.height = new_h;
        }

        false
    }

    #[allow(dead_code)]
    pub fn is_desktop_shell_window(hwnd: HWND) -> bool {
        if hwnd.0.is_null() {
            return false;
        }
        let mut buf = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
        if len == 0 {
            return false;
        }
        let cls = String::from_utf16_lossy(&buf[..len]);
        matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "DropWallpaperHostWindow"
                | "DropWidgetWindow"
        )
    }

    fn destroy_all_hosts(&mut self) {
        for host in self.hosts.drain(..) {
            if !host.hwnd.0.is_null() {
                unsafe {
                    let _ = DestroyWindow(host.hwnd);
                }
            }
        }
    }

    fn desired_host_rects(&self) -> Vec<(String, isize, RECT)> {
        if self.monitor_mode == MonitorMode::Span {
            let primary_hmon = self.monitors.first().map(|m| m.hmonitor).unwrap_or(0);
            let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
            let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
            let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
            let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
            let rc = if vw > 0 && vh > 0 {
                RECT {
                    left: vx,
                    top: vy,
                    right: vx + vw,
                    bottom: vy + vh,
                }
            } else if let Some(first) = self.monitors.first() {
                RECT {
                    left: first.info.x,
                    top: first.info.y,
                    right: first.info.x + first.info.width as i32,
                    bottom: first.info.y + first.info.height as i32,
                }
            } else {
                RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                }
            };
            return vec![("__span__".to_string(), primary_hmon, rc)];
        }

        self.monitors
            .iter()
            .map(|m| {
                (
                    m.info.id.clone(),
                    m.hmonitor,
                    RECT {
                        left: m.info.x,
                        top: m.info.y,
                        right: m.info.x + m.info.width as i32,
                        bottom: m.info.y + m.info.height as i32,
                    },
                )
            })
            .collect()
    }

    fn resolve_insert_after(&self) -> HWND {
        if self.mode == DesktopParentMode::DetachedFallback {
            return HWND_BOTTOM;
        }
        if self.mode == DesktopParentMode::RaisedProgman24H2 && !self.parent_hwnd.0.is_null() {
            if let Ok(def_view) = unsafe {
                FindWindowExW(
                    self.parent_hwnd,
                    HWND::default(),
                    w!("SHELLDLL_DefView"),
                    PCWSTR::null(),
                )
            } {
                if !def_view.0.is_null() {
                    return def_view;
                }
            }
        }
        HWND_TOP
    }

    fn resolve_desktop_parent(&self) -> Option<(HWND, HWND, DesktopParentMode)> {
        unsafe {
            let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
            if progman.0.is_null() {
                return None;
            }

            let mut result: usize = 0;
            let _ = SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(0x0D),
                LPARAM(0x1),
                SMTO_NORMAL,
                1000,
                Some(&mut result),
            );

            let progman_ex = GetWindowLongPtrW(progman, GWL_EXSTYLE) as usize;
            let is_raised = (progman_ex & WS_EX_NOREDIRECTIONBITMAP_VAL) != 0;
            let progman_def_view =
                FindWindowExW(progman, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null())
                    .unwrap_or_default();

            if is_raised && !progman_def_view.0.is_null() {
                log_info(&format!(
                    "DesktopHost: detected Win11 24H2+ raised Progman=0x{:X} ex=0x{:X} SHELLDLL_DefView=0x{:X}",
                    progman.0 as usize, progman_ex, progman_def_view.0 as usize
                ));
                return Some((progman, progman_def_view, DesktopParentMode::RaisedProgman24H2));
            }

            let _ = SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                1000,
                Some(&mut result),
            );

            let mut search = WorkerWSearch {
                def_view_parent: HWND::default(),
            };
            let _ = EnumWindows(
                Some(find_defview_enum_proc),
                LPARAM(&mut search as *mut WorkerWSearch as isize),
            );

            let mut worker_w = HWND::default();
            if !search.def_view_parent.0.is_null() {
                worker_w = FindWindowExW(
                    HWND::default(),
                    search.def_view_parent,
                    w!("WorkerW"),
                    PCWSTR::null(),
                )
                .unwrap_or_default();
            }

            if worker_w.0.is_null() && !progman_def_view.0.is_null() {
                worker_w = FindWindowExW(progman, HWND::default(), w!("WorkerW"), PCWSTR::null())
                    .unwrap_or_default();
            }

            if !worker_w.0.is_null() {
                log_info("DesktopHost: classic WorkerW parenting");
                return Some((worker_w, HWND_TOP, DesktopParentMode::ClassicWorkerW));
            }

            if !progman_def_view.0.is_null() {
                log_info("DesktopHost: fallback Progman parenting behind SHELLDLL_DefView");
                return Some((progman, progman_def_view, DesktopParentMode::RaisedProgman24H2));
            }

            None
        }
    }

    fn create_hosts_for_parent(
        &mut self,
        parent: HWND,
        insert_after: HWND,
        mode: DesktopParentMode,
    ) -> bool {
        let style: WINDOW_STYLE = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        // DirectComposition hosts must NOT carry WS_EX_LAYERED; use WS_EX_NOREDIRECTIONBITMAP.
        let ex_style: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_NOREDIRECTIONBITMAP_VAL as u32)
            | WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW;

        let desired = self.desired_host_rects();
        for (monitor_id, hmonitor, screen_rc) in desired {
            let rc = screen_rect_to_client(parent, screen_rc);
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);

            let hwnd = match unsafe {
                CreateWindowExW(
                    ex_style,
                    HOST_CLASS_NAME,
                    w!("DropWallpaperHost"),
                    style,
                    rc.left,
                    rc.top,
                    w,
                    h,
                    parent,
                    None,
                    self.instance,
                    Some(self.controller_hwnd.0 as *const c_void),
                )
            } {
                Ok(h) => h,
                Err(e) => {
                    let gle = unsafe { GetLastError().0 };
                    log_warn(&format!(
                        "DesktopHost direct WS_CHILD CreateWindowExW under parent 0x{:X} failed ({e}, gle={gle}); retrying SetParent fallback",
                        parent.0 as usize
                    ));
                    let popup_style: WINDOW_STYLE = WS_POPUP | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
                    let Ok(pop_hwnd) = (unsafe {
                        CreateWindowExW(
                            ex_style,
                            HOST_CLASS_NAME,
                            w!("DropWallpaperHost"),
                            popup_style,
                            rc.left,
                            rc.top,
                            w,
                            h,
                            None,
                            None,
                            self.instance,
                            Some(self.controller_hwnd.0 as *const c_void),
                        )
                    }) else {
                        log_error(&format!(
                            "DesktopHost fallback CreateWindowExW also failed (gle={})",
                            unsafe { GetLastError().0 }
                        ));
                        self.destroy_all_hosts();
                        return false;
                    };
                    unsafe {
                        let _ = SetWindowLongPtrW(pop_hwnd, GWL_STYLE, style.0 as isize);
                        let _ = SetParent(pop_hwnd, parent);
                    }
                    pop_hwnd
                }
            };

            let mut pushed_workerw: usize = 0;
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    insert_after,
                    rc.left,
                    rc.top,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );

                if mode == DesktopParentMode::RaisedProgman24H2 {
                    let mut child_ww = HWND::default();
                    while let Ok(next_ww) =
                        FindWindowExW(parent, child_ww, w!("WorkerW"), PCWSTR::null())
                    {
                        if next_ww.0.is_null() {
                            break;
                        }
                        pushed_workerw = next_ww.0 as usize;
                        let _ = SetWindowPos(
                            next_ww,
                            hwnd,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                        child_ww = next_ww;
                    }
                }
            }

            log_info(&format!(
                "DesktopHost attached monitor={} mode={:?} parent=0x{:X} insert_after=0x{:X} child_workerw=0x{:X} host=0x{:X} rect=({},{},{},{})",
                monitor_id,
                mode,
                parent.0 as usize,
                insert_after.0 as usize,
                pushed_workerw,
                hwnd.0 as usize,
                rc.left,
                rc.top,
                w,
                h
            ));

            self.hosts.push(HostEntry {
                monitor_id,
                hmonitor,
                hwnd,
                x: rc.left,
                y: rc.top,
                width: w as u32,
                height: h as u32,
            });
        }

        self.parent_hwnd = parent;
        self.mode = mode;
        self.last_fallback_retry = None;
        true
    }

    fn create_detached_fallback_hosts(&mut self) -> bool {
        let style: WINDOW_STYLE = WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
        let ex_style: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_NOREDIRECTIONBITMAP_VAL as u32)
            | WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW;

        let desired = self.desired_host_rects();
        for (monitor_id, hmonitor, rc) in desired {
            let w = (rc.right - rc.left).max(1);
            let h = (rc.bottom - rc.top).max(1);

            let Ok(hwnd) = (unsafe {
                CreateWindowExW(
                    ex_style,
                    HOST_CLASS_NAME,
                    w!("DropWallpaperHost"),
                    style,
                    rc.left,
                    rc.top,
                    w,
                    h,
                    None,
                    None,
                    self.instance,
                    Some(self.controller_hwnd.0 as *const c_void),
                )
            }) else {
                log_error(&format!(
                    "DesktopHost detached CreateWindowExW failed (gle={})",
                    unsafe { GetLastError().0 }
                ));
                self.destroy_all_hosts();
                return false;
            };

            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    rc.left,
                    rc.top,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
            }

            self.hosts.push(HostEntry {
                monitor_id,
                hmonitor,
                hwnd,
                x: rc.left,
                y: rc.top,
                width: w as u32,
                height: h as u32,
            });
        }

        self.parent_hwnd = HWND::default();
        self.mode = DesktopParentMode::DetachedFallback;
        self.last_fallback_retry = Some(Instant::now());
        log_warn("DesktopHost: using detached fallback (waiting for Progman)");
        true
    }

    unsafe extern "system" fn host_wnd_proc(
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

        let controller_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut c_void;
        let controller_hwnd = HWND(controller_ptr);

        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_SIZE => {
                let new_w = (lparam.0 & 0xFFFF) as usize;
                let new_h = ((lparam.0 >> 16) & 0xFFFF) as usize;
                if new_w > 0 && new_h > 0 && !controller_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        controller_hwnd,
                        WM_HOST_RESIZED,
                        WPARAM(hwnd.0 as usize),
                        LPARAM(((new_h << 16) | (new_w & 0xFFFF)) as isize),
                    );
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn screen_rect_to_client(parent: HWND, mut rc: RECT) -> RECT {
    unsafe {
        let mut tl = POINT {
            x: rc.left,
            y: rc.top,
        };
        let mut br = POINT {
            x: rc.right,
            y: rc.bottom,
        };
        let _ = ScreenToClient(parent, &mut tl);
        let _ = ScreenToClient(parent, &mut br);
        rc.left = tl.x;
        rc.top = tl.y;
        rc.right = br.x;
        rc.bottom = br.y;
        rc
    }
}
