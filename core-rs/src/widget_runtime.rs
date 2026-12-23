use crate::data_providers::DataProviders;
use crate::logging::{drop_data_root, log_error, log_info, log_warn};
use drop_shared::{MountedWidgetConfig, WidgetElement, WidgetManifest};

#[path = "widget_custom.rs"]
mod custom;
pub use custom::WidgetLiveExtras;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1PathGeometry, ID2D1RenderTarget, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    MonitorFromWindow, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW, GetWindowLongPtrW,
    GetWindowRect, KillTimer, LoadCursorW, PostMessageW, RegisterClassExW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, UnregisterClassW, UpdateLayeredWindow, CREATESTRUCTW,
    GWLP_HWNDPARENT, GWLP_USERDATA, GWL_EXSTYLE, HTCAPTION, HTTRANSPARENT, HWND_BOTTOM, IDC_ARROW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, ULW_ALPHA, WINDOWPOS,
    WINDOW_EX_STYLE, WM_APP, WM_EXITSIZEMOVE, WM_MOUSEWHEEL, WM_MOVING, WM_NCCREATE,
    WM_NCHITTEST, WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

pub const CLOCK_TIMER_ID: usize = 1004;
pub const WM_WIDGET_MOVED: u32 = WM_APP + 205;
pub const WM_WIDGET_RESIZED: u32 = WM_APP + 217;

static WIDGET_SIBLINGS: OnceLock<Mutex<Vec<(isize, RECT)>>> = OnceLock::new();

fn siblings_lock() -> &'static Mutex<Vec<(isize, RECT)>> {
    WIDGET_SIBLINGS.get_or_init(|| Mutex::new(Vec::new()))
}

fn progman_hwnd() -> Option<HWND> {
    unsafe {
        FindWindowW(w!("Progman"), None)
            .ok()
            .filter(|h| !h.0.is_null())
    }
}

const WIDGET_CLASS_NAME: PCWSTR = w!("DropWidgetWindow");

struct PaletteColors {
    ink: &'static str,
    paper: &'static str,
    accent: &'static str,
}

fn palette_for(id: &str) -> PaletteColors {
    match id {
        "cobalt-chalk" => PaletteColors {
            ink: "#131620",
            paper: "#F2F4F8",
            accent: "#5B8DEF",
        },
        "ember-sand" => PaletteColors {
            ink: "#1B1615",
            paper: "#F5EFEA",
            accent: "#F26D4B",
        },
        "mint-graphite" => PaletteColors {
            ink: "#141918",
            paper: "#EFF5F3",
            accent: "#5FE3B3",
        },
        "amber-obsidian" => PaletteColors {
            ink: "#171512",
            paper: "#F4F1EA",
            accent: "#F5B841",
        },
        "rose-slate" => PaletteColors {
            ink: "#1A1518",
            paper: "#F5EFF3",
            accent: "#F07AA5",
        },
        _ => PaletteColors {
            ink: "#151518",
            paper: "#F3F2EC",
            accent: "#D2F345",
        },
    }
}

struct WidgetWndUserData {
    controller_hwnd: HWND,
    locked: bool,
    scale: f32,
}

struct MountedWidget {
    config: MountedWidgetConfig,
    manifest: WidgetManifest,
    hwnd: HWND,
    last_render_key: String,
}

pub struct WidgetRuntime {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    class_registered: bool,
    locked: bool,
    use_24h: bool,

    d2d_factory: Option<ID2D1Factory>,
    wic_factory: Option<IWICImagingFactory>,
    dwrite_factory: Option<IDWriteFactory>,

    widgets: HashMap<String, MountedWidget>,
}

