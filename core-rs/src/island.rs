#[path = "island_tabs.rs"]
mod tabs;

use crate::agent_hub::AgentSession;
use crate::audio_controls::{AudioControls, AudioDeviceInfo};
use crate::clipboard_manager::ClipboardItemView;
use crate::drop_beam::BeamStatusView;
use crate::focus_hub::FocusSnapshot;
use crate::glass_material::{
    build_g2_squircle, draw_software_glass_surface, parse_surface,
    sync_capture_affinity, BackdropCache, GlassEffects, SurfaceKind,
};
use crate::island_icons::{
    build_squircle_geometry, draw_airdrop_rings, draw_bgra_thumb_rounded, draw_moon_icon,
    draw_nav_icon_sized, draw_vinyl_disc, fill_circle, fill_rounded_rect, fill_squircle_rect,
    stroke_rounded_rect,
    sample_dominant_bgra, stroke_arc_ring, stroke_circle, DecodedThumb,
};
use crate::logging::{log_info, log_warn};
use crate::media_controller::MediaSnapshot;
use crate::notifications::NotificationItem;
use crate::quick_tools::{BtDeviceEntry, WifiNetworkEntry};
use crate::stream_tools::StreamToolsSnapshot;
use drop_shared::{IslandConfig, PackContext, ReminderItem, ShelfItem, WebDrawerPreset};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_BORDER_MODE_SOFT, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Effect,
    ID2D1Factory, ID2D1Factory1, ID2D1Geometry, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Multithread, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface, IDCompositionTarget,
    IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextLayout1, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory1, IDXGIFactory6, IDXGISurface,
    DXGI_GPU_PREFERENCE_MINIMUM_POWER,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
    EndPaint, FillRect, GetDC, GetPixel, GetStockObject, InvalidateRect, MonitorFromRect, ReleaseDC,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLACK_BRUSH,
    BLENDFUNCTION, DIB_RGB_COLORS, HBRUSH, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, GetCursorPos, GetIconInfo,
    GetWindowLongPtrW, GetWindowRect, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW,
    RegisterClassExW, SetCursor, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, UnregisterClassW, UpdateLayeredWindow, CREATESTRUCTW, GWL_EXSTYLE,
    GWLP_USERDATA, HICON, HWND_TOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, IDC_SIZEWE, LWA_ALPHA,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WM_APP, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    WS_VISIBLE,
};

pub const WM_ISLAND_ACTION: u32 = WM_APP + 213;
const WM_DROP_ISLAND_VSYNC: u32 = WM_APP + 214;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DISPLAYCHANGE: u32 = 0x007E;

const ISLAND_CLASS: PCWSTR = w!("DropIslandWindow");
const ISLAND_VISUAL_CLASS: PCWSTR = w!("DropIslandVisual");
const TIMER_SPRING: usize = 3001;
const TIMER_HOVER_EXPAND: usize = 3002;
const TIMER_LEAVE_COLLAPSE: usize = 3003;
const TIMER_ALERT_HIDE: usize = 3004;
const TIMER_LIVE_TICK: usize = 3005;
const TIMER_WAVEFORM: usize = 3006;

// Fixed expanded card size shared by EVERY tab (compact Music proportion).
pub const EXPANDED_W: f32 = 396.0;
pub const EXPANDED_H: f32 = 184.0;
// Content region of an expanded tab; y 150..178 is reserved for the bottom nav.
pub const NAV_CONTENT_MAX_Y: f32 = 144.0;
pub const NAV_TAB_W: f32 = 28.0;
pub const NAV_TAB_H: f32 = 24.0;
pub const NAV_BOTTOM_MARGIN: f32 = 8.0;
pub const LEAVE_COLLAPSE_DEBOUNCE_MS: u32 = 180;
// Keep the expanded card open while the cursor is within +12px of its screen rect.
const LEAVE_STAY_MARGIN_PX: f32 = 12.0;
// Ignore WM_MOUSELEAVE for 250ms after an expand transition starts.
const EXPAND_LEAVE_IGNORE_MS: u64 = 250;
pub const EXPANDED_INPUT_CUSHION_PX: f32 = 6.0;
// Fixed centered overscan around the 396x184 expanded card (+ drop shadow margin).
const EXPANDED_OVERSCAN_X: f32 = 28.0;
const EXPANDED_OVERSCAN_TOP: f32 = 10.0;
const EXPANDED_OVERSCAN_BOT: f32 = 30.0;
// DropIslandInput's client origin equals the card origin while expanded.
const INPUT_CARD_PAD_X: f32 = 0.0;
const INPUT_CARD_PAD_Y: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandViewState {
    Resting,
    Alert,
    Expanded,
    Hidden,
}

impl IslandViewState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Resting => "resting",
            Self::Alert => "alert",
            Self::Expanded => "expanded",
            Self::Hidden => "hidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandTab {
    Music,
    Web,
    Alerts,
    Agents,
    Shelf,
    Clipboard,
    Bento,
    Controls,
    Capture,
    Audio,
}

impl IslandTab {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Web => "web",
            Self::Alerts => "alerts",
            Self::Agents => "agents",
            Self::Shelf => "shelf",
            Self::Clipboard => "clipboard",
            Self::Bento => "bento",
            Self::Controls => "controls",
            Self::Capture => "capture",
            Self::Audio => "audio",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "web" | "phone" | "beam" => Self::Web,
            "alerts" | "notifications" => Self::Alerts,
            "agents" | "agent" | "stream" | "obs" => Self::Agents,
            "shelf" => Self::Shelf,
            "clipboard" | "clip" | "snippets" => Self::Clipboard,
            "bento" | "focus" | "widgets" => Self::Bento,
            "controls" | "ctrls" => Self::Controls,
            "capture" | "apps" => Self::Capture,
            "audio" | "calls" | "mic" => Self::Audio,
            _ => Self::Music,
        }
    }
}

#[derive(Debug, Clone)]
pub enum IslandAction {
    PersistConfig,
    ToggleLyrics(bool),
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    MediaSeek(f64),
    RecopyClipboard(u64),
    TogglePinClipboard(u64, bool),
    DeleteClipboardEntry(u64),
    ClearUnpinnedClipboard,
    SetVolume(f32),
    ToggleMicMute,
    SetBrightness(u32),
    ToggleDnd,
    ToggleNightLight,
    ToggleWifi,
    ToggleBluetooth,
    RefreshControlsLists,
    WifiConnect(String),
    WifiDisconnect,
    BtToggleDevice(u64, bool),
    OpenSoundSettings,
    SetPowerMode(&'static str),
    AudioSetDefaultDevice(String),
    AudioTestChime,
    CaptureScreenshot,
    LaunchSnip,
    CaptureRecordToggle,
    LaunchQuickApp(usize),
    OpenStudio,
    ShelfOpen(u64),
    #[allow(dead_code)]
    ShelfReveal(u64),
    ShelfRemove(u64),
    ShelfClear,
    ShelfDragOut(u64),
    StartBeam,
    StopBeam,
    ApproveBeamPair(Option<String>),
    DenyBeamPair(Option<String>),
    CompleteReminder(u64),
    SnoozeReminder(u64),
    TimerToggle,
    TimerReset,
    StopwatchToggle,
    StopwatchLap,
    StopwatchReset,
    AgentFocus(String),
    AgentDismiss(String),
    AgentClearAll,
    PinWidgetToDesktop(&'static str),
    BentoMountAt(String, i32, i32),
    BentoToggleTodo(u64),
    NotifyDismiss(u64),
    NotifyClearAll,
    NotificationsMarkRead,
    WebDrawerToggle(Option<String>),
    ObsRecordToggle,
    ObsRecordPause,
    ObsStreamToggle,
    ProgressClear(Option<String>),
    CalendarJoin,
    ToggleCameraMirror,
    StopCameraMirror,
}

#[derive(Debug, Clone)]
pub struct AlertData {
    pub title: String,
    pub subtitle: String,
    pub accent_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HitId {
    GripDrag,
    TabMusic,
    TabWeb,
    TabAlerts,
    TabAgents,
    TabShelf,
    TabClipboard,
    TabBento,
    TabControls,
    TabCapture,
    TabAudio,
    TileStudio,
    QuickMicMute,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    ToggleLyrics,
    MediaScrub,
    ClipFilter(usize),
    ClipClear,
    ClipRow(u64),
    ClipPin(u64, bool),
    ClipDelete(u64),
    VolSlider,
    BrightSlider,
    TileWifi,
    TileWifiDetail,
    TileBluetooth,
    TileBluetoothDetail,
    ControlsBack,
    WifiConnectIdx(usize),
    BtConnectIdx(usize),
    TileDnd,
    TileNightLight,
    PowerMode(u8),
    CaptureScreenshot,
    CaptureSnip,
    CaptureRecordToggle,
    QuickAppLaunch(usize),
    AudioTestChime,
    AudioOpenSound,
    AudioPickRender(usize),
    AudioPickCapture(usize),
    ShelfClear,
    ShelfSendPhone,
    ShelfRow(u64),
    ShelfOpen(u64),
    ShelfRemove(u64),
    WebSubTab(u8),
    WebOpenPreset(usize),
    WebDrawerToggleBtn,
    BeamStart,
    BeamStop,
    BeamApprove,
    BeamDeny,
    AlertRemDone(u64),
    AlertRemSnooze(u64),
    TimerToggle,
    TimerReset,
    SwToggle,
    SwLap,
    SwReset,
    BentoCard(usize),
    BentoTodoToggle(u64),
    BentoBellFocus,
    AgentsSubTab(u8),
    AgentFocus(usize),
    AgentDismiss(usize),
    AgentClearAll,
    PinWidget(u8),
    NotifyDismiss(usize),
    NotifyClearAll,
    ObsRecordToggle,
    ObsRecordPause,
    ObsStreamToggle,
    WebDrawerOpenTwitch,
    ProgressClear,
    SecondaryPill,
    CalendarJoin,
    AudioCameraMirror,
}

#[derive(Debug, Clone, Copy)]
struct HitRect {
    rect: D2D_RECT_F,
    id: HitId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnimKind {
    Expand,
    Alert,
    Collapse,
}

struct SpringVal {
    val: f32,
    vel: f32,
    target: f32,
}

impl SpringVal {
    fn new(v: f32) -> Self {
        Self {
            val: v,
            vel: 0.0,
            target: v,
        }
    }

    fn snap(&mut self, v: f32) {
        self.val = v;
        self.target = v;
        self.vel = 0.0;
    }

    fn is_settled(&self) -> bool {
        (self.target - self.val).abs() < 0.25 && self.vel.abs() < 1.0
    }

    fn is_settled_unit(&self) -> bool {
        (self.target - self.val).abs() < 0.004 && self.vel.abs() < 0.02
    }

    fn step_sub(&mut self, dt: f32, stiffness: f32, damping: f32, unit: bool) -> bool {
        let settled = if unit {
            self.is_settled_unit()
        } else {
            self.is_settled()
        };
        if settled {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        let sub_dt = dt.clamp(0.001, 0.033) * 0.25;
        for _ in 0..4 {
            let disp = self.val - self.target;
            let accel = -stiffness * disp - damping * self.vel;
            self.vel += accel * sub_dt;
            self.val += self.vel * sub_dt;
        }
        let done = if unit {
            self.is_settled_unit()
        } else {
            self.is_settled()
        };
        if done {
            self.val = self.target;
            self.vel = 0.0;
            return false;
        }
        true
    }

    fn step(&mut self, dt: f32, stiffness: f32, damping: f32) -> bool {
        self.step_sub(dt, stiffness, damping, false)
    }

    fn step_unit(&mut self, dt: f32, stiffness: f32, damping: f32) -> bool {
        self.step_sub(dt, stiffness, damping, true)
    }
}

struct VsyncState {
    active: bool,
    stop: bool,
    pending: Arc<AtomicBool>,
    hwnd_raw: isize,
}

struct VsyncWake {
    state: Mutex<VsyncState>,
    cv: Condvar,
}

impl VsyncWake {
    fn new(hwnd: HWND) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(VsyncState {
                active: false,
                stop: false,
                pending: Arc::new(AtomicBool::new(false)),
                hwnd_raw: hwnd.0 as isize,
            }),
            cv: Condvar::new(),
        })
    }

    fn set_active(&self, active: bool) {
        if let Ok(mut st) = self.state.lock() {
            if st.active != active {
                st.active = active;
                if active {
                    self.cv.notify_one();
                }
            }
        }
    }

    fn clear_pending(&self) {
        if let Ok(st) = self.state.lock() {
            st.pending.store(false, Ordering::Release);
        }
    }

    fn stop(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.active = false;
            st.stop = true;
            st.hwnd_raw = 0;
            self.cv.notify_all();
        }
    }
}

struct GpuPipeline {
    _d3d_device: ID3D11Device,
    _dxgi_device: IDXGIDevice,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    dcomp_visual: IDCompositionVisual,
    dcomp_surface: Option<IDCompositionSurface>,
    surface_w: u32,
    surface_h: u32,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    blur_effect: Option<ID2D1Effect>,
    glass: GlassEffects,
    shadow_mask_bmp: Option<ID2D1Bitmap1>,
    shadow_mask_size: (u32, u32),
    rest_offscreen_bmp: Option<ID2D1Bitmap1>,
    rest_offscreen_size: (u32, u32),
    exp_offscreen_bmp: Option<ID2D1Bitmap1>,
    exp_offscreen_size: (u32, u32),
    art_gpu_bmp: Option<ID2D1Bitmap1>,
    art_gpu_gen: u64,
}

fn pick_lowpower_d3d_device() -> Option<(ID3D11Device, IDCompositionDevice)> {
    unsafe {
        let factory1: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter: Option<IDXGIAdapter> = factory1
            .cast::<IDXGIFactory6>()
            .ok()
            .and_then(|f6| f6.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER).ok())
            .or_else(|| factory1.EnumAdapters1(0).ok().and_then(|a| a.cast().ok()));
        let driver = if adapter.is_some() {
            D3D_DRIVER_TYPE_UNKNOWN
        } else {
            D3D_DRIVER_TYPE_HARDWARE
        };
        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];
        let mut dev: Option<ID3D11Device> = None;
        D3D11CreateDevice(
            adapter.as_ref(),
            driver,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            None,
        )
        .ok()?;
        let dev = dev?;
        if let Ok(mt) = dev.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }
        let dxgi: IDXGIDevice = dev.cast().ok()?;
        let dcomp = DCompositionCreateDevice(&dxgi).ok()?;
        Some((dev, dcomp))
    }
}

fn try_init_gpu_pipeline(
    visual_hwnd: HWND,
    d2d_factory: Option<&ID2D1Factory>,
    shared_d3d: Option<ID3D11Device>,
    shared_dcomp: Option<IDCompositionDevice>,
) -> Option<GpuPipeline> {
    if visual_hwnd.0.is_null() {
        return None;
    }
    let d2d_f1: ID2D1Factory1 = d2d_factory?.cast().ok()?;
    let d3d_device = match shared_d3d {
        Some(d) => {
            if let Ok(mt) = d.cast::<ID3D11Multithread>() {
                unsafe {
                    let _ = mt.SetMultithreadProtected(true);
                }
            }
            d
        }
        None => pick_lowpower_d3d_device()?.0,
    };
    unsafe {
        let dxgi_device: IDXGIDevice = d3d_device.cast().ok()?;
        // Dedicated IDCompositionDevice bound to the shared LowPower IDXGIDevice so
        // wallpaper resets/teardowns can never disturb the Island visual tree.
        let dcomp_device: IDCompositionDevice = match shared_dcomp.as_ref() {
            Some(d) => d.clone(),
            None => DCompositionCreateDevice(&dxgi_device).ok()?,
        };
        let d2d_device: ID2D1Device = d2d_f1.CreateDevice(&dxgi_device).ok()?;
        let d2d_ctx = d2d_device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .ok()?;
        let dcomp_target = dcomp_device.CreateTargetForHwnd(visual_hwnd, true).ok()?;
        let dcomp_visual = dcomp_device.CreateVisual().ok()?;
        dcomp_target.SetRoot(&dcomp_visual).ok()?;
        let blur_effect = d2d_ctx.CreateEffect(&CLSID_D2D1GaussianBlur).ok();
        let glass = GlassEffects::new();
        Some(GpuPipeline {
            _d3d_device: d3d_device,
            _dxgi_device: dxgi_device,
            dcomp_device,
            _dcomp_target: dcomp_target,
            dcomp_visual,
            dcomp_surface: None,
            surface_w: 0,
            surface_h: 0,
            _d2d_device: d2d_device,
            d2d_ctx,
            blur_effect,
            glass,
            shadow_mask_bmp: None,
            shadow_mask_size: (0, 0),
            rest_offscreen_bmp: None,
            rest_offscreen_size: (0, 0),
            exp_offscreen_bmp: None,
            exp_offscreen_size: (0, 0),
            art_gpu_bmp: None,
            art_gpu_gen: 0,
        })
    }
}

unsafe fn ensure_target_bmp1(
    dc: &ID2D1DeviceContext,
    slot: &mut Option<ID2D1Bitmap1>,
    slot_sz: &mut (u32, u32),
    w: u32,
    h: u32,
) -> Option<ID2D1Bitmap1> {
    let w = w.max(1);
    let h = h.max(1);
    if slot.is_none() || *slot_sz != (w, h) {
        let bp = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let bmp = dc
            .CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &bp)
            .ok()?;
        *slot = Some(bmp);
        *slot_sz = (w, h);
    }
    slot.clone()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivityKind {
    Capture,
    AgentAttn,
    ObsStream,
    Call,
    Media,
    FocusTimer,
    AgentRun,
    Beam,
    BatteryLow,
    Dnd,
}

impl ActivityKind {
    fn target_tab(&self) -> IslandTab {
        match self {
            Self::Capture => IslandTab::Capture,
            Self::AgentAttn | Self::AgentRun | Self::ObsStream => IslandTab::Agents,
            Self::Call => IslandTab::Audio,
            Self::Media => IslandTab::Music,
            Self::FocusTimer | Self::BatteryLow | Self::Dnd => IslandTab::Bento,
            Self::Beam => IslandTab::Web,
        }
    }
}

struct IslandInner {
    hwnd: HWND,
    visual_hwnd: HWND,
    controller_hwnd: HWND,
    d2d: Option<ID2D1Factory>,
    wic: Option<IWICImagingFactory>,
    dwrite: Option<IDWriteFactory>,
    gpu: Option<GpuPipeline>,
    vsync_wake: Option<Arc<VsyncWake>>,
    ui_font: String,
    mono_font: String,
    active_font_label: String,
    sf_pro_installed: bool,
    font_pref: String,
    dpi_scale: f32,

    config: IslandConfig,
    pack_context: PackContext,
    monitor_rect: RECT,
    fullscreen_hidden: bool,
    game_strip_hidden: bool,
    smart_dodge_covered: bool,
    any_app_foreground: bool,
    tuck_titlebar_rgb: (u8, u8, u8),
    wda_excluded: bool,
    backdrop: BackdropCache,

    view_state: IslandViewState,
    active_tab: IslandTab,
    clipboard_filter: String,
    clipboard_scroll: usize,
    web_beam_subtab: u8,
    agents_subtab: u8,
    bento_focus_mode: bool,

    alert: Option<AlertData>,
    media: MediaSnapshot,
    decoded_art_gen: u64,
    decoded_art: Option<DecodedThumb>,
    art_tint: D2D1_COLOR_F,
    waveform_phase: f32,
    vinyl_angle: f32,
    expand_started_at: Option<Instant>,
    expand_transition_at: Option<Instant>,
    cursor_local: Option<(f32, f32)>,
    secondary_activity_tab: Option<IslandTab>,

    clipboard_items: Vec<ClipboardItemView>,
    clipboard_thumbs: HashMap<u64, DecodedThumb>,

    shelf_items: Vec<ShelfItem>,
    shelf_scroll: usize,
    shelf_drag_cand: Option<(u64, i32, i32)>,
    shelf_thumbs: HashMap<u64, DecodedThumb>,
    quick_app_icons: HashMap<String, DecodedThumb>,
    bento_drag: Option<(usize, f32, f32)>,

    beam: BeamStatusView,
    focus: FocusSnapshot,
    reminders: Vec<ReminderItem>,
    agent_sessions: Vec<AgentSession>,
    agent_scroll: usize,
    notifications: Vec<NotificationItem>,
    alerts_scroll: usize,
    stream: StreamToolsSnapshot,
    web_drawer_open: bool,
    web_presets: Vec<WebDrawerPreset>,

    capture_recording: bool,
    capture_rec_seconds: u64,
    power_mode: String,
    controls_subpage: u8,
    wifi_networks: Vec<WifiNetworkEntry>,
    bt_devices: Vec<BtDeviceEntry>,
    wifi_connected: bool,
    bluetooth_on: bool,
    night_light_on: bool,
    has_battery: bool,
    battery_pct: u32,
    ac_online: bool,
    render_devices: Vec<AudioDeviceInfo>,
    capture_devices: Vec<AudioDeviceInfo>,
    has_camera: bool,
    camera_mirror_active: bool,
    camera_status: String,
    camera_frame: Option<DecodedThumb>,
    calendar_next: Option<crate::calendar_hub::CalendarNextView>,
    calendar_events_count: usize,
    bento_worldclock: String,
    bento_weather_temp: String,
    bento_weather_sub: String,
    bento_pc_stats: String,

    mic_muted: bool,
    call_active: bool,
    call_seconds: u64,
    volume: f32,
    volume_muted: bool,
    brightness_pct: u32,
    brightness_supported: bool,
    wallpaper_paused: bool,
    widgets_locked: bool,
    dnd_active: bool,

    spring_w: SpringVal,
    spring_h: SpringVal,
    spring_y: SpringVal,
    spring_r: SpringVal,
    spring_content: SpringVal,
    tab_pill_x: SpringVal,
    tab_fade: SpringVal,
    press_scale: SpringVal,
    detached_split: SpringVal,
    hover_hit: Option<HitId>,
    pressed_hit: Option<HitId>,
    anim_canvas_w: f32,
    anim_canvas_h: f32,
    anim_mode: AnimKind,
    animating: bool,
    wave_animating: bool,
    tracking_mouse: bool,

    dragging_bezel: bool,
    drag_start_cursor_x: i32,
    drag_start_offset_x: i32,
    dragging_scrub: bool,
    dragging_vol: bool,
    dragging_music_vol: bool,
    dragging_bright: bool,
    scrub_rect: D2D_RECT_F,
    vol_rect: D2D_RECT_F,
    music_vol_rect: D2D_RECT_F,
    bright_rect: D2D_RECT_F,
    hover_grip: bool,

    hit_rects: Vec<HitRect>,
    actions: VecDeque<IslandAction>,
    dirty: bool,
    is_shown: bool,
    last_rect: (i32, i32, i32, i32),
    last_visual_rect: (i32, i32, i32, i32),
    last_input_rect: (i32, i32, i32, i32),
    last_anim_tick: Option<Instant>,
    last_frame_drawn: Option<Instant>,
    render_count: u64,
    render_errors: u64,
    consecutive_gpu_errors: u32,
    last_err_log: Option<Instant>,
}

const PAGER_TABS: [(IslandTab, u8, HitId); 10] = [
    (IslandTab::Music, 0, HitId::TabMusic),
    (IslandTab::Controls, 7, HitId::TabControls),
    (IslandTab::Bento, 6, HitId::TabBento),
    (IslandTab::Shelf, 4, HitId::TabShelf),
    (IslandTab::Clipboard, 5, HitId::TabClipboard),
    (IslandTab::Audio, 9, HitId::TabAudio),
    (IslandTab::Agents, 3, HitId::TabAgents),
    (IslandTab::Capture, 8, HitId::TabCapture),
    (IslandTab::Alerts, 2, HitId::TabAlerts),
    (IslandTab::Web, 1, HitId::TabWeb),
];

fn tab_index(tab: IslandTab) -> usize {
    PAGER_TABS
        .iter()
        .position(|(t, _, _)| *t == tab)
        .unwrap_or(0)
}

fn tab_pill_x_for(tab: IslandTab) -> f32 {
    20.0 + (tab_index(tab) as f32) * 28.0
}

fn tab_hit_id(tab: IslandTab) -> HitId {
    PAGER_TABS
        .iter()
        .find(|(t, _, _)| *t == tab)
        .map(|(_, _, hid)| *hid)
        .unwrap_or(HitId::TabMusic)
}

/// Single source of truth for the expanded bottom nav strip.
/// Returns exact logical-pixel hit rects for every nav tab, centered in the
/// fixed bottom strip (EXPANDED_H - 32 .. EXPANDED_H - 6) with 6px bottom margin.
#[allow(dead_code)]
pub(super) fn compute_nav_rects(
    card_x: f32,
    card_y: f32,
    card_w: f32,
    card_h: f32,
) -> Vec<(IslandTab, D2D_RECT_F)> {
    let n = PAGER_TABS.len() as f32;
    let total_w = (n + 1.0) * NAV_TAB_W; // tabs + settings gear
    let start_x = card_x + (card_w - total_w) * 0.5;
    let top = card_y + card_h - NAV_BOTTOM_MARGIN - NAV_TAB_H;
    PAGER_TABS
        .iter()
        .enumerate()
        .map(|(i, (tab, _, _))| {
            let left = start_x + (i as f32) * NAV_TAB_W;
            (
                *tab,
                D2D_RECT_F {
                    left,
                    top,
                    right: left + NAV_TAB_W,
                    bottom: top + NAV_TAB_H,
                },
            )
        })
        .collect()
}

#[allow(dead_code)]
pub(super) fn compute_nav_gear_rect(
    card_x: f32,
    card_y: f32,
    card_w: f32,
    card_h: f32,
) -> D2D_RECT_F {
    let n = PAGER_TABS.len() as f32;
    let total_w = (n + 1.0) * NAV_TAB_W;
    let start_x = card_x + (card_w - total_w) * 0.5;
    let top = card_y + card_h - NAV_BOTTOM_MARGIN - NAV_TAB_H;
    let left = start_x + n * NAV_TAB_W;
    D2D_RECT_F {
        left,
        top,
        right: left + NAV_TAB_W,
        bottom: top + NAV_TAB_H,
    }
}

fn mouse_lparam_to_logical(inner: &IslandInner, lparam: LPARAM) -> (f32, f32) {
    let px = (lparam.0 & 0xFFFF) as i16 as i32;
    let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    let scale = inner.dpi_scale.max(1.0);
    (
        (px as f32) / scale - INPUT_CARD_PAD_X,
        (py as f32) / scale - INPUT_CARD_PAD_Y,
    )
}

fn scale_translate_around(s: f32, cx: f32, cy: f32, dx: f32, dy: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: s,
        M12: 0.0,
        M21: 0.0,
        M22: s,
        M31: cx * (1.0 - s) + dx,
        M32: cy * (1.0 - s) + dy,
    }
}

impl IslandInner {
    pub(super) fn press_scale_for(&self, id: HitId) -> f32 {
        if self.pressed_hit == Some(id) {
            self.press_scale.val
        } else if self.hover_hit == Some(id) {
            1.035
        } else {
            1.0
        }
    }

    fn min_frame_gap_sec(&self) -> f32 {
        match self.config.motion_mode.as_str() {
            "battery_saver" => 0.020,
            "balanced" => 0.013,
            _ => 0.0,
        }
    }

    fn update_vsync_gate(&self) {
        if let Some(ref wake) = self.vsync_wake {
            let active = self.effective_visible() && (self.animating || self.wave_animating);
            wake.set_active(active);
        }
    }

