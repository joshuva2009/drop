use crate::logging::{log_info, log_warn};
use drop_shared::GameStripConfig;
use serde::Serialize;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use windows::core::{w, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    COLORREF, ERROR_ACCESS_DENIED, ERROR_SUCCESS, FILETIME, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory4, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
};
use windows::Win32::System::Diagnostics::Etw::{
    CloseTrace, ControlTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace, StartTraceW,
    CONTROLTRACE_HANDLE, EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_RECORD, EVENT_TRACE_CONTROL_STOP,
    EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE,
    PROCESSTRACE_HANDLE, PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME,
    TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, RegisterClassExW, SetTimer,
    ShowWindow, UnregisterClassW, UpdateLayeredWindow, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

pub const GAME_STRIP_TIMER_ID: usize = 3021;
const STRIP_CLASS: PCWSTR = w!("DropGameFpsStrip");
const SESSION_NAME_WIDE: &[u16] = &[
    b'D' as u16, b'r' as u16, b'o' as u16, b'p' as u16, b'G' as u16, b'a' as u16, b'm' as u16,
    b'e' as u16, b'E' as u16, b't' as u16, b'w' as u16, b'S' as u16, b'e' as u16, b's' as u16,
    b's' as u16, b'i' as u16, b'o' as u16, b'n' as u16, 0,
];

// Microsoft-Windows-DXGI {CA11C036-0102-4A2D-A6AD-F03CFED5D3C9}
const DXGI_PROVIDER_GUID: GUID = GUID::from_u128(0xCA11C036_0102_4A2D_A6AD_F03CFED5D3C9);
// Microsoft-Windows-D3D9 {783ACA0A-790E-4D7F-8451-AA850511C6B9}
const D3D9_PROVIDER_GUID: GUID = GUID::from_u128(0x783ACA0A_790E_4D7F_8451_AA850511C6B9);

#[derive(Debug, Clone, Serialize)]
pub struct GameStripSnapshot {
    pub enabled: bool,
    pub auto_on_fullscreen: bool,
    pub active: bool,
    pub fps_source: String, // "etw_dxgi" | "dwm_fallback" | "idle"
    pub etw_available: bool,
    pub fps: f32,
    pub frame_ms: f32,
    pub low_1pct_fps: f32,
    pub cpu_pct: u32,
    pub ram_pct: u32,
    pub vram_mb: u64,
    pub battery_pct: u32,
}

#[derive(Default)]
struct EtwState {
    timestamps_100ns: VecDeque<i64>,
    last_ts: i64,
    frame_deltas_ms: VecDeque<f32>,
}

static ETW_SHARED: std::sync::OnceLock<Arc<Mutex<EtwState>>> = std::sync::OnceLock::new();

fn etw_shared() -> &'static Arc<Mutex<EtwState>> {
    ETW_SHARED.get_or_init(|| Arc::new(Mutex::new(EtwState::default())))
}

unsafe extern "system" fn etw_record_callback(event: *mut EVENT_RECORD) {
    if event.is_null() {
        return;
    }
    let rec = &*event;
    // DXGI Present Start / D3D9 Present events (small IDs 42/1 etc. or provider Present stream)
    let id = rec.EventHeader.EventDescriptor.Id;
    let is_dxgi_present = rec.EventHeader.ProviderId == DXGI_PROVIDER_GUID && (id == 42 || id == 44);
    let is_d3d9_present = rec.EventHeader.ProviderId == D3D9_PROVIDER_GUID && id == 1;
    if !(is_dxgi_present || is_d3d9_present) {
        return;
    }

    let ts = rec.EventHeader.TimeStamp;
    if let Ok(mut g) = etw_shared().lock() {
        if g.last_ts > 0 && ts > g.last_ts {
            let dt_ms = ((ts - g.last_ts) as f32) / 10_000.0;
            if dt_ms > 0.5 && dt_ms < 500.0 {
                g.frame_deltas_ms.push_back(dt_ms);
                if g.frame_deltas_ms.len() > 240 {
                    g.frame_deltas_ms.pop_front();
                }
            }
        }
        g.last_ts = ts;
        g.timestamps_100ns.push_back(ts);
        let cutoff = ts - 10_000_000;
        while let Some(&front) = g.timestamps_100ns.front() {
            if front < cutoff {
                g.timestamps_100ns.pop_front();
            } else {
                break;
            }
        }
    }
}

pub struct GameFpsStrip {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    strip_hwnd: HWND,
    class_registered: bool,