impl WidgetRuntime {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            class_registered: false,
            locked: false,
            use_24h: true,
            d2d_factory: None,
            wic_factory: None,
            dwrite_factory: None,
            widgets: HashMap::new(),
        }
    }

    pub fn initialize(&mut self, instance: HINSTANCE, controller_hwnd: HWND, locked: bool) -> bool {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
        self.locked = locked;

        Self::seed_starter_manifests();

        unsafe {
            self.d2d_factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok();
            self.wic_factory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            self.dwrite_factory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok();
        }

        if self.d2d_factory.is_none() || self.wic_factory.is_none() || self.dwrite_factory.is_none()
        {
            log_error("WidgetRuntime failed creating shared D2D/WIC/DWrite factories");
            return false;
        }
        if let Some(ref dw) = self.dwrite_factory {
            let _ = crate::typography::ensure_loaded(dw);
        }

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(Self::widget_wnd_proc),
            hInstance: instance,
            lpszClassName: WIDGET_CLASS_NAME,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            ..Default::default()
        };

        if unsafe { RegisterClassExW(&wc) } == 0 {
            log_error("WidgetRuntime RegisterClassExW failed");
            return false;
        }
        self.class_registered = true;
        true
    }

    pub fn shared_factories(
        &self,
    ) -> (
        Option<ID2D1Factory>,
        Option<IWICImagingFactory>,
        Option<IDWriteFactory>,
    ) {
        (
            self.d2d_factory.clone(),
            self.wic_factory.clone(),
            self.dwrite_factory.clone(),
        )
    }

    pub fn unmount_all(&mut self, providers: &mut DataProviders) {
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for id in ids {
            self.destroy_widget_hwnd(&id);
        }
        self.widgets.clear();
        self.sync_subscriptions(providers);
    }

    pub fn shutdown(&mut self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, CLOCK_TIMER_ID);
            }
        }

        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for id in ids {
            self.destroy_widget_hwnd(&id);
        }
        self.widgets.clear();

        self.dwrite_factory = None;
        self.wic_factory = None;
        self.d2d_factory = None;

        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(WIDGET_CLASS_NAME, self.instance);
            }
            self.class_registered = false;
        }
    }

    pub fn widgets_dir() -> PathBuf {
        let dir = drop_data_root().join("widgets");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn seed_starter_manifests() {
        let root = Self::widgets_dir();
        let starters: &[(&str, &str)] = &[
            (
                "drop-clock",
                r##"{
  "id": "drop-clock",
  "name": "Solitude Clock",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Native local time and day progress indicator.",
  "width": 280,
  "height": 124,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "palette": "acid-lime",
  "subscriptions": ["clock"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 280, "h": 124, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 18, "w": 180, "h": 52, "bind": "clock.time_24h", "font_family": "Inter", "font_size": 42, "font_weight": 300, "color": "#FFFFFF" },
    { "type": "text", "x": 20, "y": 78, "w": 180, "h": 20, "bind": "clock.date_short", "font_family": "JetBrains Mono", "font_size": 11, "font_weight": 500, "color": "#A1A1AA" },
    { "type": "progress_ring", "x": 214, "y": 36, "w": 46, "h": 46, "bind": "clock.day_progress", "color": "#D2F345", "stroke_width": 3, "wavy": true }
  ]
}"##,
            ),
            (
                "drop-quote",
                r##"{
  "id": "drop-quote",
  "name": "Editorial Quote",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Editorial quote bound to active pack context.",
  "width": 320,
  "height": 112,
  "skin": "mono",
  "surface": "smoke",
  "shape": "rect",
  "subscriptions": ["pack"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 320, "h": 112, "radius": 14, "fill": "#101014", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 16, "w": 280, "h": 16, "bind": "pack.title", "font_family": "JetBrains Mono", "font_size": 10, "font_weight": 500, "color": "#71717A" },
    { "type": "text", "x": 20, "y": 40, "w": 280, "h": 54, "bind": "pack.quote", "font_family": "Instrument Serif", "font_size": 20, "italic": true, "color": "#FFFFFF" }
  ]
}"##,
            ),
            (
                "drop-countdown",
                r##"{
  "id": "drop-countdown",
  "name": "Goal Countdown",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "D-XX milestone countdown widget.",
  "width": 220,
  "height": 120,
  "skin": "play",
  "surface": "obsidian",
  "shape": "scallop",
  "palette": "acid-lime",
  "subscriptions": ["countdown"],
  "elements": [
    { "type": "scallop", "x": 0, "y": 0, "w": 220, "h": 120, "fill": "#151518" },
    { "type": "text", "x": 24, "y": 26, "w": 172, "h": 42, "bind": "countdown.days_label", "font_family": "Inter", "font_size": 32, "font_weight": 600, "align": "center", "color": "#D2F345" },
    { "type": "text", "x": 24, "y": 74, "w": 172, "h": 20, "bind": "countdown.target_label", "font_family": "JetBrains Mono", "font_size": 11, "align": "center", "color": "#F3F2EC" }
  ]
}"##,
            ),
            (
                "drop-weather",
                r##"{
  "id": "drop-weather",
  "name": "Minimal Weather",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Keyless Open-Meteo ambient weather readout.",
  "width": 240,
  "height": 112,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["weather"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 240, "h": 112, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 16, "w": 200, "h": 16, "bind": "weather.city", "font_family": "JetBrains Mono", "font_size": 10, "font_weight": 600, "color": "#71717A" },
    { "type": "text", "x": 20, "y": 38, "w": 120, "h": 42, "bind": "weather.temp", "font_family": "Inter", "font_size": 34, "font_weight": 300, "color": "#FFFFFF" },
    { "type": "text", "x": 20, "y": 82, "w": 200, "h": 18, "bind": "weather.condition", "font_family": "Inter", "font_size": 12, "font_weight": 500, "color": "#A1A1AA" }
  ]
}"##,
            ),
            (
                "drop-worldclock",
                r##"{
  "id": "drop-worldclock",
  "name": "World Clock",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Dual timezone UTC-offset desk clock.",
  "width": 280,
  "height": 112,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["worldclock"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 280, "h": 112, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 18, "w": 110, "h": 16, "bind": "worldclock.label_1", "font_family": "JetBrains Mono", "font_size": 10, "font_weight": 600, "color": "#71717A" },
    { "type": "text", "x": 20, "y": 42, "w": 110, "h": 40, "bind": "worldclock.time_1", "font_family": "Inter", "font_size": 30, "font_weight": 300, "color": "#FFFFFF" },
    { "type": "text", "x": 152, "y": 18, "w": 110, "h": 16, "bind": "worldclock.label_2", "font_family": "JetBrains Mono", "font_size": 10, "font_weight": 600, "color": "#71717A" },
    { "type": "text", "x": 152, "y": 42, "w": 110, "h": 40, "bind": "worldclock.time_2", "font_family": "Inter", "font_size": 30, "font_weight": 300, "color": "#A1A1AA" }
  ]
}"##,
            ),
            (
                "drop-photo",
                r##"{
  "id": "drop-photo",
  "name": "Photo Frame",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Zero-idle local desktop photo frame.",
  "width": 220,
  "height": 220,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["photo"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 220, "h": 220, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "image", "x": 8, "y": 8, "w": 204, "h": 174, "radius": 10, "bind": "photo.path" },
    { "type": "text", "x": 12, "y": 190, "w": 196, "h": 18, "bind": "photo.caption", "font_family": "JetBrains Mono", "font_size": 10, "align": "center", "color": "#71717A" }
  ]
}"##,
            ),
            (
                "drop-batteries",
                r##"{
  "id": "drop-batteries",
  "name": "Power & Battery",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "System battery level and AC charging telemetry.",
  "width": 240,
  "height": 112,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["battery"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 240, "h": 112, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 16, "w": 200, "h": 16, "bind": "battery.pc_state", "font_family": "JetBrains Mono", "font_size": 10, "font_weight": 600, "color": "#71717A" },
    { "type": "text", "x": 20, "y": 38, "w": 140, "h": 40, "bind": "battery.pc_pct", "font_family": "Inter", "font_size": 32, "font_weight": 300, "color": "#FFFFFF" },
    { "type": "progress_bar", "x": 20, "y": 86, "w": 200, "h": 8, "bind": "battery.pc_pct" }
  ]
}"##,
            ),
            (
                "drop-github",
                r##"{
  "id": "drop-github",
  "name": "GitHub Activity",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Public GitHub repositories and follower summary.",
  "width": 280,
  "height": 112,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["github"],
  "elements": [
    { "type": "rect", "x": 0, "y": 0, "w": 280, "h": 112, "radius": 14, "fill": "#0D0D0F", "stroke": "#27272A", "stroke_width": 1 },
    { "type": "text", "x": 20, "y": 18, "w": 240, "h": 18, "bind": "github.username", "font_family": "JetBrains Mono", "font_size": 11, "font_weight": 600, "color": "#A1A1AA" },
    { "type": "text", "x": 20, "y": 44, "w": 240, "h": 24, "bind": "github.summary", "font_family": "Inter", "font_size": 16, "font_weight": 500, "color": "#FFFFFF" },
    { "type": "text", "x": 20, "y": 76, "w": 110, "h": 18, "bind": "github.repos", "font_family": "JetBrains Mono", "font_size": 11, "color": "#71717A" },
    { "type": "text", "x": 140, "y": 76, "w": 120, "h": 18, "bind": "github.followers", "font_family": "JetBrains Mono", "font_size": 11, "color": "#71717A" }
  ]
}"##,
            ),
            (
                "drop-visualizer-bars",
                r##"{
  "id": "drop-visualizer-bars",
  "name": "Spectrum Bars",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live WASAPI 32-band audio spectrum visualizer (Monstercat style, 0% CPU when silent).",
  "width": 340,
  "height": 120,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["visualizer"],
  "elements": [
    { "type": "custom_visualizer", "x": 0, "y": 0, "w": 340, "h": 120, "style": "bars" }
  ]
}"##,
            ),
            (
                "drop-visualizer-circle",
                r##"{
  "id": "drop-visualizer-circle",
  "name": "VisBubble Ring",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Radial audio spectrum visualizer around minimalist clock.",
  "width": 220,
  "height": 220,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["visualizer", "clock"],
  "elements": [
    { "type": "custom_visualizer", "x": 0, "y": 0, "w": 220, "h": 220, "style": "circle" }
  ]
}"##,
            ),
            (
                "drop-mond",
                r##"{
  "id": "drop-mond",
  "name": "Mond Editorial Clock",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Wide-tracked Rainmeter Mond inspired weekday typography.",
  "width": 420,
  "height": 132,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["clock"],
  "elements": [
    { "type": "custom_mond", "x": 0, "y": 0, "w": 420, "h": 132 }
  ]
}"##,
            ),
            (
                "drop-nothing",
                r##"{
  "id": "drop-nothing",
  "name": "Nothing Dot Matrix",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Dot-matrix clock, weather, and battery readout.",
  "width": 280,
  "height": 124,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["clock", "weather", "battery"],
  "elements": [
    { "type": "custom_nothing", "x": 0, "y": 0, "w": 280, "h": 124 }
  ]
}"##,
            ),
            (
                "drop-gauges",
                r##"{
  "id": "drop-gauges",
  "name": "Hardware Gauges",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "CPU, RAM, GPU VRAM rings + Network sparkline.",
  "width": 340,
  "height": 136,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["system"],
  "elements": [
    { "type": "custom_gauges", "x": 0, "y": 0, "w": 340, "h": 136 }
  ]
}"##,
            ),
            (
                "drop-cleartext",
                r##"{
  "id": "drop-cleartext",
  "name": "Cleartext Now Playing",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Minimal SMTC album art, track typography, and active mini equalizer.",
  "width": 340,
  "height": 96,
  "skin": "mono",
  "surface": "smoke",
  "shape": "rect",
  "subscriptions": ["media"],
  "elements": [
    { "type": "custom_cleartext", "x": 0, "y": 0, "w": 340, "h": 96 }
  ]
}"##,
            ),
            (
                "drop-gif",
                r##"{
  "id": "drop-gif",
  "name": "Animated GIF",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Native WIC looping animated GIF or WebP desktop companion.",
  "width": 180,
  "height": 180,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["gif"],
  "elements": [
    { "type": "custom_gif", "x": 0, "y": 0, "w": 180, "h": 180 }
  ]
}"##,
            ),
            (
                "drop-playtime",
                r##"{
  "id": "drop-playtime",
  "name": "Play Time Tracker",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Event-driven daily active time leaderboard across games and apps.",
  "width": 280,
  "height": 156,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["playtime"],
  "elements": [
    { "type": "custom_playtime", "x": 0, "y": 0, "w": 280, "h": 156 }
  ]
}"##,
            ),
            (
                "drop-social",
                r##"{
  "id": "drop-social",
  "name": "Social Counter",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live follower/subscriber badge via GitHub or local webhook.",
  "width": 240,
  "height": 108,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["social"],
  "elements": [
    { "type": "custom_social", "x": 0, "y": 0, "w": 240, "h": 108 }
  ]
}"##,
            ),
            (
                "drop-ticker",
                r##"{
  "id": "drop-ticker",
  "name": "Market Ticker",
  "version": "1.0.0",
  "min_engine_version": "1.0.0",
  "author": "Drop Team",
  "description": "Live Crypto & Equity price + 24h delta badge.",
  "width": 240,
  "height": 108,
  "skin": "mono",
  "surface": "obsidian",
  "shape": "rect",
  "subscriptions": ["ticker"],
  "elements": [
    { "type": "custom_ticker", "x": 0, "y": 0, "w": 240, "h": 108 }
  ]
}"##,
            ),
        ];

        for (id, json_text) in starters {
            let dir = root.join(id);
            let manifest_path = dir.join("manifest.json");
            if !manifest_path.is_file() {
                let _ = fs::create_dir_all(&dir);
                let _ = fs::write(&manifest_path, json_text.as_bytes());
            }
        }
    }

    pub fn mount_widget(
        &mut self,
        mut cfg: MountedWidgetConfig,
        providers: &mut DataProviders,
    ) -> Result<(), String> {
        if cfg.manifest_path.trim().is_empty() {
            cfg.manifest_path = Self::widgets_dir()
                .join(&cfg.widget_id)
                .join("manifest.json")
                .to_string_lossy()
                .to_string();
        }

        let raw = fs::read_to_string(&cfg.manifest_path)
            .map_err(|e| format!("Failed reading manifest '{}': {e}", cfg.manifest_path))?;
        let manifest: WidgetManifest = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("Invalid widget manifest '{}': {e}", cfg.manifest_path))?;

        self.destroy_widget_hwnd(&cfg.widget_id);

        if cfg.scale <= 0.0 || !cfg.scale.is_finite() {
            cfg.scale = 1.0;
        }
        cfg.scale = cfg.scale.clamp(0.75, 1.50);

        let scaled_w = ((manifest.width as f32) * cfg.scale).round().max(1.0) as i32;
        let scaled_h = ((manifest.height as f32) * cfg.scale).round().max(1.0) as i32;

        let ex_style = self.compute_ex_style();
        let data = Box::new(WidgetWndUserData {
            controller_hwnd: self.controller_hwnd,
            locked: self.locked,
            scale: cfg.scale,
        });
        let data_ptr = Box::into_raw(data);

        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                WIDGET_CLASS_NAME,
                w!("DropWidget"),
                WS_POPUP | WS_VISIBLE,
                cfg.x,
                cfg.y,
                scaled_w,
                scaled_h,
                None,
                None,
                self.instance,
                Some(data_ptr as *const c_void),
            )
        }
        .map_err(|e| {
            unsafe {
                drop(Box::from_raw(data_ptr));
            }
            format!("CreateWindowExW widget failed: {e}")
        })?;

        unsafe {
            if let Some(owner) = progman_hwnd() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
            }
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                cfg.x,
                cfg.y,
                scaled_w,
                scaled_h,
                SWP_NOACTIVATE,
            );
        }

        self.widgets.insert(
            cfg.widget_id.clone(),
            MountedWidget {
                config: cfg,
                manifest,
                hwnd,
                last_render_key: String::new(),
            },
        );

        self.sync_subscriptions(providers);
        self.render_dirty_widgets(providers, true);
        self.refresh_siblings();
        self.schedule_next_clock_timer(providers);
        Ok(())
    }

    pub fn unmount_widget(&mut self, widget_id: &str, providers: &mut DataProviders) {
        self.destroy_widget_hwnd(widget_id);
        self.widgets.remove(widget_id);
        self.refresh_siblings();
        self.sync_subscriptions(providers);
        self.schedule_next_clock_timer(providers);
    }

    pub fn reload_widget(&mut self, widget_id: &str, providers: &mut DataProviders) -> Result<(), String> {
        let Some(existing) = self.widgets.get(widget_id).map(|w| w.config.clone()) else {
            return Err(format!("Widget '{widget_id}' is not mounted"));
        };
        self.mount_widget(existing, providers)
    }

    pub fn ensure_progman_owners(&self) {
        let Some(owner) = progman_hwnd() else {
            return;
        };
        for w in self.widgets.values() {
            if !w.hwnd.0.is_null() {
                unsafe {
                    SetWindowLongPtrW(w.hwnd, GWLP_HWNDPARENT, owner.0 as isize);
                    let _ = SetWindowPos(
                        w.hwnd,
                        HWND_BOTTOM,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                    );
                }
            }
        }
    }

    pub fn on_widget_resized(
        &mut self,
        hwnd_raw: isize,
        new_scale: f32,
        providers: &DataProviders,
    ) -> bool {
        let clamped = new_scale.clamp(0.75, 1.50);
        let mut found = false;
        for w in self.widgets.values_mut() {
            if w.hwnd.0 as isize == hwnd_raw {
                w.config.scale = clamped;
                w.last_render_key.clear();
                found = true;
                break;
            }
        }
        if found {
            self.render_dirty_widgets(providers, true);
            self.refresh_siblings();
        }
        found
    }

    pub fn refresh_siblings(&self) {
        let mut list = Vec::new();
        for w in self.widgets.values() {
            if !w.hwnd.0.is_null() {
                let mut rc = RECT::default();
                if unsafe { GetWindowRect(w.hwnd, &mut rc) }.is_ok() {
                    list.push((w.hwnd.0 as isize, rc));
                }
            }
        }
        if let Ok(mut g) = siblings_lock().lock() {
            *g = list;
        }
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
        let ex_style = self.compute_ex_style();
        for widget in self.widgets.values() {
            unsafe {
                SetWindowLongPtrW(widget.hwnd, GWL_EXSTYLE, ex_style.0 as isize);
                let ptr = GetWindowLongPtrW(widget.hwnd, GWLP_USERDATA) as *mut WidgetWndUserData;
                if !ptr.is_null() {
                    (*ptr).locked = locked;
                }
                let _ = SetWindowPos(
                    widget.hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                );
            }
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn mounted_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.widgets.keys().cloned().collect();
        ids.sort();
        ids
    }

    pub fn mounted_configs(&self) -> Vec<MountedWidgetConfig> {
        let mut list: Vec<MountedWidgetConfig> =
            self.widgets.values().map(|w| w.config.clone()).collect();
        list.sort_by(|a, b| a.widget_id.cmp(&b.widget_id));
        list
    }

    pub fn sync_moved_positions(&mut self) -> bool {
        let mut changed = false;
        for widget in self.widgets.values_mut() {
            let mut rc = RECT::default();
            if unsafe { GetWindowRect(widget.hwnd, &mut rc) }.is_ok() {
                let sx = snap_8px(rc.left);
                let sy = snap_8px(rc.top);
                if sx != widget.config.x || sy != widget.config.y {
                    widget.config.x = sx;
                    widget.config.y = sy;
                    changed = true;
                }
            }
        }
        if changed {
            self.refresh_siblings();
        }
        changed
    }

    pub fn render_dirty_widgets(&mut self, providers: &DataProviders, force: bool) {
        self.render_dirty_widgets_with_extras(providers, force, &WidgetLiveExtras::default());
    }

    pub fn render_dirty_widgets_with_extras(
        &mut self,
        providers: &DataProviders,
        force: bool,
        extras: &WidgetLiveExtras<'_>,
    ) {
        let (Some(d2d), Some(wic), Some(dw)) = (
            self.d2d_factory.as_ref().cloned(),
            self.wic_factory.as_ref().cloned(),
            self.dwrite_factory.as_ref().cloned(),
        ) else {
            return;
        };

        let use_24h = self.use_24h;
        for widget in self.widgets.values_mut() {
            let key = compute_render_key(widget, providers, use_24h, extras);
            if !force && key == widget.last_render_key {
                continue;
            }
            if render_single_widget(&d2d, &wic, &dw, widget, providers, use_24h, extras) {
                widget.last_render_key = key;
            }
        }
    }

    pub fn render_matching_widgets(
        &mut self,
        id_prefix: &str,
        providers: &DataProviders,
        extras: &WidgetLiveExtras<'_>,
    ) {
        let (Some(d2d), Some(wic), Some(dw)) = (
            self.d2d_factory.as_ref().cloned(),
            self.wic_factory.as_ref().cloned(),
            self.dwrite_factory.as_ref().cloned(),
        ) else {
            return;
        };
        let use_24h = self.use_24h;
        for (wid, widget) in self.widgets.iter_mut() {
            if !wid.starts_with(id_prefix) {
                continue;
            }
            let key = compute_render_key(widget, providers, use_24h, extras);
            if render_single_widget(&d2d, &wic, &dw, widget, providers, use_24h, extras) {
                widget.last_render_key = key;
            }
        }
    }

    #[allow(dead_code)]
    pub fn on_clock_timer(&mut self, providers: &DataProviders) {
        self.render_dirty_widgets(providers, false);
        self.schedule_next_clock_timer(providers);
    }

    pub fn schedule_next_clock_timer(&self, providers: &DataProviders) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, CLOCK_TIMER_ID);
        }
        if !providers.has_clock_subscribers() {
            return;
        }

        let needs_seconds = self.widgets.values().any(|w| {
            w.manifest
                .elements
                .iter()
                .any(|e| e.bind.as_deref() == Some("clock.time_seconds"))
        });

        let delay_ms = if needs_seconds {
            1000u32
        } else {
            let lt = unsafe { GetLocalTime() };
            ((60u32.saturating_sub(lt.wSecond as u32)) * 1000).saturating_add(50)
        };

        unsafe {
            let _ = SetTimer(self.controller_hwnd, CLOCK_TIMER_ID, delay_ms, None);
        }
    }

    pub fn collect_subscriptions(&self) -> Vec<String> {
        let mut all_subs = Vec::new();
        for w in self.widgets.values() {
            if w.manifest.subscriptions.is_empty() {
                for el in &w.manifest.elements {
                    if let Some(ref b) = el.bind {
                        if let Some((prefix, _)) = b.split_once('.') {
                            all_subs.push(prefix.to_string());
                        }
                    }
                }
            } else {
                all_subs.extend(w.manifest.subscriptions.clone());
            }
        }
        all_subs
    }

    fn sync_subscriptions(&self, providers: &mut DataProviders) {
        let all_subs = self.collect_subscriptions();
        providers.update_subscriptions(&all_subs);
    }

    fn compute_ex_style(&self) -> WINDOW_EX_STYLE {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if self.locked {
            ex |= WS_EX_TRANSPARENT;
        }
        ex
    }

    fn destroy_widget_hwnd(&mut self, widget_id: &str) {
        if let Some(w) = self.widgets.get(widget_id) {
            if !w.hwnd.0.is_null() {
                unsafe {
                    let _ = DestroyWindow(w.hwnd);
                }
            }
        }
    }

    unsafe extern "system" fn widget_wnd_proc(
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

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetWndUserData;

        match msg {
            WM_WINDOWPOSCHANGING => {
                let wp = &mut *(lparam.0 as *mut WINDOWPOS);
                wp.hwndInsertAfter = HWND_BOTTOM;
                LRESULT(0)
            }
            WM_NCHITTEST => {
                if !ptr.is_null() && (*ptr).locked {
                    LRESULT(HTTRANSPARENT as isize)
                } else {
                    LRESULT(HTCAPTION as isize)
                }
            }
            WM_MOVING => {
                let drag_rc = &mut *(lparam.0 as *mut RECT);
                snap_moving_rect(hwnd, drag_rc);
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                if !ptr.is_null() && !(*ptr).locked {
                    let delta = ((wparam.0 >> 16) as u16) as i16;
                    let steps = if delta > 0 {
                        1.0_f32
                    } else if delta < 0 {
                        -1.0_f32
                    } else {
                        0.0_f32
                    };
                    if steps != 0.0 {
                        let cur = (*ptr).scale;
                        let next = (((cur + steps * 0.05) * 20.0).round() / 20.0).clamp(0.75, 1.50);
                        if (next - cur).abs() > 0.001 {
                            (*ptr).scale = next;
                            if !(*ptr).controller_hwnd.0.is_null() {
                                let packed = (next * 1000.0).round() as isize;
                                let _ = PostMessageW(
                                    (*ptr).controller_hwnd,
                                    WM_WIDGET_RESIZED,
                                    WPARAM(hwnd.0 as usize),
                                    LPARAM(packed),
                                );
                            }
                        }
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_EXITSIZEMOVE => {
                let mut rc = RECT::default();
                if GetWindowRect(hwnd, &mut rc).is_ok() {
                    let mut snapped = rc;
                    let (snap_x, snap_y) = snap_moving_rect(hwnd, &mut snapped);
                    let sx = if snap_x { snapped.left } else { snap_8px(rc.left) };
                    let sy = if snap_y { snapped.top } else { snap_8px(rc.top) };
                    if sx != rc.left || sy != rc.top {
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_BOTTOM,
                            sx,
                            sy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                    }
                    if !ptr.is_null() && !(*ptr).controller_hwnd.0.is_null() {
                        let _ = PostMessageW(
                            (*ptr).controller_hwnd,
                            WM_WIDGET_MOVED,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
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
}

fn snap_8px(v: i32) -> i32 {
    ((v as f32 / 8.0).round() as i32) * 8
}

unsafe fn snap_moving_rect(hwnd: HWND, rc: &mut RECT) -> (bool, bool) {
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let mut snapped_x = false;
    let mut snapped_y = false;
    const THRESH: i32 = 12;
    const MARGIN: i32 = 16;
    const GAP: i32 = 12;

    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(mon, &mut mi).as_bool() {
        let work = mi.rcWork;
        if (rc.left - (work.left + MARGIN)).abs() <= THRESH {
            rc.left = work.left + MARGIN;
            rc.right = rc.left + w;
            snapped_x = true;
        } else if (rc.right - (work.right - MARGIN)).abs() <= THRESH {
            rc.right = work.right - MARGIN;
            rc.left = rc.right - w;
            snapped_x = true;
        }

        if (rc.top - (work.top + MARGIN)).abs() <= THRESH {
            rc.top = work.top + MARGIN;
            rc.bottom = rc.top + h;
            snapped_y = true;
        } else if (rc.bottom - (work.bottom - MARGIN)).abs() <= THRESH {
            rc.bottom = work.bottom - MARGIN;
            rc.top = rc.bottom - h;
            snapped_y = true;
        }
    }

    if let Ok(siblings) = siblings_lock().lock() {
        let self_id = hwnd.0 as isize;
        for &(sib_id, s) in siblings.iter() {
            if sib_id == self_id {
                continue;
            }
            if !snapped_x {
                let candidates_x = [
                    s.left,
                    s.right - w,
                    s.right + GAP,
                    s.left - GAP - w,
                ];
                for cand in candidates_x {
                    if (rc.left - cand).abs() <= THRESH {
                        rc.left = cand;
                        rc.right = cand + w;
                        snapped_x = true;
                        break;
                    }
                }
            }
            if !snapped_y {
                let candidates_y = [
                    s.top,
                    s.bottom - h,
                    s.bottom + GAP,
                    s.top - GAP - h,
                ];
                for cand in candidates_y {
                    if (rc.top - cand).abs() <= THRESH {
                        rc.top = cand;
                        rc.bottom = cand + h;
                        snapped_y = true;
                        break;
                    }
                }
            }
        }
    }

    (snapped_x, snapped_y)
}

fn compute_render_key(
    widget: &MountedWidget,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) -> String {
    let mut key = format!(
        "{}:{}:{}:{}:{}:{:.2}",
        widget.manifest.version,
        widget.config.skin,
        widget.config.surface,
        widget.config.palette,
        widget.config.shape,
        widget.config.scale
    );
    for el in &widget.manifest.elements {
        if let Some(ref b) = el.bind {
            let txt = providers.resolve_text(b, use_24h);
            let prog = providers.resolve_progress(b);
            key.push('|');
            key.push_str(&txt);
            key.push(':');
            key.push_str(&format!("{prog:.3}"));
        }
        if el.kind.starts_with("custom_") {
            match el.kind.as_str() {
                "custom_visualizer" => {
                    let sum: u32 = extras
                        .bands
                        .iter()
                        .map(|&v| (v * 100.0).round() as u32)
                        .sum();
                    let pcfg = providers.providers_config();
                    key.push_str(&format!(
                        "|vis:{}:{}:{}:{sum}",
                        pcfg.visualizer_style,
                        pcfg.visualizer_accent,
                        providers.resolve_text("clock.time_24h", use_24h)
                    ));
                }
                "custom_mond" => {
                    key.push_str(&format!(
                        "|mond:{}:{}:{}",
                        providers.resolve_text("clock.weekday_spaced", use_24h),
                        providers.resolve_text("clock.date_long", use_24h),
                        providers.resolve_text("clock.time_24h", use_24h)
                    ));
                }
                "custom_nothing" => {
                    key.push_str(&format!(
                        "|noth:{}:{}:{}:{}",
                        providers.resolve_text("clock.time_24h", use_24h),
                        providers.resolve_text("weather.temp", use_24h),
                        providers.resolve_text("battery.pc_pct", use_24h),
                        providers.resolve_text("clock.date_short", use_24h)
                    ));
                }
                "custom_gauges" => {
                    let s = providers.system_snapshot();
                    key.push_str(&format!(
                        "|gauge:{}:{}:{}:{:.0}:{:.0}",
                        s.cpu_pct, s.ram_pct, s.gpu_vram_pct, s.net_down_kbps, s.net_up_kbps
                    ));
                }
                "custom_cleartext" => {
                    let m = providers.media_snapshot_clone();
                    key.push_str(&format!(
                        "|ct:{}:{}:{}:{}:{}",
                        m.title,
                        m.artist,
                        m.status,
                        m.artwork_bytes.len(),
                        extras.eq_phase
                    ));
                }
                "custom_gif" => {
                    let ptr_id = extras.gif_frame.map(|f| f.bgra.as_ptr() as usize).unwrap_or(0);
                    key.push_str(&format!("|gif:{ptr_id}"));
                }
                "custom_playtime" => {
                    key.push_str(&format!("|pt:{}:{:?}", extras.playtime_total, extras.playtime_rows));
                }
                "custom_social" => {
                    key.push_str(&format!(
                        "|soc:{}:{}:{}",
                        providers.resolve_text("social.handle", use_24h),
                        providers.resolve_text("social.count", use_24h),
                        providers.resolve_text("social.label", use_24h)
                    ));
                }
                "custom_ticker" => {
                    key.push_str(&format!(
                        "|tck:{}:{}:{}",
                        providers.resolve_text("ticker.symbol", use_24h),
                        providers.resolve_text("ticker.price", use_24h),
                        providers.resolve_text("ticker.delta", use_24h)
                    ));
                }
                _ => {}
            }
        }
    }
    key
}

fn parse_hex_color(hex: &str, alpha_override: Option<f32>) -> D2D1_COLOR_F {
    let clean = hex.trim().trim_start_matches('#');
    let rgb = u32::from_str_radix(clean, 16).unwrap_or(0xFFFFFF);
    let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F {
        r,
        g,
        b,
        a: alpha_override.unwrap_or(1.0),
    }
}

fn resolve_skin_colors(cfg: &MountedWidgetConfig) -> (D2D1_COLOR_F, D2D1_COLOR_F, D2D1_COLOR_F, Option<D2D1_COLOR_F>) {
    if cfg.skin == "play" {
        let pal = palette_for(&cfg.palette);
        return (
            parse_hex_color(pal.ink, Some(0.96)),
            parse_hex_color(pal.paper, Some(1.0)),
            parse_hex_color(pal.accent, Some(1.0)),
            None, // Play has zero outer hairlines
        );
    }

    match cfg.surface.as_str() {
        "paper" => (
            parse_hex_color("#F3F2EC", Some(0.98)),
            parse_hex_color("#0A0A0C", Some(1.0)),
            parse_hex_color("#0A0A0C", Some(1.0)),
            Some(parse_hex_color("#0A0A0C", Some(0.12))),
        ),
        "smoke" => (
            parse_hex_color("#101014", Some(0.76)),
            parse_hex_color("#FFFFFF", Some(1.0)),
            parse_hex_color("#A1A1AA", Some(1.0)),
            Some(parse_hex_color("#FFFFFF", Some(0.14))),
        ),
        _ => (
            parse_hex_color("#0D0D0F", Some(0.96)),
            parse_hex_color("#FFFFFF", Some(1.0)),
            parse_hex_color("#D2F345", Some(1.0)),
            Some(parse_hex_color("#FFFFFF", Some(0.12))),
        ),
    }
}

fn render_single_widget(
    d2d_factory: &ID2D1Factory,
    wic_factory: &IWICImagingFactory,
    dwrite_factory: &IDWriteFactory,
    widget: &MountedWidget,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) -> bool {
    let scale = widget.config.scale.clamp(0.75, 1.50);
    let w = ((widget.manifest.width as f32) * scale).round().max(1.0) as u32;
    let h = ((widget.manifest.height as f32) * scale).round().max(1.0) as u32;

    unsafe {
        let Ok(wic_bmp) = wic_factory.CreateBitmap(
            w,
            h,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        ) else {
            return false;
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

        let Ok(rt) = d2d_factory.CreateWicBitmapRenderTarget(&wic_bmp, &rt_props) else {
            log_warn("CreateWicBitmapRenderTarget failed");
            return false;
        };

        rt.BeginDraw();
        rt.SetTransform(&Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: 0.0,
            M32: 0.0,
        });
        rt.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));

        let (bg_col, fg_col, accent_col, border_col) = resolve_skin_colors(&widget.config);

        for (idx, el) in widget.manifest.elements.iter().enumerate() {
            let is_bg = idx == 0;
            draw_element(
                d2d_factory,
                wic_factory,
                dwrite_factory,
                &rt,
                el,
                &widget.config,
                is_bg,
                bg_col,
                fg_col,
                accent_col,
                border_col,
                providers,
                use_24h,
                extras,
            );
        }

        if let Err(e) = rt.EndDraw(None, None) {
            log_warn(&format!("D2D EndDraw failed: {e}"));
            return false;
        }

        // Copy WIC premultiplied PBGRA pixels into transient DIBSection and commit via UpdateLayeredWindow
        let stride = w * 4;
        let mut pixels = vec![0u8; (stride * h) as usize];
        if wic_bmp
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .is_err()
        {
            return false;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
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
        let hbmp = CreateDIBSection(
            screen_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut dib_bits,
            None,
            0,
        );

        let Ok(hbmp) = hbmp else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return false;
        };

        if !dib_bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), dib_bits as *mut u8, pixels.len());
        }

        let old_obj = SelectObject(mem_dc, hbmp);
        let mut rc = RECT::default();
        let _ = GetWindowRect(widget.hwnd, &mut rc);

        let pt_dst = POINT {
            x: rc.left,
            y: rc.top,
        };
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

        let ulw_res = UpdateLayeredWindow(
            widget.hwnd,
            screen_dc,
            Some(&pt_dst),
            Some(&size),
            mem_dc,
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );

        let _ = SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        if let Err(e) = ulw_res {
            log_warn(&format!("UpdateLayeredWindow failed: {e}"));
            return false;
        }
        true
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_element(
    d2d: &ID2D1Factory,
    wic: &IWICImagingFactory,
    dwrite: &IDWriteFactory,
    rt: &ID2D1RenderTarget,
    el: &WidgetElement,
    cfg: &MountedWidgetConfig,
    is_bg: bool,
    bg_col: D2D1_COLOR_F,
    fg_col: D2D1_COLOR_F,
    accent_col: D2D1_COLOR_F,
    border_col: Option<D2D1_COLOR_F>,
    providers: &DataProviders,
    use_24h: bool,
    extras: &WidgetLiveExtras<'_>,
) {
    if el.kind.starts_with("custom_") {
        custom::draw_custom_element(
            d2d,
            wic,
            dwrite,
            rt,
            el,
            cfg,
            bg_col,
            fg_col,
            accent_col,
            border_col,
            providers,
            use_24h,
            extras,
        );
        return;
    }
    let kind = if is_bg && cfg.skin == "play" && matches!(cfg.shape.as_str(), "pill" | "scallop" | "soft") {
        cfg.shape.as_str()
    } else if is_bg && cfg.skin == "mono" && el.kind == "scallop" {
        "rect"
    } else {
        el.kind.as_str()
    };

    match kind {
        "image" => {
            let path = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_text(b, use_24h))
                .unwrap_or_default();
            let dst = D2D_RECT_F {
                left: el.x,
                top: el.y,
                right: el.x + el.w.max(16.0),
                bottom: el.y + el.h.max(16.0),
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: dst,
                radiusX: el.radius.max(4.0),
                radiusY: el.radius.max(4.0),
            };
            let ph_col = D2D1_COLOR_F {
                r: 0.10,
                g: 0.10,
                b: 0.12,
                a: 0.9,
            };
            if let Ok(b) = rt.CreateSolidColorBrush(&ph_col, None) {
                rt.FillRoundedRectangle(&rr, &b);
            }

            if !path.trim().is_empty() && std::path::Path::new(&path).is_file() {
                let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
                if let Ok(decoder) = wic.CreateDecoderFromFilename(
                    PCWSTR(path_w.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                ) {
                    if let (Ok(frame), Ok(conv)) = (decoder.GetFrame(0), wic.CreateFormatConverter())
                    {
                        if conv
                            .Initialize(
                                &frame,
                                &GUID_WICPixelFormat32bppPBGRA,
                                WICBitmapDitherTypeNone,
                                None,
                                0.0,
                                WICBitmapPaletteTypeMedianCut,
                            )
                            .is_ok()
                        {
                            let mut img_w = 0u32;
                            let mut img_h = 0u32;
                            let _ = conv.GetSize(&mut img_w, &mut img_h);
                            if let Ok(d2d_bmp) = rt.CreateBitmapFromWicBitmap(&conv, None) {
                                let (sx, sy, sw, sh) = if img_w > 0 && img_h > 0 {
                                    let iw = img_w as f32;
                                    let ih = img_h as f32;
                                    let target_ar = el.w.max(1.0) / el.h.max(1.0);
                                    let src_ar = iw / ih;
                                    if src_ar > target_ar {
                                        let cw = ih * target_ar;
                                        ((iw - cw) * 0.5, 0.0, cw, ih)
                                    } else {
                                        let ch = iw / target_ar;
                                        (0.0, (ih - ch) * 0.5, iw, ch)
                                    }
                                } else {
                                    (0.0, 0.0, 1.0, 1.0)
                                };
                                let src_rect = D2D_RECT_F {
                                    left: sx,
                                    top: sy,
                                    right: sx + sw,
                                    bottom: sy + sh,
                                };
                                rt.DrawBitmap(
                                    &d2d_bmp,
                                    Some(&dst),
                                    1.0,
                                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                    Some(&src_rect),
                                );
                            }
                        }
                    }
                }
            }
            if let Some(bc) = border_col {
                if let Ok(sb) = rt.CreateSolidColorBrush(&bc, None) {
                    rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
                }
            }
        }
        "rect" | "pill" | "soft" => {
            let fill_col = if is_bg {
                bg_col
            } else {
                el.fill
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(bg_col)
            };
            let radius = match kind {
                "pill" => (el.h.min(el.w) * 0.5).max(16.0),
                "soft" => 26.0,
                _ => {
                    if el.radius > 0.0 {
                        el.radius
                    } else {
                        14.0
                    }
                }
            };

            let rrect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x + 0.5,
                    top: el.y + 0.5,
                    right: el.x + el.w - 0.5,
                    bottom: el.y + el.h - 0.5,
                },
                radiusX: radius,
                radiusY: radius,
            };

            if let Ok(brush) = rt.CreateSolidColorBrush(&fill_col, None) {
                rt.FillRoundedRectangle(&rrect, &brush);
            }

            if let Some(stroke_col) = border_col {
                if is_bg {
                    if let Ok(stroke_brush) = rt.CreateSolidColorBrush(&stroke_col, None) {
                        let sw = el.stroke_width.unwrap_or(1.0).max(1.0);
                        rt.DrawRoundedRectangle(&rrect, &stroke_brush, sw, None);
                    }
                }
            }
        }

        "scallop" => {
            let fill_col = if is_bg {
                bg_col
            } else {
                el.fill
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(bg_col)
            };
            if let Ok(geo) = build_scallop_geometry(d2d, el.x, el.y, el.w, el.h, 12) {
                if let Ok(brush) = rt.CreateSolidColorBrush(&fill_col, None) {
                    rt.FillGeometry(&geo, &brush, None);
                }
            }
        }

        "progress_ring" => {
            let progress = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_progress(b))
                .unwrap_or(0.65);
            let cx = el.x + el.w * 0.5;
            let cy = el.y + el.h * 0.5;
            let r = (el.w.min(el.h) * 0.5) - 3.0;
            let sw = el.stroke_width.unwrap_or(3.0);

            let track_col = D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.16,
            };
            if let Ok(track_brush) = rt.CreateSolidColorBrush(&track_col, None) {
                let ell = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                rt.DrawEllipse(&ell, &track_brush, sw, None);
            }

            let ring_col = if cfg.skin == "play" {
                accent_col
            } else {
                el.color
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(accent_col)
            };

            if progress > 0.01 {
                if let Ok(geo) = build_arc_geometry(d2d, cx, cy, r, progress) {
                    if let Ok(brush) = rt.CreateSolidColorBrush(&ring_col, None) {
                        rt.DrawGeometry(&geo, &brush, sw, None);
                    }
                }
            }
        }

        "progress_bar" => {
            let progress = el
                .bind
                .as_deref()
                .map(|b| providers.resolve_progress(b))
                .unwrap_or(0.5);
            let bar_h = el.h.max(6.0);
            let track_col = D2D1_COLOR_F {
                r: fg_col.r,
                g: fg_col.g,
                b: fg_col.b,
                a: 0.16,
            };
            let track = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x,
                    top: el.y,
                    right: el.x + el.w,
                    bottom: el.y + bar_h,
                },
                radiusX: bar_h * 0.5,
                radiusY: bar_h * 0.5,
            };
            if let Ok(tb) = rt.CreateSolidColorBrush(&track_col, None) {
                rt.FillRoundedRectangle(&track, &tb);
            }

            let fill = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: el.x,
                    top: el.y,
                    right: el.x + (el.w * progress).max(bar_h),
                    bottom: el.y + bar_h,
                },
                radiusX: bar_h * 0.5,
                radiusY: bar_h * 0.5,
            };
            if let Ok(fb) = rt.CreateSolidColorBrush(&accent_col, None) {
                rt.FillRoundedRectangle(&fill, &fb);
            }
        }

        "text" => {
            let content = if let Some(ref b) = el.bind {
                providers.resolve_text(b, use_24h)
            } else {
                el.text.clone().unwrap_or_default()
            };
            if content.is_empty() {
                return;
            }

            let family = el.font_family.as_deref().unwrap_or("Geist Sans");
            let font_size = el.font_size.unwrap_or(14.0).max(8.0);
            let weight = DWRITE_FONT_WEIGHT(el.font_weight.unwrap_or(400) as i32);
            let style = if el.italic.unwrap_or(false) {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            };

            let Ok(fmt) = crate::typography::create_text_format(
                dwrite,
                family,
                weight,
                style,
                font_size,
            ) else {
                return;
            };

            let align = match el.align.as_deref() {
                Some("center") => DWRITE_TEXT_ALIGNMENT_CENTER,
                Some("right") => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(align);

            let text_col = if cfg.skin == "mono" && cfg.surface == "paper" {
                if el.color.as_deref() == Some("#A1A1AA") || el.color.as_deref() == Some("#71717A") {
                    parse_hex_color("#52525B", None)
                } else {
                    fg_col
                }
            } else if cfg.skin == "play" && el.color.as_deref() == Some("#D2F345") {
                accent_col
            } else if cfg.skin == "play" {
                fg_col
            } else {
                el.color
                    .as_deref()
                    .map(|h| parse_hex_color(h, None))
                    .unwrap_or(fg_col)
            };

            let Ok(brush) = rt.CreateSolidColorBrush(&text_col, None) else {
                return;
            };

            let utf16: Vec<u16> = content.encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: el.x,
                top: el.y,
                right: el.x + el.w.max(40.0),
                bottom: el.y + el.h.max(font_size * 1.4),
            };
            rt.DrawText(
                &utf16,
                &fmt,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        _ => {}
    }
}