    pub(super) fn stagger_tier(&self, delay_ms: u64) -> (f32, f32) {
        let Some(started) = self.expand_started_at else {
            return (0.0, 1.0);
        };
        let elapsed_ms = started.elapsed().as_millis() as u64;
        if elapsed_ms <= delay_ms {
            return (7.0, 0.0);
        }
        let prog = ((elapsed_ms - delay_ms) as f32 / 190.0).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - prog).powi(3);
        (7.0 * (1.0 - ease), ease)
    }

    fn is_stagger_animating(&self) -> bool {
        self.view_state == IslandViewState::Expanded
            && self
                .expand_started_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(260))
    }

    pub(super) fn is_tucked(&self) -> bool {
        let trigger = match self.config.tuck_mode.as_str() {
            "off" => false,
            "maximized_only" => self.smart_dodge_covered,
            _ => self.any_app_foreground || self.smart_dodge_covered,
        };
        self.config.smart_dodge
            && trigger
            && self.view_state != IslandViewState::Expanded
            && self.view_state != IslandViewState::Alert
            && !self.dragging_bezel
            && self.config.style != "line"
    }

    fn active_activities(&self) -> (Option<ActivityKind>, Option<ActivityKind>) {
        let mut list: Vec<ActivityKind> = Vec::with_capacity(8);
        if self.capture_recording {
            list.push(ActivityKind::Capture);
        }
        if self.agent_sessions.iter().any(|s| s.status == "needs_input") {
            list.push(ActivityKind::AgentAttn);
        }
        let has_live_stream_or_export = self.stream.recording
            || self.stream.streaming
            || self
                .stream
                .active_export
                .as_ref()
                .is_some_and(|e| e.status == "running");
        if has_live_stream_or_export {
            list.push(ActivityKind::ObsStream);
        }
        if self.call_active {
            list.push(ActivityKind::Call);
        }
        if self.media.status == "Playing" {
            list.push(ActivityKind::Media);
        }
        if self.focus.pomodoro_running {
            list.push(ActivityKind::FocusTimer);
        }
        if self.agent_sessions.iter().any(|s| s.status == "running") {
            list.push(ActivityKind::AgentRun);
        }
        if self.beam.active {
            list.push(ActivityKind::Beam);
        }
        if self.has_battery && !self.ac_online && self.battery_pct <= 20 {
            list.push(ActivityKind::BatteryLow);
        }
        if self.dnd_active {
            list.push(ActivityKind::Dnd);
        }
        let primary = list.first().copied();
        let secondary = list.get(1).copied();
        (primary, secondary)
    }

    fn target_radius(&self, h: f32) -> f32 {
        let style = self.config.style.as_str();
        if self.is_tucked() {
            return 1.5;
        }
        match self.view_state {
            IslandViewState::Hidden => 3.0,
            IslandViewState::Resting => {
                if style == "line" {
                    3.0
                } else {
                    (h * 0.5).min(18.0)
                }
            }
            IslandViewState::Alert => (h * 0.5).min(20.0),
            IslandViewState::Expanded => 32.0,
        }
    }

    fn expanded_size(&self) -> (f32, f32) {
        (EXPANDED_W, EXPANDED_H)
    }

    fn start_anim_timer(&mut self) {
        self.animating = true;
        if self.last_anim_tick.is_none() {
            self.last_anim_tick = Some(Instant::now());
        }
        self.update_vsync_gate();
        if self.vsync_wake.is_none() && !self.hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.hwnd, TIMER_SPRING, 16, None);
            }
        }
    }

    fn trigger_micro_anim(&mut self) {
        if self.effective_visible() {
            self.start_anim_timer();
        }
    }

    fn record_gpu_error(&mut self, msg: &str) {
        self.render_errors = self.render_errors.saturating_add(1);
        self.consecutive_gpu_errors = self.consecutive_gpu_errors.saturating_add(1);
        let should_log = self
            .last_err_log
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
        if should_log {
            self.last_err_log = Some(Instant::now());
            log_warn(msg);
        }
    }

    fn fallback_to_cpu(&mut self, reason: &str) {
        self.record_gpu_error(reason);
        self.gpu = None;
        if !self.visual_hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.visual_hwnd);
            }
            self.visual_hwnd = HWND::default();
        }
        // Reset WS_EX_LAYERED on DropIslandInput so UpdateLayeredWindow can take over cleanly
        if !self.hwnd.0.is_null() {
            unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let _ = SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED.0 as isize));
                let _ = SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex | (WS_EX_LAYERED.0 as isize));
            }
        }
        self.is_shown = false;
        self.dirty = true;
        log_warn("island_renderer=cpu_ulw_fallback (runtime GPU recovery)");
    }

    fn queue_action(&mut self, act: IslandAction) {
        self.actions.push_back(act);
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(self.controller_hwnd, WM_ISLAND_ACTION, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn effective_visible(&self) -> bool {
        if !self.config.enabled || self.game_strip_hidden {
            return false;
        }
        if self.config.hide_on_fullscreen && self.fullscreen_hidden {
            if self.config.reminders_over_fullscreen
                && self.view_state == IslandViewState::Alert
                && self.focus.active_reminder_alert.is_some()
            {
                return true;
            }
            return false;
        }
        // Keep the single thin tucked hairline visible at the top bezel when other apps are open;
        // only hide completely during fullscreen apps/games (fullscreen_hidden above).
        true
    }

    fn target_geometry(&self) -> (f32, f32, f32) {
        let style = self.config.style.as_str();
        let top_gap = if style == "notch" { 0.0 } else { 10.0 };
        if self.is_tucked() {
            return (90.0, 5.0, 3.0);
        }
        let (primary, _) = self.active_activities();
        match self.view_state {
            IslandViewState::Hidden => (96.0, 6.0, -24.0),
            IslandViewState::Resting => match style {
                "line" => (96.0, 6.0, 6.0),
                _ => match primary {
                    Some(ActivityKind::Media) => (212.0, 36.0, top_gap),
                    Some(
                        ActivityKind::Capture
                        | ActivityKind::AgentAttn
                        | ActivityKind::ObsStream
                        | ActivityKind::Call
                        | ActivityKind::FocusTimer
                        | ActivityKind::AgentRun
                        | ActivityKind::Beam,
                    ) => (208.0, 36.0, top_gap),
                    Some(ActivityKind::BatteryLow | ActivityKind::Dnd) => (188.0, 34.0, top_gap),
                    None => (224.0, 40.0, top_gap),
                },
            },
            IslandViewState::Alert => {
                if self.focus.active_reminder_alert.is_some() || self.beam.pending_device.is_some() {
                    (348.0, 42.0, top_gap)
                } else {
                    (304.0, 38.0, top_gap)
                }
            }
            IslandViewState::Expanded => {
                let (ew, eh) = self.expanded_size();
                (ew, eh, top_gap)
            }
        }
    }

    fn mark_dirty_and_render(&mut self) {
        self.dirty = true;
        self.render();
    }

    fn sync_targets_and_animate(&mut self, snap: bool) {
        let visible = self.effective_visible();
        if !visible {
            self.view_state = IslandViewState::Hidden;
            self.wave_animating = false;
            self.expand_started_at = None;
            self.stop_anim_timer();
            self.sync_live_timer();
            self.is_shown = false;
            self.last_visual_rect = (0, 0, 0, 0);
            self.last_input_rect = (0, 0, 0, 0);
            self.backdrop.clear();
            self.release_transient_gpu_buffers(true);
            unsafe {
                if !self.hwnd.0.is_null() {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                if !self.visual_hwnd.0.is_null() {
                    let _ = ShowWindow(self.visual_hwnd, SW_HIDE);
                }
            }
            return;
        } else if self.view_state == IslandViewState::Hidden {
            self.view_state = IslandViewState::Resting;
        }

        let (tw, th, ty) = self.target_geometry();
        let tr = self.target_radius(th);
        let tc = if self.view_state == IslandViewState::Expanded {
            1.0
        } else {
            0.0
        };
        let (_, sec_act) = self.active_activities();
        let show_split = self.view_state == IslandViewState::Resting
            && !self.is_tucked()
            && self.config.style != "line"
            && sec_act.is_some();
        self.secondary_activity_tab = sec_act.map(|a| a.target_tab());
        self.detached_split.target = if show_split { 1.0 } else { 0.0 };
        let target_tab_x = tab_pill_x_for(self.active_tab);

        self.spring_w.target = tw;
        self.spring_h.target = th;
        self.spring_y.target = ty;
        self.spring_r.target = tr;
        self.spring_content.target = tc;
        self.tab_pill_x.target = target_tab_x;
        if self.view_state == IslandViewState::Expanded && self.spring_content.val < 0.25 {
            let now = Instant::now();
            if self.expand_started_at.is_none() {
                self.expand_transition_at = Some(now);
            }
            self.expand_started_at = Some(now);
        } else if self.view_state != IslandViewState::Expanded {
            self.expand_started_at = None;
            self.expand_transition_at = None;
        }
        self.anim_mode = match self.view_state {
            IslandViewState::Expanded => {
                if self.spring_content.val < 0.05 {
                    self.tab_pill_x.snap(target_tab_x);
                }
                AnimKind::Expand
            }
            IslandViewState::Alert => AnimKind::Alert,
            _ => AnimKind::Collapse,
        };
        self.dirty = true;

        if snap {
            self.spring_w.snap(tw);
            self.spring_h.snap(th);
            self.spring_y.snap(ty);
            self.spring_r.snap(tr);
            self.spring_content.snap(tc);
            self.detached_split.snap(if show_split { 1.0 } else { 0.0 });
            self.tab_pill_x.snap(target_tab_x);
            self.tab_fade.snap(1.0);
            self.press_scale.snap(1.0);
            self.expand_started_at = None;
            self.expand_transition_at = None;
            self.stop_anim_timer();
        } else {
            let needs_geom = !self.spring_w.is_settled()
                || !self.spring_h.is_settled()
                || !self.spring_y.is_settled()
                || !self.spring_r.is_settled()
                || !self.spring_content.is_settled_unit()
                || !self.detached_split.is_settled_unit();
            if needs_geom {
                let shoulder_max = if self.config.style == "notch" {
                    10.0
                } else {
                    0.0
                };
                let overscan = 36.0;
                let max_w = (self.spring_w.val + shoulder_max * 2.0)
                    .max(tw + shoulder_max * 2.0)
                    .max((self.anim_canvas_w - overscan).max(0.0));
                let max_h = (self.spring_y.val.max(0.0) + self.spring_h.val)
                    .max(ty.max(0.0) + th)
                    .max((self.anim_canvas_h - overscan).max(0.0));
                self.anim_canvas_w = max_w.ceil() + overscan;
                self.anim_canvas_h = max_h.ceil() + overscan;
            }
            self.start_anim_timer();
        }

        self.sync_live_timer();
        self.render();
    }

    fn snap_settled_geometry(&mut self) {
        if self.spring_w.is_settled()
            && self.spring_h.is_settled()
            && self.spring_y.is_settled()
            && self.spring_r.is_settled()
            && self.spring_content.is_settled_unit()
            && self.detached_split.is_settled_unit()
        {
            let s = self.dpi_scale.max(1.0);
            let q = |v: f32| (v * s).round() / s;
            let w = q(self.spring_w.target);
            let h = q(self.spring_h.target);
            let y = q(self.spring_y.target);
            let r = q(self.spring_r.target);
            self.spring_w.snap(w);
            self.spring_h.snap(h);
            self.spring_y.snap(y);
            self.spring_r.snap(r);
        }
    }

    pub(super) fn visible_pager_tabs(&self) -> Vec<(IslandTab, u8, HitId)> {
        if self.config.nav_tabs.is_empty() {
            return PAGER_TABS.to_vec();
        }
        let mut out = Vec::with_capacity(self.config.nav_tabs.len().min(PAGER_TABS.len()));
        for &(tab, icon, hid) in &PAGER_TABS {
            if self.config.nav_tabs.iter().any(|s| s == tab.as_str()) {
                out.push((tab, icon, hid));
            }
        }
        if out.is_empty() {
            PAGER_TABS.to_vec()
        } else {
            out
        }
    }

    pub(super) fn compute_nav_rects_filtered(
        &self,
        card_x: f32,
        card_y: f32,
        card_w: f32,
        card_h: f32,
    ) -> Vec<(IslandTab, D2D_RECT_F)> {
        let tabs = self.visible_pager_tabs();
        let n = tabs.len() as f32;
        let total_w = (n + 1.0) * NAV_TAB_W;
        let start_x = card_x + (card_w - total_w) * 0.5;
        let top = card_y + card_h - NAV_BOTTOM_MARGIN - NAV_TAB_H;
        tabs.into_iter()
            .enumerate()
            .map(|(i, (tab, _, _))| {
                let left = start_x + (i as f32) * NAV_TAB_W;
                (
                    tab,
                    D2D_RECT_F {
                        left,
                        top,
                        right: left + NAV_TAB_W,
                        bottom: top + NAV_TAB_H,
                    },
                )
            })
            .collect()
    }

    pub(super) fn compute_nav_gear_rect_filtered(
        &self,
        card_x: f32,
        card_y: f32,
        card_w: f32,
        card_h: f32,
    ) -> D2D_RECT_F {
        let n = self.visible_pager_tabs().len() as f32;
        let total_w = (n + 1.0) * NAV_TAB_W;
        let start_x = card_x + (card_w - total_w) * 0.5;
        let top = card_y + card_h - NAV_BOTTOM_MARGIN - NAV_TAB_H;
        let left = start_x + n * NAV_TAB_W;
        D2D_RECT_F {
            left,
            top,
            right: left + NAV_TAB_W,
            bottom: top + NAV_TAB_H,
        }
    }

    fn nav_hit_test(&self, x: f32, y: f32) -> Option<HitId> {
        if self.view_state != IslandViewState::Expanded {
            return None;
        }
        let inside = |r: D2D_RECT_F| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
        for (tab, r) in self.compute_nav_rects_filtered(0.0, 0.0, EXPANDED_W, EXPANDED_H) {
            if inside(r) {
                return Some(tab_hit_id(tab));
            }
        }
        if inside(self.compute_nav_gear_rect_filtered(0.0, 0.0, EXPANDED_W, EXPANDED_H)) {
            return Some(HitId::TileStudio);
        }
        None
    }

    fn trim_gpu_memory(&mut self) {
        if let Some(ref gpu) = self.gpu {
            unsafe {
                if let Ok(dxgi3) = gpu._dxgi_device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice3>() {
                    dxgi3.Trim();
                }
            }
        }
    }

    fn release_transient_gpu_buffers(&mut self, full_hide: bool) {
        if let Some(ref mut gpu) = self.gpu {
            gpu.rest_offscreen_bmp = None;
            gpu.rest_offscreen_size = (0, 0);
            gpu.exp_offscreen_bmp = None;
            gpu.exp_offscreen_size = (0, 0);
            if full_hide {
                gpu.shadow_mask_bmp = None;
                gpu.shadow_mask_size = (0, 0);
                gpu.dcomp_surface = None;
                gpu.surface_w = 0;
                gpu.surface_h = 0;
                gpu.glass.release_all();
                unsafe {
                    let _ = gpu.dcomp_visual.SetContent(None);
                    let _ = gpu.dcomp_device.Commit();
                }
            }
        }
        if full_hide {
            self.trim_gpu_memory();
        }
    }

    fn stop_anim_timer(&mut self) {
        self.animating = false;
        self.last_anim_tick = None;
        self.anim_canvas_w = 0.0;
        self.anim_canvas_h = 0.0;
        self.release_transient_gpu_buffers(false);
        self.update_vsync_gate();
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_SPRING);
            }
        }
    }

    fn sync_live_timer(&mut self) {
        if self.hwnd.0.is_null() {
            return;
        }
        let need_tick = self.effective_visible()
            && !self.is_tucked()
            && (self.call_active
                || self.capture_recording
                || (self.view_state == IslandViewState::Expanded
                    && self.active_tab == IslandTab::Music
                    && self.media.status == "Playing"));
        let need_wave = self.effective_visible()
            && !self.is_tucked()
            && (self.media.status == "Playing" || self.call_active)
            && (self.view_state == IslandViewState::Resting
                || (self.view_state == IslandViewState::Expanded
                    && self.active_tab == IslandTab::Music
                    && (self.config.scrubber_style == "waveform" || self.media.status == "Playing")));
        self.wave_animating = need_wave;
        self.update_vsync_gate();
        unsafe {
            if need_tick {
                let _ = SetTimer(self.hwnd, TIMER_LIVE_TICK, 900, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_LIVE_TICK);
            }
            if need_wave && self.vsync_wake.is_none() {
                let _ = SetTimer(self.hwnd, TIMER_WAVEFORM, 50, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_WAVEFORM);
            }
        }
    }

    fn clamp_offset_x(&self, offset: i32, width: i32) -> i32 {
        let mon_w = (self.monitor_rect.right - self.monitor_rect.left).max(480);
        let max_off = ((mon_w - width) / 2 - 12).max(0);
        offset.clamp(-max_off, max_off)
    }

    fn refresh_dpi_scale(&mut self) {
        let mut scale = 1.0f32;
        unsafe {
            let mon = MonitorFromRect(&self.monitor_rect, MONITOR_DEFAULTTONEAREST);
            if !mon.is_invalid() {
                let mut dx = 96u32;
                let mut dy = 96u32;
                if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() && dx >= 96 {
                    scale = (dx as f32 / 96.0).clamp(1.0, 2.5);
                }
            }
        }
        self.dpi_scale = scale;
    }

    fn ensure_decoded_art(&mut self) {
        if self.decoded_art_gen == self.media.artwork_gen {
            return;
        }
        self.decoded_art_gen = self.media.artwork_gen;
        self.decoded_art = None;
        if let Some(ref mut gpu) = self.gpu {
            gpu.art_gpu_bmp = None;
            gpu.art_gpu_gen = 0;
        }
        if self.media.artwork_bytes.is_empty() {
            return;
        }
        let Some(ref wic) = self.wic else {
            return;
        };
        if let Some(thumb) = decode_image_bytes_to_bgra(wic, &self.media.artwork_bytes, 128, 128) {
            self.art_tint = sample_dominant_bgra(&thumb);
            if let Some(ref mut gpu) = self.gpu {
                let bp = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: windows::Win32::Graphics::Direct2D::D2D1_BITMAP_OPTIONS_NONE,
                    colorContext: std::mem::ManuallyDrop::new(None),
                };
                if let Ok(bmp) = unsafe {
                    gpu.d2d_ctx.CreateBitmap(
                        D2D_SIZE_U {
                            width: thumb.w,
                            height: thumb.h,
                        },
                        Some(thumb.bgra.as_ptr() as *const c_void),
                        thumb.w * 4,
                        &bp,
                    )
                } {
                    gpu.art_gpu_bmp = Some(bmp);
                    gpu.art_gpu_gen = self.media.artwork_gen;
                }
            }
            self.decoded_art = Some(thumb);
        }
    }

    fn ensure_shelf_thumbs(&mut self) {
        let Some(ref wic) = self.wic else {
            return;
        };
        let valid_ids: std::collections::HashSet<u64> =
            self.shelf_items.iter().map(|s| s.id).collect();
        self.shelf_thumbs.retain(|id, _| valid_ids.contains(id));

        for item in &self.shelf_items {
            if self.shelf_thumbs.contains_key(&item.id) {
                continue;
            }
            if !matches!(
                item.ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp"
            ) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&item.path) {
                if let Some(th) = decode_image_bytes_to_bgra(wic, &bytes, 64, 64) {
                    self.shelf_thumbs.insert(item.id, th);
                }
            }
        }
    }

    fn ensure_quick_app_icons(&mut self) {
        for app in &self.config.quick_apps {
            if app.exe_path.is_empty() || self.quick_app_icons.contains_key(&app.exe_path) {
                continue;
            }
            if let Some(th) = extract_exe_icon_bgra(&app.exe_path) {
                self.quick_app_icons.insert(app.exe_path.clone(), th);
            }
        }
    }

    fn resolve_colors(&self) -> (D2D1_COLOR_F, D2D1_COLOR_F, D2D1_COLOR_F, D2D1_COLOR_F, bool) {
        // (bg, fg, muted, accent, is_glass_specular)
        let custom_accent = if self.config.accent_hex.starts_with('#')
            && self.config.accent_hex.len() >= 7
        {
            Some(hex_color(&self.config.accent_hex, 1.0))
        } else {
            None
        };

        let (bg, fg, muted, base_accent, is_glass) = match self.config.theme.as_str() {
            "graphite" => (
                hex_color("#1B1B20", 0.96),
                hex_color("#FFFFFF", 1.0),
                hex_color("#A1A1AA", 1.0),
                hex_color("#FFFFFF", 0.92),
                false,
            ),
            "clear_glass" => (
                hex_color("#101014", 0.44),
                hex_color("#FFFFFF", 1.0),
                hex_color("#D1D1D6", 1.0),
                hex_color("#FFFFFF", 0.96),
                true,
            ),
            "clear" => (
                hex_color("#0E0E12", 0.28),
                hex_color("#FFFFFF", 1.0),
                hex_color("#E4E4E7", 1.0),
                hex_color("#FFFFFF", 0.98),
                true,
            ),
            "textured_glass" => (
                hex_color("#121216", 0.80),
                hex_color("#FFFFFF", 1.0),
                hex_color("#B4B4BE", 1.0),
                hex_color("#FFFFFF", 0.95),
                true,
            ),
            "acrylic" => (
                hex_color("#141418", 0.78),
                hex_color("#FFFFFF", 1.0),
                hex_color("#C4C4CC", 1.0),
                hex_color("#FFFFFF", 0.96),
                true,
            ),
            "aero" => (
                hex_color("#121C29", 0.60),
                hex_color("#FFFFFF", 1.0),
                hex_color("#CFE0F5", 1.0),
                hex_color("#60A5FA", 1.0),
                true,
            ),
            "liquid_glass" | "glass" => (
                hex_color(
                    "#101014",
                    if self.config.acrylic_backdrop { 0.68 } else { 0.72 },
                ),
                hex_color("#FFFFFF", 1.0),
                hex_color("#B4B4BE", 1.0),
                hex_color("#FFFFFF", 0.95),
                true,
            ),
            "midnight" => (
                hex_color("#0B1220", 0.96),
                hex_color("#F8FAFC", 1.0),
                hex_color("#94A3B8", 1.0),
                hex_color("#60A5FA", 1.0),
                false,
            ),
            "titanium" => (
                hex_color("#242427", 0.97),
                hex_color("#FAFAFA", 1.0),
                hex_color("#A1A1AA", 1.0),
                hex_color("#E4E4E7", 1.0),
                false,
            ),
            "forest" => (
                hex_color("#0B1914", 0.97),
                hex_color("#ECFDF5", 1.0),
                hex_color("#86EFAC", 0.82),
                hex_color("#34D399", 1.0),
                false,
            ),
            "sunset" => (
                hex_color("#231215", 0.97),
                hex_color("#FFF7ED", 1.0),
                hex_color("#FDBA74", 0.86),
                hex_color("#FB923C", 1.0),
                false,
            ),
            "rose" => (
                hex_color("#2B1822", 0.96),
                hex_color("#FFF5F9", 1.0),
                hex_color("#D8B4C4", 1.0),
                hex_color("#FB7185", 1.0),
                false,
            ),
            "peach" => (
                hex_color("#2B1F18", 0.96),
                hex_color("#FFF7F0", 1.0),
                hex_color("#DFC3B0", 1.0),
                hex_color("#FB923C", 1.0),
                false,
            ),
            "sakura" => (
                hex_color("#2E1E28", 0.96),
                hex_color("#FFF4FA", 1.0),
                hex_color("#E2C2D4", 1.0),
                hex_color("#F472B6", 1.0),
                false,
            ),
            "paper" => (
                hex_color("#F3F2EC", 0.98),
                hex_color("#0A0A0C", 1.0),
                hex_color("#52525B", 1.0),
                hex_color("#0A0A0C", 1.0),
                false,
            ),
            "play" => (
                hex_color("#151518", 0.98),
                hex_color("#F3F2EC", 1.0),
                hex_color("#A1A1AA", 1.0),
                hex_color("#D2F345", 1.0),
                false,
            ),
            "sync" => (
                hex_color("#0A0A0D", 0.97),
                hex_color("#FFFFFF", 1.0),
                hex_color("#A1A1AA", 1.0),
                hex_color(&self.pack_context.accent_color, 1.0),
                false,
            ),
            _ => (
                hex_color("#000000", 0.99),
                hex_color("#FFFFFF", 1.0),
                hex_color("#8E8E93", 1.0),
                hex_color("#FFFFFF", 0.94),
                false,
            ),
        };

        let accent = match self.config.theme.as_str() {
            "sync" => base_accent,
            "paper" | "play" | "rose" | "peach" | "sakura" | "midnight" | "titanium"
            | "forest" | "sunset" | "aero" => {
                if self.config.accent_hex.eq_ignore_ascii_case("#FFFFFF") {
                    base_accent
                } else {
                    custom_accent.unwrap_or(base_accent)
                }
            }
            _ => custom_accent.unwrap_or(base_accent),
        };

        (bg, fg, muted, accent, is_glass)
    }

    fn render(&mut self) {
        if self.hwnd.0.is_null() || !self.effective_visible() {
            if self.camera_mirror_active {
                self.camera_mirror_active = false;
                self.camera_frame = None;
                self.queue_action(IslandAction::StopCameraMirror);
            }
            return;
        }
        if self.camera_mirror_active
            && (self.view_state != IslandViewState::Expanded || self.active_tab != IslandTab::Audio)
        {
            self.camera_mirror_active = false;
            self.camera_frame = None;
            self.queue_action(IslandAction::StopCameraMirror);
        }
        self.ensure_decoded_art();
        if self.view_state == IslandViewState::Expanded {
            if self.active_tab == IslandTab::Shelf {
                self.ensure_shelf_thumbs();
            } else if self.active_tab == IslandTab::Capture {
                self.ensure_quick_app_icons();
            }
        }

        if self.gpu.is_some() && !self.visual_hwnd.0.is_null() {
            self.render_gpu();
        } else {
            self.render_cpu_fallback();
        }
    }

    /// One static DropIslandVisual rect for the whole process lifetime
    /// (changes only on startup, monitor change or DPI change).
    fn static_visual_rect(&self) -> (i32, i32, i32, i32) {
        let scale = self.dpi_scale.max(1.0);
        let mon_center_x =
            self.monitor_rect.left + (self.monitor_rect.right - self.monitor_rect.left) / 2;
        let vw = (((EXPANDED_W + EXPANDED_OVERSCAN_X * 2.0) * scale).round() as i32).max(120)
            & !1;
        let vh = (((EXPANDED_H + EXPANDED_OVERSCAN_TOP + EXPANDED_OVERSCAN_BOT) * scale).round()
            as i32)
            .max(70);
        (mon_center_x - vw / 2, self.monitor_rect.top, vw, vh)
    }

    fn render_gpu(&mut self) {
        let (Some(d2d), Some(dwrite)) = (self.d2d.clone(), self.dwrite.clone()) else {
            return;
        };

        let is_tucked = self.is_tucked();
        let surf_kind = if is_tucked {
            SurfaceKind::Obsidian
        } else {
            parse_surface(&self.config.theme)
        };
        let is_glass_mode = surf_kind != SurfaceKind::Obsidian;
        sync_capture_affinity(self.visual_hwnd, is_glass_mode, &mut self.wda_excluded);

        let scale = self.dpi_scale.max(1.0);
        let is_notch = self.config.style == "notch";
        let is_line = self.config.style == "line";
        let c = self.spring_content.val.clamp(0.0, 1.0);
        let body_w = self.spring_w.val.max(40.0);
        let body_h = self.spring_h.val.max(3.0);
        let cur_shoulder = if is_notch
            && !is_line
            && !is_tucked
            && self.view_state != IslandViewState::Expanded
            && body_h > 14.0
        {
            let w_frac = ((body_w - 188.0) / (388.0 - 188.0)).clamp(0.0, 1.0);
            6.0 + 4.0 * w_frac
        } else {
            0.0
        };
        let outer_w = body_w + cur_shoulder * 2.0;
        let (exp_bw, exp_bh) = self.expanded_size();
        let split_v = self.detached_split.val.clamp(0.0, 1.0);
        let (_, sec_act) = self.active_activities();
        let show_sec = split_v > 0.04
            && c < 0.25
            && !is_tucked
            && !is_line
            && body_h >= 24.0
            && sec_act.is_some();

        let clamped_off = self.clamp_offset_x(
            self.config.offset_x,
            (outer_w * scale).round() as i32,
        );
        let mon_center_x =
            self.monitor_rect.left + (self.monitor_rect.right - self.monitor_rect.left) / 2;
        let pill_w_px = ((outer_w * scale).round() as i32).max(40) & !1;
        let pill_h_px = (body_h * scale).round().max(4.0) as i32;
        let pill_x_px = mon_center_x + clamped_off - (pill_w_px / 2);
        let pill_y_px = self.monitor_rect.top + (self.spring_y.val * scale).round() as i32;
        let cur_pill_rect = (pill_x_px, pill_y_px, pill_w_px, pill_h_px);

        if !self.dirty && self.last_rect == cur_pill_rect && self.is_shown {
            return;
        }
        self.dirty = false;
        self.last_rect = cur_pill_rect;
        self.render_count = self.render_count.saturating_add(1);

        let fixed_expanded = self.view_state == IslandViewState::Expanded;
        // DropIslandVisual stays at ONE static rect; all states draw centered in this canvas.
        let (vis_x_px, vis_y_px, vis_w_px, vis_h_px) = self.static_visual_rect();
        let vis_actual_dip_w = (vis_w_px as f32) / scale;
        let vis_actual_dip_h = (vis_h_px as f32) / scale;
        let pill_y_in_canvas = self.spring_y.val;
        let pill_outer_x = (vis_actual_dip_w - outer_w) * 0.5 + (clamped_off as f32) / scale;
        let cur_vis_rect = (vis_x_px, vis_y_px, vis_w_px, vis_h_px);

        let vis_w_u = vis_w_px as u32;
        let vis_h_u = vis_h_px as u32;

        if is_glass_mode {
            let _ = self.backdrop.maybe_capture(
                vis_x_px,
                vis_y_px,
                vis_w_px,
                vis_h_px,
                self.animating || self.wave_animating,
                self.tracking_mouse || self.view_state == IslandViewState::Expanded,
            );
            if let Some(ref mut gpu) = self.gpu {
                gpu.glass.release_unused(surf_kind);
            }
        } else {
            let had_bg = !self.backdrop.pixels.is_empty();
            self.backdrop.clear();
            if let Some(ref mut gpu) = self.gpu {
                gpu.glass.release_all();
            }
            if had_bg {
                self.trim_gpu_memory();
            }
        }

        let (dcomp_dev, surf, dc2d, blur_opt, glass_ref, shadow_bmp, rest_bmp, exp_bmp, art_bmp, bg_gpu_bmp, bg_screen_rect) = {
            let Some(ref mut gpu) = self.gpu else {
                return;
            };
            unsafe {
                let bg_gpu_bmp = if is_glass_mode {
                    self.backdrop.ensure_gpu_bitmap(&gpu.d2d_ctx)
                } else {
                    None
                };
                if surf_kind == SurfaceKind::TexturedGlass && !is_tucked {
                    gpu.glass.prepare_grain_offscreen(&gpu.d2d_ctx);
                }
                let mut need_recreate = gpu.dcomp_surface.is_none()
                    || gpu.surface_w != vis_w_u
                    || gpu.surface_h != vis_h_u;
                if need_recreate {
                    match gpu.dcomp_device.CreateSurface(
                        vis_w_u,
                        vis_h_u,
                        DXGI_FORMAT_B8G8R8A8_UNORM,
                        DXGI_ALPHA_MODE_PREMULTIPLIED,
                    ) {
                        Ok(s) => {
                            if let Err(e) = gpu.dcomp_visual.SetContent(&s) {
                                self.fallback_to_cpu(&format!("DropIsland SetContent failed: {e}"));
                                self.render_cpu_fallback();
                                return;
                            }
                            gpu.dcomp_surface = Some(s);
                            gpu.surface_w = vis_w_u;
                            gpu.surface_h = vis_h_u;
                        }
                        Err(e) => {
                            if self.render_count <= 2 || self.consecutive_gpu_errors >= 2 {
                                self.fallback_to_cpu(&format!("DropIsland CreateSurface failed: {e}"));
                                self.render_cpu_fallback();
                            } else {
                                self.record_gpu_error(&format!("DropIsland CreateSurface failed: {e}"));
                            }
                            return;
                        }
                    }
                    need_recreate = false;
                }
                let _ = need_recreate;
                let shadow_bmp = ensure_target_bmp1(
                    &gpu.d2d_ctx,
                    &mut gpu.shadow_mask_bmp,
                    &mut gpu.shadow_mask_size,
                    vis_w_u,
                    vis_h_u,
                );
                let is_morph = c > 0.02 && c < 0.98;
                let rest_bmp = if is_morph && c < 0.42 {
                    let rw = (body_w * scale).ceil().max(40.0) as u32;
                    let rh = (body_h * scale).ceil().max(24.0) as u32;
                    ensure_target_bmp1(
                        &gpu.d2d_ctx,
                        &mut gpu.rest_offscreen_bmp,
                        &mut gpu.rest_offscreen_size,
                        rw,
                        rh,
                    )
                } else {
                    None
                };
                let exp_bmp = if is_morph && c > 0.25 {
                    let ew = (exp_bw * scale).ceil() as u32;
                    let eh = (exp_bh * scale).ceil() as u32;
                    ensure_target_bmp1(
                        &gpu.d2d_ctx,
                        &mut gpu.exp_offscreen_bmp,
                        &mut gpu.exp_offscreen_size,
                        ew,
                        eh,
                    )
                } else {
                    None
                };
                let Some(surf) = gpu.dcomp_surface.clone() else {
                    return;
                };
                let glass_ptr: *const GlassEffects = &gpu.glass;
                (
                    gpu.dcomp_device.clone(),
                    surf,
                    gpu.d2d_ctx.clone(),
                    gpu.blur_effect.clone(),
                    glass_ptr,
                    shadow_bmp,
                    rest_bmp,
                    exp_bmp,
                    gpu.art_gpu_bmp.clone(),
                    bg_gpu_bmp,
                    self.backdrop.screen_rect,
                )
            }
        };

        self.hit_rects.clear();

        unsafe {
            let rt_ctx: &ID2D1RenderTarget = &dc2d;
            let (bg, fg, muted, accent, is_glass) = self.resolve_colors();
            let is_paper = self.config.theme == "paper";
            let is_morph = c > 0.02 && c < 0.98;
            let off_scale_tf = Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: 0.0,
                M32: 0.0,
            };

            // PASS 1a: Solid mask for 2-layer GPU Gaussian blur drop shadow (1:1 physical pixels @ 96 DPI)
            let sec_x_dip = pill_outer_x + outer_w + 8.0 * split_v - (1.0 - split_v) * 18.0;
            let sec_y_dip = pill_y_in_canvas + (body_h - 36.0) * 0.5;
            let sec_rect_dip = D2D_RECT_F {
                left: sec_x_dip,
                top: sec_y_dip,
                right: sec_x_dip + 36.0,
                bottom: sec_y_dip + 36.0,
            };
            let mask_geo = build_island_shape_geometry(
                &d2d,
                pill_outer_x,
                pill_y_in_canvas,
                outer_w,
                body_h,
                cur_shoulder,
                self.spring_r.val.clamp(2.0, (body_h * 0.5).max(2.0)),
                is_notch && !is_line && !is_tucked && body_h > 14.0,
            );
            if let (Some(ref sbmp), Some(ref mgeo)) = (&shadow_bmp, &mask_geo) {
                dc2d.SetTarget(sbmp);
                dc2d.SetDpi(96.0, 96.0);
                dc2d.BeginDraw();
                dc2d.SetTransform(&off_scale_tf);
                dc2d.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));
                if !is_tucked {
                    if let Ok(black) = rt_ctx.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        },
                        None,
                    ) {
                        rt_ctx.FillGeometry(mgeo, &black, None);
                        if show_sec {
                            if let Some(sec_geo) = build_g2_squircle(&d2d, sec_rect_dip, 18.0) {
                                let sg: ID2D1Geometry = sec_geo.into();
                                rt_ctx.FillGeometry(&sg, &black, None);
                            }
                        }
                    }
                }
                if let Err(e) = dc2d.EndDraw(None, None) {
                    self.record_gpu_error(&format!("Island GPU shadow EndDraw failed: {e}"));
                }
                dc2d.SetTarget(None);
            }

            // PASS 1b: Pre-render offscreen content bitmaps ONLY during optical blur-dissolve morph
            let mut has_rest_off = false;
            if let Some(ref rbmp) = rest_bmp {
                dc2d.SetTarget(rbmp);
                dc2d.SetDpi(96.0, 96.0);
                dc2d.BeginDraw();
                dc2d.SetTransform(&off_scale_tf);
                dc2d.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));
                if self.view_state == IslandViewState::Alert
                    || (self.alert.is_some() && body_w >= 240.0 && body_h >= 34.0)
                {
                    self.draw_alert_content(rt_ctx, &dwrite, 0.0, body_w, body_h, fg, muted, accent);
                } else {
                    self.draw_resting_content(
                        &d2d, rt_ctx, &dwrite, 0.0, body_w, body_h, fg, muted, accent,
                    );
                }
                match dc2d.EndDraw(None, None) {
                    Ok(()) => has_rest_off = true,
                    Err(e) => self.record_gpu_error(&format!("Island GPU rest offscreen EndDraw failed: {e}")),
                }
                dc2d.SetTarget(None);
            }

            let mut has_exp_off = false;
            if let Some(ref ebmp) = exp_bmp {
                dc2d.SetTarget(ebmp);
                dc2d.SetDpi(96.0, 96.0);
                dc2d.BeginDraw();
                dc2d.SetTransform(&off_scale_tf);
                dc2d.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));
                let art_ctx = blur_opt
                    .as_ref()
                    .and_then(|bl| art_bmp.as_ref().map(|ab| (&dc2d, bl, ab)));
                self.draw_expanded_content(
                    &d2d, rt_ctx, &dwrite, art_ctx, 0.0, exp_bw, exp_bh, fg, muted, accent,
                );
                match dc2d.EndDraw(None, None) {
                    Ok(()) => has_exp_off = true,
                    Err(e) => self.record_gpu_error(&format!("Island GPU exp offscreen EndDraw failed: {e}")),
                }
                dc2d.SetTarget(None);
            }
            self.hit_rects.clear();

            // PASS 2: Final composite onto IDCompositionSurface @ 96 DPI (1:1 physical pixels + offset)
            let mut update_offset = POINT::default();
            let dxgi_surf: IDXGISurface = match surf.BeginDraw(None, &mut update_offset) {
                Ok(s) => s,
                Err(e) => {
                    if self.render_count <= 2 || self.consecutive_gpu_errors >= 2 {
                        self.fallback_to_cpu(&format!("Island surf.BeginDraw failed: {e}"));
                        self.render_cpu_fallback();
                    } else {
                        self.record_gpu_error(&format!("Island surf.BeginDraw failed: {e}"));
                    }
                    return;
                }
            };
            let bp = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let surf_bmp = match dc2d.CreateBitmapFromDxgiSurface(&dxgi_surf, Some(&bp)) {
                Ok(b) => b,
                Err(e) => {
                    if let Err(se) = surf.EndDraw() {
                        self.record_gpu_error(&format!("Island surf.EndDraw cleanup failed: {se}"));
                    }
                    if self.render_count <= 2 || self.consecutive_gpu_errors >= 2 {
                        self.fallback_to_cpu(&format!("Island CreateBitmapFromDxgiSurface failed: {e}"));
                        self.render_cpu_fallback();
                    } else {
                        self.record_gpu_error(&format!("Island CreateBitmapFromDxgiSurface failed: {e}"));
                    }
                    return;
                }
            };

            dc2d.SetTarget(&surf_bmp);
            dc2d.SetDpi(96.0, 96.0);
            dc2d.BeginDraw();
            dc2d.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            // Physical pixel atlas translation & DIP-to-pixel scaled base transform
            let pixel_tf = Matrix3x2::translation(update_offset.x as f32, update_offset.y as f32);
            let base_tf = off_scale_tf * pixel_tf;
            dc2d.SetTransform(&base_tf);
            dc2d.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: vis_actual_dip_w,
                    bottom: vis_actual_dip_h,
                },
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
            dc2d.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let full_bounds = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: vis_actual_dip_w,
                bottom: vis_actual_dip_h,
            };

            // Two-layer Apple GPU drop shadow (Ambient + Contact), rendered 1:1 in physical pixels
            if let (Some(ref sbmp), Some(ref blur)) = (&shadow_bmp, &blur_opt) {
                if !is_line {
                    dc2d.SetTransform(&pixel_tf);
                    blur.SetInput(0, sbmp, true);
                    let bm_soft: u32 = D2D1_BORDER_MODE_SOFT.0 as u32;
                    let _ = blur.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                        D2D1_PROPERTY_TYPE_ENUM,
                        &bm_soft.to_ne_bytes(),
                    );
                    if let Ok(out_img) = blur.GetOutput() {
                        let px_bounds = D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: vis_w_px as f32,
                            bottom: vis_h_px as f32,
                        };
                        // Ambient shadow: offsetY=+10*scale, stdDev=14.0*scale, alpha=0.42
                        let std_amb: f32 = 14.0 * scale;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                            D2D1_PROPERTY_TYPE_FLOAT,
                            &std_amb.to_ne_bytes(),
                        );
                        let lp_amb = D2D1_LAYER_PARAMETERS {
                            contentBounds: px_bounds,
                            geometricMask: std::mem::ManuallyDrop::new(None),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: 0.42,
                            opacityBrush: std::mem::ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS_NONE,
                        };
                        rt_ctx.PushLayer(&lp_amb, None);
                        dc2d.DrawImage(
                            &out_img,
                            Some(&D2D_POINT_2F {
                                x: 0.0,
                                y: 10.0 * scale,
                            }),
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                        rt_ctx.PopLayer();

                        // Contact shadow: offsetY=+2*scale, stdDev=3.0*scale, alpha=0.55
                        let std_con: f32 = 3.0 * scale;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                            D2D1_PROPERTY_TYPE_FLOAT,
                            &std_con.to_ne_bytes(),
                        );
                        let lp_con = D2D1_LAYER_PARAMETERS {
                            contentBounds: px_bounds,
                            geometricMask: std::mem::ManuallyDrop::new(None),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: 0.55,
                            opacityBrush: std::mem::ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS_NONE,
                        };
                        rt_ctx.PushLayer(&lp_con, None);
                        dc2d.DrawImage(
                            &out_img,
                            Some(&D2D_POINT_2F {
                                x: 0.0,
                                y: 2.0 * scale,
                            }),
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                        rt_ctx.PopLayer();
                    }
                    dc2d.SetTransform(&base_tf);
                }
            }

            // Surface body (Prismatic Liquid Glass / Clear Glass / Textured Glass / OLED #000000 + Detached Secondary Pill)
            let glass_effects = &*glass_ref;
            let rad = self.spring_r.val.clamp(2.0, (body_h * 0.5).max(2.0));
            let clip_geo: Option<ID2D1Geometry> = if is_glass_mode && !is_line {
                let shape_geo = build_island_shape_geometry(
                    &d2d,
                    pill_outer_x + if is_notch { 0.0 } else { 0.5 },
                    pill_y_in_canvas + if is_notch { 0.0 } else { 0.5 },
                    if is_notch { outer_w } else { (body_w - 1.0).max(4.0) },
                    if is_notch { body_h } else { (body_h - 1.0).max(4.0) },
                    cur_shoulder,
                    rad,
                    is_notch && body_h > 14.0,
                );
                if let Some(ref geo) = shape_geo {
                    let card_rect = D2D_RECT_F {
                        left: pill_outer_x,
                        top: pill_y_in_canvas,
                        right: pill_outer_x + outer_w,
                        bottom: pill_y_in_canvas + body_h,
                    };
                    let cur_pt = self
                        .cursor_local
                        .map(|(lx, ly)| (pill_outer_x + lx, pill_y_in_canvas + ly));
                    glass_effects.draw_gpu_surface(
                        &dc2d,
                        rt_ctx,
                        &d2d,
                        surf_kind,
                        card_rect,
                        rad,
                        geo,
                        scale,
                        bg_gpu_bmp.as_ref(),
                        bg_screen_rect,
                        self.backdrop.avg_luminance,
                        vis_x_px as f32 + pill_outer_x * scale,
                        vis_y_px as f32 + pill_y_in_canvas * scale,
                        cur_pt,
                        bg,
                        hex_color("#FFFFFF", 0.24),
                        1.0,
                    );
                }
                shape_geo
            } else if is_notch && !is_line && !is_tucked && body_h > 14.0 {
                let r_bot = self.spring_r.val.clamp(4.0, (body_h * 0.5).max(4.0));
                draw_notch_surface(
                    &d2d,
                    rt_ctx,
                    pill_outer_x,
                    pill_y_in_canvas,
                    outer_w,
                    body_h,
                    cur_shoulder,
                    r_bot,
                    bg,
                    is_glass,
                    is_paper,
                )
            } else if is_tucked {
                // Translucent tucked hairline draws its own contrast-safe pill + outline in draw_resting_pill.
                None
            } else {
                draw_pill_surface(
                    &d2d,
                    rt_ctx,
                    pill_outer_x + 0.5,
                    pill_y_in_canvas + 0.5,
                    (body_w - 1.0).max(4.0),
                    (body_h - 1.0).max(4.0),
                    rad,
                    bg,
                    is_glass,
                    is_paper,
                )
            };

            if show_sec {
                if let Some(sec_kind) = sec_act {
                    if let Some(sec_path) = build_g2_squircle(&d2d, sec_rect_dip, 18.0) {
                        let sec_geo: ID2D1Geometry = sec_path.into();
                        let slp = D2D1_LAYER_PARAMETERS {
                            contentBounds: full_bounds,
                            geometricMask: std::mem::ManuallyDrop::new(None),
                            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            maskTransform: Matrix3x2::identity(),
                            opacity: split_v,
                            opacityBrush: std::mem::ManuallyDrop::new(None),
                            layerOptions: D2D1_LAYER_OPTIONS_NONE,
                        };
                        rt_ctx.PushLayer(&slp, None);
                        if is_glass_mode {
                            glass_effects.draw_gpu_surface(
                                &dc2d,
                                rt_ctx,
                                &d2d,
                                surf_kind,
                                sec_rect_dip,
                                18.0,
                                &sec_geo,
                                scale,
                                bg_gpu_bmp.as_ref(),
                                bg_screen_rect,
                                self.backdrop.avg_luminance,
                                vis_x_px as f32 + sec_rect_dip.left * scale,
                                vis_y_px as f32 + sec_rect_dip.top * scale,
                                None,
                                bg,
                                hex_color("#FFFFFF", 0.24),
                                1.0,
                            );
                        } else {
                            if let Ok(br) = rt_ctx.CreateSolidColorBrush(&bg, None) {
                                rt_ctx.FillGeometry(&sec_geo, &br, None);
                            }
                            if let Some(rim_brush) = create_rim_brush(
                                rt_ctx,
                                sec_rect_dip.top,
                                sec_rect_dip.bottom,
                                false,
                                is_paper,
                            ) {
                                rt_ctx.DrawGeometry(&sec_geo, &rim_brush, 0.75, None);
                            }
                        }
                        self.draw_secondary_pill_icon(
                            &d2d,
                            rt_ctx,
                            sec_kind,
                            sec_rect_dip.left + 18.0,
                            sec_rect_dip.top + 18.0,
                            fg,
                            accent,
                        );
                        rt_ctx.PopLayer();
                        let sec_hit_x = sec_rect_dip.left - pill_outer_x;
                        let sec_hit_y = sec_rect_dip.top - pill_y_in_canvas;
                        self.hit_rects.push(HitRect {
                            rect: D2D_RECT_F {
                                left: sec_hit_x,
                                top: sec_hit_y,
                                right: sec_hit_x + 36.0,
                                bottom: sec_hit_y + 36.0,
                            },
                            id: HitId::SecondaryPill,
                        });
                    }
                }
            }

            let mut pushed_clip = false;
            if let Some(geo) = clip_geo {
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: full_bounds,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geo)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt_ctx.PushLayer(&lp, None);
                let _ = std::mem::ManuallyDrop::into_inner(lp.geometricMask);
                pushed_clip = true;
            }

            // Translate into DropIslandInput local space so self.hit_rects match input HWND (0..outer_w, 0..body_h)
            let local_tf = Matrix3x2::translation(pill_outer_x, pill_y_in_canvas) * base_tf;
            let local_pixel_tf = Matrix3x2::translation(
                pill_outer_x * scale,
                pill_y_in_canvas * scale,
            ) * pixel_tf;
            dc2d.SetTransform(&local_tf);
            let bx = cur_shoulder;

            if body_h >= 24.0 && body_w >= 140.0 {
                let gx = bx + 11.0;
                let gy = if body_h > 60.0 { 16.0 } else { body_h * 0.5 - 4.0 };
                if self.hover_grip || self.dragging_bezel {
                    draw_six_dot_grip(rt_ctx, gx, gy, muted);
                }
                self.hit_rects.push(HitRect {
                    rect: D2D_RECT_F {
                        left: gx - 6.0,
                        top: gy - 6.0,
                        right: gx + 14.0,
                        bottom: gy + 14.0,
                    },
                    id: HitId::GripDrag,
                });
            }

            let cx = bx + body_w * 0.5;
            let cy_local = body_h * 0.5;

            if !is_morph {
                if c <= 0.02 && (body_h >= 24.0 || is_tucked || is_line) {
                    if self.view_state == IslandViewState::Alert
                        || (self.alert.is_some() && body_w >= 240.0 && body_h >= 34.0)
                    {
                        self.draw_alert_content(
                            rt_ctx, &dwrite, bx, body_w, body_h, fg, muted, accent,
                        );
                    } else {
                        self.draw_resting_content(
                            &d2d, rt_ctx, &dwrite, bx, body_w, body_h, fg, muted, accent,
                        );
                    }
                } else if c >= 0.98 && body_w >= 260.0 && body_h >= 120.0 {
                    let exp_bx = cx - exp_bw * 0.5;
                    let art_ctx = blur_opt
                        .as_ref()
                        .and_then(|bl| art_bmp.as_ref().map(|ab| (&dc2d, bl, ab)));
                    self.draw_expanded_content(
                        &d2d, rt_ctx, &dwrite, art_ctx, exp_bx, exp_bw, exp_bh, fg, muted, accent,
                    );
                }
            } else {
                // Optical Blur-Dissolve Content Morph during transition (1:1 physical-pixel composite)
                if has_rest_off {
                    if let (Some(ref rbmp), Some(ref blur)) = (&rest_bmp, &blur_opt) {
                        let rest_fade = (1.0 - (c / 0.42)).clamp(0.0, 1.0);
                        let rest_scale = 0.94 + 0.06 * rest_fade;
                        blur.SetInput(0, rbmp, true);
                        let std_dev: f32 = (c * 5.0).clamp(0.0, 5.0) * scale;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                            D2D1_PROPERTY_TYPE_FLOAT,
                            &std_dev.to_ne_bytes(),
                        );
                        let bm_soft: u32 = D2D1_BORDER_MODE_SOFT.0 as u32;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                            D2D1_PROPERTY_TYPE_ENUM,
                            &bm_soft.to_ne_bytes(),
                        );
                        if let Ok(out_img) = blur.GetOutput() {
                            let lp = D2D1_LAYER_PARAMETERS {
                                contentBounds: D2D_RECT_F {
                                    left: 0.0,
                                    top: 0.0,
                                    right: outer_w,
                                    bottom: body_h,
                                },
                                geometricMask: std::mem::ManuallyDrop::new(None),
                                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                maskTransform: Matrix3x2::identity(),
                                opacity: rest_fade,
                                opacityBrush: std::mem::ManuallyDrop::new(None),
                                layerOptions: D2D1_LAYER_OPTIONS_NONE,
                            };
                            rt_ctx.PushLayer(&lp, None);
                            dc2d.SetTransform(
                                &(scale_translate_around(
                                    rest_scale,
                                    body_w * 0.5 * scale,
                                    cy_local * scale,
                                    bx * scale,
                                    0.0,
                                ) * local_pixel_tf),
                            );
                            dc2d.DrawImage(
                                &out_img,
                                None,
                                None,
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                D2D1_COMPOSITE_MODE_SOURCE_OVER,
                            );
                            dc2d.SetTransform(&local_tf);
                            rt_ctx.PopLayer();
                        }
                    }
                }

                if has_exp_off && body_w >= 220.0 && body_h >= 70.0 {
                    if let (Some(ref ebmp), Some(ref blur)) = (&exp_bmp, &blur_opt) {
                        let exp_alpha = ((c - 0.25) / 0.75).clamp(0.0, 1.0);
                        let exp_scale = 0.94 + 0.06 * exp_alpha;
                        let exp_dy = 6.0 * (1.0 - exp_alpha);
                        let exp_bx = cx - exp_bw * 0.5;
                        blur.SetInput(0, ebmp, true);
                        let std_dev: f32 = ((1.0 - c) * 5.0).clamp(0.0, 5.0) * scale;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                            D2D1_PROPERTY_TYPE_FLOAT,
                            &std_dev.to_ne_bytes(),
                        );
                        let bm_soft: u32 = D2D1_BORDER_MODE_SOFT.0 as u32;
                        let _ = blur.SetValue(
                            D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                            D2D1_PROPERTY_TYPE_ENUM,
                            &bm_soft.to_ne_bytes(),
                        );
                        if let Ok(out_img) = blur.GetOutput() {
                            let lp = D2D1_LAYER_PARAMETERS {
                                contentBounds: D2D_RECT_F {
                                    left: 0.0,
                                    top: 0.0,
                                    right: outer_w,
                                    bottom: body_h.max(exp_bh),
                                },
                                geometricMask: std::mem::ManuallyDrop::new(None),
                                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                maskTransform: Matrix3x2::identity(),
                                opacity: exp_alpha,
                                opacityBrush: std::mem::ManuallyDrop::new(None),
                                layerOptions: D2D1_LAYER_OPTIONS_NONE,
                            };
                            rt_ctx.PushLayer(&lp, None);
                            dc2d.SetTransform(
                                &(scale_translate_around(
                                    exp_scale,
                                    exp_bw * 0.5 * scale,
                                    exp_bh * 0.5 * scale,
                                    exp_bx * scale,
                                    exp_dy * scale,
                                ) * local_pixel_tf),
                            );
                            dc2d.DrawImage(
                                &out_img,
                                None,
                                None,
                                D2D1_INTERPOLATION_MODE_LINEAR,
                                D2D1_COMPOSITE_MODE_SOURCE_OVER,
                            );
                            dc2d.SetTransform(&local_tf);
                            rt_ctx.PopLayer();
                        }
                    }
                }
            }

            dc2d.SetTransform(&base_tf);
            if pushed_clip {
                rt_ctx.PopLayer();
            }
            dc2d.PopAxisAlignedClip();

            let mut frame_err: Option<String> = None;
            if let Err(e) = dc2d.EndDraw(None, None) {
                frame_err = Some(format!("Island GPU D2D EndDraw failed: {e}"));
            }
            dc2d.SetTarget(None);
            drop(surf_bmp);
            drop(dxgi_surf);
            if let Err(e) = surf.EndDraw() {
                if frame_err.is_none() {
                    frame_err = Some(format!("Island surf.EndDraw failed: {e}"));
                }
            }
            if let Err(e) = dcomp_dev.Commit() {
                if frame_err.is_none() {
                    frame_err = Some(format!("Island DComposition Commit failed: {e}"));
                }
            }

            if let Some(err_msg) = frame_err {
                if self.render_count <= 2 || self.consecutive_gpu_errors >= 2 {
                    self.fallback_to_cpu(&err_msg);
                    self.render_cpu_fallback();
                } else {
                    self.record_gpu_error(&err_msg);
                }
                return;
            }
            self.consecutive_gpu_errors = 0;

            // Update DropIslandVisual bounds first, then keep DropIslandInput strictly ABOVE it in Z-order
            let vis_changed = !self.is_shown || self.last_visual_rect != cur_vis_rect;
            if vis_changed {
                if !self.is_shown {
                    let _ = ShowWindow(self.visual_hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    self.visual_hwnd,
                    HWND_TOPMOST,
                    vis_x_px,
                    vis_y_px,
                    vis_w_px,
                    vis_h_px,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.last_visual_rect = cur_vis_rect;
            }

            let input_extra_w = if !is_tucked && c <= 0.02 && show_sec && split_v > 0.85 {
                (44.0 * scale).round() as i32
            } else {
                0
            };
            let cur_input_rect = if fixed_expanded {
                // Full expanded card rect (+6px bottom hover cushion), locked during tab switches.
                let iw = ((EXPANDED_W * scale).ceil() as i32).max(40);
                let ih = (EXPANDED_H * scale).ceil() as i32
                    + (EXPANDED_INPUT_CUSHION_PX * scale).ceil() as i32;
                let vis_center_x = vis_x_px + vis_w_px / 2;
                let ix = vis_center_x + clamped_off - (iw / 2);
                let iy = self.monitor_rect.top + (self.spring_y.val * scale).round() as i32;
                (ix, iy, iw, ih)
            } else if is_tucked {
                // Strictly 90x4 logical px at the extreme top edge (y=0..4px) so Chrome tabs/titlebars
                // below y>=4px are 100% click-through and never disturbed.
                let iw = (90.0 * scale).round() as i32;
                let ih = (4.0 * scale).round().max(4.0) as i32;
                let ix = mon_center_x + clamped_off - (iw / 2);
                (ix, self.monitor_rect.top, iw, ih)
            } else {
                (pill_x_px, pill_y_px, pill_w_px + input_extra_w, pill_h_px)
            };
            let should_sync_input = !self.animating || !self.is_shown || self.dragging_bezel;
            if should_sync_input && (cur_input_rect != self.last_input_rect || !self.is_shown || vis_changed) {
                if !self.is_shown {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    cur_input_rect.0,
                    cur_input_rect.1,
                    cur_input_rect.2,
                    cur_input_rect.3,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = InvalidateRect(self.hwnd, None, true);
                self.last_input_rect = cur_input_rect;
            } else if vis_changed {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            self.is_shown = true;
        }

        // Release temporary blur-dissolve offscreen targets as soon as the morph settles.
        if !(c > 0.02 && c < 0.98) {
            if let Some(ref mut gpu) = self.gpu {
                gpu.rest_offscreen_bmp = None;
                gpu.exp_offscreen_bmp = None;
                gpu.rest_offscreen_size = (0, 0);
                gpu.exp_offscreen_size = (0, 0);
            }
        }
    }

    fn render_cpu_fallback(&mut self) {
        let (Some(d2d), Some(wic), Some(dwrite)) =
            (self.d2d.clone(), self.wic.clone(), self.dwrite.clone())
        else {
            return;
        };

        let is_tucked = self.is_tucked();
        let surf_kind = if is_tucked {
            SurfaceKind::Obsidian
        } else {
            parse_surface(&self.config.theme)
        };
        let is_glass_mode = surf_kind != SurfaceKind::Obsidian;
        sync_capture_affinity(self.hwnd, is_glass_mode, &mut self.wda_excluded);

        let scale = self.dpi_scale.max(1.0);
        let is_notch = self.config.style == "notch";
        let is_line = self.config.style == "line";
        let c = self.spring_content.val.clamp(0.0, 1.0);
        let body_w = self.spring_w.val.max(40.0);
        let body_h = self.spring_h.val.max(3.0);
        let cur_shoulder = if is_notch
            && !is_line
            && !is_tucked
            && self.view_state != IslandViewState::Expanded
            && body_h > 14.0
        {
            let w_frac = ((body_w - 188.0) / (388.0 - 188.0)).clamp(0.0, 1.0);
            6.0 + 4.0 * w_frac
        } else {
            0.0
        };
        let outer_w = body_w + cur_shoulder * 2.0;
        let (exp_bw, exp_bh) = self.expanded_size();

        let in_canvas = self.animating && self.anim_canvas_w > 0.0 && self.anim_canvas_h > 0.0;
        let (dip_total_w, dip_total_h, top_y, pill_y) = if in_canvas {
            let cw = self.anim_canvas_w.max(outer_w);
            let ch = self
                .anim_canvas_h
                .max(self.spring_y.val.max(0.0) + body_h);
            (cw, ch, self.monitor_rect.top, self.spring_y.val)
        } else {
            let ty = self.monitor_rect.top + (self.spring_y.val * scale).round() as i32;
            (outer_w, body_h, ty, 0.0)
        };

        let mut total_w = (dip_total_w * scale).round() as i32;
        total_w = (total_w.max(40)) & !1;
        let total_h = (dip_total_h * scale).round().max(6.0) as i32;
        let actual_dip_w = (total_w as f32) / scale;
        let actual_dip_h = (total_h as f32) / scale;
        let pill_outer_x = if in_canvas {
            (actual_dip_w - outer_w) * 0.5
        } else {
            0.0
        };

        let clamped_off = self.clamp_offset_x(
            self.config.offset_x,
            (outer_w * scale).round() as i32,
        );
        let mon_center_x =
            self.monitor_rect.left + (self.monitor_rect.right - self.monitor_rect.left) / 2;
        let dst_x = mon_center_x + clamped_off - (total_w / 2);

        let cur_rect = (dst_x, top_y, total_w, total_h);
        if !self.dirty && self.last_rect == cur_rect {
            return;
        }
        self.dirty = false;
        self.last_rect = cur_rect;
        self.render_count = self.render_count.saturating_add(1);

        let total_w_u = total_w as u32;
        let total_h_u = total_h as u32;

        self.hit_rects.clear();
        if is_glass_mode {
            let _ = self.backdrop.maybe_capture(
                dst_x,
                top_y,
                total_w,
                total_h,
                self.animating || self.wave_animating,
                self.tracking_mouse || self.view_state == IslandViewState::Expanded,
            );
        } else {
            self.backdrop.clear();
        }

        unsafe {
            let Ok(wic_bmp) = wic.CreateBitmap(
                total_w_u,
                total_h_u,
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
                dpiX: 96.0 * scale,
                dpiY: 96.0 * scale,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };

            let Ok(rt) = d2d.CreateWicBitmapRenderTarget(&wic_bmp, &rt_props) else {
                return;
            };

            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            rt.BeginDraw();
            rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let (bg, fg, muted, accent, is_glass) = self.resolve_colors();
            let is_paper = self.config.theme == "paper";
            let clip_bounds = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: actual_dip_w,
                bottom: actual_dip_h,
            };

            let clip_geo: Option<ID2D1Geometry> = if is_glass_mode && !is_line {
                let rad = self.spring_r.val.clamp(2.0, (body_h * 0.5).max(2.0));
                let card_rect = D2D_RECT_F {
                    left: pill_outer_x + 0.5,
                    top: pill_y + 0.5,
                    right: pill_outer_x + outer_w - 0.5,
                    bottom: pill_y + body_h - 0.5,
                };
                draw_software_glass_surface(
                    &rt,
                    &d2d,
                    Some(&self.backdrop),
                    surf_kind,
                    card_rect,
                    rad,
                    dst_x + (pill_outer_x * scale).round() as i32,
                    top_y + (pill_y * scale).round() as i32,
                    scale,
                    bg,
                    hex_color("#FFFFFF", 0.24),
                    1.0,
                );
                build_island_shape_geometry(
                    &d2d,
                    pill_outer_x,
                    pill_y,
                    outer_w,
                    body_h,
                    cur_shoulder,
                    rad,
                    is_notch && body_h > 14.0,
                )
            } else if is_notch && !is_line && !is_tucked && body_h > 14.0 {
                let r_bot = self.spring_r.val.clamp(4.0, (body_h * 0.5).max(4.0));
                draw_notch_surface(
                    &d2d,
                    &rt,
                    pill_outer_x,
                    pill_y,
                    outer_w,
                    body_h,
                    cur_shoulder,
                    r_bot,
                    bg,
                    is_glass,
                    is_paper,
                )
            } else if is_tucked {
                None
            } else {
                let rad = self.spring_r.val.clamp(2.0, (body_h * 0.5).max(2.0));
                draw_pill_surface(
                    &d2d,
                    &rt,
                    pill_outer_x + 0.5,
                    pill_y + 0.5,
                    (body_w - 1.0).max(4.0),
                    (body_h - 1.0).max(4.0),
                    rad,
                    bg,
                    is_glass,
                    is_paper,
                )
            };

            let mut pushed_clip = false;
            if let Some(geo) = clip_geo {
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: clip_bounds,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geo)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt.PushLayer(&lp, None);
                let _ = std::mem::ManuallyDrop::into_inner(lp.geometricMask);
                pushed_clip = true;
            }

            let bx = pill_outer_x + cur_shoulder;
            if body_h >= 24.0 && body_w >= 140.0 {
                let gx = bx + 11.0;
                let gy = pill_y + if body_h > 60.0 { 16.0 } else { body_h * 0.5 - 4.0 };
                if self.hover_grip || self.dragging_bezel {
                    draw_six_dot_grip(&rt, gx, gy, muted);
                }
                self.hit_rects.push(HitRect {
                    rect: D2D_RECT_F {
                        left: gx - 6.0,
                        top: gy - 6.0,
                        right: gx + 14.0,
                        bottom: gy + 14.0,
                    },
                    id: HitId::GripDrag,
                });
            }

            let cx = bx + body_w * 0.5;
            let cy_local = body_h * 0.5;

            if c < 0.35 && body_h >= 24.0 {
                let rest_fade = (1.0 - (c / 0.35)).clamp(0.0, 1.0);
                let rest_scale = 0.94 + 0.06 * rest_fade;
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: clip_bounds,
                    geometricMask: std::mem::ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: rest_fade,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                let mut prev_r_tf = Matrix3x2::default();
                rt.GetTransform(&mut prev_r_tf);
                rt.PushLayer(&lp, None);
                rt.SetTransform(&(scale_translate_around(rest_scale, cx, cy_local, 0.0, pill_y) * prev_r_tf));
                if self.view_state == IslandViewState::Alert
                    || (self.alert.is_some() && body_w >= 240.0 && body_h >= 34.0)
                {
                    self.draw_alert_content(&rt, &dwrite, bx, body_w, body_h, fg, muted, accent);
                } else {
                    self.draw_resting_content(
                        &d2d, &rt, &dwrite, bx, body_w, body_h, fg, muted, accent,
                    );
                }
                rt.SetTransform(&prev_r_tf);
                rt.PopLayer();
            }

            if c > 0.30 && body_w >= 220.0 && body_h >= 100.0 {
                let exp_alpha = ((c - 0.30) / 0.70).clamp(0.0, 1.0);
                let exp_scale = 0.94 + 0.06 * exp_alpha;
                let exp_dy = 6.0 * (1.0 - exp_alpha);
                let exp_bx = cx - exp_bw * 0.5;
                let lp = D2D1_LAYER_PARAMETERS {
                    contentBounds: clip_bounds,
                    geometricMask: std::mem::ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: exp_alpha,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                let mut prev_e_tf = Matrix3x2::default();
                rt.GetTransform(&mut prev_e_tf);
                rt.PushLayer(&lp, None);
                rt.SetTransform(&(scale_translate_around(
                    exp_scale,
                    cx,
                    exp_bh * 0.5,
                    0.0,
                    pill_y + exp_dy,
                ) * prev_e_tf));
                self.draw_expanded_content(
                    &d2d, &rt, &dwrite, None, exp_bx, exp_bw, exp_bh, fg, muted, accent,
                );
                rt.SetTransform(&prev_e_tf);
                rt.PopLayer();
            }

            if pushed_clip {
                rt.PopLayer();
            }

            if let Err(e) = rt.EndDraw(None, None) {
                log_warn(&format!("Island D2D EndDraw failed: {e}"));
                return;
            }

            let stride = total_w_u * 4;
            let mut pixels = vec![0u8; (stride * total_h_u) as usize];
            if wic_bmp
                .CopyPixels(std::ptr::null(), stride, &mut pixels)
                .is_err()
            {
                return;
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: total_w,
                    biHeight: -total_h,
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

            let old_obj = SelectObject(mem_dc, hbmp);
            let pt_dst = POINT { x: dst_x, y: top_y };
            let size = SIZE {
                cx: total_w,
                cy: total_h,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            if !self.is_shown {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.is_shown = true;
            }
            let _ = UpdateLayeredWindow(
                self.hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );

            SelectObject(mem_dc, old_obj);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
    }

    unsafe fn draw_secondary_pill_icon(
        &self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        kind: ActivityKind,
        cx: f32,
        cy: f32,
        fg: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
    ) {
        let track = hex_color("#2C2C2E", 1.0);
        match kind {
            ActivityKind::Media => {
                if self.config.resting_music_style == "waveform" {
                    let eq_col = self.boosted_art_accent(accent);
                    for i in 0..4 {
                        let w = (self.waveform_phase + (i as f32) * 1.1).sin() * 0.5 + 0.5;
                        let h_bar = 4.0 + w * 9.0;
                        fill_rounded_rect(
                            rt,
                            cx - 7.5 + (i as f32) * 4.4,
                            cy - h_bar * 0.5,
                            2.4,
                            h_bar,
                            1.2,
                            eq_col,
                        );
                    }
                } else {
                    draw_vinyl_disc(
                        d2d,
                        rt,
                        cx,
                        cy,
                        11.5,
                        self.vinyl_angle,
                        self.boosted_art_accent(accent),
                    );
                }
            }
            ActivityKind::FocusTimer => {
                let total_p = (if self.focus.pomodoro_phase == "break" {
                    self.focus.break_min
                } else {
                    self.focus.focus_min
                }
                .max(1)
                    * 60) as f32;
                let frac = 1.0 - (self.focus.remaining_sec as f32 / total_p).clamp(0.0, 1.0);
                let amber = hex_color("#F59E0B", 1.0);
                stroke_arc_ring(d2d, rt, cx, cy, 9.5, 2.3, frac, track, amber);
                fill_circle(rt, cx, cy, 2.5, amber);
            }
            ActivityKind::Call => {
                let col = if self.mic_muted {
                    hex_color("#FF3B30", 1.0)
                } else {
                    hex_color("#34C759", 1.0)
                };
                draw_nav_icon_sized(rt, d2d, 9, cx, cy, 14.0, col, true);
            }
            ActivityKind::Capture | ActivityKind::ObsStream => {
                let red = hex_color("#FF3B30", 1.0);
                stroke_circle(rt, cx, cy, 8.5, 1.5, D2D1_COLOR_F { a: 0.45, ..red });
                fill_circle(rt, cx, cy, 4.5, red);
            }
            ActivityKind::Beam => {
                draw_airdrop_rings(d2d, rt, cx, cy, 15.0, hex_color("#0A84FF", 1.0));
            }
            ActivityKind::AgentAttn | ActivityKind::AgentRun => {
                let col = if kind == ActivityKind::AgentAttn {
                    hex_color("#F59E0B", 1.0)
                } else {
                    hex_color("#34C759", 1.0)
                };
                stroke_arc_ring(d2d, rt, cx, cy, 9.0, 2.2, 0.72, track, col);
                fill_circle(rt, cx, cy, 2.5, col);
            }
            ActivityKind::BatteryLow => {
                fill_circle(rt, cx, cy, 4.5, hex_color("#FF453A", 1.0));
            }
            ActivityKind::Dnd => {
                draw_moon_icon(d2d, rt, cx, cy, 14.0, hex_color("#818CF8", 1.0));
            }
        }
        let _ = fg;
    }

    unsafe fn draw_resting_content(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
    ) {
        if self.is_tucked() || bh < 18.0 {
            // Adaptive titlebar-blended hairline (90x3.5 logical px) that matches the open app beneath it.
            let bar_w = 90.0f32;
            let bar_h = 3.5f32;
            let bar_x = bx + bw * 0.5 - bar_w * 0.5;
            let bar_y = 0.75f32;
            let (sr, sg, sb) = self.tuck_titlebar_rgb;
            let (fr, fg_c, fb) = (sr as f32 / 255.0, sg as f32 / 255.0, sb as f32 / 255.0);
            let luma = 0.2126 * fr + 0.7152 * fg_c + 0.0722 * fb;
            let (fill_col, rim_col) = if luma < 0.50 {
                (
                    D2D1_COLOR_F {
                        r: fr + (1.0 - fr) * 0.34,
                        g: fg_c + (1.0 - fg_c) * 0.34,
                        b: fb + (1.0 - fb) * 0.34,
                        a: 0.78,
                    },
                    D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.16,
                    },
                )
            } else {
                (
                    D2D1_COLOR_F {
                        r: fr * 0.52,
                        g: fg_c * 0.52,
                        b: fb * 0.52,
                        a: 0.68,
                    },
                    D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.14,
                    },
                )
            };
            fill_rounded_rect(rt, bar_x, bar_y, bar_w, bar_h, 1.75, fill_col);
            stroke_rounded_rect(
                rt,
                bar_x - 0.5,
                bar_y - 0.5,
                bar_w + 1.0,
                bar_h + 1.0,
                2.25,
                0.75,
                rim_col,
            );
            return;
        }
        let cy = bh * 0.5;
        let ring_track = hex_color("#2C2C2E", 1.0);

        if self.capture_recording {
            let rec_col = hex_color("#FF3B30", 1.0);
            fill_circle(rt, bx + 18.0, cy, 4.5, rec_col);
            let rm = self.capture_rec_seconds / 60;
            let rs = self.capture_rec_seconds % 60;
            draw_text_aligned_ex(
                rt,
                dwrite,
                &format!("{rm}:{rs:02}"),
                bx + 28.0,
                0.0,
                48.0,
                bh,
                &self.ui_font,
                12.5,
                600,
                rec_col,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                true,
                None,
            );
            draw_text_aligned(
                rt,
                dwrite,
                "Recording",
                bx + 74.0,
                0.0,
                bw - 108.0,
                bh,
                &self.ui_font,
                12.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            fill_squircle_rect(
                d2d,
                rt,
                bx + bw - 26.0,
                cy - 8.5,
                17.0,
                17.0,
                4.5,
                hex_color("#FFFFFF", 0.16),
            );
            fill_circle(rt, bx + bw - 17.5, cy, 2.8, rec_col);
            self.hit_rects.push(HitRect {
                rect: D2D_RECT_F {
                    left: bx + 10.0,
                    top: 0.0,
                    right: bx + bw,
                    bottom: bh,
                },
                id: HitId::CaptureRecordToggle,
            });
            return;
        }
        if let Some(attn) = self
            .agent_sessions
            .iter()
            .find(|s| s.status == "needs_input")
        {
            let warn_col = hex_color("#F59E0B", 1.0);
            fill_circle(rt, bx + 18.0, cy, 4.0, warn_col);
            draw_text_aligned(
                rt,
                dwrite,
                &attn.badge,
                bx + 28.0,
                0.0,
                bw - 92.0,
                bh,
                &self.ui_font,
                12.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                "INPUT",
                bx + bw - 62.0,
                0.0,
                50.0,
                bh,
                &self.mono_font,
                10.0,
                600,
                warn_col,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
            return;
        }
        if self.stream.recording {
            let rec_col = hex_color("#FF3B30", 1.0);
            fill_circle(rt, bx + 18.0, cy, 4.5, rec_col);
            draw_text_aligned(
                rt,
                dwrite,
                if self.stream.record_paused { "Paused" } else { "OBS" },
                bx + 28.0,
                0.0,
                76.0,
                bh,
                &self.ui_font,
                12.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let tc = if self.stream.record_timecode.is_empty() {
                "REC".to_string()
            } else {
                self.stream.record_timecode.clone()
            };
            draw_text_aligned_ex(
                rt,
                dwrite,
                &tc,
                bx + bw - 84.0,
                0.0,
                70.0,
                bh,
                &self.ui_font,
                12.0,
                500,
                rec_col,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                None,
            );
            return;
        }
        if self.stream.streaming {
            let live_col = hex_color("#34C759", 1.0);
            fill_circle(rt, bx + 18.0, cy, 4.0, live_col);
            draw_text_aligned(
                rt,
                dwrite,
                "Live",
                bx + 28.0,
                0.0,
                70.0,
                bh,
                &self.ui_font,
                12.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let tc = if self.stream.stream_timecode.is_empty() {
                "ON AIR".to_string()
            } else {
                self.stream.stream_timecode.clone()
            };
            draw_text_aligned_ex(
                rt,
                dwrite,
                &tc,
                bx + bw - 84.0,
                0.0,
                70.0,
                bh,
                &self.ui_font,
                11.5,
                500,
                live_col,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                None,
            );
            return;
        }
        if let Some(ref exp) = self.stream.active_export {
            if exp.status == "running" {
                let pct = (exp.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
                fill_circle(rt, bx + 18.0, cy, 4.0, accent);
                draw_text_aligned(
                    rt,
                    dwrite,
                    &exp.app,
                    bx + 28.0,
                    0.0,
                    bw - 98.0,
                    bh,
                    &self.ui_font,
                    12.0,
                    600,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                draw_text_aligned_ex(
                    rt,
                    dwrite,
                    &format!("{pct}%"),
                    bx + bw - 68.0,
                    0.0,
                    34.0,
                    bh,
                    &self.ui_font,
                    11.5,
                    500,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                    true,
                    None,
                );
                stroke_arc_ring(d2d, rt, bx + bw - 21.0, cy, 8.5, 2.4, exp.progress, ring_track, accent);
                return;
            }
        }
        if self.call_active {
            let dot_col = if self.mic_muted {
                hex_color("#FF3B30", 1.0)
            } else {
                hex_color("#34C759", 1.0)
            };
            fill_circle(rt, bx + 17.0, cy, 4.0, dot_col);
            let mins = self.call_seconds / 60;
            let secs = self.call_seconds % 60;
            draw_text_aligned_ex(
                rt,
                dwrite,
                &format!("{mins}:{secs:02}"),
                bx + 26.0,
                0.0,
                52.0,
                bh,
                &self.ui_font,
                12.5,
                600,
                dot_col,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                true,
                None,
            );
            // Symmetrical miniature waveform right
            let wx = bx + bw - 44.0;
            for i in 0..7 {
                let amp = (self.waveform_phase * 1.3 + (i as f32 - 3.0).abs() * 0.9)
                    .sin()
                    .abs()
                    * 0.55
                    + 0.25;
                let h_bar = 3.0 + amp * 10.0;
                fill_rounded_rect(rt, wx + (i as f32) * 4.5, cy - h_bar * 0.5, 2.0, h_bar, 1.0, fg);
            }
            return;
        }

        if self.media.status == "Playing" {
            // Left: 22x22 G2 squircle artwork + subtle title
            let tx_left;
            if let Some(ref art) = self.decoded_art {
                draw_bgra_thumb_rounded(
                    d2d,
                    rt,
                    art,
                    D2D_RECT_F {
                        left: bx + 10.0,
                        top: cy - 11.0,
                        right: bx + 32.0,
                        bottom: cy + 11.0,
                    },
                    6.0,
                );
                tx_left = bx + 38.0;
            } else {
                fill_squircle_rect(d2d, rt, bx + 10.0, cy - 10.0, 20.0, 20.0, 6.0, accent);
                tx_left = bx + 36.0;
            }
            let right_reserve = if self.config.resting_music_style == "waveform" {
                38.0
            } else {
                38.0
            };
            draw_text_aligned_ex(
                rt,
                dwrite,
                &self.media.title,
                tx_left,
                0.0,
                (bw - (tx_left - bx) - right_reserve).max(40.0),
                bh,
                &self.ui_font,
                12.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
                Some(-0.012),
            );
            let eq_col = self.boosted_art_accent(accent);
            if self.config.resting_music_style == "waveform" {
                let sym_weights: [f32; 5] = [0.42, 0.72, 1.0, 0.72, 0.42];
                let eq_start_x = bx + bw - 31.0;
                for i in 0..5 {
                    let phase =
                        (self.waveform_phase + (i as f32 - 2.0).abs() * 0.9).sin() * 0.5 + 0.5;
                    let amp = sym_weights[i] * (0.48 + 0.52 * phase);
                    let h_bar = 4.0 + amp * 11.0;
                    fill_rounded_rect(
                        rt,
                        eq_start_x + (i as f32) * 4.2,
                        cy - h_bar * 0.5,
                        2.2,
                        h_bar,
                        1.1,
                        fg,
                    );
                }
            } else {
                // Reference-matched spinning 26x26 metallic vinyl disc on the right
                draw_vinyl_disc(d2d, rt, bx + bw - 18.0, cy, 13.0, self.vinyl_angle, eq_col);
            }
            return;
        }

        if self.focus.pomodoro_running {
            let amber = hex_color("#F59E0B", 1.0);
            let amber_bg = hex_color("#F59E0B", 0.22);
            // Reference-matched circular amber pause + dark close badge on left, "Timer 0:21" on right
            fill_circle(rt, bx + 19.0, cy, 11.0, amber_bg);
            fill_rounded_rect(rt, bx + 16.0, cy - 4.0, 2.2, 8.0, 1.0, amber);
            fill_rounded_rect(rt, bx + 19.8, cy - 4.0, 2.2, 8.0, 1.0, amber);
            draw_text_aligned(
                rt,
                dwrite,
                "Timer",
                bx + 36.0,
                0.0,
                56.0,
                bh,
                &self.ui_font,
                11.5,
                500,
                amber,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let pm = self.focus.remaining_sec / 60;
            let ps = self.focus.remaining_sec % 60;
            draw_text_aligned_ex(
                rt,
                dwrite,
                &format!("{pm}:{ps:02}"),
                bx + bw - 74.0,
                0.0,
                60.0,
                bh,
                &self.ui_font,
                16.0,
                500,
                amber,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                None,
            );
            return;
        }

        if let Some(run) = self.agent_sessions.iter().find(|s| s.status == "running") {
            let col = hex_color(&run.accent_hex, 1.0);
            fill_circle(rt, bx + 18.0, cy, 3.8, col);
            draw_text_aligned(
                rt,
                dwrite,
                &run.badge,
                bx + 28.0,
                0.0,
                bw - 68.0,
                bh,
                &self.ui_font,
                12.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            if run.progress > 0.01 {
                stroke_arc_ring(d2d, rt, bx + bw - 21.0, cy, 8.5, 2.4, run.progress, ring_track, col);
            } else {
                draw_text_aligned(
                    rt,
                    dwrite,
                    "LIVE",
                    bx + bw - 54.0,
                    0.0,
                    42.0,
                    bh,
                    &self.mono_font,
                    9.5,
                    600,
                    col,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                );
            }
            return;
        }

        if self.beam.active {
            let blue = hex_color("#0A84FF", 1.0);
            draw_airdrop_rings(d2d, rt, bx + 20.0, cy, 16.0, blue);
            let files_txt = if self.shelf_items.is_empty() {
                "Drop Beam".to_string()
            } else {
                format!("Beam · {}", self.shelf_items.len())
            };
            draw_text_aligned(
                rt,
                dwrite,
                &files_txt,
                bx + 34.0,
                0.0,
                bw - 70.0,
                bh,
                &self.ui_font,
                12.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            stroke_arc_ring(
                d2d,
                rt,
                bx + bw - 19.0,
                cy,
                8.5,
                2.3,
                if self.beam.paired_count > 0 { 0.85 } else { 0.35 },
                ring_track,
                blue,
            );
            return;
        }

        if self.has_battery && !self.ac_online && self.battery_pct <= 20 {
            let coral = hex_color("#FF453A", 1.0);
            draw_text_aligned(
                rt,
                dwrite,
                "Low Battery",
                bx + 16.0,
                0.0,
                96.0,
                bh,
                &self.ui_font,
                11.5,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned_ex(
                rt,
                dwrite,
                &format!("{}%", self.battery_pct),
                bx + bw - 56.0,
                0.0,
                40.0,
                bh,
                &self.ui_font,
                11.5,
                600,
                coral,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                true,
                None,
            );
            return;
        }

        if self.dnd_active {
            let indigo = hex_color("#818CF8", 1.0);
            draw_moon_icon(d2d, rt, bx + 18.0, cy, 13.5, indigo);
            draw_text_aligned(
                rt,
                dwrite,
                "Focus",
                bx + 32.0,
                0.0,
                72.0,
                bh,
                &self.ui_font,
                12.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                "On",
                bx + bw - 48.0,
                0.0,
                32.0,
                bh,
                &self.ui_font,
                11.5,
                600,
                indigo,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
            return;
        }

        // Idle resting: quiet capsule with crisp tabular clock
        let lt = GetLocalTime();
        let time_str = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
        draw_text_aligned_ex(
            rt,
            dwrite,
            &time_str,
            bx + 12.0,
            0.0,
            bw - 24.0,
            bh,
            &self.ui_font,
            12.5,
            500,
            D2D1_COLOR_F { a: 0.72, ..fg },
            DWRITE_TEXT_ALIGNMENT_CENTER,
            true,
            None,
        );
    }

    unsafe fn draw_alert_content(
        &mut self,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
    ) {
        let cy = bh * 0.5;
        let is_paper = self.config.theme == "paper";
        let subtle_pill = if is_paper {
            hex_color("#000000", 0.08)
        } else {
            hex_color("#FFFFFF", 0.12)
        };
        let active_text = if is_paper {
            hex_color("#FFFFFF", 1.0)
        } else {
            hex_color("#0A0A0C", 1.0)
        };

        if let Some(ref pend) = self.beam.pending_device {
            fill_circle(rt, bx + 26.0, cy, 4.5, accent);
            draw_text_aligned(
                rt,
                dwrite,
                &format!("Pair {}?", pend.device),
                bx + 36.0,
                0.0,
                bw - 178.0,
                bh,
                &self.ui_font,
                11.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let allow_r = D2D_RECT_F {
                left: bx + bw - 134.0,
                top: 9.0,
                right: bx + bw - 74.0,
                bottom: bh - 9.0,
            };
            let deny_r = D2D_RECT_F {
                left: bx + bw - 68.0,
                top: 9.0,
                right: bx + bw - 12.0,
                bottom: bh - 9.0,
            };
            fill_rounded_rect(rt, allow_r.left, allow_r.top, 60.0, bh - 18.0, 11.0, fg);
            draw_text_aligned(
                rt,
                dwrite,
                "ALLOW",
                allow_r.left,
                allow_r.top,
                60.0,
                bh - 18.0,
                &self.mono_font,
                9.5,
                600,
                active_text,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            fill_rounded_rect(rt, deny_r.left, deny_r.top, 56.0, bh - 18.0, 11.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "DENY",
                deny_r.left,
                deny_r.top,
                56.0,
                bh - 18.0,
                &self.mono_font,
                9.5,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: allow_r, id: HitId::BeamApprove });
            self.hit_rects.push(HitRect { rect: deny_r, id: HitId::BeamDeny });
            return;
        }

        if let Some(ref rem) = self.focus.active_reminder_alert {
            fill_circle(rt, bx + 26.0, cy, 4.5, accent);
            draw_text_aligned(
                rt,
                dwrite,
                &rem.title,
                bx + 36.0,
                0.0,
                bw - 178.0,
                bh,
                &self.ui_font,
                11.0,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let done_r = D2D_RECT_F {
                left: bx + bw - 134.0,
                top: 9.0,
                right: bx + bw - 78.0,
                bottom: bh - 9.0,
            };
            let snz_r = D2D_RECT_F {
                left: bx + bw - 72.0,
                top: 9.0,
                right: bx + bw - 12.0,
                bottom: bh - 9.0,
            };
            fill_rounded_rect(rt, done_r.left, done_r.top, 56.0, bh - 18.0, 11.0, fg);
            draw_text_aligned(
                rt,
                dwrite,
                "DONE",
                done_r.left,
                done_r.top,
                56.0,
                bh - 18.0,
                &self.mono_font,
                9.5,
                600,
                active_text,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            fill_rounded_rect(rt, snz_r.left, snz_r.top, 60.0, bh - 18.0, 11.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "+10M",
                snz_r.left,
                snz_r.top,
                60.0,
                bh - 18.0,
                &self.mono_font,
                9.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: done_r, id: HitId::AlertRemDone(rem.id) });
            self.hit_rects.push(HitRect { rect: snz_r, id: HitId::AlertRemSnooze(rem.id) });
            return;
        }

        let (title, sub, dot_col) = if let Some(ref al) = self.alert {
            let col = if al.accent_hex.starts_with('#') {
                hex_color(&al.accent_hex, 1.0)
            } else {
                accent
            };
            (al.title.as_str(), al.subtitle.as_str(), col)
        } else {
            ("Drop", "Ready", accent)
        };

        fill_circle(rt, bx + 28.0, cy, 5.0, dot_col);
        draw_text_aligned(
            rt,
            dwrite,
            title,
            bx + 40.0,
            0.0,
            110.0,
            bh,
            &self.ui_font,
            11.5,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        draw_text_aligned(
            rt,
            dwrite,
            sub,
            bx + 150.0,
            0.0,
            bw - 166.0,
            bh,
            &self.mono_font,
            10.0,
            400,
            muted,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
    }

    unsafe fn draw_expanded_content(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        gpu_art_blur: Option<(&ID2D1DeviceContext, &ID2D1Effect, &ID2D1Bitmap1)>,
        bx: f32,
        bw: f32,
        bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
    ) {
        let is_paper = self.config.theme == "paper";
        let subtle_pill = if is_paper {
            hex_color("#000000", 0.06)
        } else {
            hex_color("#161618", 0.96)
        };
        let active_pill = fg;
        let active_text = if is_paper {
            hex_color("#FFFFFF", 1.0)
        } else {
            hex_color("#000000", 1.0)
        };

        // Whisper-quiet layout: ZERO top-bar icon clutter!
        // Utility tabs keep a clean quiet label header; Music starts directly at top pad 22px.
        if self.active_tab != IslandTab::Music {
            let tab_title = match self.active_tab {
                IslandTab::Controls => "Controls",
                IslandTab::Bento => "Widgets",
                IslandTab::Shelf => "File Shelf",
                IslandTab::Clipboard => "Clipboard",
                IslandTab::Audio => "Audio",
                IslandTab::Agents => "Agents",
                IslandTab::Capture => "Capture",
                IslandTab::Alerts => "Alerts",
                IslandTab::Web => "Web & Beam",
                IslandTab::Music => "",
            };
            let has_cal = self.active_tab == IslandTab::Bento && self.calendar_next.is_some();
            draw_text_aligned_ex(
                rt,
                dwrite,
                tab_title,
                bx + 22.0,
                14.0,
                if has_cal { 110.0 } else { bw - 44.0 },
                22.0,
                &self.ui_font,
                12.5,
                600,
                D2D1_COLOR_F { a: 0.72, ..fg },
                if has_cal {
                    DWRITE_TEXT_ALIGNMENT_LEADING
                } else {
                    DWRITE_TEXT_ALIGNMENT_CENTER
                },
                false,
                Some(-0.010),
            );
            if has_cal {
                if let Some(ref ev) = self.calendar_next.clone() {
                    let has_url = !ev.meeting_url.is_empty();
                    let pill_w = 240.0;
                    let pill_x = bx + bw - 20.0 - pill_w;
                    let pill_y = 14.0;
                    fill_rounded_rect(rt, pill_x, pill_y, pill_w, 22.0, 11.0, subtle_pill);
                    let dot_c = if ev.is_live {
                        hex_color("#22C55E", 1.0)
                    } else if ev.is_soon {
                        accent
                    } else {
                        muted
                    };
                    fill_circle(rt, pill_x + 11.0, pill_y + 11.0, 3.0, dot_c);
                    let text_w = if has_url { pill_w - 64.0 } else { pill_w - 24.0 };
                    let summary = format!("{} · {}", ev.title, ev.countdown_label);
                    draw_text_aligned(
                        rt,
                        dwrite,
                        &summary,
                        pill_x + 18.0,
                        pill_y,
                        text_w,
                        22.0,
                        &self.ui_font,
                        10.0,
                        500,
                        fg,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    );
                    if has_url {
                        let jr = D2D_RECT_F {
                            left: pill_x + pill_w - 44.0,
                            top: pill_y + 2.0,
                            right: pill_x + pill_w - 2.0,
                            bottom: pill_y + 20.0,
                        };
                        fill_rounded_rect(rt, jr.left, jr.top, 42.0, 18.0, 9.0, active_pill);
                        draw_text_aligned(
                            rt,
                            dwrite,
                            "Join",
                            jr.left,
                            jr.top,
                            42.0,
                            18.0,
                            &self.ui_font,
                            9.0,
                            600,
                            active_text,
                            DWRITE_TEXT_ALIGNMENT_CENTER,
                        );
                        self.hit_rects.push(HitRect {
                            rect: jr,
                            id: HitId::CalendarJoin,
                        });
                    }
                }
            }
        }

        let tab_f = self.tab_fade.val.clamp(0.85, 1.0);
        let mut prev_tf = Matrix3x2::identity();
        let mut pushed_tab_fade = false;
        if tab_f < 0.999 {
            let u = ((tab_f - 0.85) / 0.15).clamp(0.0, 1.0);
            let s_tab = 0.985 + 0.015 * u;
            let op_tab = 0.45 + 0.55 * u;
            rt.GetTransform(&mut prev_tf);
            let body_top = if self.active_tab == IslandTab::Music { 0.0 } else { 40.0 };
            let lp = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F {
                    left: bx,
                    top: body_top,
                    right: bx + bw,
                    bottom: NAV_CONTENT_MAX_Y,
                },
                geometricMask: std::mem::ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: op_tab,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            rt.PushLayer(&lp, None);
            let tab_tf = scale_translate_around(
                s_tab,
                bx + bw * 0.5,
                body_top + (NAV_CONTENT_MAX_Y - body_top) * 0.5,
                0.0,
                0.0,
            );
            rt.SetTransform(&(tab_tf * prev_tf));
            pushed_tab_fade = true;
        }

        match self.active_tab {
            IslandTab::Music => self.draw_music_tab_v2(
                d2d,
                rt,
                dwrite,
                gpu_art_blur,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Web => self.draw_web_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Alerts => self.draw_alerts_tab(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Agents => {
                let sub_tabs = [(0u8, "Agents", 64.0f32), (1u8, "OBS & Export", 94.0f32)];
                let mut sx = bx + 22.0;
                for (idx, lbl, sw) in sub_tabs {
                    let r = D2D_RECT_F {
                        left: sx,
                        top: 42.0,
                        right: sx + sw,
                        bottom: 62.0,
                    };
                    let sel = self.agents_subtab == idx;
                    fill_rounded_rect(
                        rt,
                        r.left,
                        r.top,
                        sw,
                        20.0,
                        10.0,
                        if sel { active_pill } else { subtle_pill },
                    );
                    draw_text_aligned(
                        rt,
                        dwrite,
                        lbl,
                        r.left,
                        r.top,
                        sw,
                        20.0,
                        &self.ui_font,
                        10.0,
                        600,
                        if sel { active_text } else { muted },
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    );
                    self.hit_rects.push(HitRect {
                        rect: r,
                        id: HitId::AgentsSubTab(idx),
                    });
                    sx += sw + 6.0;
                }
                let clr_r = D2D_RECT_F {
                    left: bx + bw - 66.0,
                    top: 42.0,
                    right: bx + bw - 22.0,
                    bottom: 62.0,
                };
                fill_rounded_rect(rt, clr_r.left, clr_r.top, 44.0, 20.0, 10.0, subtle_pill);
                draw_text_aligned(
                    rt,
                    dwrite,
                    "Clear",
                    clr_r.left,
                    clr_r.top,
                    44.0,
                    20.0,
                    &self.ui_font,
                    9.5,
                    500,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                );
                let clr_id = if self.agents_subtab == 1 {
                    HitId::ProgressClear
                } else {
                    HitId::AgentClearAll
                };
                self.hit_rects.push(HitRect {
                    rect: clr_r,
                    id: clr_id,
                });
                if self.agents_subtab == 1 {
                    self.draw_stream_tab(
                        d2d,
                        rt,
                        dwrite,
                        bx,
                        bw,
                        bh,
                        fg,
                        muted,
                        accent,
                        subtle_pill,
                        active_pill,
                        active_text,
                    );
                } else {
                    self.draw_agents_tab(
                        d2d,
                        rt,
                        dwrite,
                        bx,
                        bw,
                        bh,
                        fg,
                        muted,
                        accent,
                        subtle_pill,
                        active_pill,
                        active_text,
                    );
                }
            }
            IslandTab::Shelf => self.draw_shelf_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Clipboard => self.draw_clipboard_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Bento => self.draw_bento_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Controls => self.draw_controls_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
            IslandTab::Capture => self.draw_capture_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
            ),
            IslandTab::Audio => self.draw_audio_tab_v2(
                d2d,
                rt,
                dwrite,
                bx,
                bw,
                bh,
                fg,
                muted,
                accent,
                subtle_pill,
                active_pill,
                active_text,
            ),
        }
        if pushed_tab_fade {
            rt.SetTransform(&prev_tf);
            rt.PopLayer();
        }

        // Fixed always-visible monochrome bottom nav (single source of truth: compute_nav_rects)
        let unread_alerts = self.notifications.iter().any(|n| n.unread);
        for (tab, r) in self.compute_nav_rects_filtered(bx, 0.0, bw, bh) {
            let cx_i = (r.left + r.right) * 0.5;
            let cy_i = (r.top + r.bottom) * 0.5;
            let is_sel = self.active_tab == tab;
            let is_hov = self.hover_hit == Some(tab_hit_id(tab));
            let icon_idx = PAGER_TABS
                .iter()
                .find(|(t, _, _)| *t == tab)
                .map(|(_, i, _)| *i)
                .unwrap_or(0);
            if is_sel || is_hov {
                fill_rounded_rect(
                    rt,
                    cx_i - 15.0,
                    cy_i - 12.0,
                    30.0,
                    24.0,
                    12.0,
                    D2D1_COLOR_F {
                        a: if is_sel { 0.15 } else { 0.08 },
                        ..fg
                    },
                );
            }
            let on_glass = crate::glass_material::is_glass_surface(&self.config.theme);
            let col = if is_sel || is_hov {
                fg
            } else if on_glass {
                D2D1_COLOR_F { a: 0.78, ..fg }
            } else {
                D2D1_COLOR_F { a: 0.65, ..muted }
            };
            draw_nav_icon_sized(rt, d2d, icon_idx, cx_i, cy_i, 15.0, col, is_sel);
            if tab == IslandTab::Alerts && unread_alerts && !is_sel {
                fill_circle(rt, cx_i + 7.0, cy_i - 6.0, 2.0, accent);
            }
            self.hit_rects.push(HitRect {
                rect: r,
                id: tab_hit_id(tab),
            });
        }
        let gear_r = self.compute_nav_gear_rect_filtered(bx, 0.0, bw, bh);
        let gear_hov = self.hover_hit == Some(HitId::TileStudio);
        draw_nav_icon_sized(
            rt,
            d2d,
            10,
            (gear_r.left + gear_r.right) * 0.5,
            (gear_r.top + gear_r.bottom) * 0.5,
            15.0,
            if gear_hov {
                fg
            } else {
                D2D1_COLOR_F { a: 0.55, ..muted }
            },
            false,
        );
        self.hit_rects.push(HitRect {
            rect: gear_r,
            id: HitId::TileStudio,
        });
    }

    unsafe fn draw_focus_tab(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        let pill_bg = hex_color("#1C1C1E", 1.0);
        let track_col = hex_color("#262628", 1.0);
        let total_p = (if self.focus.pomodoro_phase == "break" {
            self.focus.break_min
        } else {
            self.focus.focus_min
        }
        .max(1)
            * 60) as f32;
        let frac = 1.0 - (self.focus.remaining_sec as f32 / total_p).clamp(0.0, 1.0);
        let p_mins = self.focus.remaining_sec / 60;
        let p_secs = self.focus.remaining_sec % 60;
        let metric = if p_mins >= 60 {
            format!("{}h {}min", p_mins / 60, p_mins % 60)
        } else {
            format!("{:02}:{:02}", p_mins, p_secs)
        };
        let phase_sub = if self.focus.pomodoro_running {
            format!("{} · Active", self.focus.pomodoro_phase)
        } else {
            format!("{} · Paused", self.focus.pomodoro_phase)
        };

        tabs::draw_hero_live_activity_card(
            d2d,
            rt,
            dwrite,
            &self.ui_font,
            &self.mono_font,
            bx + 22.0,
            40.0,
            bw - 44.0,
            "FOC",
            "Focus Timer",
            &phase_sub,
            &metric,
            frac,
            fg,
            muted,
            accent,
            pill_bg,
            track_col,
        );

        let btn_y = 108.0;
        let btns = [
            (
                bx + 22.0,
                if self.focus.pomodoro_running { "||" } else { "▶" },
                true,
                HitId::TimerToggle,
            ),
            (bx + 52.0, "↺", false, HitId::TimerReset),
            (bx + 82.0, "📌", false, HitId::PinWidget(1)),
        ];
        for (x, lbl, is_pri, hid) in btns {
            let r = D2D_RECT_F {
                left: x,
                top: btn_y,
                right: x + 24.0,
                bottom: btn_y + 24.0,
            };
            fill_circle(
                rt,
                x + 12.0,
                btn_y + 12.0,
                12.0,
                if is_pri { active_pill } else { pill_bg },
            );
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                r.left,
                r.top,
                24.0,
                24.0,
                &self.mono_font,
                9.5,
                700,
                if is_pri { active_text } else { fg },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: r, id: hid });
        }

        // Compact stopwatch strip right of the action buttons
        fill_rounded_rect(rt, bx + 116.0, 108.0, bw - 138.0, 24.0, 12.0, subtle_pill);
        let ms = self.focus.stopwatch_ms;
        let sw_m = (ms / 60_000) % 100;
        let sw_s = (ms / 1000) % 60;
        let sw_cs = (ms % 1000) / 10;
        draw_text_aligned(
            rt,
            dwrite,
            &format!("{sw_m:02}:{sw_s:02}.{sw_cs:02}"),
            bx + 124.0,
            108.0,
            76.0,
            24.0,
            &self.mono_font,
            9.5,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        let sw_right = bx + bw - 24.0;
        let sw_btns = [
            (
                sw_right - 38.0,
                38.0,
                if self.focus.stopwatch_running { "Stop" } else { "Run" },
                true,
                HitId::SwToggle,
            ),
            (sw_right - 74.0, 32.0, "Lap", false, HitId::SwLap),
            (sw_right - 106.0, 28.0, "Clr", false, HitId::SwReset),
        ];
        for (x, w, lbl, pri, hid) in sw_btns {
            let sr = D2D_RECT_F {
                left: x,
                top: 112.0,
                right: x + w,
                bottom: 130.0,
            };
            fill_rounded_rect(
                rt,
                sr.left,
                sr.top,
                w,
                18.0,
                9.0,
                if pri { active_pill } else { pill_bg },
            );
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                sr.left,
                sr.top,
                w,
                18.0,
                &self.ui_font,
                8.5,
                600,
                if pri { active_text } else { muted },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: sr, id: hid });
        }
    }

    unsafe fn draw_agents_tab(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        _active_pill: D2D1_COLOR_F,
        _active_text: D2D1_COLOR_F,
    ) {
        let count = self.agent_sessions.len();
        if count == 0 {
            draw_text_aligned(
                rt,
                dwrite,
                "No active AI agents · Hook 127.0.0.1:47832",
                bx + 22.0,
                88.0,
                bw - 44.0,
                28.0,
                &self.ui_font,
                11.5,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            return;
        }

        let pill_bg = hex_color("#1C1C1E", 1.0);
        let track_col = hex_color("#262628", 1.0);
        if count == 1 {
            let s = &self.agent_sessions[0];
            let b_col = hex_color(&s.accent_hex, 1.0);
            let metric = if s.tokens_used >= 1000 {
                format!("{:.1}k tokens", s.tokens_used as f32 / 1000.0)
            } else if s.tokens_used > 0 {
                format!("{} tokens", s.tokens_used)
            } else {
                format!("{} · {}%", s.status, (s.progress.clamp(0.0, 1.0) * 100.0).round() as u32)
            };
            tabs::draw_hero_live_activity_card(
                d2d,
                rt,
                dwrite,
                &self.ui_font,
                &self.mono_font,
                bx + 22.0,
                66.0,
                bw - 44.0,
                &s.badge.chars().take(3).collect::<String>().to_ascii_uppercase(),
                &s.badge,
                &s.task,
                &metric,
                s.progress,
                fg,
                muted,
                b_col,
                pill_bg,
                track_col,
            );
            let foc_r = D2D_RECT_F {
                left: bx + 22.0,
                top: 128.0,
                right: bx + 76.0,
                bottom: 144.0,
            };
            fill_rounded_rect(rt, foc_r.left, foc_r.top, 54.0, 16.0, 8.0, pill_bg);
            draw_text_aligned(
                rt,
                dwrite,
                "Focus",
                foc_r.left,
                foc_r.top,
                54.0,
                16.0,
                &self.ui_font,
                9.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: foc_r,
                id: HitId::AgentFocus(0),
            });
            let dis_r = D2D_RECT_F {
                left: bx + 82.0,
                top: 128.0,
                right: bx + 98.0,
                bottom: 144.0,
            };
            fill_circle(rt, dis_r.left + 8.0, 136.0, 8.0, pill_bg);
            draw_text_aligned(
                rt,
                dwrite,
                "×",
                dis_r.left,
                dis_r.top,
                16.0,
                16.0,
                &self.mono_font,
                9.5,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: dis_r,
                id: HitId::AgentDismiss(0),
            });
            return;
        }

        let max_scroll = count.saturating_sub(2);
        if self.agent_scroll > max_scroll {
            self.agent_scroll = max_scroll;
        }
        let start = self.agent_scroll;
        let row_w = bw - 44.0;
        for (i, idx) in (start..(start + 2).min(count)).enumerate() {
            let s = &self.agent_sessions[idx];
            let ry = 68.0 + (i as f32) * 38.0;
            fill_squircle_rect(d2d, rt, bx + 22.0, ry, row_w, 34.0, 12.0, subtle_pill);
            let dot_col = match s.status.as_str() {
                "needs_input" => hex_color("#F59E0B", 1.0),
                "running" => hex_color("#22C55E", 1.0),
                "error" => hex_color("#EF4444", 1.0),
                _ => muted,
            };
            fill_circle(rt, bx + 32.0, ry + 11.0, 3.0, dot_col);
            let b_col = hex_color(&s.accent_hex, 1.0);
            draw_text_aligned(
                rt,
                dwrite,
                &s.badge,
                bx + 40.0,
                ry + 3.0,
                64.0,
                15.0,
                &self.ui_font,
                10.0,
                600,
                b_col,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            draw_text_aligned(
                rt,
                dwrite,
                &s.task,
                bx + 106.0,
                ry + 3.0,
                row_w - 190.0,
                15.0,
                &self.ui_font,
                10.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let prog = s.progress.clamp(0.0, 1.0);
            fill_rounded_rect(rt, bx + 40.0, ry + 23.0, 120.0, 3.0, 1.5, track_col);
            if prog > 0.01 {
                fill_rounded_rect(
                    rt,
                    bx + 40.0,
                    ry + 23.0,
                    (120.0 * prog).max(3.0),
                    3.0,
                    1.5,
                    accent,
                );
            }
            let foc_r = D2D_RECT_F {
                left: bx + bw - 76.0,
                top: ry + 8.0,
                right: bx + bw - 48.0,
                bottom: ry + 26.0,
            };
            fill_rounded_rect(rt, foc_r.left, foc_r.top, 28.0, 18.0, 9.0, pill_bg);
            draw_text_aligned(
                rt,
                dwrite,
                "Foc",
                foc_r.left,
                foc_r.top,
                28.0,
                18.0,
                &self.ui_font,
                8.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: foc_r,
                id: HitId::AgentFocus(idx),
            });
            let dis_r = D2D_RECT_F {
                left: bx + bw - 42.0,
                top: ry + 8.0,
                right: bx + bw - 24.0,
                bottom: ry + 26.0,
            };
            fill_circle(rt, dis_r.left + 9.0, ry + 17.0, 9.0, pill_bg);
            draw_text_aligned(
                rt,
                dwrite,
                "×",
                dis_r.left,
                dis_r.top,
                18.0,
                18.0,
                &self.mono_font,
                9.0,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: dis_r,
                id: HitId::AgentDismiss(idx),
            });
        }
    }

    unsafe fn draw_alerts_tab(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        _active_pill: D2D1_COLOR_F,
        _active_text: D2D1_COLOR_F,
    ) {
        let count = self.notifications.len();
        draw_text_aligned(
            rt,
            dwrite,
            &format!("Notifications · {count}"),
            bx + 22.0,
            42.0,
            bw - 110.0,
            20.0,
            &self.ui_font,
            12.5,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );

        let clr_r = D2D_RECT_F {
            left: bx + bw - 66.0,
            top: 42.0,
            right: bx + bw - 22.0,
            bottom: 62.0,
        };
        fill_rounded_rect(rt, clr_r.left, clr_r.top, 44.0, 20.0, 10.0, subtle_pill);
        draw_text_aligned(
            rt,
            dwrite,
            "Clear",
            clr_r.left,
            clr_r.top,
            44.0,
            20.0,
            &self.ui_font,
            9.5,
            500,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: clr_r,
            id: HitId::NotifyClearAll,
        });

        if count == 0 {
            draw_text_aligned(
                rt,
                dwrite,
                "No recent notifications",
                bx + 22.0,
                88.0,
                bw - 44.0,
                28.0,
                &self.ui_font,
                11.5,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            return;
        }

        let max_scroll = count.saturating_sub(2);
        if self.alerts_scroll > max_scroll {
            self.alerts_scroll = max_scroll;
        }
        let start = self.alerts_scroll;
        let row_w = bw - 44.0;
        for (i, idx) in (start..(start + 2).min(count)).enumerate() {
            let n = &self.notifications[idx];
            let ry = 68.0 + (i as f32) * 38.0;
            fill_squircle_rect(d2d, rt, bx + 22.0, ry, row_w, 34.0, 12.0, subtle_pill);
            if n.unread {
                fill_circle(rt, bx + 33.0, ry + 11.0, 3.0, accent);
            }
            draw_text_aligned(
                rt,
                dwrite,
                &n.title,
                bx + 42.0,
                ry + 3.0,
                row_w - 56.0,
                15.0,
                &self.ui_font,
                10.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let sub = if n.body.is_empty() {
                format!("{} · {}", n.app, n.timestamp_hhmm)
            } else {
                format!("{} · {}", n.app, n.body)
            };
            draw_text_aligned(
                rt,
                dwrite,
                &sub,
                bx + 42.0,
                ry + 18.0,
                row_w - 56.0,
                13.0,
                &self.ui_font,
                9.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let dis_r = D2D_RECT_F {
                left: bx + bw - 44.0,
                top: ry + 8.0,
                right: bx + bw - 26.0,
                bottom: ry + 26.0,
            };
            fill_circle(rt, dis_r.left + 9.0, ry + 17.0, 9.0, hex_color("#1C1C1E", 1.0));
            draw_text_aligned(
                rt,
                dwrite,
                "×",
                dis_r.left,
                dis_r.top,
                18.0,
                18.0,
                &self.mono_font,
                9.0,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: dis_r,
                id: HitId::NotifyDismiss(idx),
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_stream_tab(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        let pill_bg = hex_color("#1C1C1E", 1.0);
        let track_col = hex_color("#262628", 1.0);

        // Concise 2-line active export status when OBS/Twitch are off
        if let Some(ref exp) = self.stream.active_export {
            if !self.stream.obs_enabled && !self.stream.twitch_enabled {
                let pct = (exp.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
                fill_squircle_rect(
                    d2d,
                    rt,
                    bx + 22.0,
                    68.0,
                    bw - 44.0,
                    68.0,
                    14.0,
                    subtle_pill,
                );
                draw_text_aligned(
                    rt,
                    dwrite,
                    &format!("{} · {}", exp.app, exp.label),
                    bx + 34.0,
                    74.0,
                    bw - 130.0,
                    18.0,
                    &self.ui_font,
                    11.5,
                    600,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                draw_text_aligned(
                    rt,
                    dwrite,
                    &format!("{pct}% complete"),
                    bx + 34.0,
                    94.0,
                    bw - 130.0,
                    16.0,
                    &self.mono_font,
                    9.5,
                    400,
                    muted,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
                fill_rounded_rect(
                    rt,
                    bx + 34.0,
                    118.0,
                    bw - 68.0,
                    6.0,
                    3.0,
                    track_col,
                );
                fill_rounded_rect(
                    rt,
                    bx + 34.0,
                    118.0,
                    ((bw - 68.0) * exp.progress.clamp(0.02, 1.0)).max(8.0),
                    6.0,
                    3.0,
                    accent,
                );
                return;
            }
        }

        // Row 1: compact OBS control bar
        fill_squircle_rect(d2d, rt, bx + 22.0, 68.0, bw - 44.0, 28.0, 11.0, subtle_pill);
        let obs_lbl = if !self.stream.obs_enabled {
            "OBS · Off".to_string()
        } else if !self.stream.obs_connected {
            "OBS · Standby".to_string()
        } else if self.stream.recording {
            format!("REC {}", self.stream.record_timecode)
        } else if self.stream.streaming {
            format!("LIVE {}", self.stream.stream_timecode)
        } else {
            "OBS · Ready".to_string()
        };
        let dot_c = if self.stream.recording {
            hex_color("#EF4444", 1.0)
        } else if self.stream.streaming || self.stream.obs_connected {
            hex_color("#22C55E", 1.0)
        } else {
            muted
        };
        fill_circle(rt, bx + 34.0, 82.0, 3.0, dot_c);
        draw_text_aligned(
            rt,
            dwrite,
            &obs_lbl,
            bx + 43.0,
            70.0,
            176.0,
            24.0,
            &self.mono_font,
            9.0,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );

        let obs_btns = [
            (
                bx + bw - 164.0,
                if self.stream.recording { "Stop" } else { "Rec" },
                self.stream.recording,
                HitId::ObsRecordToggle,
            ),
            (
                bx + bw - 126.0,
                if self.stream.record_paused { "Res" } else { "Pause" },
                self.stream.record_paused,
                HitId::ObsRecordPause,
            ),
            (
                bx + bw - 84.0,
                if self.stream.streaming { "End" } else { "Live" },
                self.stream.streaming,
                HitId::ObsStreamToggle,
            ),
            (
                bx + bw - 50.0,
                "Chat",
                false,
                HitId::WebDrawerOpenTwitch,
            ),
        ];
        for (x, lbl, on, hid) in obs_btns {
            let w = if lbl == "Chat" { 28.0 } else if lbl == "Pause" || lbl == "Res" { 34.0 } else { 34.0 };
            let r = D2D_RECT_F {
                left: x,
                top: 73.0,
                right: x + w,
                bottom: 91.0,
            };
            fill_rounded_rect(
                rt,
                r.left,
                r.top,
                w,
                18.0,
                9.0,
                if on { active_pill } else { pill_bg },
            );
            draw_text_aligned(
                rt,
                dwrite,
                lbl,
                r.left,
                r.top,
                w,
                18.0,
                &self.ui_font,
                8.5,
                600,
                if on { active_text } else { fg },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect { rect: r, id: hid });
        }

        // Row 2: export progress pill (only when active)
        let mut chat_top = 100.0_f32;
        if let Some(ref exp) = self.stream.active_export {
            fill_squircle_rect(d2d, rt, bx + 22.0, 100.0, bw - 44.0, 24.0, 10.0, subtle_pill);
            let pct = (exp.progress * 100.0).round() as u32;
            draw_text_aligned(
                rt,
                dwrite,
                &format!("{} · {} ({}%)", exp.app, exp.label, pct),
                bx + 32.0,
                100.0,
                bw - 64.0,
                24.0,
                &self.ui_font,
                9.5,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            fill_rounded_rect(rt, bx + 32.0, 118.0, bw - 64.0, 3.0, 1.5, track_col);
            fill_rounded_rect(
                rt,
                bx + 32.0,
                118.0,
                ((bw - 64.0) * exp.progress.clamp(0.03, 1.0)).max(6.0),
                3.0,
                1.5,
                accent,
            );
            chat_top = 128.0;
        }

        // Row 3: compact Twitch chat feed
        let chat_h = (142.0 - chat_top).max(14.0);
        fill_squircle_rect(d2d, rt, bx + 22.0, chat_top, bw - 44.0, chat_h, 10.0, subtle_pill);
        if self.stream.twitch_messages.is_empty() {
            let msg = if self.stream.twitch_enabled && !self.stream.twitch_channel.is_empty() {
                if self.stream.twitch_connected {
                    format!("Connected to #{}", self.stream.twitch_channel)
                } else {
                    format!("Connecting #{}…", self.stream.twitch_channel)
                }
            } else {
                "OBS & Twitch Chat standby".to_string()
            };
            draw_text_aligned(
                rt,
                dwrite,
                &msg,
                bx + 28.0,
                chat_top,
                bw - 56.0,
                chat_h,
                &self.ui_font,
                if chat_h > 24.0 { 10.5 } else { 8.5 },
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
        } else {
            let max_lines = if chat_h > 30.0 { 2 } else { 1 };
            let total = self.stream.twitch_messages.len();
            let start = total.saturating_sub(max_lines);
            let y0 = chat_top + if max_lines == 1 { 2.0 } else { 3.0 };
            for (i, m) in self.stream.twitch_messages[start..].iter().enumerate() {
                draw_text_aligned(
                    rt,
                    dwrite,
                    &format!("{}: {}", m.user, m.text),
                    bx + 30.0,
                    y0 + (i as f32) * 16.0,
                    bw - 60.0,
                    14.0,
                    &self.ui_font,
                    9.0,
                    400,
                    fg,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_phone_tab(
        &mut self,
        d2d: &ID2D1Factory,
        rt: &ID2D1RenderTarget,
        dwrite: &IDWriteFactory,
        bx: f32,
        bw: f32,
        _bh: f32,
        fg: D2D1_COLOR_F,
        muted: D2D1_COLOR_F,
        accent: D2D1_COLOR_F,
        subtle_pill: D2D1_COLOR_F,
        active_pill: D2D1_COLOR_F,
        active_text: D2D1_COLOR_F,
    ) {
        if !self.beam.active {
            draw_text_aligned(
                rt,
                dwrite,
                "Drop Beam",
                bx + 22.0,
                60.0,
                bw - 44.0,
                20.0,
                &self.ui_font,
                13.5,
                600,
                fg,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            draw_text_aligned(
                rt,
                dwrite,
                "LAN Wi-Fi transfer & trackpad · 0 ports open",
                bx + 22.0,
                82.0,
                bw - 44.0,
                18.0,
                &self.ui_font,
                10.5,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            let start_r = D2D_RECT_F {
                left: bx + bw * 0.5 - 70.0,
                top: 108.0,
                right: bx + bw * 0.5 + 70.0,
                bottom: 136.0,
            };
            fill_rounded_rect(rt, start_r.left, start_r.top, 140.0, 28.0, 14.0, active_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "Start Wi-Fi Bridge",
                start_r.left,
                start_r.top,
                140.0,
                28.0,
                &self.ui_font,
                10.5,
                600,
                active_text,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: start_r,
                id: HitId::BeamStart,
            });
            return;
        }

        // Left: compact 88x88 QR code
        let qr_box = 88.0;
        let qx = bx + 22.0;
        let qy = 44.0;
        fill_squircle_rect(
            d2d,
            rt,
            qx,
            qy,
            qr_box,
            qr_box,
            12.0,
            hex_color("#FFFFFF", 1.0),
        );
        if self.beam.qr_size > 0 && self.beam.qr_modules.len() == self.beam.qr_size * self.beam.qr_size
        {
            let pad = 7.0;
            let cell = (qr_box - pad * 2.0) / self.beam.qr_size as f32;
            if let Ok(dark_brush) = rt.CreateSolidColorBrush(&hex_color("#070709", 1.0), None) {
                for r in 0..self.beam.qr_size {
                    for c in 0..self.beam.qr_size {
                        if self.beam.qr_modules[r * self.beam.qr_size + c] == 1 {
                            let mr = D2D_RECT_F {
                                left: qx + pad + (c as f32) * cell,
                                top: qy + pad + (r as f32) * cell,
                                right: qx + pad + ((c + 1) as f32) * cell,
                                bottom: qy + pad + ((r + 1) as f32) * cell,
                            };
                            rt.FillRectangle(&mr, &dark_brush);
                        }
                    }
                }
            }
        }

        let rx = qx + qr_box + 12.0;
        let rw = bw - (rx - bx) - 22.0;
        draw_text_aligned(
            rt,
            dwrite,
            &format!("{}:{}", self.beam.lan_ip, self.beam.port),
            rx,
            44.0,
            rw,
            16.0,
            &self.mono_font,
            10.0,
            600,
            fg,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );
        draw_text_aligned(
            rt,
            dwrite,
            &format!("PIN {} · {} paired", self.beam.pin, self.beam.paired_count),
            rx,
            62.0,
            rw,
            18.0,
            &self.mono_font,
            10.5,
            600,
            accent,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        );

        if let Some(ref pend) = self.beam.pending_device {
            draw_text_aligned(
                rt,
                dwrite,
                &format!("Pair {}?", pend.device),
                rx,
                84.0,
                rw,
                16.0,
                &self.ui_font,
                10.0,
                500,
                fg,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
            let allow_r = D2D_RECT_F {
                left: rx,
                top: 102.0,
                right: rx + 60.0,
                bottom: 122.0,
            };
            let deny_r = D2D_RECT_F {
                left: rx + 66.0,
                top: 102.0,
                right: rx + 122.0,
                bottom: 122.0,
            };
            fill_rounded_rect(rt, allow_r.left, allow_r.top, 60.0, 20.0, 10.0, active_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "Allow",
                allow_r.left,
                allow_r.top,
                60.0,
                20.0,
                &self.ui_font,
                9.5,
                600,
                active_text,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            fill_rounded_rect(rt, deny_r.left, deny_r.top, 56.0, 20.0, 10.0, subtle_pill);
            draw_text_aligned(
                rt,
                dwrite,
                "Deny",
                deny_r.left,
                deny_r.top,
                56.0,
                20.0,
                &self.ui_font,
                9.5,
                600,
                muted,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
            self.hit_rects.push(HitRect {
                rect: allow_r,
                id: HitId::BeamApprove,
            });
            self.hit_rects.push(HitRect {
                rect: deny_r,
                id: HitId::BeamDeny,
            });
        } else {
            draw_text_aligned(
                rt,
                dwrite,
                "Scan QR with phone camera",
                rx,
                86.0,
                rw,
                18.0,
                &self.ui_font,
                10.0,
                400,
                muted,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            );
        }

        let stop_r = D2D_RECT_F {
            left: rx,
            top: 128.0,
            right: rx + 86.0,
            bottom: 144.0,
        };
        fill_rounded_rect(rt, stop_r.left, stop_r.top, 86.0, 16.0, 8.0, subtle_pill);
        draw_text_aligned(
            rt,
            dwrite,
            "Stop Bridge",
            stop_r.left,
            stop_r.top,
            86.0,
            16.0,
            &self.ui_font,
            9.0,
            600,
            muted,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
        self.hit_rects.push(HitRect {
            rect: stop_r,
            id: HitId::BeamStop,
        });
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<HitId> {
        if let Some(nav) = self.nav_hit_test(x, y) {
            return Some(nav);
        }
        for hr in self.hit_rects.iter().rev() {
            if x >= hr.rect.left && x <= hr.rect.right && y >= hr.rect.top && y <= hr.rect.bottom {
                return Some(hr.id);
            }
        }
        None
    }

    fn handle_slider_drag(&mut self, x: f32, y: f32, kind: SliderDragKind) {
        match kind {
            SliderDragKind::Scrub => {
                let w = (self.scrub_rect.right - self.scrub_rect.left).max(1.0);
                let frac = ((x - self.scrub_rect.left) / w).clamp(0.0, 1.0);
                if self.media.duration_sec > 0.5 {
                    let pos = (frac as f64) * self.media.duration_sec;
                    self.media.position_sec = pos;
                    self.queue_action(IslandAction::MediaSeek(pos));
                    self.render();
                }
            }
            SliderDragKind::MusicVol => {
                let w = (self.music_vol_rect.right - self.music_vol_rect.left).max(1.0);
                let frac = ((x - self.music_vol_rect.left) / w).clamp(0.0, 1.0);
                self.volume = frac;
                self.volume_muted = false;
                self.queue_action(IslandAction::SetVolume(frac));
                self.render();
            }
            SliderDragKind::Vol => {
                let h = (self.vol_rect.bottom - self.vol_rect.top).max(1.0);
                let frac = (1.0 - (y - self.vol_rect.top) / h).clamp(0.0, 1.0);
                self.volume = frac;
                self.volume_muted = false;
                self.queue_action(IslandAction::SetVolume(frac));
                self.render();
            }
            SliderDragKind::Bright => {
                let h = (self.bright_rect.bottom - self.bright_rect.top).max(1.0);
                let frac = (1.0 - (y - self.bright_rect.top) / h).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u32;
                self.brightness_pct = pct;
                self.queue_action(IslandAction::SetBrightness(pct));
                self.render();
            }
        }
    }
}

#[derive(Clone, Copy)]
enum SliderDragKind {
    Scrub,
    MusicVol,
    Vol,
    Bright,
}

pub struct DropIsland {
    instance: HINSTANCE,
    class_registered: bool,
    visual_class_registered: bool,
    hwnd: HWND,
    visual_hwnd: HWND,
    vsync_thread: Option<JoinHandle<()>>,
    inner: Rc<RefCell<IslandInner>>,
}

impl DropIsland {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            class_registered: false,
            visual_class_registered: false,
            hwnd: HWND::default(),
            visual_hwnd: HWND::default(),
            vsync_thread: None,
            inner: Rc::new(RefCell::new(IslandInner {
                hwnd: HWND::default(),
                visual_hwnd: HWND::default(),
                controller_hwnd: HWND::default(),
                d2d: None,
                wic: None,
                dwrite: None,
                gpu: None,
                vsync_wake: None,
                ui_font: "Segoe UI".to_string(),
                mono_font: "Consolas".to_string(),
                active_font_label: "Geist".to_string(),
                sf_pro_installed: false,
                font_pref: "apple_auto".to_string(),
                dpi_scale: 1.0,
                config: IslandConfig::default(),
                pack_context: PackContext::default(),
                monitor_rect: RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
                fullscreen_hidden: false,
                game_strip_hidden: false,
                smart_dodge_covered: false,
                any_app_foreground: false,
                tuck_titlebar_rgb: (32, 33, 36),
                wda_excluded: false,
                backdrop: BackdropCache::new(),
                view_state: IslandViewState::Resting,
                active_tab: IslandTab::Music,
                clipboard_filter: "all".to_string(),
                clipboard_scroll: 0,
                web_beam_subtab: 0,
                agents_subtab: 0,
                bento_focus_mode: false,
                alert: None,
                media: MediaSnapshot::default(),
                decoded_art_gen: 0,
                decoded_art: None,
                art_tint: hex_color("#25252B", 1.0),
                waveform_phase: 0.0,
                vinyl_angle: 0.0,
                expand_started_at: None,
                expand_transition_at: None,
                cursor_local: None,
                secondary_activity_tab: None,
                clipboard_items: Vec::new(),
                clipboard_thumbs: HashMap::new(),
                shelf_items: Vec::new(),
                shelf_scroll: 0,
                shelf_drag_cand: None,
                shelf_thumbs: HashMap::new(),
                quick_app_icons: HashMap::new(),
                bento_drag: None,
                beam: BeamStatusView {
                    active: false,
                    url: String::new(),
                    port: 0,
                    pin: String::new(),
                    pending_device: None,
                    paired_count: 0,
                    mac_address: String::new(),
                    lan_ip: "127.0.0.1".to_string(),
                    qr_size: 0,
                    qr_modules: Vec::new(),
                },
                focus: FocusSnapshot {
                    pomodoro_running: false,
                    pomodoro_phase: "focus".to_string(),
                    remaining_sec: 1500,
                    focus_min: 25,
                    break_min: 5,
                    stopwatch_running: false,
                    stopwatch_ms: 0,
                    laps: Vec::new(),
                    hydration_interval_min: 0,
                    pending_reminders: 0,
                    active_reminder_alert: None,
                },
                reminders: Vec::new(),
                agent_sessions: Vec::new(),
                agent_scroll: 0,
                notifications: Vec::new(),
                alerts_scroll: 0,
                stream: StreamToolsSnapshot {
                    obs_enabled: false,
                    obs_connected: false,
                    obs_status: "disabled".to_string(),
                    recording: false,
                    record_paused: false,
                    record_timecode: String::new(),
                    streaming: false,
                    stream_timecode: String::new(),
                    watch_exports: false,
                    active_export: None,
                    exports: Vec::new(),
                    twitch_enabled: false,
                    twitch_connected: false,
                    twitch_channel: String::new(),
                    twitch_messages: Vec::new(),
                },
                web_drawer_open: false,
                web_presets: Vec::new(),
                capture_recording: false,
                capture_rec_seconds: 0,
                power_mode: "balanced".to_string(),
                controls_subpage: 0,
                wifi_networks: Vec::new(),
                bt_devices: Vec::new(),
                wifi_connected: true,
                bluetooth_on: false,
                night_light_on: false,
                has_battery: false,
                battery_pct: 100,
                ac_online: true,
                render_devices: Vec::new(),
                capture_devices: Vec::new(),
                has_camera: false,
                camera_mirror_active: false,
                camera_status: "Idle".to_string(),
                camera_frame: None,
                calendar_next: None,
                calendar_events_count: 0,
                bento_worldclock: "UTC · 00:00".to_string(),
                bento_weather_temp: "--°".to_string(),
                bento_weather_sub: "Weather".to_string(),
                bento_pc_stats: "CPU 0% · RAM 0%".to_string(),
                mic_muted: false,
                call_active: false,
                call_seconds: 0,
                volume: 0.5,
                volume_muted: false,
                brightness_pct: 80,
                brightness_supported: false,
                wallpaper_paused: false,
                widgets_locked: false,
                dnd_active: false,
                spring_w: SpringVal::new(192.0),
                spring_h: SpringVal::new(34.0),
                spring_y: SpringVal::new(0.0),
                spring_r: SpringVal::new(15.3),
                spring_content: SpringVal::new(0.0),
                tab_pill_x: SpringVal::new(26.0),
                tab_fade: SpringVal::new(1.0),
                press_scale: SpringVal::new(1.0),
                detached_split: SpringVal::new(0.0),
                hover_hit: None,
                pressed_hit: None,
                anim_canvas_w: 0.0,
                anim_canvas_h: 0.0,
                anim_mode: AnimKind::Collapse,
                animating: false,
                wave_animating: false,
                tracking_mouse: false,
                dragging_bezel: false,
                drag_start_cursor_x: 0,
                drag_start_offset_x: 0,
                dragging_scrub: false,
                dragging_vol: false,
                dragging_music_vol: false,
                dragging_bright: false,
                scrub_rect: D2D_RECT_F::default(),
                vol_rect: D2D_RECT_F::default(),
                music_vol_rect: D2D_RECT_F::default(),
                bright_rect: D2D_RECT_F::default(),
                hover_grip: false,
                hit_rects: Vec::new(),
                actions: VecDeque::new(),
                dirty: true,
                is_shown: false,
                last_rect: (0, 0, 0, 0),
                last_visual_rect: (0, 0, 0, 0),
                last_input_rect: (0, 0, 0, 0),
                last_anim_tick: None,
                last_frame_drawn: None,
                render_count: 0,
                render_errors: 0,
                consecutive_gpu_errors: 0,
                last_err_log: None,
            })),
        }
    }

    pub fn initialize(
        &mut self,
        instance: HINSTANCE,
        controller_hwnd: HWND,
        d2d: Option<ID2D1Factory>,
        wic: Option<IWICImagingFactory>,
        dwrite: Option<IDWriteFactory>,
        shared_d3d: Option<ID3D11Device>,
        shared_dcomp: Option<IDCompositionDevice>,
        config: IslandConfig,
        pack_context: PackContext,
        monitor_rect: RECT,
    ) -> bool {
        let d2d_for_gpu = d2d.clone();
        self.instance = instance;
        {
            let mut inner = self.inner.borrow_mut();
            inner.controller_hwnd = controller_hwnd;
            inner.d2d = d2d;
            inner.wic = wic;
            if let Some(ref dw) = dwrite {
                let summary = crate::typography::ensure_loaded(dw);
                inner.ui_font = summary.ui_font;
                inner.mono_font = summary.mono_font;
                inner.active_font_label = summary.active_label;
                inner.sf_pro_installed = summary.sf_pro_installed;
                inner.font_pref = crate::typography::get_font_preference();
            }
            inner.dwrite = dwrite;
            inner.config = config;
            inner.pack_context = pack_context;
            inner.monitor_rect = monitor_rect;
            inner.refresh_dpi_scale();
            inner.dirty = true;
        }

        // 1. Register & create DropIslandVisual (WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT) for GPU DComp
        let v_wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(Self::visual_wnd_proc),
            hInstance: instance,
            lpszClassName: ISLAND_VISUAL_CLASS,
            ..Default::default()
        };
        let mut visual_hwnd = HWND::default();
        if unsafe { RegisterClassExW(&v_wc) } != 0 {
            self.visual_class_registered = true;
            if let Ok(vhwnd) = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST
                        | WS_EX_LAYERED
                        | WS_EX_NOREDIRECTIONBITMAP
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE,
                    ISLAND_VISUAL_CLASS,
                    w!("DropIslandVisual"),
                    WS_POPUP | WS_VISIBLE,
                    monitor_rect.left + 800,
                    monitor_rect.top,
                    240,
                    90,
                    None,
                    None,
                    instance,
                    None,
                )
            } {
                visual_hwnd = vhwnd;
            }
        }

        let gpu_pipe = try_init_gpu_pipeline(
            visual_hwnd,
            d2d_for_gpu.as_ref(),
            shared_d3d,
            shared_dcomp,
        );
        let has_gpu = gpu_pipe.is_some();
        if has_gpu {
            self.visual_hwnd = visual_hwnd;
            log_info("island_renderer=dcomp_gpu");
        } else {
            if !visual_hwnd.0.is_null() {
                unsafe {
                    let _ = DestroyWindow(visual_hwnd);
                }
            }
            log_warn("island_renderer=cpu_ulw_fallback");
        }

        // 2. Register & create DropIslandInput (hit-testing, bezel drag, OLE RegisterDragDrop)
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(Self::wnd_proc),
            hInstance: instance,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            hbrBackground: if has_gpu {
                unsafe { HBRUSH(GetStockObject(BLACK_BRUSH).0) }
            } else {
                HBRUSH::default()
            },
            lpszClassName: ISLAND_CLASS,
            ..Default::default()
        };

        if unsafe { RegisterClassExW(&wc) } == 0 {
            log_warn("DropIsland RegisterClassExW failed");
            return false;
        }
        self.class_registered = true;

        let rc_ptr = Rc::as_ptr(&self.inner) as *const c_void;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                ISLAND_CLASS,
                w!("DropIsland"),
                WS_POPUP | WS_VISIBLE,
                monitor_rect.left + 840,
                monitor_rect.top,
                192,
                34,
                None,
                None,
                instance,
                Some(rc_ptr),
            )
        };

        let Ok(hwnd) = hwnd else {
            log_warn("DropIsland CreateWindowExW failed");
            return false;
        };

        if has_gpu {
            unsafe {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA);
            }
        }

        // 3. Lazy condvar-gated DwmFlush VSync thread (0.0% resting CPU when parked)
        let wake = VsyncWake::new(hwnd);
        let wake_bg = wake.clone();
        self.vsync_thread = std::thread::Builder::new()
            .name("drop_island_vsync".to_string())
            .spawn(move || loop {
                let (hwnd_raw, pending) = {
                    let Ok(mut st) = wake_bg.state.lock() else {
                        break;
                    };
                    while !st.active && !st.stop {
                        let Ok(guard) = wake_bg.cv.wait(st) else {
                            return;
                        };
                        st = guard;
                    }
                    if st.stop {
                        break;
                    }
                    (st.hwnd_raw, st.pending.clone())
                };
                let t0 = Instant::now();
                unsafe {
                    let _ = DwmFlush();
                }
                if t0.elapsed() < Duration::from_millis(2) {
                    std::thread::sleep(Duration::from_millis(8));
                }
                let (still_active, target_raw) = {
                    let Ok(st) = wake_bg.state.lock() else {
                        break;
                    };
                    (st.active && !st.stop, st.hwnd_raw)
                };
                if still_active && hwnd_raw != 0 && target_raw == hwnd_raw {
                    if !pending.swap(true, Ordering::AcqRel) {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_DROP_ISLAND_VSYNC,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            })
            .ok();

        self.hwnd = hwnd;
        {
            let mut inner = self.inner.borrow_mut();
            inner.hwnd = hwnd;
            inner.visual_hwnd = self.visual_hwnd;
            inner.gpu = gpu_pipe;
            inner.vsync_wake = Some(wake);
            inner.sync_targets_and_animate(true);
        }
        true
    }

    pub fn shutdown(&mut self) {
        let wake_opt = {
            let mut inner = self.inner.borrow_mut();
            inner.wave_animating = false;
            inner.stop_anim_timer();
            inner.gpu = None;
            inner.vsync_wake.take()
        };
        if let Some(wake) = wake_opt {
            wake.stop();
        }
        if let Some(handle) = self.vsync_thread.take() {
            let _ = handle.join();
        }
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_SPRING);
                let _ = KillTimer(self.hwnd, TIMER_HOVER_EXPAND);
                let _ = KillTimer(self.hwnd, TIMER_LEAVE_COLLAPSE);
                let _ = KillTimer(self.hwnd, TIMER_ALERT_HIDE);
                let _ = KillTimer(self.hwnd, TIMER_LIVE_TICK);
                let _ = KillTimer(self.hwnd, TIMER_WAVEFORM);
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
        }
        if !self.visual_hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.visual_hwnd);
            }
            self.visual_hwnd = HWND::default();
        }
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(ISLAND_CLASS, self.instance);
            }
            self.class_registered = false;
        }
        if self.visual_class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(ISLAND_VISUAL_CLASS, self.instance);
            }
            self.visual_class_registered = false;
        }
    }

    pub fn renderer_name(&self) -> &'static str {
        if self.inner.borrow().gpu.is_some() {
            "dcomp_gpu"
        } else {
            "cpu_ulw_fallback"
        }
    }

    pub fn render_errors(&self) -> u64 {
        self.inner.borrow().render_errors
    }

    pub fn diagnostics_hw(&self) -> (bool, (i32, i32, i32, i32), bool, (i32, i32, i32, i32)) {
        let mut vis_vis = false;
        let mut vis_r = (0, 0, 0, 0);
        let mut inp_vis = false;
        let mut inp_r = (0, 0, 0, 0);
        unsafe {
            if !self.visual_hwnd.0.is_null() {
                vis_vis = IsWindowVisible(self.visual_hwnd).as_bool();
                if vis_vis {
                    let mut rc = RECT::default();
                    if GetWindowRect(self.visual_hwnd, &mut rc).is_ok() {
                        vis_r = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
                    }
                }
            }
            if !self.hwnd.0.is_null() {
                inp_vis = IsWindowVisible(self.hwnd).as_bool();
                if inp_vis {
                    let mut rc = RECT::default();
                    if GetWindowRect(self.hwnd, &mut rc).is_ok() {
                        inp_r = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
                    }
                }
            }
        }
        (vis_vis, vis_r, inp_vis, inp_r)
    }

    pub fn drain_actions(&self) -> Vec<IslandAction> {
        let mut inner = self.inner.borrow_mut();
        inner.actions.drain(..).collect()
    }

    pub fn config(&self) -> IslandConfig {
        self.inner.borrow().config.clone()
    }

    pub fn view_state(&self) -> IslandViewState {
        self.inner.borrow().view_state
    }

    pub fn active_tab(&self) -> IslandTab {
        self.inner.borrow().active_tab
    }

    pub fn dnd_active(&self) -> bool {
        self.inner.borrow().dnd_active
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn rendered_rect(&self) -> (i32, i32, i32, i32) {
        self.inner.borrow().last_rect
    }

    pub fn render_count(&self) -> u64 {
        self.inner.borrow().render_count
    }

    pub fn ui_font(&self) -> String {
        self.inner.borrow().active_font_label.clone()
    }

    pub fn font_info(&self) -> (String, String, bool) {
        let inner = self.inner.borrow();
        (
            inner.font_pref.clone(),
            inner.active_font_label.clone(),
            inner.sf_pro_installed,
        )
    }

    pub fn set_font_preference(&self, pref: &str) {
        crate::typography::set_font_preference(pref);
        let mut inner = self.inner.borrow_mut();
        if let Some(ref dw) = inner.dwrite {
            let summary = crate::typography::refresh_fonts(dw);
            inner.ui_font = summary.ui_font;
            inner.mono_font = summary.mono_font;
            inner.active_font_label = summary.active_label;
            inner.sf_pro_installed = summary.sf_pro_installed;
            inner.font_pref = crate::typography::get_font_preference();
        }
        if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn is_tucked(&self) -> bool {
        self.inner.borrow().is_tucked()
    }

    #[allow(dead_code)]
    pub fn set_smart_dodge_covered(&self, covered: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.smart_dodge_covered != covered {
            inner.smart_dodge_covered = covered;
            if inner.view_state == IslandViewState::Resting && inner.config.smart_dodge {
                inner.sync_targets_and_animate(false);
            }
        }
    }

    pub fn set_app_tuck_state(&self, any_app: bool, top_covered: bool) {
        let mut inner = self.inner.borrow_mut();
        let was_tucked = inner.is_tucked();
        let changed = inner.any_app_foreground != any_app || inner.smart_dodge_covered != top_covered;
        inner.any_app_foreground = any_app;
        inner.smart_dodge_covered = top_covered;
        let now_tucked = inner.is_tucked();
        if now_tucked {
            let cx = inner.monitor_rect.left
                + (inner.monitor_rect.right - inner.monitor_rect.left) / 2
                + inner.config.offset_x;
            let sy = inner.monitor_rect.top + 8;
            unsafe {
                let hdc = GetDC(None);
                if !hdc.0.is_null() {
                    let mut sum_r = 0u32;
                    let mut sum_g = 0u32;
                    let mut sum_b = 0u32;
                    let mut count = 0u32;
                    for dx in [-68, 0, 68] {
                        let px = GetPixel(hdc, cx + dx, sy);
                        if px.0 != 0xFFFFFFFF {
                            sum_r += px.0 & 0xFF;
                            sum_g += (px.0 >> 8) & 0xFF;
                            sum_b += (px.0 >> 16) & 0xFF;
                            count += 1;
                        }
                    }
                    let _ = ReleaseDC(None, hdc);
                    if count > 0 {
                        inner.tuck_titlebar_rgb = (
                            (sum_r / count) as u8,
                            (sum_g / count) as u8,
                            (sum_b / count) as u8,
                        );
                    }
                }
            }
        }
        if (changed || was_tucked != now_tucked)
            && (inner.view_state == IslandViewState::Resting
                || inner.view_state == IslandViewState::Hidden)
            && inner.config.smart_dodge
        {
            inner.sync_targets_and_animate(false);
        }
    }

    pub fn set_shelf(&self, items: Vec<ShelfItem>) {
        let mut inner = self.inner.borrow_mut();
        inner.shelf_items = items;
        if inner.view_state == IslandViewState::Expanded && inner.active_tab == IslandTab::Shelf {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_beam_status(&self, beam: BeamStatusView) {
        let mut inner = self.inner.borrow_mut();
        let had_pending = inner.beam.pending_device.is_some();
        let has_pending = beam.pending_device.is_some();
        inner.beam = beam;
        if !had_pending && has_pending && inner.view_state != IslandViewState::Expanded {
            inner.view_state = IslandViewState::Alert;
            inner.sync_targets_and_animate(false);
        } else if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_focus(&self, snap: FocusSnapshot, reminders: Vec<ReminderItem>) {
        let mut inner = self.inner.borrow_mut();
        let had_rem = inner.focus.active_reminder_alert.is_some();
        let has_rem = snap.active_reminder_alert.is_some();
        inner.focus = snap;
        inner.reminders = reminders;
        if !had_rem && has_rem {
            inner.view_state = IslandViewState::Alert;
            if !inner.hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(inner.hwnd, TIMER_ALERT_HIDE);
                }
            }
            inner.sync_targets_and_animate(false);
        } else if had_rem && !has_rem && inner.view_state == IslandViewState::Alert {
            inner.view_state = IslandViewState::Resting;
            inner.sync_targets_and_animate(false);
        } else if inner.view_state == IslandViewState::Expanded
            && inner.active_tab == IslandTab::Bento
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_capture_state(&self, recording: bool, elapsed_sec: u64) {
        let mut inner = self.inner.borrow_mut();
        let changed = inner.capture_recording != recording;
        let sec_changed = inner.capture_rec_seconds != elapsed_sec;
        inner.capture_recording = recording;
        inner.capture_rec_seconds = elapsed_sec;
        if changed {
            inner.sync_live_timer();
            inner.sync_targets_and_animate(false);
        } else if sec_changed && inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_system_status(
        &self,
        power_mode: &str,
        wifi_connected: bool,
        has_battery: bool,
        battery_pct: u32,
        ac_online: bool,
    ) {
        let mut inner = self.inner.borrow_mut();
        let changed = inner.power_mode != power_mode
            || inner.wifi_connected != wifi_connected
            || inner.has_battery != has_battery
            || inner.battery_pct != battery_pct
            || inner.ac_online != ac_online;
        if !changed {
            return;
        }
        inner.power_mode = power_mode.to_string();
        inner.wifi_connected = wifi_connected;
        inner.has_battery = has_battery;
        inner.battery_pct = battery_pct;
        inner.ac_online = ac_online;
        if inner.view_state == IslandViewState::Expanded
            && (inner.active_tab == IslandTab::Controls || inner.active_tab == IslandTab::Bento)
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_radio_and_display_status(
        &self,
        wifi_on: Option<bool>,
        bluetooth_on: Option<bool>,
        night_light_on: Option<bool>,
    ) {
        let mut inner = self.inner.borrow_mut();
        let mut changed = false;
        if let Some(w) = wifi_on {
            if inner.wifi_connected != w {
                inner.wifi_connected = w;
                changed = true;
            }
        }
        if let Some(b) = bluetooth_on {
            if inner.bluetooth_on != b {
                inner.bluetooth_on = b;
                changed = true;
            }
        }
        if let Some(n) = night_light_on {
            if inner.night_light_on != n {
                inner.night_light_on = n;
                changed = true;
            }
        }
        if changed
            && inner.view_state == IslandViewState::Expanded
            && inner.active_tab == IslandTab::Controls
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_audio_devices(
        &self,
        render_devices: Vec<AudioDeviceInfo>,
        capture_devices: Vec<AudioDeviceInfo>,
        has_camera: bool,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.render_devices = render_devices;
        inner.capture_devices = capture_devices;
        inner.has_camera = has_camera;
        if inner.view_state == IslandViewState::Expanded && inner.active_tab == IslandTab::Audio {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_web_presets(&self, presets: Vec<WebDrawerPreset>) {
        let mut inner = self.inner.borrow_mut();
        inner.web_presets = presets;
        if inner.view_state == IslandViewState::Expanded && inner.active_tab == IslandTab::Web {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_bento_data(
        &self,
        worldclock: String,
        weather_temp: String,
        weather_sub: String,
        pc_stats: String,
    ) {
        let mut inner = self.inner.borrow_mut();
        if inner.bento_worldclock == worldclock
            && inner.bento_weather_temp == weather_temp
            && inner.bento_weather_sub == weather_sub
            && inner.bento_pc_stats == pc_stats
        {
            return;
        }
        inner.bento_worldclock = worldclock;
        inner.bento_weather_temp = weather_temp;
        inner.bento_weather_sub = weather_sub;
        inner.bento_pc_stats = pc_stats;
        if inner.view_state == IslandViewState::Expanded && inner.active_tab == IslandTab::Bento {
            inner.mark_dirty_and_render();
        }
    }

    pub fn toggle_expand_by_name(&self, explicit: Option<bool>, tab_name: Option<&str>) {
        let tab = tab_name.map(IslandTab::from_str);
        if let Some(s) = tab_name {
            let mut inner = self.inner.borrow_mut();
            match s.to_ascii_lowercase().as_str() {
                "phone" | "beam" => inner.web_beam_subtab = 1,
                "web" => inner.web_beam_subtab = 0,
                "stream" | "obs" => inner.agents_subtab = 1,
                "agents" | "agent" => inner.agents_subtab = 0,
                "focus" => inner.bento_focus_mode = true,
                "bento" | "widgets" => inner.bento_focus_mode = false,
                _ => {}
            }
        }
        self.toggle_expand(explicit, tab);
    }

    pub fn expand_to_tab(&self, tab: IslandTab) {
        self.toggle_expand(Some(true), Some(tab));
    }

    pub fn set_controls_lists(
        &self,
        wifi_nets: Vec<WifiNetworkEntry>,
        bt_devs: Vec<BtDeviceEntry>,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.wifi_networks = wifi_nets;
        inner.bt_devices = bt_devs;
        if inner.view_state == IslandViewState::Expanded
            && inner.active_tab == IslandTab::Controls
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_dnd_active(&self, active: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.dnd_active == active {
            return;
        }
        inner.dnd_active = active;
        if inner.view_state == IslandViewState::Expanded {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_config(&self, cfg: IslandConfig) {
        let mut inner = self.inner.borrow_mut();
        inner.config = cfg;
        inner.sync_targets_and_animate(false);
    }

    pub fn set_monitor_rect(&self, rect: RECT) {
        let mut inner = self.inner.borrow_mut();
        if inner.monitor_rect.left == rect.left
            && inner.monitor_rect.top == rect.top
            && inner.monitor_rect.right == rect.right
            && inner.monitor_rect.bottom == rect.bottom
        {
            return;
        }
        inner.monitor_rect = rect;
        inner.refresh_dpi_scale();
        // Re-anchor the static visual + input windows on the new monitor/DPI.
        inner.last_visual_rect = (0, 0, 0, 0);
        inner.last_input_rect = (0, 0, 0, 0);
        inner.is_shown = false;
        inner.dirty = true;
        inner.render();
    }

    pub fn set_pack_context(&self, ctx: PackContext) {
        let mut inner = self.inner.borrow_mut();
        inner.pack_context = ctx;
        if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_fullscreen_hidden(&self, hidden: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.fullscreen_hidden != hidden {
            inner.fullscreen_hidden = hidden;
            inner.sync_targets_and_animate(false);
        }
    }

    pub fn set_game_strip_hidden(&self, hidden: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.game_strip_hidden != hidden {
            inner.game_strip_hidden = hidden;
            inner.sync_targets_and_animate(true);
        }
    }

    pub fn set_agent_sessions(&self, sessions: Vec<AgentSession>) {
        let mut inner = self.inner.borrow_mut();
        let prev_attn = inner.agent_sessions.iter().any(|s| s.status == "needs_input");
        let next_attn = sessions.iter().any(|s| s.status == "needs_input");
        inner.agent_sessions = sessions;
        if inner.agent_scroll >= inner.agent_sessions.len() {
            inner.agent_scroll = 0;
        }
        if prev_attn != next_attn && inner.view_state == IslandViewState::Resting {
            inner.sync_targets_and_animate(false);
        } else if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_notifications(&self, items: Vec<NotificationItem>) {
        let mut inner = self.inner.borrow_mut();
        inner.notifications = items;
        if inner.alerts_scroll >= inner.notifications.len() {
            inner.alerts_scroll = 0;
        }
        if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_stream_tools(&self, snap: StreamToolsSnapshot) {
        let mut inner = self.inner.borrow_mut();
        let was_live = inner.stream.recording
            || inner.stream.streaming
            || inner.stream.active_export.as_ref().is_some_and(|e| e.status == "running");
        let is_live = snap.recording
            || snap.streaming
            || snap.active_export.as_ref().is_some_and(|e| e.status == "running");
        inner.stream = snap;
        if was_live != is_live && inner.view_state == IslandViewState::Resting {
            inner.sync_targets_and_animate(false);
        } else if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_web_drawer_open(&self, open: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.web_drawer_open != open {
            inner.web_drawer_open = open;
            if inner.view_state == IslandViewState::Expanded {
                inner.mark_dirty_and_render();
            }
        }
    }

    pub fn set_calendar_snapshot(
        &self,
        next: Option<crate::calendar_hub::CalendarNextView>,
        count: usize,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.calendar_next = next;
        inner.calendar_events_count = count;
        if inner.effective_visible()
            && inner.view_state == IslandViewState::Expanded
            && inner.active_tab == IslandTab::Bento
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_camera_state(
        &self,
        active: bool,
        status: String,
        frame: Option<DecodedThumb>,
    ) {
        let mut inner = self.inner.borrow_mut();
        inner.camera_mirror_active = active;
        inner.camera_status = status;
        inner.camera_frame = frame;
        if inner.effective_visible()
            && inner.view_state == IslandViewState::Expanded
            && inner.active_tab == IslandTab::Audio
        {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_wallpaper_state(&self, paused: bool, widgets_locked: bool) {
        let mut inner = self.inner.borrow_mut();
        if inner.wallpaper_paused != paused || inner.widgets_locked != widgets_locked {
            inner.wallpaper_paused = paused;
            inner.widgets_locked = widgets_locked;
            if inner.view_state == IslandViewState::Expanded {
                inner.mark_dirty_and_render();
            }
        }
    }

    pub fn set_media(&self, snap: MediaSnapshot) {
        let mut inner = self.inner.borrow_mut();
        let changed = inner.media.title != snap.title
            || inner.media.artist != snap.artist
            || inner.media.album != snap.album
            || inner.media.status != snap.status
            || inner.media.artwork_gen != snap.artwork_gen
            || inner.media.lyrics_status != snap.lyrics_status
            || (inner.view_state == IslandViewState::Expanded
                && inner.active_tab == IslandTab::Music
                && ((inner.media.position_sec - snap.position_sec).abs() > 0.4
                    || (inner.media.duration_sec - snap.duration_sec).abs() > 0.4));
        let status_changed = inner.media.status != snap.status;
        inner.media = snap;
        inner.sync_live_timer();
        if status_changed && inner.view_state == IslandViewState::Resting && inner.config.style != "line" {
            inner.sync_targets_and_animate(false);
        } else if changed && inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_clipboard(&self, items: Vec<ClipboardItemView>, thumbs: HashMap<u64, (u32, u32, Vec<u8>)>) {
        let mut inner = self.inner.borrow_mut();
        inner.clipboard_items = items;
        inner.clipboard_thumbs.clear();
        for (id, (w, h, bgra)) in thumbs {
            inner.clipboard_thumbs.insert(id, DecodedThumb { w, h, bgra });
        }
        if inner.view_state == IslandViewState::Expanded && inner.active_tab == IslandTab::Clipboard {
            inner.mark_dirty_and_render();
        }
    }

    pub fn set_audio_state(&self, audio: &AudioControls) {
        let mut inner = self.inner.borrow_mut();
        let call_changed = inner.call_active != audio.call_active();
        let changed = call_changed
            || inner.mic_muted != audio.mic_muted()
            || inner.call_seconds != audio.call_seconds()
            || (inner.volume - audio.volume()).abs() > 0.01
            || inner.volume_muted != audio.volume_muted()
            || inner.brightness_pct != audio.brightness_pct();
        if !changed {
            return;
        }
        inner.mic_muted = audio.mic_muted();
        inner.call_active = audio.call_active();
        inner.call_seconds = audio.call_seconds();
        inner.volume = audio.volume();
        inner.volume_muted = audio.volume_muted();
        inner.brightness_pct = audio.brightness_pct();
        inner.brightness_supported = audio.brightness_supported();
        if call_changed {
            inner.sync_targets_and_animate(false);
        } else if inner.effective_visible() {
            inner.mark_dirty_and_render();
        }
    }

    pub fn show_alert(&self, title: &str, subtitle: &str, accent_hex: &str) {
        self.show_alert_ms(title, subtitle, accent_hex, 2200);
    }

    pub fn show_alert_ms(&self, title: &str, subtitle: &str, accent_hex: &str, duration_ms: u32) {
        let mut inner = self.inner.borrow_mut();
        if !inner.effective_visible() || inner.dnd_active {
            return;
        }
        if inner.view_state == IslandViewState::Expanded {
            return;
        }
        inner.alert = Some(AlertData {
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            accent_hex: accent_hex.to_string(),
        });
        inner.view_state = IslandViewState::Alert;
        if !inner.hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(inner.hwnd, TIMER_ALERT_HIDE, duration_ms, None);
            }
        }
        inner.sync_targets_and_animate(false);
    }

    pub fn toggle_expand(&self, explicit: Option<bool>, tab: Option<IslandTab>) {
        let mut inner = self.inner.borrow_mut();
        if !inner.config.enabled {
            return;
        }
        if let Some(t) = tab {
            inner.active_tab = t;
            inner.tab_pill_x.target = tab_pill_x_for(t);
        }
        let target_expand = explicit.unwrap_or(inner.view_state != IslandViewState::Expanded);
        inner.view_state = if target_expand {
            IslandViewState::Expanded
        } else {
            IslandViewState::Resting
        };
        if !inner.hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(inner.hwnd, TIMER_HOVER_EXPAND);
                let _ = KillTimer(inner.hwnd, TIMER_LEAVE_COLLAPSE);
                let _ = KillTimer(inner.hwnd, TIMER_ALERT_HIDE);
            }
        }
        inner.sync_targets_and_animate(false);
    }

    unsafe extern "system" fn visual_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCHITTEST => LRESULT(-1), // HTTRANSPARENT
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe extern "system" fn wnd_proc(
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

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<IslandInner>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let cell = &*ptr;

        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let is_gpu = cell.borrow().gpu.is_some();
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if is_gpu && !hdc.0.is_null() {
                    let brush = HBRUSH(GetStockObject(BLACK_BRUSH).0);
                    let _ = FillRect(hdc, &ps.rcPaint, brush);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_DROP_ISLAND_VSYNC => {
                let mut inner = cell.borrow_mut();
                if let Some(ref wake) = inner.vsync_wake {
                    wake.clear_pending();
                }
                if !inner.animating && !inner.wave_animating {
                    return LRESULT(0);
                }
                let now = Instant::now();
                let min_gap = inner.min_frame_gap_sec();
                if min_gap > 0.0 {
                    if let Some(prev_f) = inner.last_frame_drawn {
                        if now.duration_since(prev_f).as_secs_f32() < min_gap {
                            return LRESULT(0);
                        }
                    }
                }
                inner.last_frame_drawn = Some(now);
                let dt = inner
                    .last_anim_tick
                    .map(|t| now.duration_since(t).as_secs_f32())
                    .unwrap_or(0.016)
                    .clamp(0.001, 0.033);
                inner.last_anim_tick = Some(now);

                if inner.wave_animating {
                    inner.waveform_phase =
                        (inner.waveform_phase + dt * 5.6) % (std::f32::consts::TAU * 8.0);
                    if inner.media.status == "Playing" {
                        inner.vinyl_angle = (inner.vinyl_angle + dt * 45.0) % 360.0;
                    }
                }

                if inner.animating {
                    let (stiff, damp) = match inner.anim_mode {
                        AnimKind::Expand => (265.0, 26.0),
                        AnimKind::Alert => (340.0, 27.0),
                        AnimKind::Collapse => (320.0, 33.5),
                    };
                    let a1 = inner.spring_w.step(dt, stiff, damp);
                    let a2 = inner.spring_h.step(dt, stiff, damp);
                    let a3 = inner.spring_y.step(dt, stiff, damp);
                    let a4 = inner.spring_r.step(dt, stiff, damp);
                    let a5 = inner.spring_content.step_unit(dt, stiff, damp);
                    let a_split = inner.detached_split.step_unit(dt, 340.0, 27.0);
                    if !(a1 || a2 || a3 || a4 || a5 || a_split) {
                        inner.anim_canvas_w = 0.0;
                        inner.anim_canvas_h = 0.0;
                    }
                    let a6 = inner.tab_pill_x.step(dt, 380.0, 32.0);
                    let a7 = inner.tab_fade.step_unit(dt, 380.0, 32.0);
                    let a8 = inner.press_scale.step_unit(dt, 540.0, 28.0);
                    inner.snap_settled_geometry();
                    let a_stag = inner.is_stagger_animating();
                    if !(a1 || a2 || a3 || a4 || a5 || a_split || a6 || a7 || a8 || a_stag) {
                        inner.stop_anim_timer();
                    }
                }
                inner.mark_dirty_and_render();
                LRESULT(0)
            }

            WM_TIMER => {
                let mut inner = cell.borrow_mut();
                match wparam.0 {
                    TIMER_SPRING => {
                        let now = Instant::now();
                        let dt = inner
                            .last_anim_tick
                            .map(|t| now.duration_since(t).as_secs_f32())
                            .unwrap_or(0.016)
                            .clamp(0.001, 0.033);
                        inner.last_anim_tick = Some(now);
                        let (stiff, damp) = match inner.anim_mode {
                            AnimKind::Expand => (265.0, 26.0),
                            AnimKind::Alert => (340.0, 27.0),
                            AnimKind::Collapse => (320.0, 33.5),
                        };
                        let a1 = inner.spring_w.step(dt, stiff, damp);
                        let a2 = inner.spring_h.step(dt, stiff, damp);
                        let a3 = inner.spring_y.step(dt, stiff, damp);
                        let a4 = inner.spring_r.step(dt, stiff, damp);
                        let a5 = inner.spring_content.step_unit(dt, stiff, damp);
                        let a_split = inner.detached_split.step_unit(dt, 340.0, 27.0);
                        if !(a1 || a2 || a3 || a4 || a5 || a_split) {
                            inner.anim_canvas_w = 0.0;
                            inner.anim_canvas_h = 0.0;
                        }
                        let a6 = inner.tab_pill_x.step(dt, 380.0, 32.0);
                        let a7 = inner.tab_fade.step_unit(dt, 520.0, 34.0);
                        let a8 = inner.press_scale.step_unit(dt, 540.0, 28.0);
                        inner.snap_settled_geometry();
                        let a_stag = inner.is_stagger_animating();
                        if !(a1 || a2 || a3 || a4 || a5 || a_split || a6 || a7 || a8 || a_stag) {
                            inner.stop_anim_timer();
                        }
                        inner.mark_dirty_and_render();
                    }
                    TIMER_HOVER_EXPAND => {
                        let _ = KillTimer(hwnd, TIMER_HOVER_EXPAND);
                        let mut still_inside = false;
                        let mut pt = POINT::default();
                        if GetCursorPos(&mut pt).is_ok() {
                            let (rx, ry, rw, rh) = inner.last_input_rect;
                            still_inside = pt.x >= rx - 2
                                && pt.x <= rx + rw + 2
                                && pt.y >= ry - 2
                                && pt.y <= ry + rh + 2;
                        }
                        if inner.tracking_mouse
                            && still_inside
                            && inner.view_state != IslandViewState::Expanded
                        {
                            inner.view_state = IslandViewState::Expanded;
                            inner.sync_targets_and_animate(false);
                        } else if !still_inside {
                            inner.tracking_mouse = false;
                            if inner.is_tucked() {
                                inner.sync_targets_and_animate(false);
                            }
                        }
                    }
                    TIMER_LEAVE_COLLAPSE => {
                        let _ = KillTimer(hwnd, TIMER_LEAVE_COLLAPSE);
                        if inner.view_state == IslandViewState::Expanded
                            && !inner.config.pinned
                            && !inner.dragging_bezel
                            && !inner.dragging_scrub
                            && !inner.dragging_vol
                            && !inner.dragging_bright
                        {
                            let margin = (LEAVE_STAY_MARGIN_PX * inner.dpi_scale).round() as i32;
                            let (rx, ry, rw, rh) = inner.last_input_rect;
                            let mut cursor_inside = false;
                            let mut pt = POINT::default();
                            if GetCursorPos(&mut pt).is_ok() {
                                cursor_inside = pt.x >= rx - margin
                                    && pt.x <= rx + rw + margin
                                    && pt.y >= ry - margin
                                    && pt.y <= ry + rh + margin;
                            }
                            let mouse_held =
                                (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0
                                    || (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000)
                                        != 0
                                    || (GetAsyncKeyState(VK_MBUTTON.0 as i32) as u16 & 0x8000)
                                        != 0;
                            if cursor_inside || mouse_held {
                                // Cursor is still on/near the card or a button is held:
                                // cancel collapse and re-arm leave tracking.
                                let mut tme = TRACKMOUSEEVENT {
                                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                    dwFlags: TME_LEAVE,
                                    hwndTrack: hwnd,
                                    dwHoverTime: 0,
                                };
                                let _ = TrackMouseEvent(&mut tme);
                                inner.tracking_mouse = true;
                                return LRESULT(0);
                            }
                            inner.view_state = IslandViewState::Resting;
                            inner.sync_targets_and_animate(false);
                        }
                    }
                    TIMER_ALERT_HIDE => {
                        let _ = KillTimer(hwnd, TIMER_ALERT_HIDE);
                        if inner.view_state == IslandViewState::Alert
                            && inner.focus.active_reminder_alert.is_none()
                            && inner.beam.pending_device.is_none()
                        {
                            inner.view_state = IslandViewState::Resting;
                            inner.alert = None;
                            inner.sync_targets_and_animate(false);
                        }
                    }
                    TIMER_LIVE_TICK => {
                        if inner.call_active {
                            inner.call_seconds = inner.call_seconds.saturating_add(1);
                        }
                        if inner.capture_recording {
                            inner.capture_rec_seconds = inner.capture_rec_seconds.saturating_add(1);
                        }
                        inner.mark_dirty_and_render();
                    }
                    TIMER_WAVEFORM => {
                        inner.waveform_phase = (inner.waveform_phase + 0.35) % (std::f32::consts::TAU * 8.0);
                        if inner.media.status == "Playing" {
                            inner.vinyl_angle = (inner.vinyl_angle + 2.25) % 360.0;
                        }
                        inner.mark_dirty_and_render();
                    }
                    _ => {}
                }
                LRESULT(0)
            }

            WM_MOUSEMOVE => {
                let mut inner = cell.borrow_mut();
                let (x, y) = mouse_lparam_to_logical(&inner, lparam);

                if inner.dragging_bezel {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let dx = pt.x - inner.drag_start_cursor_x;
                    let total_w = (inner.spring_w.val * inner.dpi_scale).ceil() as i32
                        + if inner.config.style == "notch" { (20.0 * inner.dpi_scale).round() as i32 } else { 0 };
                    let next_off = inner.clamp_offset_x(inner.drag_start_offset_x + dx, total_w);
                    if next_off != inner.config.offset_x {
                        inner.config.offset_x = next_off;
                        inner.mark_dirty_and_render();
                    }
                    return LRESULT(0);
                }
                if inner.dragging_scrub {
                    inner.handle_slider_drag(x, y, SliderDragKind::Scrub);
                    return LRESULT(0);
                }
                if inner.dragging_music_vol {
                    inner.handle_slider_drag(x, y, SliderDragKind::MusicVol);
                    return LRESULT(0);
                }
                if inner.dragging_vol {
                    inner.handle_slider_drag(x, y, SliderDragKind::Vol);
                    return LRESULT(0);
                }
                if inner.dragging_bright {
                    inner.handle_slider_drag(x, y, SliderDragKind::Bright);
                    return LRESULT(0);
                }
                if let Some((id, sx, sy)) = inner.shelf_drag_cand {
                    let dx = (x as i32 - sx).abs();
                    let dy = (y as i32 - sy).abs();
                    if dx > 5 || dy > 5 {
                        inner.shelf_drag_cand = None;
                        inner.queue_action(IslandAction::ShelfDragOut(id));
                        return LRESULT(0);
                    }
                }

                let _ = KillTimer(hwnd, TIMER_LEAVE_COLLAPSE);
                inner.cursor_local = Some((x, y));
                let next_hover = inner.hit_test(x, y);
                inner.hover_grip = matches!(next_hover, Some(HitId::GripDrag));
                if inner.hover_hit != next_hover {
                    inner.hover_hit = next_hover;
                    if inner.view_state == IslandViewState::Expanded {
                        inner.mark_dirty_and_render();
                    }
                }

                if !inner.tracking_mouse {
                    let was_tucked = inner.is_tucked();
                    inner.tracking_mouse = true;
                    let _ = KillTimer(hwnd, TIMER_LEAVE_COLLAPSE);
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    if inner.view_state == IslandViewState::Resting && !was_tucked {
                        let _ = SetTimer(hwnd, TIMER_HOVER_EXPAND, 140, None);
                    }
                }
                LRESULT(0)
            }

            WM_MOUSELEAVE => {
                let mut inner = cell.borrow_mut();
                inner.tracking_mouse = false;
                inner.hover_grip = false;
                inner.cursor_local = None;
                let had_hover = inner.hover_hit.take().is_some();
                let _ = KillTimer(hwnd, TIMER_HOVER_EXPAND);
                if had_hover && inner.view_state == IslandViewState::Expanded {
                    inner.mark_dirty_and_render();
                } else if inner.is_tucked() {
                    inner.sync_targets_and_animate(false);
                }
                if inner.view_state == IslandViewState::Expanded
                    && !inner.config.pinned
                    && inner.bento_drag.is_none()
                {
                    let in_expand_transition = inner.expand_transition_at.is_some_and(|t| {
                        t.elapsed() < Duration::from_millis(EXPAND_LEAVE_IGNORE_MS)
                    });
                    if in_expand_transition {
                        // Ignore leave right after expand starts; keep tracking armed.
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                    } else {
                        // 180ms collapse debounce: brief edge brushes never start collapse
                        let _ = SetTimer(hwnd, TIMER_LEAVE_COLLAPSE, LEAVE_COLLAPSE_DEBOUNCE_MS, None);
                    }
                }
                LRESULT(0)
            }

            WM_SETCURSOR => {
                let inner = cell.borrow();
                let cur = if inner.hover_grip || inner.dragging_bezel {
                    LoadCursorW(None, IDC_SIZEWE)
                } else if inner.view_state == IslandViewState::Expanded {
                    LoadCursorW(None, IDC_HAND)
                } else {
                    LoadCursorW(None, IDC_ARROW)
                };
                if let Ok(c) = cur {
                    SetCursor(c);
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) as u16) as i16;
                let mut inner = cell.borrow_mut();
                if inner.view_state == IslandViewState::Expanded {
                    let clip_count = if inner.clipboard_filter == "all" {
                        inner.clipboard_items.len()
                    } else {
                        inner
                            .clipboard_items
                            .iter()
                            .filter(|i| i.kind == inner.clipboard_filter)
                            .count()
                    };
                    if inner.active_tab == IslandTab::Clipboard && clip_count > 2 {
                        if delta < 0 {
                            inner.clipboard_scroll = inner.clipboard_scroll.saturating_add(1);
                        } else {
                            inner.clipboard_scroll = inner.clipboard_scroll.saturating_sub(1);
                        }
                        inner.mark_dirty_and_render();
                    } else if inner.active_tab == IslandTab::Shelf && inner.shelf_items.len() > 3 {
                        if delta < 0 {
                            inner.shelf_scroll = inner.shelf_scroll.saturating_add(1);
                        } else {
                            inner.shelf_scroll = inner.shelf_scroll.saturating_sub(1);
                        }
                        inner.mark_dirty_and_render();
                    } else if inner.active_tab == IslandTab::Agents && inner.agent_sessions.len() > 3 {
                        if delta < 0 {
                            inner.agent_scroll = inner.agent_scroll.saturating_add(1);
                        } else {
                            inner.agent_scroll = inner.agent_scroll.saturating_sub(1);
                        }
                        inner.mark_dirty_and_render();
                    } else if inner.active_tab == IslandTab::Alerts && inner.notifications.len() > 3 {
                        if delta < 0 {
                            inner.alerts_scroll = inner.alerts_scroll.saturating_add(1);
                        } else {
                            inner.alerts_scroll = inner.alerts_scroll.saturating_sub(1);
                        }
                        inner.mark_dirty_and_render();
                    }
                }
                LRESULT(0)
            }

            WM_LBUTTONDOWN => {
                let mut inner = cell.borrow_mut();
                let (x, y) = mouse_lparam_to_logical(&inner, lparam);

                if let Some(hit) = inner.hit_test(x, y) {
                    inner.pressed_hit = Some(hit);
                    inner.press_scale.snap(0.92);
                    inner.press_scale.target = 1.0;
                    inner.trigger_micro_anim();
                    let prev_tab = inner.active_tab;
                    match hit {
                        HitId::GripDrag => {
                            let mut pt = POINT::default();
                            let _ = GetCursorPos(&mut pt);
                            inner.dragging_bezel = true;
                            inner.drag_start_cursor_x = pt.x;
                            inner.drag_start_offset_x = inner.config.offset_x;
                            let _ = SetCapture(hwnd);
                            return LRESULT(0);
                        }
                        HitId::TabMusic => inner.active_tab = IslandTab::Music,
                        HitId::TabWeb => inner.active_tab = IslandTab::Web,
                        HitId::TabAlerts => {
                            inner.active_tab = IslandTab::Alerts;
                            inner.queue_action(IslandAction::NotificationsMarkRead);
                        }
                        HitId::TabAgents => inner.active_tab = IslandTab::Agents,
                        HitId::TabShelf => inner.active_tab = IslandTab::Shelf,
                        HitId::TabClipboard => inner.active_tab = IslandTab::Clipboard,
                        HitId::TabBento => inner.active_tab = IslandTab::Bento,
                        HitId::TabControls => {
                            inner.active_tab = IslandTab::Controls;
                            inner.controls_subpage = 0;
                            inner.queue_action(IslandAction::RefreshControlsLists);
                        }
                        HitId::TabCapture => inner.active_tab = IslandTab::Capture,
                        HitId::TabAudio => inner.active_tab = IslandTab::Audio,
                        HitId::QuickMicMute => inner.queue_action(IslandAction::ToggleMicMute),
                        HitId::MediaPrev => inner.queue_action(IslandAction::MediaPrev),
                        HitId::MediaPlayPause => inner.queue_action(IslandAction::MediaPlayPause),
                        HitId::MediaNext => inner.queue_action(IslandAction::MediaNext),
                        HitId::ToggleLyrics => {
                            let next = !inner.config.lyrics_enabled;
                            inner.config.lyrics_enabled = next;
                            inner.queue_action(IslandAction::ToggleLyrics(next));
                        }
                        HitId::MediaScrub => {
                            inner.dragging_scrub = true;
                            let _ = SetCapture(hwnd);
                            inner.handle_slider_drag(x, y, SliderDragKind::Scrub);
                        }
                        HitId::ClipFilter(idx) => {
                            let f = match idx {
                                1 => "text",
                                2 => "links",
                                3 => "images",
                                4 => "files",
                                5 => "snippets",
                                _ => "all",
                            };
                            inner.clipboard_filter = f.to_string();
                            inner.clipboard_scroll = 0;
                        }
                        HitId::ClipClear => {
                            inner.queue_action(IslandAction::ClearUnpinnedClipboard);
                        }
                        HitId::ClipRow(id) => {
                            inner.queue_action(IslandAction::RecopyClipboard(id));
                        }
                        HitId::ClipPin(id, pin) => {
                            inner.queue_action(IslandAction::TogglePinClipboard(id, pin));
                        }
                        HitId::ClipDelete(id) => {
                            inner.queue_action(IslandAction::DeleteClipboardEntry(id));
                        }
                        HitId::VolSlider => {
                            inner.dragging_vol = true;
                            let _ = SetCapture(hwnd);
                            inner.handle_slider_drag(x, y, SliderDragKind::Vol);
                        }
                        HitId::BrightSlider => {
                            inner.dragging_bright = true;
                            let _ = SetCapture(hwnd);
                            inner.handle_slider_drag(x, y, SliderDragKind::Bright);
                        }
                        HitId::TileWifi => inner.queue_action(IslandAction::ToggleWifi),
                        HitId::TileWifiDetail => {
                            inner.controls_subpage = 1;
                            inner.queue_action(IslandAction::RefreshControlsLists);
                        }
                        HitId::TileBluetooth => {
                            inner.queue_action(IslandAction::ToggleBluetooth)
                        }
                        HitId::TileBluetoothDetail => {
                            inner.controls_subpage = 2;
                            inner.queue_action(IslandAction::RefreshControlsLists);
                        }
                        HitId::ControlsBack => {
                            inner.controls_subpage = 0;
                        }
                        HitId::WifiConnectIdx(i) => {
                            if let Some(net) = inner.wifi_networks.get(i).cloned() {
                                if net.connected {
                                    inner.queue_action(IslandAction::WifiDisconnect);
                                } else {
                                    inner.queue_action(IslandAction::WifiConnect(net.profile_name));
                                }
                            }
                        }
                        HitId::BtConnectIdx(i) => {
                            if let Some(dev) = inner.bt_devices.get(i).cloned() {
                                inner.queue_action(IslandAction::BtToggleDevice(
                                    dev.address,
                                    dev.connected,
                                ));
                            }
                        }
                        HitId::TileDnd => inner.queue_action(IslandAction::ToggleDnd),
                        HitId::TileNightLight => {
                            inner.queue_action(IslandAction::ToggleNightLight)
                        }
                        HitId::PowerMode(idx) => {
                            let mode = match idx {
                                0 => "battery",
                                2 => "performance",
                                _ => "balanced",
                            };
                            inner.power_mode = mode.to_string();
                            inner.queue_action(IslandAction::SetPowerMode(mode));
                        }
                        HitId::CaptureScreenshot => {
                            inner.queue_action(IslandAction::CaptureScreenshot);
                        }
                        HitId::CaptureSnip => inner.queue_action(IslandAction::LaunchSnip),
                        HitId::CaptureRecordToggle => {
                            inner.queue_action(IslandAction::CaptureRecordToggle);
                        }
                        HitId::QuickAppLaunch(slot) => {
                            inner.queue_action(IslandAction::LaunchQuickApp(slot));
                        }
                        HitId::AudioTestChime => inner.queue_action(IslandAction::AudioTestChime),
                        HitId::AudioOpenSound => inner.queue_action(IslandAction::OpenSoundSettings),
                        HitId::AudioCameraMirror => inner.queue_action(IslandAction::ToggleCameraMirror),
                        HitId::CalendarJoin => inner.queue_action(IslandAction::CalendarJoin),
                        HitId::AudioPickRender(idx) => {
                            if let Some(dev) = inner.render_devices.get(idx) {
                                let did = dev.id.clone();
                                inner.queue_action(IslandAction::AudioSetDefaultDevice(did));
                            }
                        }
                        HitId::AudioPickCapture(idx) => {
                            if let Some(dev) = inner.capture_devices.get(idx) {
                                let did = dev.id.clone();
                                inner.queue_action(IslandAction::AudioSetDefaultDevice(did));
                            }
                        }
                        HitId::TileStudio => inner.queue_action(IslandAction::OpenStudio),
                        HitId::ShelfClear => inner.queue_action(IslandAction::ShelfClear),
                        HitId::ShelfSendPhone => {
                            inner.active_tab = IslandTab::Web;
                            inner.web_beam_subtab = 1;
                            if !inner.beam.active {
                                inner.queue_action(IslandAction::StartBeam);
                            }
                        }
                        HitId::ShelfRow(id) => {
                            inner.shelf_drag_cand = Some((id, x as i32, y as i32));
                        }
                        HitId::ShelfOpen(id) => inner.queue_action(IslandAction::ShelfOpen(id)),
                        HitId::ShelfRemove(id) => inner.queue_action(IslandAction::ShelfRemove(id)),
                        HitId::WebSubTab(idx) => {
                            inner.web_beam_subtab = idx;
                        }
                        HitId::WebOpenPreset(idx) => {
                            if let Some(p) = inner.web_presets.get(idx) {
                                let u = p.url.clone();
                                inner.queue_action(IslandAction::WebDrawerToggle(Some(u)));
                            }
                        }
                        HitId::WebDrawerToggleBtn => {
                            inner.queue_action(IslandAction::WebDrawerToggle(None));
                        }
                        HitId::BeamStart => inner.queue_action(IslandAction::StartBeam),
                        HitId::BeamStop => inner.queue_action(IslandAction::StopBeam),
                        HitId::BeamApprove => {
                            let rid = inner.beam.pending_device.as_ref().map(|p| p.request_id.clone());
                            inner.queue_action(IslandAction::ApproveBeamPair(rid));
                        }
                        HitId::BeamDeny => {
                            let rid = inner.beam.pending_device.as_ref().map(|p| p.request_id.clone());
                            inner.queue_action(IslandAction::DenyBeamPair(rid));
                        }
                        HitId::AlertRemDone(id) => {
                            inner.queue_action(IslandAction::CompleteReminder(id));
                        }
                        HitId::AlertRemSnooze(id) => {
                            inner.queue_action(IslandAction::SnoozeReminder(id));
                        }
                        HitId::TimerToggle => inner.queue_action(IslandAction::TimerToggle),
                        HitId::TimerReset => inner.queue_action(IslandAction::TimerReset),
                        HitId::SwToggle => inner.queue_action(IslandAction::StopwatchToggle),
                        HitId::SwLap => inner.queue_action(IslandAction::StopwatchLap),
                        HitId::SwReset => inner.queue_action(IslandAction::StopwatchReset),
                        HitId::BentoCard(slot) => {
                            inner.bento_drag = Some((slot, x, y));
                            let _ = SetCapture(hwnd);
                        }
                        HitId::BentoTodoToggle(tid) => {
                            inner.bento_drag = Some((1, x, y));
                            let _ = SetCapture(hwnd);
                            let _ = tid;
                        }
                        HitId::BentoBellFocus => {
                            inner.bento_focus_mode = !inner.bento_focus_mode;
                        }
                        HitId::AgentsSubTab(idx) => {
                            inner.agents_subtab = idx;
                        }
                        HitId::AgentFocus(idx) => {
                            if let Some(s) = inner.agent_sessions.get(idx) {
                                let sid = s.session_id.clone();
                                inner.queue_action(IslandAction::AgentFocus(sid));
                            }
                        }
                        HitId::AgentDismiss(idx) => {
                            if let Some(s) = inner.agent_sessions.get(idx) {
                                let sid = s.session_id.clone();
                                inner.queue_action(IslandAction::AgentDismiss(sid));
                            }
                        }
                        HitId::AgentClearAll => {
                            inner.queue_action(IslandAction::AgentClearAll);
                        }
                        HitId::PinWidget(which) => {
                            let wid = match which {
                                1 => "drop-countdown",
                                2 => "drop-weather",
                                _ => "drop-clock",
                            };
                            inner.queue_action(IslandAction::PinWidgetToDesktop(wid));
                        }
                        HitId::NotifyDismiss(idx) => {
                            if let Some(n) = inner.notifications.get(idx) {
                                let nid = n.id;
                                inner.queue_action(IslandAction::NotifyDismiss(nid));
                            }
                        }
                        HitId::NotifyClearAll => {
                            inner.queue_action(IslandAction::NotifyClearAll);
                        }
                        HitId::ObsRecordToggle => {
                            inner.queue_action(IslandAction::ObsRecordToggle);
                        }
                        HitId::ObsRecordPause => {
                            inner.queue_action(IslandAction::ObsRecordPause);
                        }
                        HitId::ObsStreamToggle => {
                            inner.queue_action(IslandAction::ObsStreamToggle);
                        }
                        HitId::WebDrawerOpenTwitch => {
                            inner.queue_action(IslandAction::WebDrawerToggle(Some("twitch".to_string())));
                        }
                        HitId::ProgressClear => {
                            inner.queue_action(IslandAction::ProgressClear(None));
                        }
                        HitId::SecondaryPill => {
                            if let Some(tab) = inner.secondary_activity_tab {
                                inner.active_tab = tab;
                            }
                            inner.view_state = IslandViewState::Expanded;
                            inner.sync_targets_and_animate(false);
                        }
                    }
                    if inner.active_tab != prev_tab {
                        inner.tab_pill_x.target = tab_pill_x_for(inner.active_tab);
                        inner.tab_fade.snap(0.85);
                        inner.tab_fade.target = 1.0;
                        inner.trigger_micro_anim();
                    }
                    inner.sync_live_timer();
                    let (_, target_h) = inner.expanded_size();
                    if inner.view_state == IslandViewState::Expanded
                        && (inner.spring_h.target - target_h).abs() > 1.0
                    {
                        inner.sync_targets_and_animate(false);
                    } else {
                        inner.mark_dirty_and_render();
                    }
                } else if inner.view_state != IslandViewState::Expanded {
                    inner.view_state = IslandViewState::Expanded;
                    inner.sync_targets_and_animate(false);
                }
                LRESULT(0)
            }

            WM_LBUTTONUP => {
                let mut inner = cell.borrow_mut();
                let (x, y) = mouse_lparam_to_logical(&inner, lparam);
                inner.shelf_drag_cand = None;

                if let Some((slot, _sx, _sy)) = inner.bento_drag.take() {
                    let _ = ReleaseCapture();
                    let body_h = inner.spring_h.val;
                    let kind = inner
                        .config
                        .bento_cards
                        .get(slot)
                        .map(|s| s.as_str())
                        .unwrap_or(match slot {
                            0 => "worldclock",
                            1 => "todo",
                            2 => "weather",
                            _ => "battery",
                        })
                        .to_string();
                    if y > body_h - 4.0 {
                        let mut pt = POINT {
                            x: (lparam.0 & 0xFFFF) as i16 as i32,
                            y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                        };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        inner.queue_action(IslandAction::BentoMountAt(kind, pt.x, pt.y));
                    } else if kind == "todo" {
                        if let Some(HitId::BentoTodoToggle(tid)) = inner.hit_test(x, y) {
                            inner.queue_action(IslandAction::BentoToggleTodo(tid));
                        }
                    } else if kind == "focus_timer" {
                        inner.bento_focus_mode = true;
                        inner.mark_dirty_and_render();
                    }
                    return LRESULT(0);
                }

                let was_dragging = inner.dragging_bezel
                    || inner.dragging_scrub
                    || inner.dragging_music_vol
                    || inner.dragging_vol
                    || inner.dragging_bright;
                if inner.dragging_bezel {
                    inner.dragging_bezel = false;
                    inner.queue_action(IslandAction::PersistConfig);
                }
                inner.dragging_scrub = false;
                inner.dragging_music_vol = false;
                inner.dragging_vol = false;
                inner.dragging_bright = false;
                if was_dragging {
                    let _ = ReleaseCapture();
                }
                if inner.pressed_hit.take().is_some() {
                    inner.press_scale.target = 1.0;
                    if inner.view_state == IslandViewState::Expanded {
                        inner.trigger_micro_anim();
                        inner.mark_dirty_and_render();
                    }
                }
                LRESULT(0)
            }

            WM_DISPLAYCHANGE => {
                let mut inner = cell.borrow_mut();
                inner.refresh_dpi_scale();
                inner.last_visual_rect = (0, 0, 0, 0);
                inner.last_input_rect = (0, 0, 0, 0);
                inner.is_shown = false;
                inner.sync_targets_and_animate(true);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn hex_color(hex: &str, alpha: f32) -> D2D1_COLOR_F {
    let s = hex.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(255) as f32 / 255.0;
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(255) as f32 / 255.0;
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(255) as f32 / 255.0;
        D2D1_COLOR_F { r, g, b, a: alpha }
    } else {
        D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: alpha,
        }
    }
}

unsafe fn create_rim_brush(
    rt: &ID2D1RenderTarget,
    y0: f32,
    y1: f32,
    is_glass: bool,
    is_paper: bool,
) -> Option<ID2D1LinearGradientBrush> {
    let top_col = if is_paper {
        hex_color("#000000", 0.14)
    } else if is_glass {
        hex_color("#FFFFFF", 0.24)
    } else {
        hex_color("#FFFFFF", 0.10)
    };
    let bot_col = if is_paper {
        hex_color("#000000", 0.04)
    } else if is_glass {
        hex_color("#FFFFFF", 0.06)
    } else {
        hex_color("#FFFFFF", 0.03)
    };
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: top_col,
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: bot_col,
        },
    ];
    let stop_coll = rt
        .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        .ok()?;
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: D2D_POINT_2F { x: 0.0, y: y0 },
        endPoint: D2D_POINT_2F { x: 0.0, y: y1 },
    };
    rt.CreateLinearGradientBrush(&props, None, &stop_coll).ok()
}

unsafe fn create_glass_sheen_brush(
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Option<ID2D1LinearGradientBrush> {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: hex_color("#FFFFFF", 0.14),
        },
        D2D1_GRADIENT_STOP {
            position: 0.45,
            color: hex_color("#FFFFFF", 0.03),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: hex_color("#FFFFFF", 0.0),
        },
    ];
    let stop_coll = rt
        .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        .ok()?;
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: D2D_POINT_2F { x, y },
        endPoint: D2D_POINT_2F {
            x: x + w * 0.85,
            y: y + h * 0.85,
        },
    };
    rt.CreateLinearGradientBrush(&props, None, &stop_coll).ok()
}

unsafe fn build_notch_path_geometry(
    d2d: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    shoulder: f32,
    r_bot: f32,
) -> Option<ID2D1PathGeometry> {
    let geo: ID2D1PathGeometry = d2d.CreatePathGeometry().ok()?;
    let sink = geo.Open().ok()?;

    let s = shoulder;
    let body_l = x + s;
    let body_r = x + w - s;
    let body_w = (body_r - body_l).max(8.0);
    let top = y;
    let bot = y + h - 0.5;
    let r_b = r_bot.min((body_w * 0.45).max(2.0));
    let ext = (r_b * 1.28).min(body_w * 0.5).min((bot - top - s).max(2.0));
    let h_off = (r_b * 0.38).min(ext * 0.72);

    sink.BeginFigure(D2D_POINT_2F { x, y: top }, D2D1_FIGURE_BEGIN_FILLED);
    // Concave top-left tangential ear shoulder
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: x + s * 0.62, y: top },
        point2: D2D_POINT_2F { x: body_l, y: top + s * 0.38 },
        point3: D2D_POINT_2F { x: body_l, y: top + s },
    });
    // Left vertical edge down to G2 squircle corner
    sink.AddLine(D2D_POINT_2F {
        x: body_l,
        y: (bot - ext).max(top + s),
    });
    // Bottom-left G2 squircle corner
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: body_l, y: bot - h_off },
        point2: D2D_POINT_2F { x: body_l + h_off, y: bot },
        point3: D2D_POINT_2F { x: body_l + ext, y: bot },
    });
    // Bottom edge
    sink.AddLine(D2D_POINT_2F {
        x: body_r - ext,
        y: bot,
    });
    // Bottom-right G2 squircle corner
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: body_r - h_off, y: bot },
        point2: D2D_POINT_2F { x: body_r, y: bot - h_off },
        point3: D2D_POINT_2F {
            x: body_r,
            y: (bot - ext).max(top + s),
        },
    });
    // Right vertical edge up to concave shoulder
    sink.AddLine(D2D_POINT_2F {
        x: body_r,
        y: top + s,
    });
    // Concave top-right tangential ear shoulder
    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
        point1: D2D_POINT_2F { x: body_r, y: top + s * 0.38 },
        point2: D2D_POINT_2F {
            x: x + w - s * 0.62,
            y: top,
        },
        point3: D2D_POINT_2F { x: x + w, y: top },
    });

    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    let _ = sink.Close();
    Some(geo)
}

unsafe fn build_island_shape_geometry(
    d2d: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    shoulder: f32,
    r_bot: f32,
    is_notch: bool,
) -> Option<ID2D1Geometry> {
    if is_notch {
        build_notch_path_geometry(d2d, x, y, w, h, shoulder, r_bot).map(Into::into)
    } else {
        build_squircle_geometry(d2d, x + 0.5, y + 0.5, (w - 1.0).max(4.0), (h - 1.0).max(4.0), r_bot)
            .map(Into::into)
    }
}

unsafe fn draw_pill_surface(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    bg: D2D1_COLOR_F,
    is_glass: bool,
    is_paper: bool,
) -> Option<ID2D1Geometry> {
    let Some(geo) = build_squircle_geometry(d2d, x, y, w, h, r) else {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r,
            radiusY: r,
        };
        if let Ok(brush) = rt.CreateSolidColorBrush(&bg, None) {
            rt.FillRoundedRectangle(&rr, &brush);
        }
        return d2d.CreateRoundedRectangleGeometry(&rr).ok().map(Into::into);
    };
    if let Ok(brush) = rt.CreateSolidColorBrush(&bg, None) {
        rt.FillGeometry(&geo, &brush, None);
    }
    if is_glass {
        if let Some(sheen) = create_glass_sheen_brush(rt, x, y, w, h) {
            rt.FillGeometry(&geo, &sheen, None);
        }
    }
    if let Some(rim_brush) = create_rim_brush(rt, y, y + h, is_glass, is_paper) {
        rt.DrawGeometry(&geo, &rim_brush, if is_glass { 1.0 } else { 0.75 }, None);
    }
    if is_glass && w > 28.0 && h >= 16.0 {
        let spec = D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.24,
        };
        fill_rounded_rect(
            rt,
            x + r.min(20.0),
            y + 1.0,
            (w - r.min(20.0) * 2.0).max(8.0),
            1.0,
            0.5,
            spec,
        );
    }
    Some(geo.into())
}

unsafe fn draw_notch_surface(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    shoulder: f32,
    r_bot: f32,
    bg: D2D1_COLOR_F,
    is_glass: bool,
    is_paper: bool,
) -> Option<ID2D1Geometry> {
    let geo = build_notch_path_geometry(d2d, x, y, w, h, shoulder, r_bot)?;

    if let Ok(brush) = rt.CreateSolidColorBrush(&bg, None) {
        rt.FillGeometry(&geo, &brush, None);
    }
    if is_glass {
        if let Some(sheen) = create_glass_sheen_brush(rt, x, y, w, h) {
            rt.FillGeometry(&geo, &sheen, None);
        }
    }
    if let Some(rim_brush) = create_rim_brush(rt, y, y + h, is_glass, is_paper) {
        rt.DrawGeometry(&geo, &rim_brush, if is_glass { 1.0 } else { 0.75 }, None);
    }
    if is_glass && w > 40.0 {
        let spec = D2D1_COLOR_F {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.24,
        };
        let body_l = x + shoulder;
        let body_r = x + w - shoulder;
        fill_rounded_rect(
            rt,
            body_l + 8.0,
            y + 1.0,
            (body_r - body_l - 16.0).max(8.0),
            1.0,
            0.5,
            spec,
        );
    }
    Some(geo.into())
}

unsafe fn draw_six_dot_grip(rt: &ID2D1RenderTarget, x: f32, y: f32, color: D2D1_COLOR_F) {
    let col = D2D1_COLOR_F {
        a: 0.42,
        ..color
    };
    if let Ok(brush) = rt.CreateSolidColorBrush(&col, None) {
        for r in 0..3 {
            for c in 0..2 {
                let ell = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: x + (c as f32) * 3.8,
                        y: y + (r as f32) * 3.8,
                    },
                    radiusX: 1.1,
                    radiusY: 1.1,
                };
                rt.FillEllipse(&ell, &brush);
            }
        }
    }
}

unsafe fn draw_text_aligned(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    size: f32,
    weight: u32,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) {
    draw_text_aligned_ex(
        rt,
        dwrite,
        text,
        x,
        y,
        w,
        h,
        family,
        size,
        weight,
        color,
        align,
        false,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text_aligned_ex(
    rt: &ID2D1RenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    size: f32,
    weight: u32,
    color: D2D1_COLOR_F,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
    tabular_nums: bool,
    custom_tracking_em: Option<f32>,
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

    let txt_w: Vec<u16> = text.encode_utf16().collect();
    let Ok(brush) = rt.CreateSolidColorBrush(&color, None) else {
        return;
    };
    if let Ok(layout) = dwrite.CreateTextLayout(&txt_w, &fmt, w.max(1.0), h.max(1.0)) {
        if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
            crate::typography::configure_text_layout(
                dwrite,
                &layout1,
                txt_w.len() as u32,
                size,
                tabular_nums,
                custom_tracking_em,
            );
        }
        rt.DrawTextLayout(
            D2D_POINT_2F { x, y },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
}

fn decode_image_bytes_to_bgra(
    wic: &IWICImagingFactory,
    bytes: &[u8],
    target_w: u32,
    target_h: u32,
) -> Option<DecodedThumb> {
    crate::island_icons::decode_image_bytes_to_bgra(wic, bytes, target_w, target_h)
}

fn extract_exe_icon_bgra(exe_path: &str) -> Option<DecodedThumb> {
    let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut sfi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || sfi.hIcon.0.is_null() {
            return None;
        }
        let thumb = hicon_to_bgra(sfi.hIcon, 32, 32);
        let _ = DestroyIcon(sfi.hIcon);
        thumb
    }
}

unsafe fn hicon_to_bgra(hicon: HICON, tw: i32, th: i32) -> Option<DecodedThumb> {
    let mut ii = ICONINFO::default();
    if GetIconInfo(hicon, &mut ii).is_err() {
        return None;
    }
    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen_dc);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: tw,
            biHeight: -th,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let Ok(dib) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        if !ii.hbmColor.0.is_null() {
            let _ = DeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.0.is_null() {
            let _ = DeleteObject(ii.hbmMask);
        }
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        return None;
    };

    let old = SelectObject(mem_dc, dib);
    let _ = windows::Win32::UI::WindowsAndMessaging::DrawIconEx(
        mem_dc,
        0,
        0,
        hicon,
        tw,
        th,
        0,
        None,
        windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
    );
    let len = (tw * th * 4) as usize;
    let mut bgra = vec![0u8; len];
    if !bits.is_null() {
        std::ptr::copy_nonoverlapping(bits as *const u8, bgra.as_mut_ptr(), len);
    }

    SelectObject(mem_dc, old);
    let _ = DeleteObject(dib);
    if !ii.hbmColor.0.is_null() {
        let _ = DeleteObject(ii.hbmColor);
    }
    if !ii.hbmMask.0.is_null() {
        let _ = DeleteObject(ii.hbmMask);
    }
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(None, screen_dc);
    Some(DecodedThumb {
        w: tw as u32,
        h: th as u32,
        bgra,
    })
}