    d2d: Option<ID2D1Factory>,
    wic: Option<IWICImagingFactory>,
    dwrite: Option<IDWriteFactory>,
    dxgi_adapter: Option<IDXGIAdapter3>,

    config: GameStripConfig,
    manual_active: bool,
    active: bool,
    monitor_rect: RECT,

    etw_available: bool,
    fps_source: String,
    etw_session: CONTROLTRACE_HANDLE,
    etw_trace: PROCESSTRACE_HANDLE,
    etw_stop: Arc<AtomicBool>,
    etw_thread: Option<JoinHandle<()>>,

    fps: f32,
    frame_ms: f32,
    low_1pct_fps: f32,
    cpu_pct: u32,
    ram_pct: u32,
    vram_mb: u64,
    battery_pct: u32,

    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
    prev_dwm_frames: u64,
    prev_qpc: i64,
    qpc_freq: i64,
}

unsafe extern "system" fn strip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl GameFpsStrip {
    pub fn new(config: GameStripConfig) -> Self {
        let mut freq = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut freq);
        }
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            strip_hwnd: HWND::default(),
            class_registered: false,
            d2d: None,
            wic: None,
            dwrite: None,
            dxgi_adapter: None,
            config,
            manual_active: false,
            active: false,
            monitor_rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            etw_available: true,
            fps_source: "idle".to_string(),
            etw_session: CONTROLTRACE_HANDLE::default(),
            etw_trace: PROCESSTRACE_HANDLE::default(),
            etw_stop: Arc::new(AtomicBool::new(false)),
            etw_thread: None,
            fps: 0.0,
            frame_ms: 0.0,
            low_1pct_fps: 0.0,
            cpu_pct: 0,
            ram_pct: 0,
            vram_mb: 0,
            battery_pct: 100,
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            prev_dwm_frames: 0,
            prev_qpc: 0,
            qpc_freq: freq.max(1),
        }
    }

    pub fn initialize(
        &mut self,
        instance: HINSTANCE,
        controller_hwnd: HWND,
        d2d: Option<ID2D1Factory>,
        wic: Option<IWICImagingFactory>,
        dwrite: Option<IDWriteFactory>,
        monitor_rect: RECT,
    ) {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
        self.d2d = d2d;
        self.wic = wic;
        self.dwrite = dwrite;
        self.monitor_rect = monitor_rect;

        unsafe {
            if let Ok(fac) = CreateDXGIFactory1::<IDXGIFactory4>() {
                if let Ok(adp) = fac.EnumAdapters1(0) {
                    if let Ok(adp3) = windows::core::Interface::cast::<IDXGIAdapter3>(&adp) {
                        self.dxgi_adapter = Some(adp3);
                    }
                }
            }
        }
    }

    pub fn set_monitor_rect(&mut self, rect: RECT) {
        self.monitor_rect = rect;
        if self.active {
            self.render();
        }
    }

    pub fn config(&self) -> GameStripConfig {
        self.config.clone()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn snapshot(&self) -> GameStripSnapshot {
        GameStripSnapshot {
            enabled: self.config.enabled,
            auto_on_fullscreen: self.config.auto_on_fullscreen,
            active: self.active,
            fps_source: self.fps_source.clone(),
            etw_available: self.etw_available,
            fps: (self.fps * 10.0).round() / 10.0,
            frame_ms: (self.frame_ms * 10.0).round() / 10.0,
            low_1pct_fps: (self.low_1pct_fps * 10.0).round() / 10.0,
            cpu_pct: self.cpu_pct,
            ram_pct: self.ram_pct,
            vram_mb: self.vram_mb,
            battery_pct: self.battery_pct,
        }
    }

    pub fn set_config(&mut self, cfg: GameStripConfig, fullscreen_occluded: bool) {
        self.config = cfg;
        self.sync_activation(fullscreen_occluded);
    }

    pub fn toggle_manual(&mut self, explicit: Option<bool>, fullscreen_occluded: bool) -> bool {
        self.manual_active = explicit.unwrap_or(!self.manual_active);
        if self.manual_active && !self.config.enabled {
            self.config.enabled = true;
        }
        self.sync_activation(fullscreen_occluded);
        self.active
    }

    pub fn sync_activation(&mut self, fullscreen_occluded: bool) {
        let should_be_active = self.config.enabled
            && (self.manual_active || (self.config.auto_on_fullscreen && fullscreen_occluded));
        if should_be_active && !self.active {
            self.activate();
        } else if !should_be_active && self.active {
            self.deactivate();
        }
    }

    pub fn shutdown(&mut self) {
        self.manual_active = false;
        self.deactivate();
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(STRIP_CLASS, self.instance);
            }
            self.class_registered = false;
        }
        self.dxgi_adapter = None;
        self.d2d = None;
        self.wic = None;
        self.dwrite = None;
        self.controller_hwnd = HWND::default();
    }

    fn activate(&mut self) {
        if self.active {
            return;
        }
        self.ensure_window();
        self.active = true;
        self.prev_dwm_frames = 0;
        self.prev_qpc = 0;
        self.has_prev_cpu = false;

        if self.try_start_etw() {
            self.etw_available = true;
            self.fps_source = "etw_dxgi".to_string();
        } else {
            self.etw_available = false;
            self.fps_source = "dwm_fallback".to_string();
        }

        self.on_timer_tick();
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.controller_hwnd, GAME_STRIP_TIMER_ID, 1000, None);
            }
        }
    }

    fn deactivate(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        self.fps_source = "idle".to_string();
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, GAME_STRIP_TIMER_ID);
            }
        }
        self.stop_etw();
        if !self.strip_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.strip_hwnd, SW_HIDE);
                let _ = DestroyWindow(self.strip_hwnd);
            }
            self.strip_hwnd = HWND::default();
        }
    }

    pub fn on_timer_tick(&mut self) {
        if !self.active {
            return;
        }

        self.poll_system_metrics();
        if self.fps_source == "etw_dxgi" {
            self.compute_etw_fps();
        } else {
            self.compute_dwm_fallback_fps();
        }
        self.render();
    }

    fn compute_etw_fps(&mut self) {
        if let Ok(g) = etw_shared().lock() {
            let count = g.timestamps_100ns.len();
            if count >= 2 {
                let span_sec = ((g.timestamps_100ns.back().copied().unwrap_or(0)
                    - g.timestamps_100ns.front().copied().unwrap_or(0))
                    as f32)
                    / 10_000_000.0;
                if span_sec > 0.05 {
                    self.fps = ((count - 1) as f32) / span_sec;
                }
            }
            if !g.frame_deltas_ms.is_empty() {
                let sum: f32 = g.frame_deltas_ms.iter().sum();
                self.frame_ms = sum / g.frame_deltas_ms.len() as f32;
                let mut sorted: Vec<f32> = g.frame_deltas_ms.iter().copied().collect();
                sorted.sort_by(|a, b| b.total_cmp(a));
                let idx_1pct = (sorted.len() / 100).min(sorted.len().saturating_sub(1));
                let p99_ms = sorted[idx_1pct].max(0.1);
                self.low_1pct_fps = 1000.0 / p99_ms;
            }
        }
        if self.fps <= 0.1 {
            self.compute_dwm_fallback_fps();
        }
    }

    fn compute_dwm_fallback_fps(&mut self) {
        unsafe {
            let mut ti = DWM_TIMING_INFO {
                cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
                ..Default::default()
            };
            let mut qpc = 0i64;
            let _ = QueryPerformanceCounter(&mut qpc);
            if DwmGetCompositionTimingInfo(HWND::default(), &mut ti).is_ok() {
                let frames = ti.cFramesDisplayed as u64;
                if self.prev_qpc > 0 && qpc > self.prev_qpc && frames > self.prev_dwm_frames {
                    let dt = (qpc - self.prev_qpc) as f32 / self.qpc_freq as f32;
                    let df = (frames - self.prev_dwm_frames) as f32;
                    if dt > 0.1 {
                        self.fps = (df / dt).clamp(1.0, 480.0);
                        self.frame_ms = 1000.0 / self.fps;
                        self.low_1pct_fps = (self.fps * 0.92).max(1.0);
                    }
                } else if ti.rateRefresh.uiDenominator > 0 {
                    let refresh =
                        ti.rateRefresh.uiNumerator as f32 / ti.rateRefresh.uiDenominator as f32;
                    self.fps = refresh.clamp(1.0, 480.0);
                    self.frame_ms = 1000.0 / self.fps;
                    self.low_1pct_fps = self.fps;
                }
                self.prev_dwm_frames = frames;
                self.prev_qpc = qpc;
            }
        }
    }

    fn poll_system_metrics(&mut self) {
        let mut idle_ft = FILETIME::default();
        let mut kernel_ft = FILETIME::default();
        let mut user_ft = FILETIME::default();
        if unsafe { GetSystemTimes(Some(&mut idle_ft), Some(&mut kernel_ft), Some(&mut user_ft)) }
            .is_ok()
        {
            let idle = ft_to_u64(idle_ft);
            let kernel = ft_to_u64(kernel_ft);
            let user = ft_to_u64(user_ft);
            if self.has_prev_cpu {
                let d_idle = idle.saturating_sub(self.prev_idle);
                let d_tot = kernel
                    .saturating_sub(self.prev_kernel)
                    .saturating_add(user.saturating_sub(self.prev_user));
                if d_tot > 0 {
                    self.cpu_pct =
                        ((d_tot.saturating_sub(d_idle) * 100) / d_tot).min(100) as u32;
                }
            }
            self.prev_idle = idle;
            self.prev_kernel = kernel;
            self.prev_user = user;
            self.has_prev_cpu = true;
        }

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            self.ram_pct = mem.dwMemoryLoad;
        }

        let mut sps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() && sps.BatteryLifePercent <= 100 {
            self.battery_pct = sps.BatteryLifePercent as u32;
        }

        if let Some(ref adp) = self.dxgi_adapter {
            let mut vmi = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            if unsafe { adp.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut vmi) }
                .is_ok()
            {
                self.vram_mb = vmi.CurrentUsage / (1024 * 1024);
            }
        }
    }

    fn try_start_etw(&mut self) -> bool {
        let prop_sz = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
        let name_bytes = SESSION_NAME_WIDE.len() * 2;
        let total_sz = prop_sz + name_bytes;
        let mut buf = vec![0u8; total_sz];

        unsafe {
            let props = &mut *(buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
            props.Wnode.BufferSize = total_sz as u32;
            props.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            props.Wnode.ClientContext = 1; // QPC
            props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            props.LoggerNameOffset = prop_sz as u32;

            // Stop any orphaned trace with the same name first
            let _ = ControlTraceW(
                CONTROLTRACE_HANDLE::default(),
                PCWSTR(SESSION_NAME_WIDE.as_ptr()),
                props,
                EVENT_TRACE_CONTROL_STOP,
            );
            buf.fill(0);
            let props = &mut *(buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
            props.Wnode.BufferSize = total_sz as u32;
            props.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            props.Wnode.ClientContext = 1;
            props.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            props.LoggerNameOffset = prop_sz as u32;

            let mut session = CONTROLTRACE_HANDLE::default();
            let err = StartTraceW(&mut session, PCWSTR(SESSION_NAME_WIDE.as_ptr()), props);
            if err == ERROR_ACCESS_DENIED {
                log_info("GameFpsStrip: ETW access denied (non-admin); using DWM fallback");
                return false;
            }
            if err != ERROR_SUCCESS {
                log_warn(&format!("GameFpsStrip: StartTraceW failed with {err:?}; using DWM fallback"));
                return false;
            }

            let _ = EnableTraceEx2(
                session,
                &DXGI_PROVIDER_GUID,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                TRACE_LEVEL_INFORMATION as u8,
                u64::MAX,
                0,
                0,
                None,
            );
            let _ = EnableTraceEx2(
                session,
                &D3D9_PROVIDER_GUID,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                TRACE_LEVEL_INFORMATION as u8,
                u64::MAX,
                0,
                0,
                None,
            );

            let mut name_mut = SESSION_NAME_WIDE.to_vec();
            let mut log_file = EVENT_TRACE_LOGFILEW::default();
            log_file.LoggerName = PWSTR(name_mut.as_mut_ptr());
            log_file.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log_file.Anonymous2.EventRecordCallback = Some(etw_record_callback);

            let trace = OpenTraceW(&mut log_file);
            if trace.Value == u64::MAX {
                let _ = ControlTraceW(
                    session,
                    PCWSTR(SESSION_NAME_WIDE.as_ptr()),
                    props,
                    EVENT_TRACE_CONTROL_STOP,
                );
                return false;
            }

            self.etw_session = session;
            self.etw_trace = trace;
            self.etw_stop.store(false, Ordering::Relaxed);
            if let Ok(mut g) = etw_shared().lock() {
                *g = EtwState::default();
            }

            let trace_val = trace.Value;
            let stop_c = Arc::clone(&self.etw_stop);
            self.etw_thread = Some(thread::spawn(move || {
                let handles = [PROCESSTRACE_HANDLE { Value: trace_val }];
                while !stop_c.load(Ordering::Relaxed) {
                    let err = ProcessTrace(&handles, None, None);
                    if err != ERROR_SUCCESS || stop_c.load(Ordering::Relaxed) {
                        break;
                    }
                }
            }));
            log_info("GameFpsStrip: ETW DXGI Present tracing active");
            true
        }
    }

    fn stop_etw(&mut self) {
        self.etw_stop.store(true, Ordering::Relaxed);
        if self.etw_session.Value != 0 {
            let prop_sz = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
            let total_sz = prop_sz + SESSION_NAME_WIDE.len() * 2;
            let mut buf = vec![0u8; total_sz];
            unsafe {
                let props = &mut *(buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
                props.Wnode.BufferSize = total_sz as u32;
                props.LoggerNameOffset = prop_sz as u32;
                let _ = ControlTraceW(
                    self.etw_session,
                    PCWSTR(SESSION_NAME_WIDE.as_ptr()),
                    props,
                    EVENT_TRACE_CONTROL_STOP,
                );
            }
            self.etw_session = CONTROLTRACE_HANDLE::default();
        }
        if self.etw_trace.Value != 0 {
            unsafe {
                let _ = CloseTrace(self.etw_trace);
            }
            self.etw_trace = PROCESSTRACE_HANDLE::default();
        }
        if let Some(h) = self.etw_thread.take() {
            let _ = h.join();
        }
    }

    fn ensure_window(&mut self) {
        if !self.strip_hwnd.0.is_null() {
            return;
        }
        if !self.class_registered {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(strip_wnd_proc),
                hInstance: self.instance,
                lpszClassName: STRIP_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&wc) } == 0 {
                return;
            }
            self.class_registered = true;
        }

        if let Ok(h) = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                STRIP_CLASS,
                w!("DropGameStrip"),
                WS_POPUP,
                0,
                0,
                380,
                28,
                None,
                None,
                self.instance,
                None,
            )
        } {
            self.strip_hwnd = h;
        }
    }

    fn render(&self) {
        if self.strip_hwnd.0.is_null() || !self.active {
            return;
        }
        let (Some(d2d), Some(wic), Some(dwrite)) = (&self.d2d, &self.wic, &self.dwrite) else {
            return;
        };

        let w = 384u32;
        let h = 28u32;
        let cx = self.monitor_rect.left + (self.monitor_rect.right - self.monitor_rect.left) / 2;
        let dst_x = cx - (w as i32) / 2;
        let dst_y = self.monitor_rect.top + 8;

        let text = format!(
            "{:.0} FPS · {:.1}ms · CPU {}% · RAM {}% · VRAM {} MB",
            self.fps, self.frame_ms, self.cpu_pct, self.ram_pct, self.vram_mb
        );

        unsafe {
            let Ok(wic_bmp) = wic.CreateBitmap(
                w,
                h,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            ) else {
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

            let bg = D2D1_COLOR_F {
                r: 0.04,
                g: 0.04,
                b: 0.05,
                a: 0.88,
            };
            let border = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.14,
            };
            let fg = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.96,
            };

            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.5,
                    top: 0.5,
                    right: (w as f32) - 0.5,
                    bottom: (h as f32) - 0.5,
                },
                radiusX: 13.5,
                radiusY: 13.5,
            };
            if let Ok(br) = rt.CreateSolidColorBrush(&bg, None) {
                rt.FillRoundedRectangle(&rr, &br);
            }
            if let Ok(bbr) = rt.CreateSolidColorBrush(&border, None) {
                rt.DrawRoundedRectangle(&rr, &bbr, 1.0, None);
            }

            let fam: Vec<u16> = "JetBrains Mono\0".encode_utf16().collect();
            let loc: Vec<u16> = "en-US\0".encode_utf16().collect();
            if let Ok(fmt) = dwrite.CreateTextFormat(
                PCWSTR(fam.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT(600),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                10.5,
                PCWSTR(loc.as_ptr()),
            ) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if let Ok(tbr) = rt.CreateSolidColorBrush(&fg, None) {
                    let tw: Vec<u16> = text.encode_utf16().collect();
                    rt.DrawText(
                        &tw,
                        &fmt,
                        &D2D_RECT_F {
                            left: 8.0,
                            top: 0.0,
                            right: (w as f32) - 8.0,
                            bottom: h as f32,
                        },
                        &tbr,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }

            if rt.EndDraw(None, None).is_err() {
                return;
            }

            let stride = w * 4;
            let mut pixels = vec![0u8; (stride * h) as usize];
            if wic_bmp
                .CopyPixels(std::ptr::null(), stride, &mut pixels)
                .is_err()
            {
                return;
            }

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
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(hbmp) =
                CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return;
            };
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
            }
            let old = SelectObject(mem_dc, hbmp);
            let pt_dst = POINT { x: dst_x, y: dst_y };
            let sz = SIZE {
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
            let _ = ShowWindow(self.strip_hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateLayeredWindow(
                self.strip_hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&sz),
                mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(mem_dc, old);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
    }
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}