unsafe fn build_scallop_geometry(
    d2d: &ID2D1Factory,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    lobes: usize,
) -> windows::core::Result<ID2D1PathGeometry> {
    let geo = d2d.CreatePathGeometry()?;
    let sink = geo.Open()?;

    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let rx_outer = w * 0.48;
    let ry_outer = h * 0.48;
    let rx_inner = rx_outer * 0.84;
    let ry_inner = ry_outer * 0.84;
    let total = lobes * 2;

    for i in 0..total {
        let angle = (std::f32::consts::TAU * i as f32) / total as f32 - std::f32::consts::FRAC_PI_2;
        let (rx, ry) = if i % 2 == 0 {
            (rx_outer, ry_outer)
        } else {
            (rx_inner, ry_inner)
        };
        let pt = D2D_POINT_2F {
            x: cx + angle.cos() * rx,
            y: cy + angle.sin() * ry,
        };
        if i == 0 {
            sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_FILLED);
        } else {
            sink.AddLine(pt);
        }
    }

    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    Ok(geo)
}

unsafe fn build_arc_geometry(
    d2d: &ID2D1Factory,
    cx: f32,
    cy: f32,
    r: f32,
    progress: f32,
) -> windows::core::Result<ID2D1PathGeometry> {
    let geo = d2d.CreatePathGeometry()?;
    let sink = geo.Open()?;

    let clamped = progress.clamp(0.01, 0.999);
    let sweep = std::f32::consts::TAU * clamped;
    let start_angle = -std::f32::consts::FRAC_PI_2;
    let end_angle = start_angle + sweep;

    let start = D2D_POINT_2F {
        x: cx + start_angle.cos() * r,
        y: cy + start_angle.sin() * r,
    };
    let end = D2D_POINT_2F {
        x: cx + end_angle.cos() * r,
        y: cy + end_angle.sin() * r,
    };

    sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
    let arc = D2D1_ARC_SEGMENT {
        point: end,
        size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
            width: r,
            height: r,
        },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: if sweep > std::f32::consts::PI {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        },
    };
    sink.AddArc(&arc);
    sink.EndFigure(D2D1_FIGURE_END_OPEN);
    sink.Close()?;
    Ok(geo)
}

pub fn log_widget_ready() {
    log_info("WidgetRuntime initialized (D2D software + UpdateLayeredWindow)");
}
