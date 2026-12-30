mod bluetooth_battery;
mod data_bus;
mod http_client;
mod icons;
mod ics_parser;
mod legacy;
mod presets;
mod render_aesthetic;
mod render_clocks;
mod render_gaming;
mod render_media;
mod render_productivity;
mod render_system;
mod render_weather;
mod snap;
mod storage;
mod surface;
mod types;
mod weather_cache;
mod window;

pub use legacy::WidgetLiveExtras;
pub use window::{
    WM_WIDGET_CLICK, WM_WIDGET_DBLCLICK, WM_WIDGET_DRAG_BEGIN, WM_WIDGET_DRAG_END,
    WM_WIDGET_DRAG_MOVE, WM_WIDGET_HOVER, WM_WIDGET_MOVED, WM_WIDGET_RCLICK, WM_WIDGET_RESIZED,
    WM_WIDGET_SCROLL,
};

use crate::data_providers::DataProviders;
use crate::desktop_host::MonitorDesc;
use crate::focus_hub::FocusSnapshot;
use crate::logging::{log_error, log_info};
use drop_shared::{
    MountedWidgetConfig, WeatherDefaultConfig, WidgetInstanceConfig, WidgetManifest,
    WidgetsV2Config,
};
use data_bus::{BusSubscriptions, PendingBusUpdate, WidgetDataBus};
use serde_json::{json, Value};
use snap::{compute_snap, LogicalRect, SnapGuideOverlay};
use std::collections::HashSet;
use std::process::Command;
use std::time::{Duration, Instant};
use storage::{today_iso_date, WidgetStorage};
use surface::{
    create_bitmap_from_bytes, create_grain_bitmap, load_wic_bitmap_scaled, paint_widget_surface,
};
use types::{
    widgets_catalog, HitRegion, RefreshPolicy, WidgetAccent, WidgetKind, WidgetMaterial,
    WidgetSize, SHADOW_PAD_B, SHADOW_PAD_L, SHADOW_PAD_R, SHADOW_PAD_T, WIDGET_GUTTER_LOGICAL,
    WIDGET_MARGIN_LOGICAL, WIDGET_TOP_ISLAND_CLEARANCE,
};
use window::{
    create_widget_hwnd, destroy_widget_hwnd, progman_hwnd, register_widget_class,
    unregister_widget_class, update_hwnd_state, WidgetBackingBuffer,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetForegroundWindow, KillTimer, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, SetWindowPos, TrackPopupMenuEx, GWLP_HWNDPARENT, HWND_BOTTOM,
    HWND_TOPMOST, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNORMAL, TPM_LEFTALIGN, TPM_RETURNCMD,
    TPM_TOPALIGN, WM_APP,
};

pub const CLOCK_TIMER_ID: usize = 1004;
pub const WIDGET_SECOND_TIMER_ID: usize = 1008;
pub const WIDGET_SLOW_TIMER_ID: usize = 1009;
pub const WIDGET_TRIM_TIMER_ID: usize = 1010;
pub const WIDGET_FLIP_TIMER_ID: usize = 1011;
pub const WIDGET_NOTES_COPY_TIMER_ID: usize = 1012;
pub const WM_WIDGET_DATA_READY: u32 = WM_APP + 269;

const CTX_CMD_BASE: u32 = 41000;

pub enum WidgetUiAction {
    PersistConfig,
    ShowAlert(String, String, String),
    PomodoroCmd(String),
    MediaCmd(String),
}

struct WidgetInstance {
    cfg: WidgetInstanceConfig,
    kind: WidgetKind,
    size: WidgetSize,
    hwnd: HWND,
    backing: WidgetBackingBuffer,
    legacy_manifest: Option<WidgetManifest>,
    legacy_cfg: Option<MountedWidgetConfig>,
    hit_regions: Vec<HitRegion>,
    hover_region: Option<String>,
    last_render_key: String,
    dirty: bool,
    occluded: bool,
    dpi_scale: f32,
    scroll_offset: i32,
    quote_index: usize,
    cal_month_offset: i32,
    copied_until: Option<Instant>,
    cached_bmp: Option<(String, ID2D1Bitmap)>,
}

pub struct WidgetRuntime {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    class_registered: bool,
    use_24h: bool,

    v2: WidgetsV2Config,
    island_theme: String,
    desktop_peek_active: bool,
    wallpaper_accent_rgb: [u8; 3],
    renders_total: u64,
    seq_counter: u64,

    d2d_factory: Option<ID2D1Factory>,
    dc_rt: Option<ID2D1DCRenderTarget>,
    wic_factory: Option<IWICImagingFactory>,
    dwrite_factory: Option<IDWriteFactory>,
    grain_bmp: Option<ID2D1Bitmap>,

    storage: WidgetStorage,
    bus: WidgetDataBus,
    focus_snap: FocusSnapshot,
    flip_last_minute: u16,
    flip_phase: u8,
    snap_overlay: Option<SnapGuideOverlay>,
    drag_state: Option<DragSession>,
    instances: Vec<WidgetInstance>,
    occluded_monitors: HashSet<String>,

    spectrum_bands: [f32; crate::audio_visualizer::BAND_COUNT],
    spectrum_silent: bool,

    second_timer_active: bool,
    slow_timer_active: bool,
}

struct DragSession {
    instance_id: String,
    work_rect: RECT,
    is_primary: bool,
    dpi_scale: f32,
    card_w: i32,
    card_h: i32,
    siblings: Vec<LogicalRect>,
    last_pos: (i32, i32),
}

impl WidgetRuntime {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            class_registered: false,
            use_24h: false,
            v2: WidgetsV2Config::default(),
            island_theme: "liquid_glass".to_string(),
            desktop_peek_active: false,
            wallpaper_accent_rgb: [10, 132, 255],
            renders_total: 0,
            seq_counter: 1,
            d2d_factory: None,
            dc_rt: None,
            wic_factory: None,
            dwrite_factory: None,
            grain_bmp: None,
            storage: WidgetStorage::load(),
            bus: WidgetDataBus::new(WM_WIDGET_DATA_READY),
            focus_snap: FocusSnapshot {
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
            flip_last_minute: 99,
            flip_phase: 0,
            snap_overlay: None,
            drag_state: None,
            instances: Vec::new(),
            occluded_monitors: HashSet::new(),
            spectrum_bands: [0.0; crate::audio_visualizer::BAND_COUNT],
            spectrum_silent: true,
            second_timer_active: false,
            slow_timer_active: false,
        }
    }

    pub fn initialize(&mut self, instance: HINSTANCE, controller_hwnd: HWND, locked: bool) -> bool {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
        self.bus.set_controller_hwnd(controller_hwnd);
        self.v2.lock_all = locked;

        legacy::seed_starter_manifests();

        unsafe {
            self.d2d_factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok();
            self.dwrite_factory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok();
            self.wic_factory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
        }
        if let Some(ref d2d) = self.d2d_factory {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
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
            self.dc_rt = unsafe { d2d.CreateDCRenderTarget(&props).ok() };
        }

        if self.d2d_factory.is_none() || self.dc_rt.is_none() || self.dwrite_factory.is_none() {
            log_error("WidgetRuntime failed creating shared D2D/DWrite resources");
            return false;
        }
        if let Some(ref dw) = self.dwrite_factory {
            let _ = crate::typography::ensure_loaded(dw);
        }

        if !register_widget_class(instance) {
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

    pub fn set_island_theme(&mut self, theme: &str) {
        let next = theme.to_string();
        if self.island_theme != next {
            self.island_theme = next;
            if self.v2.sync_material_with_island {
                for inst in &mut self.instances {
                    if WidgetMaterial::parse(&inst.cfg.material) == WidgetMaterial::Inherit {
                        inst.dirty = true;
                    }
                }
            }
        }
    }

    pub fn reload_fonts(&mut self) {
        if let Some(ref dw) = self.dwrite_factory {
            let _ = crate::typography::refresh_fonts(dw);
        }
        for inst in &mut self.instances {
            inst.dirty = true;
        }
    }

    pub fn has_active_visualizer_edge(&self) -> bool {
        self.v2.enabled
            && self.instances.iter().any(|i| {
                i.cfg.visible
                    && matches!(
                        i.kind,
                        WidgetKind::VisualizerEdge | WidgetKind::GamingAudioReactive
                    )
                    && (self.desktop_peek_active || !self.occluded_monitors.contains(&i.cfg.monitor_id))
            })
    }

    pub fn on_spectrum_frame(
        &mut self,
        bands: &[f32; crate::audio_visualizer::BAND_COUNT],
        silent: bool,
        _monitors: &[MonitorDesc],
        providers: &DataProviders,
    ) {
        let was_silent = self.spectrum_silent;
        self.spectrum_bands = *bands;
        self.spectrum_silent = silent;
        if silent && was_silent {
            return;
        }
        let mut any_dirty = false;
        for inst in &mut self.instances {
            if matches!(
                inst.kind,
                WidgetKind::VisualizerEdge | WidgetKind::GamingAudioReactive
            ) && inst.cfg.visible
            {
                inst.dirty = true;
                any_dirty = true;
            }
        }
        if any_dirty {
            self.render_dirty_widgets(providers, false);
        }
    }

    pub fn set_wallpaper_accent_rgb(&mut self, rgb: [u8; 3]) {
        if self.wallpaper_accent_rgb != rgb {
            self.wallpaper_accent_rgb = rgb;
            for inst in &mut self.instances {
                if WidgetAccent::parse(&inst.cfg.accent) == WidgetAccent::Auto {
                    inst.dirty = true;
                }
            }
        }
    }

    pub fn effective_global_material(&self) -> &str {
        if self.v2.sync_material_with_island {
            &self.island_theme
        } else {
            &self.v2.global_material
        }
    }

    pub fn restore_from_configs(
        &mut self,
        v2_cfg: &WidgetsV2Config,
        legacy_mounted: &[MountedWidgetConfig],
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) {
        self.v2 = v2_cfg.clone();
        if self.v2.instances.is_empty() && !legacy_mounted.is_empty() {
            for lm in legacy_mounted {
                let kind = WidgetKind::parse(&lm.widget_id);
                let mut cfg = WidgetInstanceConfig {
                    instance_id: lm.widget_id.clone(),
                    kind: kind.canonical_str(),
                    size: kind.default_size().as_str().to_string(),
                    monitor_id: "primary".to_string(),
                    x: lm.x,
                    y: lm.y,
                    material: lm.surface.clone(),
                    opacity: 1.0,
                    accent: "auto".to_string(),
                    locked: false,
                    visible: true,
                    z_order: 0,
                    scale: lm.scale,
                    settings: kind.default_settings(&lm.widget_id),
                };
                if matches!(kind, WidgetKind::LegacyManifest(_)) {
                    cfg.size = "custom".to_string();
                }
                self.v2.instances.push(cfg);
            }
        }
        let cloned = self.v2.instances.clone();
        self.v2.instances.clear();
        for inst_cfg in cloned {
            let _ = self.add_instance_internal(inst_cfg, None, monitors, providers);
        }
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);
    }

    pub fn export_v2_config(&self) -> WidgetsV2Config {
        let mut out = self.v2.clone();
        out.instances = self.instances.iter().map(|i| i.cfg.clone()).collect();
        out
    }

    pub fn peek_hotkey_enabled(&self) -> bool {
        self.v2.peek_hotkey_enabled
    }

    pub fn is_desktop_peek_active(&self) -> bool {
        self.desktop_peek_active
    }

    pub fn has_lyrics_widget(&self) -> bool {
        self.v2.enabled
            && self
                .instances
                .iter()
                .any(|i| i.kind == WidgetKind::MediaLyrics && i.cfg.visible && !i.occluded)
    }

    pub fn widget_renders_total(&self) -> u64 {
        self.renders_total
    }

    pub fn is_any_occluded(&self) -> bool {
        !self.instances.is_empty() && self.instances.iter().all(|i| i.occluded)
    }

    pub fn active_widget_kinds(&self) -> Vec<String> {
        self.instances.iter().map(|i| i.kind.canonical_str()).collect()
    }

    pub fn catalog_json() -> Value {
        json!({ "catalog": widgets_catalog() })
    }

    pub fn widgets_dir() -> std::path::PathBuf {
        legacy::widgets_dir()
    }

    pub fn list_json(&self, monitors: &[MonitorDesc]) -> Value {
        let list: Vec<Value> = self
            .instances
            .iter()
            .map(|inst| self.instance_to_json(inst, monitors))
            .collect();
        json!({
            "enabled": self.v2.enabled,
            "lock_all": self.v2.lock_all,
            "snap_to_grid": self.v2.snap_to_grid,
            "sync_material_with_island": self.v2.sync_material_with_island,
            "global_material": self.v2.global_material,
            "peek_hotkey_enabled": self.v2.peek_hotkey_enabled,
            "desktop_peek_active": self.desktop_peek_active,
            "weather_default": self.v2.weather_default,
            "instances": list,
        })
    }

    fn instance_to_json(&self, inst: &WidgetInstance, _monitors: &[MonitorDesc]) -> Value {
        let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
        let mut rc = RECT::default();
        if !inst.hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(inst.hwnd, &mut rc);
            }
        }
        json!({
            "instance_id": inst.cfg.instance_id,
            "kind": inst.cfg.kind,
            "size": inst.cfg.size,
            "monitor_id": inst.cfg.monitor_id,
            "x": inst.cfg.x,
            "y": inst.cfg.y,
            "width": lw,
            "height": lh,
            "hwnd": inst.hwnd.0 as isize,
            "hwnd_w": rc.right - rc.left,
            "hwnd_h": rc.bottom - rc.top,
            "dpi_scale": (inst.dpi_scale * 100.0).round() / 100.0,
            "material": inst.cfg.material,
            "opacity": inst.cfg.opacity,
            "accent": inst.cfg.accent,
            "locked": inst.cfg.locked,
            "visible": inst.cfg.visible,
            "z_order": inst.cfg.z_order,
            "scale": inst.cfg.scale,
            "occluded": inst.occluded,
            "settings": inst.cfg.settings,
        })
    }

    fn next_instance_id(&mut self, kind: &WidgetKind) -> String {
        let slug = kind.canonical_str().replace('-', "_");
        loop {
            let cand = format!("w_{}_{}", slug, self.seq_counter);
            self.seq_counter = self.seq_counter.saturating_add(1);
            if !self.instances.iter().any(|i| i.cfg.instance_id == cand) {
                return cand;
            }
        }
    }

    fn resolve_monitor<'a>(&self, mon_id: &str, monitors: &'a [MonitorDesc]) -> Option<&'a MonitorDesc> {
        if mon_id == "primary" || mon_id.is_empty() {
            monitors.iter().find(|m| m.info.is_primary).or_else(|| monitors.first())
        } else {
            monitors
                .iter()
                .find(|m| m.info.id == mon_id || m.info.device_name == mon_id)
                .or_else(|| monitors.iter().find(|m| m.info.is_primary))
                .or_else(|| monitors.first())
        }
    }

    fn monitor_work_logical(&self, mon_id: &str, monitors: &[MonitorDesc]) -> (RECT, f32, bool, i32, i32, String) {
        if let Some(m) = self.resolve_monitor(mon_id, monitors) {
            let dpi = monitor_dpi_scale(m.info.x + 16, m.info.y + 16);
            let wr = monitor_work_rect(m.info.x + 16, m.info.y + 16).unwrap_or(RECT {
                left: m.info.x,
                top: m.info.y,
                right: m.info.x + m.info.width as i32,
                bottom: m.info.y + m.info.height as i32,
            });
            let lw = ((wr.right - wr.left) as f32 / dpi).round().max(320.0) as i32;
            let lh = ((wr.bottom - wr.top) as f32 / dpi).round().max(240.0) as i32;
            return (wr, dpi, m.info.is_primary, lw, lh, m.info.id.clone());
        }
        (
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            1.0,
            true,
            1920,
            1040,
            "primary".to_string(),
        )
    }

    fn auto_place(
        &self,
        mon_id: &str,
        w: i32,
        h: i32,
        monitors: &[MonitorDesc],
    ) -> (i32, i32) {
        let (_, _, is_primary, work_w, work_h, resolved_mon_id) =
            self.monitor_work_logical(mon_id, monitors);
        let top_start = if is_primary {
            WIDGET_TOP_ISLAND_CLEARANCE
        } else {
            WIDGET_MARGIN_LOGICAL
        };
        let max_x = (work_w - WIDGET_MARGIN_LOGICAL - w).max(WIDGET_MARGIN_LOGICAL);
        let max_y = (work_h - WIDGET_MARGIN_LOGICAL - h).max(top_start);

        let existing: Vec<(i32, i32, i32, i32)> = self
            .instances
            .iter()
            .filter(|i| {
                let (_, _, _, _, _, m2) = self.monitor_work_logical(&i.cfg.monitor_id, monitors);
                m2 == resolved_mon_id
            })
            .map(|i| {
                let (iw, ih) = i.size.logical_dims(i.cfg.scale);
                (i.cfg.x, i.cfg.y, iw, ih)
            })
            .collect();

        let mut cy = top_start;
        while cy <= max_y {
            let mut cx = WIDGET_MARGIN_LOGICAL;
            while cx <= max_x {
                let collides = existing.iter().any(|&(ex, ey, ew, eh)| {
                    let g = WIDGET_GUTTER_LOGICAL;
                    cx < ex + ew + g && cx + w + g > ex && cy < ey + eh + g && cy + h + g > ey
                });
                if !collides {
                    return (cx, cy);
                }
                cx += 48;
            }
            cy += 48;
        }
        let offset = ((self.instances.len() as i32) * 28) % 180;
        (
            (WIDGET_MARGIN_LOGICAL + offset).min(max_x),
            (top_start + offset).min(max_y),
        )
    }

    pub fn add_instance_ipc(
        &mut self,
        p: &Value,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Result<Value, String> {
        let raw_kind = p
            .get("kind")
            .or_else(|| p.get("widget_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if raw_kind.is_empty() {
            return Err("Missing widget 'kind'".to_string());
        }
        let kind = WidgetKind::parse(raw_kind);
        let instance_id = p
            .get("instance_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.next_instance_id(&kind));

        let size_str = p
            .get("size")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| kind.default_size().as_str().to_string());
        let size = WidgetSize::parse(&size_str);
        let scale = p
            .get("scale")
            .and_then(|v| v.as_f64())
            .map(|v| (v as f32).clamp(0.5, 2.0))
            .unwrap_or(1.0);
        let monitor_id = p
            .get("monitor_id")
            .and_then(|v| v.as_str())
            .unwrap_or("primary")
            .to_string();
        let (lw, lh) = size.logical_dims(scale);

        let (x, y) = match (
            p.get("x").and_then(|v| v.as_i64()),
            p.get("y").and_then(|v| v.as_i64()),
        ) {
            (Some(px), Some(py)) => (px as i32, py as i32),
            _ => self.auto_place(&monitor_id, lw, lh, monitors),
        };

        let mut settings = kind.default_settings(raw_kind);
        if let (Some(base), Some(ov)) = (
            settings.as_object_mut(),
            p.get("settings").and_then(|v| v.as_object()),
        ) {
            for (k, v) in ov {
                base.insert(k.clone(), v.clone());
            }
        }

        let cfg = WidgetInstanceConfig {
            instance_id: instance_id.clone(),
            kind: kind.canonical_str(),
            size: size_str,
            monitor_id,
            x,
            y,
            material: p
                .get("material")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| kind.default_material().as_str())
                .to_string(),
            opacity: p
                .get("opacity")
                .and_then(|v| v.as_f64())
                .map(|v| (v as f32).clamp(0.25, 1.0))
                .unwrap_or(1.0),
            accent: p
                .get("accent")
                .and_then(|v| v.as_str())
                .unwrap_or("auto")
                .to_string(),
            locked: p.get("locked").and_then(|v| v.as_bool()).unwrap_or(false),
            visible: p.get("visible").and_then(|v| v.as_bool()).unwrap_or(true),
            z_order: p.get("z_order").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            scale,
            settings,
        };

        self.add_instance_internal(cfg, None, monitors, providers)?;
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);

        let inst_json = self
            .instances
            .iter()
            .find(|i| i.cfg.instance_id == instance_id)
            .map(|i| self.instance_to_json(i, monitors))
            .unwrap_or(Value::Null);

        Ok(json!({
            "instance": inst_json,
            "instances": self.list_json(monitors)["instances"],
            "mounted_widgets": self.mounted_ids(),
        }))
    }

    fn add_instance_internal(
        &mut self,
        mut cfg: WidgetInstanceConfig,
        legacy_cfg: Option<MountedWidgetConfig>,
        monitors: &[MonitorDesc],
        _providers: &mut DataProviders,
    ) -> Result<(), String> {
        let kind = WidgetKind::parse(&cfg.kind);
        let mut legacy_manifest = None;
        let size = if let WidgetKind::LegacyManifest(ref mid) = kind {
            let man_path = legacy_cfg
                .as_ref()
                .map(|l| l.manifest_path.as_str())
                .unwrap_or("");
            let m = legacy::load_manifest(mid, man_path)?;
            let sz = WidgetSize::Custom(m.width as i32, m.height as i32);
            legacy_manifest = Some(m);
            sz
        } else {
            let requested = WidgetSize::parse(&cfg.size);
            let supported = kind.supported_sizes();
            if supported.contains(&requested) {
                requested
            } else {
                kind.default_size()
            }
        };
        if !matches!(kind, WidgetKind::LegacyManifest(_)) {
            cfg.size = size.as_str().to_string();
        }

        // Remove any prior instance with same id
        self.remove_hwnd_by_id(&cfg.instance_id);

        let (work_rect, dpi_scale, _, work_w, work_h, _) =
            self.monitor_work_logical(&cfg.monitor_id, monitors);
        let (lw, lh) = size.logical_dims(cfg.scale);
        cfg.x = cfg.x.clamp(0, (work_w - lw).max(0));
        cfg.y = cfg.y.clamp(0, (work_h - lh).max(0));

        let (phys_x, phys_y, phys_w, phys_h) = calc_phys_rect(work_rect, dpi_scale, cfg.x, cfg.y, lw, lh);
        let hwnd = create_widget_hwnd(
            self.instance,
            self.controller_hwnd,
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            dpi_scale,
            cfg.scale,
            lw as f32,
            lh as f32,
            self.v2.lock_all || cfg.locked,
            self.desktop_peek_active,
            matches!(
                kind,
                WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
            ),
        )?;

        let visible = self.v2.enabled && cfg.visible;
        if !visible {
            update_hwnd_state(
                hwnd,
                self.v2.lock_all || cfg.locked,
                self.desktop_peek_active,
                false,
                false,
                dpi_scale,
                cfg.scale,
                lw as f32,
                lh as f32,
                Vec::new(),
            );
        }

        let occluded = !self.desktop_peek_active
            && self
                .resolve_monitor(&cfg.monitor_id, monitors)
                .map(|m| self.occluded_monitors.contains(&m.info.id))
                .unwrap_or(false);

        self.instances.push(WidgetInstance {
            cfg,
            kind,
            size,
            hwnd,
            backing: WidgetBackingBuffer::new(),
            legacy_manifest,
            legacy_cfg,
            hit_regions: Vec::new(),
            hover_region: None,
            last_render_key: String::new(),
            dirty: true,
            occluded,
            dpi_scale,
            scroll_offset: 0,
            quote_index: 0,
            cal_month_offset: 0,
            copied_until: None,
            cached_bmp: None,
        });
        Ok(())
    }

    pub fn update_instance_ipc(
        &mut self,
        p: &Value,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Result<Value, String> {
        let id = p
            .get("instance_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if id.is_empty() {
            return Err("Missing 'instance_id'".to_string());
        }
        let Some(pos) = self.instances.iter().position(|i| i.cfg.instance_id == id) else {
            return Err(format!("Widget instance '{id}' not found"));
        };

        let mon_id = p
            .get("monitor_id")
            .and_then(|v| v.as_str())
            .unwrap_or(&self.instances[pos].cfg.monitor_id)
            .to_string();
        let (work_rect, dpi_scale, _, work_w, work_h, _) =
            self.monitor_work_logical(&mon_id, monitors);

        {
            let inst = &mut self.instances[pos];
            inst.cfg.monitor_id = mon_id;
            inst.dpi_scale = dpi_scale;

            if let Some(sz_str) = p.get("size").and_then(|v| v.as_str()) {
                let req = WidgetSize::parse(sz_str);
                if inst.kind.supported_sizes().contains(&req) {
                    inst.size = req;
                    inst.cfg.size = req.as_str().to_string();
                }
            }
            if let Some(sc) = p.get("scale").and_then(|v| v.as_f64()) {
                inst.cfg.scale = (sc as f32).clamp(0.5, 2.0);
            }
            let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
            if let Some(vx) = p.get("x").and_then(|v| v.as_i64()) {
                inst.cfg.x = vx as i32;
            }
            if let Some(vy) = p.get("y").and_then(|v| v.as_i64()) {
                inst.cfg.y = vy as i32;
            }
            inst.cfg.x = inst.cfg.x.clamp(0, (work_w - lw).max(0));
            inst.cfg.y = inst.cfg.y.clamp(0, (work_h - lh).max(0));

            if let Some(m) = p.get("material").and_then(|v| v.as_str()) {
                inst.cfg.material = WidgetMaterial::parse(m).as_str().to_string();
            }
            if let Some(op) = p.get("opacity").and_then(|v| v.as_f64()) {
                inst.cfg.opacity = (op as f32).clamp(0.25, 1.0);
            }
            if let Some(acc) = p.get("accent").and_then(|v| v.as_str()) {
                inst.cfg.accent = acc.to_string();
            }
            if let Some(lk) = p.get("locked").and_then(|v| v.as_bool()) {
                inst.cfg.locked = lk;
            }
            if let Some(vis) = p.get("visible").and_then(|v| v.as_bool()) {
                inst.cfg.visible = vis;
            }
            if let Some(ov) = p.get("settings").and_then(|v| v.as_object()) {
                if !inst.cfg.settings.is_object() {
                    inst.cfg.settings = json!({});
                }
                if let Some(dst) = inst.cfg.settings.as_object_mut() {
                    for (k, v) in ov {
                        dst.insert(k.clone(), v.clone());
                    }
                }
            }

            let (phys_x, phys_y, phys_w, phys_h) =
                calc_phys_rect(work_rect, dpi_scale, inst.cfg.x, inst.cfg.y, lw, lh);
            let z_after = if self.desktop_peek_active {
                HWND_TOPMOST
            } else {
                HWND_BOTTOM
            };
            unsafe {
                let _ = SetWindowPos(
                    inst.hwnd,
                    z_after,
                    phys_x,
                    phys_y,
                    phys_w,
                    phys_h,
                    SWP_NOACTIVATE,
                );
            }
            update_hwnd_state(
                inst.hwnd,
                self.v2.lock_all || inst.cfg.locked,
                self.desktop_peek_active,
                self.v2.enabled && inst.cfg.visible,
                matches!(
                    inst.kind,
                    WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
                ),
                dpi_scale,
                inst.cfg.scale,
                lw as f32,
                lh as f32,
                inst.hit_regions.clone(),
            );
            inst.last_render_key.clear();
            inst.dirty = true;
        }

        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);
        let inst_json = self.instance_to_json(&self.instances[pos], monitors);
        Ok(json!({
            "instance": inst_json,
            "instances": self.list_json(monitors)["instances"],
        }))
    }

    pub fn remove_instance_ipc(
        &mut self,
        id: &str,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Value {
        let removed = self.remove_hwnd_by_id(id);
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        if self.instances.is_empty() {
            self.schedule_trim_timer();
        }
        json!({
            "removed": removed,
            "instances": self.list_json(monitors)["instances"],
            "mounted_widgets": self.mounted_ids(),
        })
    }

    fn remove_hwnd_by_id(&mut self, id: &str) -> bool {
        if let Some(idx) = self.instances.iter().position(|i| i.cfg.instance_id == id) {
            let mut inst = self.instances.remove(idx);
            inst.cached_bmp = None;
            inst.backing.release();
            destroy_widget_hwnd(inst.hwnd);
            true
        } else {
            false
        }
    }

    pub fn set_global_ipc(
        &mut self,
        p: &Value,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Value {
        if let Some(v) = p.get("enabled").and_then(|v| v.as_bool()) {
            self.v2.enabled = v;
        }
        if let Some(v) = p.get("lock_all").and_then(|v| v.as_bool()) {
            self.v2.lock_all = v;
        }
        if let Some(v) = p.get("snap_to_grid").and_then(|v| v.as_bool()) {
            self.v2.snap_to_grid = v;
        }
        if let Some(v) = p.get("sync_material_with_island").and_then(|v| v.as_bool()) {
            self.v2.sync_material_with_island = v;
        }
        if let Some(v) = p.get("global_material").and_then(|v| v.as_str()) {
            self.v2.global_material = WidgetMaterial::parse(v).as_str().to_string();
        }
        if let Some(v) = p.get("peek_hotkey_enabled").and_then(|v| v.as_bool()) {
            self.v2.peek_hotkey_enabled = v;
        }
        if let Some(wd) = p.get("weather_default") {
            if let Ok(parsed) = serde_json::from_value::<WeatherDefaultConfig>(wd.clone()) {
                self.v2.weather_default = parsed;
            }
        }
        for inst in &mut self.instances {
            let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
            update_hwnd_state(
                inst.hwnd,
                self.v2.lock_all || inst.cfg.locked,
                self.desktop_peek_active,
                self.v2.enabled && inst.cfg.visible,
                matches!(
                    inst.kind,
                    WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
                ),
                inst.dpi_scale,
                inst.cfg.scale,
                lw as f32,
                lh as f32,
                inst.hit_regions.clone(),
            );
            inst.dirty = true;
            inst.last_render_key.clear();
        }
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);
        self.list_json(monitors)
    }

    pub fn apply_preset_ipc(
        &mut self,
        preset_id: &str,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Result<Value, String> {
        let (_, _, _, work_w, work_h, _) = self.monitor_work_logical("primary", monitors);
        let Some(new_cfgs) = presets::build_preset_instances(preset_id, work_w, work_h) else {
            return Err(format!("Unknown widget preset '{preset_id}'"));
        };
        self.unmount_all(providers);
        for c in new_cfgs {
            let _ = self.add_instance_internal(c, None, monitors, providers);
        }
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);
        if self.instances.is_empty() {
            self.schedule_trim_timer();
        }
        Ok(json!({
            "preset_id": preset_id,
            "instances": self.list_json(monitors)["instances"],
            "mounted_widgets": self.mounted_ids(),
        }))
    }

    pub fn export_layout_json(&self) -> Value {
        let cur = self.export_v2_config();
        let bundle = presets::export_layout_bundle(&cur);
        json!({
            "bundle": bundle,
            "layout": cur,
        })
    }

    pub fn import_layout_ipc(
        &mut self,
        raw: &str,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Result<Value, String> {
        let parsed = presets::import_layout_bundle(raw)?;
        self.unmount_all(providers);
        self.v2 = parsed.clone();
        self.restore_from_configs(&parsed, &[], monitors, providers);
        Ok(self.list_json(monitors))
    }

    pub fn data_action_ipc(
        &mut self,
        target: &str,
        action: &str,
        p: &Value,
        providers: &DataProviders,
    ) -> Result<Value, String> {
        match target.trim().to_ascii_lowercase().as_str() {
            "tasks" => {
                let list_id = p.get("list_id").and_then(|v| v.as_str()).unwrap_or("default");
                match action {
                    "add" => {
                        let text = p.get("text").and_then(|v| v.as_str()).unwrap_or("");
                        let item = self.storage.add_task(list_id, text);
                        self.mark_kind_dirty(&WidgetKind::TasksChecklist, providers);
                        return Ok(json!({ "item": item, "tasks": self.storage.tasks_for(list_id) }));
                    }
                    "toggle" => {
                        let tid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                        let ok = self.storage.toggle_task(list_id, tid);
                        self.mark_kind_dirty(&WidgetKind::TasksChecklist, providers);
                        return Ok(json!({ "toggled": ok, "tasks": self.storage.tasks_for(list_id) }));
                    }
                    "delete" => {
                        let tid = p.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                        let ok = self.storage.delete_task(list_id, tid);
                        self.mark_kind_dirty(&WidgetKind::TasksChecklist, providers);
                        return Ok(json!({ "deleted": ok, "tasks": self.storage.tasks_for(list_id) }));
                    }
                    "clear_completed" => {
                        let rem = self.storage.clear_completed_tasks(list_id);
                        self.mark_kind_dirty(&WidgetKind::TasksChecklist, providers);
                        return Ok(json!({ "removed": rem, "tasks": self.storage.tasks_for(list_id) }));
                    }
                    _ => return Ok(json!({ "tasks": self.storage.tasks_for(list_id) })),
                }
            }
            "notes" => {
                let note_id = p.get("note_id").and_then(|v| v.as_str()).unwrap_or("default");
                if action == "update" {
                    let title = p.get("title").and_then(|v| v.as_str());
                    let content = p.get("content").and_then(|v| v.as_str());
                    let tint = p.get("tint").and_then(|v| v.as_str());
                    self.storage.upsert_note(note_id, title, content, tint);
                    self.mark_kind_dirty(&WidgetKind::NotesScratchpad, providers);
                }
                return Ok(json!({ "note": self.storage.notes.notes.get(note_id) }));
            }
            "habits" => {
                let hid = p.get("habit_id").and_then(|v| v.as_str()).unwrap_or("workout");
                let today = today_iso_date();
                match action {
                    "toggle_today" => {
                        let added = self.storage.toggle_habit_date(hid, &today);
                        let streak = self.storage.streak_for(hid, &today);
                        self.mark_kind_dirty(&WidgetKind::HabitsGrid, providers);
                        return Ok(json!({ "completed": added, "streak": streak, "date": today, "entries": self.storage.habits.entries }));
                    }
                    _ => {
                        let streak = self.storage.streak_for(hid, &today);
                        return Ok(json!({ "streak": streak, "entries": self.storage.habits.entries }));
                    }
                }
            }
            "quotes" => {
                if action == "next" {
                    for inst in &mut self.instances {
                        if inst.kind == WidgetKind::QuotesDaily {
                            inst.quote_index = inst.quote_index.wrapping_add(1);
                            inst.dirty = true;
                        }
                    }
                    self.render_dirty_widgets(providers, true);
                }
                return Ok(json!({ "ok": true }));
            }
            "weather" => {
                if action == "geocode" {
                    let q = p.get("query").and_then(|v| v.as_str()).unwrap_or("");
                    let list = weather_cache::geocode_city(q)?;
                    return Ok(json!({ "results": list }));
                }
                if action == "refresh" {
                    let lat = p.get("lat").and_then(|v| v.as_f64()).unwrap_or(self.v2.weather_default.lat);
                    let lon = p.get("lon").and_then(|v| v.as_f64()).unwrap_or(self.v2.weather_default.lon);
                    let city = p.get("city").and_then(|v| v.as_str()).unwrap_or(&self.v2.weather_default.city).to_string();
                    self.bus.trigger_weather_fetch(lat, lon, &city);
                    return Ok(json!({ "refreshing": true }));
                }
                let lat = p.get("lat").and_then(|v| v.as_f64()).unwrap_or(self.v2.weather_default.lat);
                let lon = p.get("lon").and_then(|v| v.as_f64()).unwrap_or(self.v2.weather_default.lon);
                let city = p.get("city").and_then(|v| v.as_str()).unwrap_or(&self.v2.weather_default.city);
                return Ok(json!({ "weather": self.bus.weather_for(lat, lon, city) }));
            }
            "github" => {
                let user = p.get("username").and_then(|v| v.as_str()).unwrap_or("");
                if action == "refresh" && !user.trim().is_empty() {
                    self.bus.trigger_github_fetch(user);
                }
                return Ok(json!({ "github": self.bus.github_for(user) }));
            }
            "calendar" => {
                let path = p.get("ics_path").and_then(|v| v.as_str()).unwrap_or("");
                let url = p.get("ics_url").and_then(|v| v.as_str()).unwrap_or("");
                if action == "refresh" && (!path.trim().is_empty() || !url.trim().is_empty()) {
                    self.bus.trigger_ics_fetch(path, url);
                }
                let mut events = self.bus.ics_for(path, url);
                if events.is_empty() && !path.trim().is_empty() {
                    if let Ok(parsed) = ics_parser::load_ics_events(path, "") {
                        let k = format!("{path}|{url}");
                        self.bus.ics_events_by_source.insert(k, parsed.clone());
                        events = parsed;
                    }
                }
                return Ok(json!({ "events": events }));
            }
            "batteries" => {
                if action == "refresh" {
                    self.bus.poll_batteries();
                    self.mark_kind_dirty(&WidgetKind::BatteriesRing, providers);
                }
                return Ok(json!({ "devices": self.bus.batteries }));
            }
            _ => Ok(json!({ "ok": true })),
        }
    }

    fn mark_kind_dirty(&mut self, kind: &WidgetKind, providers: &DataProviders) {
        for inst in &mut self.instances {
            if &inst.kind == kind {
                inst.dirty = true;
                inst.last_render_key.clear();
            }
        }
        self.render_dirty_widgets(providers, true);
    }

    pub fn toggle_peek(
        &mut self,
        occluded: &HashSet<String>,
        monitors: &[MonitorDesc],
        providers: &DataProviders,
    ) -> bool {
        self.set_peek(!self.desktop_peek_active, occluded, monitors, providers)
    }

    pub fn set_peek(
        &mut self,
        active: bool,
        occluded: &HashSet<String>,
        monitors: &[MonitorDesc],
        providers: &DataProviders,
    ) -> bool {
        self.desktop_peek_active = active;
        self.apply_occlusion_state(occluded, monitors, providers);
        self.desktop_peek_active
    }

    pub fn on_occlusion_changed(
        &mut self,
        occluded: &HashSet<String>,
        monitors: &[MonitorDesc],
        providers: &DataProviders,
    ) {
        if self.occluded_monitors != *occluded {
            self.apply_occlusion_state(occluded, monitors, providers);
        }
    }

    fn apply_occlusion_state(
        &mut self,
        occluded: &HashSet<String>,
        monitors: &[MonitorDesc],
        providers: &DataProviders,
    ) {
        self.occluded_monitors = occluded.clone();
        let resolved_mons: Vec<String> = self
            .instances
            .iter()
            .map(|inst| {
                self.resolve_monitor(&inst.cfg.monitor_id, monitors)
                    .map(|m| m.info.id.clone())
                    .unwrap_or_default()
            })
            .collect();
        let mut woke_any = false;
        let mut newly_all_occluded = !self.instances.is_empty();
        for (inst, mon_id) in self.instances.iter_mut().zip(resolved_mons.iter()) {
            let is_occ = !self.desktop_peek_active && self.occluded_monitors.contains(mon_id);
            if inst.occluded && !is_occ {
                inst.dirty = true;
                woke_any = true;
            }
            inst.occluded = is_occ;
            if !is_occ {
                newly_all_occluded = false;
            }
            let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
            update_hwnd_state(
                inst.hwnd,
                self.v2.lock_all || inst.cfg.locked,
                self.desktop_peek_active,
                self.v2.enabled && inst.cfg.visible,
                matches!(
                    inst.kind,
                    WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
                ),
                inst.dpi_scale,
                inst.cfg.scale,
                lw as f32,
                lh as f32,
                inst.hit_regions.clone(),
            );
            if self.desktop_peek_active {
                inst.dirty = true;
            }
        }
        self.sync_timers(providers);
        if woke_any || self.desktop_peek_active {
            self.render_dirty_widgets(providers, true);
        } else if newly_all_occluded {
            self.schedule_trim_timer();
        }
    }

    pub fn on_display_changed(&mut self, monitors: &[MonitorDesc], providers: &DataProviders) {
        for inst in &mut self.instances {
            let (work_rect, dpi_scale, _, work_w, work_h, _) = {
                let m = monitors
                    .iter()
                    .find(|m| m.info.id == inst.cfg.monitor_id || m.info.device_name == inst.cfg.monitor_id)
                    .or_else(|| monitors.iter().find(|m| m.info.is_primary))
                    .or_else(|| monitors.first());
                if let Some(m) = m {
                    let dpi = monitor_dpi_scale(m.info.x + 16, m.info.y + 16);
                    let wr = monitor_work_rect(m.info.x + 16, m.info.y + 16).unwrap_or(RECT {
                        left: m.info.x,
                        top: m.info.y,
                        right: m.info.x + m.info.width as i32,
                        bottom: m.info.y + m.info.height as i32,
                    });
                    let lw = ((wr.right - wr.left) as f32 / dpi).round().max(320.0) as i32;
                    let lh = ((wr.bottom - wr.top) as f32 / dpi).round().max(240.0) as i32;
                    (wr, dpi, m.info.is_primary, lw, lh, m.info.id.clone())
                } else {
                    continue;
                }
            };
            let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
            inst.dpi_scale = dpi_scale;
            inst.cfg.x = inst.cfg.x.clamp(0, (work_w - lw).max(0));
            inst.cfg.y = inst.cfg.y.clamp(0, (work_h - lh).max(0));
            let (phys_x, phys_y, phys_w, phys_h) =
                calc_phys_rect(work_rect, dpi_scale, inst.cfg.x, inst.cfg.y, lw, lh);
            unsafe {
                let _ = SetWindowPos(
                    inst.hwnd,
                    if self.desktop_peek_active { HWND_TOPMOST } else { HWND_BOTTOM },
                    phys_x,
                    phys_y,
                    phys_w,
                    phys_h,
                    SWP_NOACTIVATE,
                );
            }
            inst.last_render_key.clear();
            inst.dirty = true;
        }
        self.render_dirty_widgets(providers, true);
    }

    pub fn on_second_timer(&mut self, providers: &DataProviders) {
        self.bus.on_second_tick();
        let media_playing = providers
            .media_snapshot_clone()
            .status
            .eq_ignore_ascii_case("PLAYING");
        let mut any_dirty = false;
        for inst in &mut self.instances {
            if inst.occluded || !self.v2.enabled || !inst.cfg.visible {
                continue;
            }
            let policy = refresh_policy_for(inst);
            let is_live_media = media_playing
                && matches!(inst.kind, WidgetKind::MediaVinyl | WidgetKind::MediaLyrics);
            if policy == RefreshPolicy::SecondTickActiveOnly || is_live_media {
                inst.dirty = true;
                any_dirty = true;
            }
        }
        if any_dirty {
            self.render_dirty_widgets(providers, true);
        }
    }

    pub fn on_slow_timer(&mut self, providers: &DataProviders) {
        self.bus.on_slow_tick();
        let mut any_dirty = false;
        for inst in &mut self.instances {
            if inst.occluded || !self.v2.enabled || !inst.cfg.visible {
                continue;
            }
            if matches!(refresh_policy_for(inst), RefreshPolicy::SlowInterval(_)) {
                inst.dirty = true;
                any_dirty = true;
            }
        }
        if any_dirty {
            self.render_dirty_widgets(providers, true);
        }
    }

    pub fn on_bus_data_ready(&mut self, lparam: isize, providers: &DataProviders) {
        if lparam == 0 {
            return;
        }
        let upd = unsafe { Box::from_raw(lparam as *mut PendingBusUpdate) };
        match self.bus.apply_async_update(*upd) {
            "weather" => {
                for inst in &mut self.instances {
                    if matches!(inst.kind, WidgetKind::WeatherCurrent | WidgetKind::WeatherForecast) {
                        inst.dirty = true;
                        inst.last_render_key.clear();
                    }
                }
                self.render_dirty_widgets(providers, true);
            }
            "github" => {
                self.mark_kind_dirty(&WidgetKind::GithubContrib, providers);
            }
            "calendar" => {
                self.mark_kind_dirty(&WidgetKind::CalendarUpnext, providers);
            }
            _ => {}
        }
    }

    pub fn on_trim_timer(&self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, WIDGET_TRIM_TIMER_ID);
            }
        }
        let all_idle_or_occ = self.instances.is_empty() || self.is_any_occluded();
        if all_idle_or_occ {
            unsafe {
                let _ = SetProcessWorkingSetSizeEx(
                    GetCurrentProcess(),
                    usize::MAX,
                    usize::MAX,
                    windows::Win32::System::Memory::SETPROCESSWORKINGSETSIZEEX_FLAGS(0),
                );
            }
        }
    }

    fn schedule_trim_timer(&self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(self.controller_hwnd, WIDGET_TRIM_TIMER_ID, 3000, None);
            }
        }
    }

    pub fn sync_timers(&mut self, providers: &DataProviders) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        let media_playing = providers
            .media_snapshot_clone()
            .status
            .eq_ignore_ascii_case("PLAYING");
        let want_second = self.v2.enabled
            && self.instances.iter().any(|i| {
                i.cfg.visible
                    && !i.occluded
                    && (refresh_policy_for(i) == RefreshPolicy::SecondTickActiveOnly
                        || (media_playing
                            && matches!(i.kind, WidgetKind::MediaVinyl | WidgetKind::MediaLyrics)))
            });
        let want_slow = self.v2.enabled
            && self.instances.iter().any(|i| {
                i.cfg.visible
                    && !i.occluded
                    && matches!(refresh_policy_for(i), RefreshPolicy::SlowInterval(_))
            });

        unsafe {
            if want_second && !self.second_timer_active {
                let _ = SetTimer(self.controller_hwnd, WIDGET_SECOND_TIMER_ID, 1000, None);
                self.second_timer_active = true;
            } else if !want_second && self.second_timer_active {
                let _ = KillTimer(self.controller_hwnd, WIDGET_SECOND_TIMER_ID);
                self.second_timer_active = false;
            }

            if want_slow && !self.slow_timer_active {
                let _ = SetTimer(self.controller_hwnd, WIDGET_SLOW_TIMER_ID, 60_000, None);
                self.slow_timer_active = true;
            } else if !want_slow && self.slow_timer_active {
                let _ = KillTimer(self.controller_hwnd, WIDGET_SLOW_TIMER_ID);
                self.slow_timer_active = false;
            }
        }
    }

    pub fn handle_window_msg(
        &mut self,
        msg: u32,
        wparam_raw: usize,
        lparam_raw: isize,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Option<WidgetUiAction> {
        let hwnd_raw = wparam_raw as isize;
        let lx = (lparam_raw & 0xFFFF) as i16 as i32;
        let ly = ((lparam_raw >> 16) & 0xFFFF) as i16 as i32;

        match msg {
            WM_WIDGET_HOVER => {
                let idx = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw)?;
                let hovered = if lx < -1000 {
                    None
                } else {
                    self.instances[idx]
                        .hit_regions
                        .iter()
                        .find(|r| r.contains(lx as f32, ly as f32))
                        .map(|r| r.id.clone())
                };
                if self.instances[idx].hover_region != hovered {
                    self.instances[idx].hover_region = hovered;
                    self.instances[idx].dirty = true;
                    self.render_dirty_widgets(providers, true);
                    return Some(WidgetUiAction::ShowAlert(
                        "Copied Note".to_string(),
                        "Clipboard".to_string(),
                        "#FFFFFF".to_string(),
                    ));
                }
                None
            }
            WM_WIDGET_CLICK => {
                let idx = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw)?;
                let hit_id = self.instances[idx]
                    .hit_regions
                    .iter()
                    .find(|r| r.contains(lx as f32, ly as f32))
                    .map(|r| r.id.clone());
                if let Some(hid) = hit_id {
                    return self.on_hit_region_click(idx, &hid, providers);
                }
                if self.instances[idx].kind == WidgetKind::QuotesDaily {
                    self.instances[idx].quote_index = self.instances[idx].quote_index.wrapping_add(1);
                    self.instances[idx].dirty = true;
                    self.render_dirty_widgets(providers, true);
                    return Some(WidgetUiAction::ShowAlert(
                        "Copied Note".to_string(),
                        "Clipboard".to_string(),
                        "#FFFFFF".to_string(),
                    ));
                }
                None
            }
            WM_WIDGET_DBLCLICK => {
                let idx = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw)?;
                if self.instances[idx].kind == WidgetKind::NotesScratchpad {
                    let note_id = self.instances[idx]
                        .cfg
                        .settings
                        .get("note_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("default")
                        .to_string();
                    let text = self
                        .storage
                        .notes
                        .notes
                        .get(&note_id)
                        .map(|n| n.content.clone())
                        .unwrap_or_else(|| {
                            self.instances[idx]
                                .cfg
                                .settings
                                .get("content")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string()
                        });
                    let _ = copy_text_to_clipboard(&text);
                    self.instances[idx].copied_until =
                        Some(Instant::now() + Duration::from_millis(1200));
                    self.instances[idx].dirty = true;
                    if !self.controller_hwnd.0.is_null() {
                        unsafe {
                            let _ = SetTimer(
                                self.controller_hwnd,
                                WIDGET_NOTES_COPY_TIMER_ID,
                                1250,
                                None,
                            );
                        }
                    }
                    self.render_dirty_widgets(providers, true);
                    return Some(WidgetUiAction::ShowAlert(
                        "Copied Note".to_string(),
                        "Clipboard".to_string(),
                        "#FFFFFF".to_string(),
                    ));
                }
                None
            }
            WM_WIDGET_SCROLL => {
                let delta = lparam_raw as i32;
                let idx = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw)?;
                let step = if delta > 0 { -1 } else { 1 };
                let inst = &mut self.instances[idx];
                inst.scroll_offset = (inst.scroll_offset + step).max(0);
                inst.dirty = true;
                self.render_dirty_widgets(providers, true);
                None
            }
            WM_WIDGET_DRAG_BEGIN => {
                let idx = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw)?;
                let inst_id = self.instances[idx].cfg.instance_id.clone();
                let mon_id = self.instances[idx].cfg.monitor_id.clone();
                let (work_rect, dpi_scale, is_primary, work_w, work_h, resolved_mon_id) =
                    self.monitor_work_logical(&mon_id, monitors);
                let (cw, ch) = self.instances[idx].size.logical_dims(self.instances[idx].cfg.scale);
                let siblings: Vec<LogicalRect> = self
                    .instances
                    .iter()
                    .filter(|i| {
                        let (_, _, _, _, _, m2) = self.monitor_work_logical(&i.cfg.monitor_id, monitors);
                        m2 == resolved_mon_id
                    })
                    .map(|i| {
                        let (sw, sh) = i.size.logical_dims(i.cfg.scale);
                        LogicalRect {
                            id: i.cfg.instance_id.clone(),
                            x: i.cfg.x,
                            y: i.cfg.y,
                            w: sw,
                            h: sh,
                        }
                    })
                    .collect();
                self.drag_state = Some(DragSession {
                    instance_id: inst_id,
                    work_rect,
                    is_primary,
                    dpi_scale,
                    card_w: cw,
                    card_h: ch,
                    siblings,
                    last_pos: (self.instances[idx].cfg.x, self.instances[idx].cfg.y),
                });
                let _ = (work_w, work_h);
                if self.v2.snap_to_grid {
                    if let (Some(d2d), Some(_)) = (&self.d2d_factory, &self.dwrite_factory) {
                        let mut overlay = self
                            .snap_overlay
                            .take()
                            .unwrap_or_else(|| SnapGuideOverlay::new(self.instance));
                        overlay.begin(d2d, work_rect, dpi_scale);
                        self.snap_overlay = Some(overlay);
                    }
                }
                None
            }
            WM_WIDGET_DRAG_MOVE => {
                let Some(ref mut ds) = self.drag_state else {
                    return None;
                };
                let idx = self
                    .instances
                    .iter()
                    .position(|i| i.cfg.instance_id == ds.instance_id)?;
                let pad_l = (SHADOW_PAD_L * ds.dpi_scale).round() as i32;
                let pad_t = (SHADOW_PAD_T * ds.dpi_scale).round() as i32;
                let raw_card_phys_x = lx + pad_l - ds.work_rect.left;
                let raw_card_phys_y = ly + pad_t - ds.work_rect.top;
                let raw_lx = (raw_card_phys_x as f32 / ds.dpi_scale).round() as i32;
                let raw_ly = (raw_card_phys_y as f32 / ds.dpi_scale).round() as i32;
                let work_lw = ((ds.work_rect.right - ds.work_rect.left) as f32 / ds.dpi_scale).round() as i32;
                let work_lh = ((ds.work_rect.bottom - ds.work_rect.top) as f32 / ds.dpi_scale).round() as i32;

                let alt_held = unsafe { (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
                let snap = compute_snap(
                    &ds.instance_id,
                    raw_lx,
                    raw_ly,
                    ds.card_w,
                    ds.card_h,
                    work_lw,
                    work_lh,
                    ds.is_primary,
                    &ds.siblings,
                    alt_held || !self.v2.snap_to_grid,
                );
                ds.last_pos = (snap.x, snap.y);
                self.instances[idx].cfg.x = snap.x;
                self.instances[idx].cfg.y = snap.y;

                let (px, py, _, _) =
                    calc_phys_rect(ds.work_rect, ds.dpi_scale, snap.x, snap.y, ds.card_w, ds.card_h);
                unsafe {
                    let _ = SetWindowPos(
                        self.instances[idx].hwnd,
                        if self.desktop_peek_active { HWND_TOPMOST } else { HWND_BOTTOM },
                        px,
                        py,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                if let (Some(overlay), Some(dw)) = (self.snap_overlay.as_mut(), &self.dwrite_factory) {
                    overlay.draw_guides(dw, &snap.guides);
                }
                None
            }
            WM_WIDGET_DRAG_END => {
                if let Some(ds) = self.drag_state.take() {
                    if let Some(inst) = self
                        .instances
                        .iter_mut()
                        .find(|i| i.cfg.instance_id == ds.instance_id)
                    {
                        inst.cfg.x = ds.last_pos.0;
                        inst.cfg.y = ds.last_pos.1;
                    }
                }
                if let Some(mut overlay) = self.snap_overlay.take() {
                    overlay.end();
                    // Keep closed overlay dropped -> 0 MB idle
                }
                Some(WidgetUiAction::PersistConfig)
            }
            WM_WIDGET_RCLICK => {
                return self.show_context_menu(hwnd_raw, lx, ly, monitors, providers);
            }
            WM_WIDGET_RESIZED => {
                let scale = (lparam_raw as f32) / 1000.0;
                if self.on_widget_resized(hwnd_raw, scale, providers) {
                    return Some(WidgetUiAction::PersistConfig);
                }
                None
            }
            _ => None,
        }
    }

    fn on_hit_region_click(
        &mut self,
        idx: usize,
        hit_id: &str,
        providers: &DataProviders,
    ) -> Option<WidgetUiAction> {
        let kind = self.instances[idx].kind.clone();
        match (kind, hit_id) {
            (WidgetKind::CalendarMonth, "prev_month") => {
                self.instances[idx].cal_month_offset -= 1;
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
            }
            (WidgetKind::CalendarMonth, "next_month") => {
                self.instances[idx].cal_month_offset += 1;
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
            }
            (WidgetKind::CalendarMonth, "reset_today") => {
                self.instances[idx].cal_month_offset = 0;
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
            }
            (WidgetKind::TasksChecklist, id) if id.starts_with("task_toggle:") => {
                if let Ok(tid) = id.trim_start_matches("task_toggle:").parse::<u64>() {
                    let list_id = self.instances[idx]
                        .cfg
                        .settings
                        .get("list_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("default")
                        .to_string();
                    if self.storage.toggle_task(&list_id, tid) {
                        self.mark_kind_dirty(&WidgetKind::TasksChecklist, providers);
                    }
                }
            }
            (WidgetKind::TasksChecklist, "toggle_completed_filter") => {
                let cur = self.instances[idx]
                    .cfg
                    .settings
                    .get("hide_completed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if let Some(obj) = self.instances[idx].cfg.settings.as_object_mut() {
                    obj.insert("hide_completed".to_string(), json!(!cur));
                }
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
                return Some(WidgetUiAction::PersistConfig);
            }
            (WidgetKind::HabitsGrid, id) if id.starts_with("habit_toggle:") => {
                let hid = id.trim_start_matches("habit_toggle:").to_string();
                let today = today_iso_date();
                self.storage.toggle_habit_date(&hid, &today);
                self.mark_kind_dirty(&WidgetKind::HabitsGrid, providers);
            }
            (WidgetKind::QuotesDaily, _) => {
                self.instances[idx].quote_index = self.instances[idx].quote_index.wrapping_add(1);
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
            }
            (WidgetKind::PomodoroFocus, "pomo_toggle") => {
                return Some(WidgetUiAction::PomodoroCmd("toggle".to_string()));
            }
            (WidgetKind::PomodoroFocus, "pomo_reset") => {
                return Some(WidgetUiAction::PomodoroCmd("reset".to_string()));
            }
            (WidgetKind::CalendarUpnext, id) if id.starts_with("cal_join:") => {
                let url = id.trim_start_matches("cal_join:").trim();
                if url.starts_with("https://") || url.starts_with("http://") {
                    shell_open_safe(url);
                }
            }
            (WidgetKind::MediaVinyl, "media_prev") => {
                return Some(WidgetUiAction::MediaCmd("prev".to_string()));
            }
            (WidgetKind::MediaVinyl, "media_play_pause") => {
                return Some(WidgetUiAction::MediaCmd("play_pause".to_string()));
            }
            (WidgetKind::MediaVinyl, "media_next") => {
                return Some(WidgetUiAction::MediaCmd("next".to_string()));
            }
            (WidgetKind::PhotoFrame, "photo_next") => {
                self.instances[idx].quote_index = self.instances[idx].quote_index.wrapping_add(1);
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
            }
            (WidgetKind::WeatherForecast, "weather_toggle_view") => {
                let next = if self.instances[idx]
                    .cfg
                    .settings
                    .get("view")
                    .and_then(|v| v.as_str())
                    == Some("daily")
                {
                    "hourly"
                } else {
                    "daily"
                };
                if let Some(obj) = self.instances[idx].cfg.settings.as_object_mut() {
                    obj.insert("view".to_string(), json!(next));
                }
                self.instances[idx].dirty = true;
                self.render_dirty_widgets(providers, true);
                return Some(WidgetUiAction::PersistConfig);
            }
            (WidgetKind::StorageDrives, id) if id.starts_with("drive_open:") => {
                let root = id.trim_start_matches("drive_open:").trim();
                if root.len() >= 2 && root.as_bytes()[1] == b':' {
                    shell_open_safe(root);
                }
            }
            (WidgetKind::QuickLaunch, id) if id.starts_with("launch_idx:") => {
                if let Ok(li) = id.trim_start_matches("launch_idx:").parse::<usize>() {
                    let items = render_system::parsed_launch_items(&self.instances[idx].cfg.settings);
                    if let Some((_, target, _)) = items.get(li) {
                        shell_open_safe(target);
                    }
                }
            }
            (WidgetKind::GamingQuickLaunch, id) if id.starts_with("launch_idx:") => {
                if let Ok(li) = id.trim_start_matches("launch_idx:").parse::<usize>() {
                    let defaults = ["steam://open/main", "discord://", "spotify:", "https://", "wt.exe"];
                    let apps_str = self.instances[idx]
                        .cfg
                        .settings
                        .get("apps")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Steam,Discord,Spotify,Browser,Terminal");
                    let names: Vec<&str> = apps_str.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                    let target_owned: String = if let Some(name) = names.get(li) {
                        let lower = name.to_ascii_lowercase();
                        match lower.as_str() {
                            "steam" => "steam://open/main".to_string(),
                            "discord" => "discord://".to_string(),
                            "spotify" => "spotify:".to_string(),
                            "browser" => "https://".to_string(),
                            "terminal" => "wt.exe".to_string(),
                            "obs" => "obs64.exe".to_string(),
                            _ => name.to_string(),
                        }
                    } else {
                        defaults.get(li).copied().unwrap_or("").to_string()
                    };
                    if !target_owned.is_empty() {
                        shell_open_safe(&target_owned);
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn show_context_menu(
        &mut self,
        hwnd_raw: isize,
        screen_x: i32,
        screen_y: i32,
        monitors: &[MonitorDesc],
        providers: &mut DataProviders,
    ) -> Option<WidgetUiAction> {
        let Some(pos) = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw) else {
            return None;
        };
        let inst_id = self.instances[pos].cfg.instance_id.clone();
        let cur_size = self.instances[pos].size;
        let cur_mat = WidgetMaterial::parse(&self.instances[pos].cfg.material);
        let supported_sizes = self.instances[pos].kind.supported_sizes();
        let inst_locked = self.instances[pos].cfg.locked;
        let all_locked = self.v2.lock_all;
        let fg_before = unsafe { GetForegroundWindow() };

        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return None;
            };
            let Ok(size_sub) = CreatePopupMenu() else {
                let _ = DestroyMenu(menu);
                return None;
            };
            let Ok(mat_sub) = CreatePopupMenu() else {
                let _ = DestroyMenu(size_sub);
                let _ = DestroyMenu(menu);
                return None;
            };

            let all_sizes = [
                WidgetSize::Small,
                WidgetSize::Medium,
                WidgetSize::Large,
                WidgetSize::Wide,
                WidgetSize::Hero,
            ];
            for (i, sz) in all_sizes.iter().enumerate() {
                if !supported_sizes.contains(sz) && *sz != cur_size {
                    continue;
                }
                let wlabel: Vec<u16> = sz
                    .display_label()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let mut flags = MF_STRING;
                if *sz == cur_size {
                    flags |= MF_CHECKED;
                }
                if !supported_sizes.contains(sz) {
                    flags |= MF_GRAYED;
                }
                let _ = AppendMenuW(size_sub, flags, (CTX_CMD_BASE + 10 + i as u32) as usize, PCWSTR(wlabel.as_ptr()));
            }

            let mats = [
                (WidgetMaterial::Inherit, "Inherit Global"),
                (WidgetMaterial::Obsidian, "Obsidian"),
                (WidgetMaterial::LiquidGlass, "Liquid Glass"),
                (WidgetMaterial::ClearGlass, "Clear Glass"),
                (WidgetMaterial::TexturedGlass, "Textured Glass"),
                (WidgetMaterial::Frameless, "Frameless"),
            ];
            for (i, (mat, label)) in mats.iter().enumerate() {
                let wlabel: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
                let flags = MF_STRING | if *mat == cur_mat { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(mat_sub, flags, (CTX_CMD_BASE + 30 + i as u32) as usize, PCWSTR(wlabel.as_ptr()));
            }

            let _ = AppendMenuW(menu, MF_POPUP, size_sub.0 as usize, w!("Size"));
            let _ = AppendMenuW(menu, MF_POPUP, mat_sub.0 as usize, w!("Material"));
            let _ = AppendMenuW(
                menu,
                MF_STRING | if inst_locked { MF_CHECKED } else { MF_UNCHECKED },
                (CTX_CMD_BASE + 1) as usize,
                w!("Lock Position"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | if all_locked { MF_CHECKED } else { MF_UNCHECKED },
                (CTX_CMD_BASE + 2) as usize,
                w!("Lock All Widgets"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                (CTX_CMD_BASE + 3) as usize,
                w!("Configure in Drop Studio..."),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                (CTX_CMD_BASE + 4) as usize,
                w!("Duplicate Widget"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                (CTX_CMD_BASE + 5) as usize,
                w!("Remove Widget"),
            );

            let _ = SetForegroundWindow(self.controller_hwnd);
            let chosen = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD).0,
                screen_x,
                screen_y,
                self.controller_hwnd,
                None,
            );
            if !fg_before.0.is_null() && fg_before != self.controller_hwnd {
                let _ = SetForegroundWindow(fg_before);
            }
            let _ = DestroyMenu(menu);

            let cmd = chosen.0 as u32;
            if cmd == 0 {
                return None;
            }
            if (CTX_CMD_BASE + 10..CTX_CMD_BASE + 20).contains(&cmd) {
                let i = (cmd - (CTX_CMD_BASE + 10)) as usize;
                let all_sizes = ["small", "medium", "large", "wide", "hero"];
                if let Some(&sz) = all_sizes.get(i) {
                    let _ = self.update_instance_ipc(
                        &json!({ "instance_id": inst_id, "size": sz }),
                        monitors,
                        providers,
                    );
                    return Some(WidgetUiAction::PersistConfig);
                }
            } else if (CTX_CMD_BASE + 30..CTX_CMD_BASE + 40).contains(&cmd) {
                let i = (cmd - (CTX_CMD_BASE + 30)) as usize;
                if let Some((mat, _)) = mats.get(i) {
                    let _ = self.update_instance_ipc(
                        &json!({ "instance_id": inst_id, "material": mat.as_str() }),
                        monitors,
                        providers,
                    );
                    return Some(WidgetUiAction::PersistConfig);
                }
            } else {
                match cmd - CTX_CMD_BASE {
                    1 => {
                        let _ = self.update_instance_ipc(
                            &json!({ "instance_id": inst_id, "locked": !inst_locked }),
                            monitors,
                            providers,
                        );
                        return Some(WidgetUiAction::PersistConfig);
                    }
                    2 => {
                        self.set_locked(!all_locked);
                        return Some(WidgetUiAction::PersistConfig);
                    }
                    3 => {
                        launch_studio_on_widget(&inst_id);
                    }
                    4 => {
                        if let Some(orig) = self.instances.iter().find(|i| i.cfg.instance_id == inst_id) {
                            let mut cloned_cfg = orig.cfg.clone();
                            let kind = orig.kind.clone();
                            cloned_cfg.instance_id = self.next_instance_id(&kind);
                            cloned_cfg.x += 24;
                            cloned_cfg.y += 24;
                            let _ = self.add_instance_internal(cloned_cfg, None, monitors, providers);
                            self.sync_subscriptions(providers);
                            self.sync_timers(providers);
                            self.render_dirty_widgets(providers, true);
                            return Some(WidgetUiAction::PersistConfig);
                        }
                    }
                    5 => {
                        self.remove_instance_ipc(&inst_id, monitors, providers);
                        return Some(WidgetUiAction::PersistConfig);
                    }
                    _ => {}
                }
            }
        }
        None
    }

    // ---- Backward-compatible methods used by main.rs & existing tests ----

    pub fn mount_widget(
        &mut self,
        mut cfg: MountedWidgetConfig,
        providers: &mut DataProviders,
    ) -> Result<(), String> {
        let kind = WidgetKind::parse(&cfg.widget_id);
        let mon = monitor_list_fallback();
        let size = if matches!(kind, WidgetKind::LegacyManifest(_)) {
            if cfg.manifest_path.trim().is_empty() {
                cfg.manifest_path = legacy::widgets_dir()
                    .join(&cfg.widget_id)
                    .join("manifest.json")
                    .to_string_lossy()
                    .to_string();
            }
            WidgetSize::Custom(280, 124)
        } else {
            kind.default_size()
        };

        let mut settings = kind.default_settings(&cfg.widget_id);
        if cfg.widget_id == "drop-mond" || cfg.widget_id == "mond" {
            if let Some(obj) = settings.as_object_mut() {
                obj.insert("style".to_string(), json!("mond"));
            }
        }
        let material = if kind == WidgetKind::ClockDepth && cfg.surface == "obsidian" {
            kind.default_material().as_str().to_string()
        } else {
            WidgetMaterial::parse(&cfg.surface).as_str().to_string()
        };

        let inst_cfg = WidgetInstanceConfig {
            instance_id: cfg.widget_id.clone(),
            kind: kind.canonical_str(),
            size: size.as_str().to_string(),
            monitor_id: "primary".to_string(),
            x: cfg.x,
            y: cfg.y,
            material,
            opacity: 1.0,
            accent: "auto".to_string(),
            locked: false,
            visible: true,
            z_order: 0,
            scale: if cfg.scale <= 0.0 || !cfg.scale.is_finite() {
                1.0
            } else {
                cfg.scale.clamp(0.50, 2.00)
            },
            settings,
        };

        self.add_instance_internal(inst_cfg, Some(cfg), &mon, providers)?;
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        self.render_dirty_widgets(providers, true);
        Ok(())
    }

    pub fn unmount_widget(&mut self, widget_id: &str, providers: &mut DataProviders) {
        self.remove_hwnd_by_id(widget_id);
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
        if self.instances.is_empty() {
            self.schedule_trim_timer();
        }
    }

    pub fn reload_widget(&mut self, widget_id: &str, providers: &mut DataProviders) -> Result<(), String> {
        let Some(pos) = self
            .instances
            .iter()
            .position(|i| i.cfg.instance_id == widget_id)
        else {
            return Err(format!("Widget '{widget_id}' is not mounted"));
        };
        if let Some(ref legacy_cfg) = self.instances[pos].legacy_cfg.clone() {
            return self.mount_widget(legacy_cfg.clone(), providers);
        }
        self.instances[pos].dirty = true;
        self.instances[pos].last_render_key.clear();
        self.render_dirty_widgets(providers, true);
        Ok(())
    }

    pub fn unmount_all(&mut self, providers: &mut DataProviders) {
        for mut inst in self.instances.drain(..) {
            inst.cached_bmp = None;
            inst.backing.release();
            destroy_widget_hwnd(inst.hwnd);
        }
        self.sync_subscriptions(providers);
        self.sync_timers(providers);
    }

    pub fn shutdown(&mut self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, CLOCK_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, WIDGET_SECOND_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, WIDGET_SLOW_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, WIDGET_TRIM_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, WIDGET_FLIP_TIMER_ID);
                let _ = KillTimer(self.controller_hwnd, WIDGET_NOTES_COPY_TIMER_ID);
            }
        }
        if let Some(mut ov) = self.snap_overlay.take() {
            ov.shutdown();
        }
        for mut inst in self.instances.drain(..) {
            inst.cached_bmp = None;
            inst.backing.release();
            destroy_widget_hwnd(inst.hwnd);
        }
        self.grain_bmp = None;
        self.dc_rt = None;
        self.dwrite_factory = None;
        self.wic_factory = None;
        self.d2d_factory = None;
        if self.class_registered && !self.instance.0.is_null() {
            unregister_widget_class(self.instance);
            self.class_registered = false;
        }
    }

    pub fn ensure_progman_owners(&self) {
        if self.desktop_peek_active {
            return;
        }
        let Some(owner) = progman_hwnd() else {
            return;
        };
        for inst in &self.instances {
            if !inst.hwnd.0.is_null() {
                unsafe {
                    SetWindowLongPtrW(inst.hwnd, GWLP_HWNDPARENT, owner.0 as isize);
                    let _ = SetWindowPos(
                        inst.hwnd,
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
        let clamped = new_scale.clamp(0.50, 2.00);
        let mon = monitor_list_fallback();
        let Some(pos) = self.instances.iter().position(|i| i.hwnd.0 as isize == hwnd_raw) else {
            return false;
        };
        let mon_id = self.instances[pos].cfg.monitor_id.clone();
        let (work_rect, dpi_scale, _, _, _, _) = self.monitor_work_logical(&mon_id, &mon);
        let inst = &mut self.instances[pos];
        inst.cfg.scale = clamped;
        let (lw, lh) = inst.size.logical_dims(clamped);
        let (px, py, pw, ph) = calc_phys_rect(work_rect, dpi_scale, inst.cfg.x, inst.cfg.y, lw, lh);
        unsafe {
            let _ = SetWindowPos(
                inst.hwnd,
                if self.desktop_peek_active { HWND_TOPMOST } else { HWND_BOTTOM },
                px,
                py,
                pw,
                ph,
                SWP_NOACTIVATE,
            );
        }
        inst.last_render_key.clear();
        inst.dirty = true;
        self.render_dirty_widgets(providers, true);
        true
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.v2.lock_all = locked;
        for inst in &mut self.instances {
            let (lw, lh) = inst.size.logical_dims(inst.cfg.scale);
            update_hwnd_state(
                inst.hwnd,
                self.v2.lock_all || inst.cfg.locked,
                self.desktop_peek_active,
                self.v2.enabled && inst.cfg.visible,
                matches!(
                    inst.kind,
                    WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
                ),
                inst.dpi_scale,
                inst.cfg.scale,
                lw as f32,
                lh as f32,
                inst.hit_regions.clone(),
            );
        }
    }

    pub fn is_locked(&self) -> bool {
        self.v2.lock_all
    }

    pub fn mounted_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .instances
            .iter()
            .map(|i| i.cfg.instance_id.clone())
            .collect();
        ids.sort();
        ids
    }

    pub fn mounted_configs(&self) -> Vec<MountedWidgetConfig> {
        let mut list: Vec<MountedWidgetConfig> = self
            .instances
            .iter()
            .map(|i| {
                i.legacy_cfg.clone().unwrap_or_else(|| MountedWidgetConfig {
                    widget_id: i.cfg.instance_id.clone(),
                    manifest_path: String::new(),
                    x: i.cfg.x,
                    y: i.cfg.y,
                    skin: "mono".to_string(),
                    surface: i.cfg.material.clone(),
                    palette: "acid-lime".to_string(),
                    shape: "rect".to_string(),
                    scale: i.cfg.scale,
                })
            })
            .collect();
        list.sort_by(|a, b| a.widget_id.cmp(&b.widget_id));
        list
    }

    pub fn collect_subscriptions(&self) -> Vec<String> {
        let mut subs = Vec::new();
        for inst in &self.instances {
            if let Some(ref man) = inst.legacy_manifest {
                subs.extend(man.subscriptions.clone());
            } else {
                match inst.kind {
                    WidgetKind::ClockDepth
                    | WidgetKind::ClockFlip
                    | WidgetKind::ClockAnalog
                    | WidgetKind::ProgressTime
                    | WidgetKind::CalendarMonth => subs.push("clock".to_string()),
                    WidgetKind::ClockWorld => subs.push("worldclock".to_string()),
                    WidgetKind::CountdownEvent => subs.push("countdown".to_string()),
                    WidgetKind::MediaVinyl | WidgetKind::MediaLyrics => {
                        subs.push("media".to_string())
                    }
                    WidgetKind::PhotoFrame => subs.push("photo".to_string()),
                    WidgetKind::WeatherCurrent | WidgetKind::WeatherForecast => {
                        subs.push("weather".to_string())
                    }
                    WidgetKind::BatteriesRing => subs.push("battery".to_string()),
                    WidgetKind::SystemTelemetry
                    | WidgetKind::NetworkSpeed
                    | WidgetKind::GamingFpsHud
                    | WidgetKind::GamingSystemRings => {
                        subs.push("system".to_string())
                    }
                    WidgetKind::GithubContrib => subs.push("github".to_string()),
                    WidgetKind::QuotesDaily => subs.push("pack".to_string()),
                    _ => {}
                }
            }
        }
        subs
    }

    fn sync_subscriptions(&mut self, providers: &mut DataProviders) {
        let subs = self.collect_subscriptions();
        providers.update_subscriptions(&subs);

        let mut bsubs = BusSubscriptions::default();
        if self.v2.enabled {
            for inst in &self.instances {
                if !inst.cfg.visible {
                    continue;
                }
                let active_unoccluded = !inst.occluded || self.desktop_peek_active;
                match inst.kind {
                    WidgetKind::SystemTelemetry
                    | WidgetKind::GamingFpsHud
                    | WidgetKind::GamingSystemRings
                        if active_unoccluded =>
                    {
                        bsubs.telemetry = true
                    }
                    WidgetKind::NetworkSpeed if active_unoccluded => bsubs.network = true,
                    WidgetKind::StorageDrives if active_unoccluded => bsubs.drives = true,
                    WidgetKind::BatteriesRing if active_unoccluded => bsubs.batteries = true,
                    WidgetKind::WeatherCurrent | WidgetKind::WeatherForecast => {
                        let lat = inst
                            .cfg
                            .settings
                            .get("lat")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(self.v2.weather_default.lat);
                        let lon = inst
                            .cfg
                            .settings
                            .get("lon")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(self.v2.weather_default.lon);
                        let city = inst
                            .cfg
                            .settings
                            .get("city")
                            .and_then(|v| v.as_str())
                            .unwrap_or(&self.v2.weather_default.city)
                            .to_string();
                        if !bsubs.weather_coords.iter().any(|c| (c.0 - lat).abs() < 0.01 && (c.1 - lon).abs() < 0.01) {
                            bsubs.weather_coords.push((lat, lon, city));
                        }
                    }
                    WidgetKind::GithubContrib => {
                        if let Some(u) = inst.cfg.settings.get("username").and_then(|v| v.as_str()) {
                            let tr = u.trim().to_string();
                            if !tr.is_empty() && !bsubs.github_users.contains(&tr) {
                                bsubs.github_users.push(tr);
                            }
                        }
                    }
                    WidgetKind::CalendarUpnext => {
                        let p = inst
                            .cfg
                            .settings
                            .get("ics_path")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let u = inst
                            .cfg
                            .settings
                            .get("ics_url")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if (!p.is_empty() || !u.is_empty())
                            && !bsubs.ics_sources.iter().any(|s| s.0 == p && s.1 == u)
                        {
                            bsubs.ics_sources.push((p, u));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.bus.update_subscriptions(bsubs);
    }

    pub fn schedule_next_clock_timer(&self, providers: &DataProviders) {
        if self.controller_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = KillTimer(self.controller_hwnd, CLOCK_TIMER_ID);
        }
        let has_minute = self.v2.enabled
            && self.instances.iter().any(|i| {
                i.cfg.visible
                    && !i.occluded
                    && refresh_policy_for(i) == RefreshPolicy::MinuteTick
            });
        if !has_minute && !providers.has_clock_subscribers() {
            return;
        }
        let all_occluded = !self.instances.is_empty() && self.instances.iter().all(|i| i.occluded);
        if all_occluded {
            return;
        }
        let lt = unsafe { GetLocalTime() };
        let delay_ms = ((60u32.saturating_sub(lt.wSecond as u32)) * 1000).saturating_add(50);
        unsafe {
            let _ = SetTimer(self.controller_hwnd, CLOCK_TIMER_ID, delay_ms, None);
        }
    }

    pub fn set_focus_snapshot(&mut self, snap: FocusSnapshot, providers: &DataProviders) {
        let changed = self.focus_snap.pomodoro_running != snap.pomodoro_running
            || self.focus_snap.pomodoro_phase != snap.pomodoro_phase
            || self.focus_snap.remaining_sec != snap.remaining_sec
            || self.focus_snap.focus_min != snap.focus_min
            || self.focus_snap.break_min != snap.break_min;
        self.focus_snap = snap;
        if changed {
            self.mark_kind_dirty(&WidgetKind::PomodoroFocus, providers);
        }
    }

    pub fn on_flip_timer(&mut self, providers: &DataProviders) {
        match self.flip_phase {
            1 => {
                self.flip_phase = 2;
                self.mark_kind_dirty(&WidgetKind::ClockFlip, providers);
            }
            _ => {
                self.flip_phase = 0;
                if !self.controller_hwnd.0.is_null() {
                    unsafe {
                        let _ = KillTimer(self.controller_hwnd, WIDGET_FLIP_TIMER_ID);
                    }
                }
                self.mark_kind_dirty(&WidgetKind::ClockFlip, providers);
            }
        }
    }

    pub fn on_notes_copy_timer(&mut self, providers: &DataProviders) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, WIDGET_NOTES_COPY_TIMER_ID);
            }
        }
        self.mark_kind_dirty(&WidgetKind::NotesScratchpad, providers);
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
        let (Some(d2d), Some(dc_rt), Some(dw)) = (
            self.d2d_factory.clone(),
            self.dc_rt.clone(),
            self.dwrite_factory.clone(),
        ) else {
            return;
        };
        if !self.v2.enabled {
            return;
        }
        if self.grain_bmp.is_none()
            && self.instances.iter().any(|i| {
                WidgetMaterial::parse(&i.cfg.material).resolve(self.effective_global_material())
                    == WidgetMaterial::TexturedGlass
            })
        {
            let rt_base: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = &dc_rt;
            self.grain_bmp = create_grain_bitmap(rt_base);
        }

        let mon = monitor_list_fallback();
        let global_mat = self.effective_global_material().to_string();
        let use_24h = self.use_24h;
        let wp_rgb = self.wallpaper_accent_rgb;
        let peek = self.desktop_peek_active;

        let now_lt = unsafe { GetLocalTime() };
        if self.flip_last_minute == 99 {
            self.flip_last_minute = now_lt.wMinute;
        } else if now_lt.wMinute != self.flip_last_minute {
            self.flip_last_minute = now_lt.wMinute;
            let has_flip = self
                .instances
                .iter()
                .any(|i| i.kind == WidgetKind::ClockFlip && i.cfg.visible && !i.occluded);
            if has_flip && !self.controller_hwnd.0.is_null() {
                self.flip_phase = 1;
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, WIDGET_FLIP_TIMER_ID, 60, None);
                }
            }
        }
        let cur_flip_phase = self.flip_phase;

        for idx in 0..self.instances.len() {
            if self.instances[idx].occluded && !peek {
                continue;
            }
            if !self.instances[idx].cfg.visible {
                continue;
            }
            let copied_active = self.instances[idx]
                .copied_until
                .map(|t| t > Instant::now())
                .unwrap_or(false);
            let media_snap = providers.media_snapshot_clone();
            let key = if let Some(ref man) = self.instances[idx].legacy_manifest {
                let lcfg = self.instances[idx]
                    .legacy_cfg
                    .clone()
                    .unwrap_or_else(|| MountedWidgetConfig {
                        widget_id: self.instances[idx].cfg.instance_id.clone(),
                        manifest_path: String::new(),
                        x: self.instances[idx].cfg.x,
                        y: self.instances[idx].cfg.y,
                        skin: "mono".to_string(),
                        surface: self.instances[idx].cfg.material.clone(),
                        palette: "acid-lime".to_string(),
                        shape: "rect".to_string(),
                        scale: self.instances[idx].cfg.scale,
                    });
                legacy::compute_legacy_render_key(man, &lcfg, providers, use_24h, extras)
            } else {
                compute_v2_render_key(
                    &self.instances[idx],
                    &now_lt,
                    copied_active,
                    cur_flip_phase,
                    &self.focus_snap,
                    &self.storage,
                    &self.bus,
                    &self.v2.weather_default,
                    &media_snap,
                )
            };

            if !force && !self.instances[idx].dirty && key == self.instances[idx].last_render_key {
                continue;
            }

            let mon_id = self.instances[idx].cfg.monitor_id.clone();
            let (work_rect, dpi_scale, _, _, _, _) = self.monitor_work_logical(&mon_id, &mon);
            self.instances[idx].dpi_scale = dpi_scale;
            let (lw, lh) = self.instances[idx]
                .size
                .logical_dims(self.instances[idx].cfg.scale);
            let (px, py, pw, ph) = calc_phys_rect(
                work_rect,
                dpi_scale,
                self.instances[idx].cfg.x,
                self.instances[idx].cfg.y,
                lw,
                lh,
            );

            // Prepare cached WIC / SMTC bitmaps on persistent dc_rt (zero per-frame re-decode)
            let rt_base: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = &dc_rt;
            match self.instances[idx].kind {
                WidgetKind::ClockDepth => {
                    let mask_path = self.instances[idx]
                        .cfg
                        .settings
                        .get("depth_mask_path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if mask_path.is_empty() {
                        self.instances[idx].cached_bmp = None;
                    } else {
                        let cache_k = format!("mask:{mask_path}:{lw}x{lh}");
                        let needs = self.instances[idx]
                            .cached_bmp
                            .as_ref()
                            .map(|(k, _)| k != &cache_k)
                            .unwrap_or(true);
                        if needs {
                            self.instances[idx].cached_bmp = self
                                .wic_factory
                                .as_ref()
                                .and_then(|w| {
                                    load_wic_bitmap_scaled(
                                        w,
                                        rt_base,
                                        &mask_path,
                                        (lw * 2) as u32,
                                        (lh * 2) as u32,
                                        false,
                                    )
                                })
                                .map(|b| (cache_k, b));
                        }
                    }
                }
                WidgetKind::PhotoFrame => {
                    let src = self.instances[idx]
                        .cfg
                        .settings
                        .get("source_path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let mono = self.instances[idx]
                        .cfg
                        .settings
                        .get("monochrome")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let resolved = render_media::resolve_photo_path(&src, self.instances[idx].quote_index);
                    match resolved {
                        None => self.instances[idx].cached_bmp = None,
                        Some(path) => {
                            let cap_w = ((lw as f32 * dpi_scale).round() as u32).clamp(64, 352);
                            let cap_h = ((lh as f32 * dpi_scale).round() as u32).clamp(64, 352);
                            let cache_k = format!("photo:{path}:{cap_w}x{cap_h}:{mono}");
                            let needs = self.instances[idx]
                                .cached_bmp
                                .as_ref()
                                .map(|(k, _)| k != &cache_k)
                                .unwrap_or(true);
                            if needs {
                                self.instances[idx].cached_bmp = self
                                    .wic_factory
                                    .as_ref()
                                    .and_then(|w| {
                                        load_wic_bitmap_scaled(w, rt_base, &path, cap_w, cap_h, mono)
                                    })
                                    .map(|b| (cache_k, b));
                            }
                        }
                    }
                }
                WidgetKind::MediaVinyl => {
                    if media_snap.artwork_bytes.is_empty() {
                        self.instances[idx].cached_bmp = None;
                    } else {
                        let cache_k = format!("art:{}", media_snap.artwork_gen);
                        let needs = self.instances[idx]
                            .cached_bmp
                            .as_ref()
                            .map(|(k, _)| k != &cache_k)
                            .unwrap_or(true);
                        if needs {
                            self.instances[idx].cached_bmp = self
                                .wic_factory
                                .as_ref()
                                .and_then(|w| {
                                    create_bitmap_from_bytes(
                                        w,
                                        rt_base,
                                        &media_snap.artwork_bytes,
                                        256,
                                        256,
                                    )
                                })
                                .map(|b| (cache_k, b));
                        }
                    }
                }
                _ => {}
            }

            let mat = WidgetMaterial::parse(&self.instances[idx].cfg.material).resolve(&global_mat);
            let opacity = self.instances[idx].cfg.opacity;
            let radius = self.instances[idx].size.corner_radius();
            let accent = WidgetAccent::parse(&self.instances[idx].cfg.accent).resolve_color(wp_rgb);
            let grain_ref = self.grain_bmp.as_ref();
            let wic_ref = self.wic_factory.as_ref();
            let storage_ref = &self.storage;
            let bus_ref = &self.bus;
            let focus_ref = &self.focus_snap;
            let weather_def_ref = &self.v2.weather_default;
            let pack_ctx_ref = providers.pack_context();

            let inst_ptr = &mut self.instances[idx] as *mut WidgetInstance;
            let inst_ro = unsafe { &*inst_ptr };
            let inst_rw = unsafe { &mut *inst_ptr };
            let mut hits: Vec<HitRegion> = Vec::new();
            let ok = inst_rw.backing.paint_and_commit(
                inst_ro.hwnd,
                &dc_rt,
                px,
                py,
                pw,
                ph,
                dpi_scale,
                |rt| {
                    if let Some(ref man) = inst_ro.legacy_manifest {
                        let lcfg = inst_ro.legacy_cfg.clone().unwrap();
                        let scale = inst_ro.cfg.scale;
                        unsafe {
                            let mut prev = windows::Foundation::Numerics::Matrix3x2::default();
                            rt.GetTransform(&mut prev);
                            rt.SetTransform(&windows::Foundation::Numerics::Matrix3x2 {
                                M11: prev.M11 * scale,
                                M12: 0.0,
                                M21: 0.0,
                                M22: prev.M22 * scale,
                                M31: prev.M31 + SHADOW_PAD_L * prev.M11,
                                M32: prev.M32 + SHADOW_PAD_T * prev.M22,
                            });
                            legacy::render_legacy_manifest(
                                &d2d,
                                wic_ref,
                                &dw,
                                rt,
                                man,
                                &lcfg,
                                providers,
                                use_24h,
                                extras,
                            );
                            rt.SetTransform(&prev);
                        }
                    } else {
                        let card_rect = D2D_RECT_F {
                            left: SHADOW_PAD_L,
                            top: SHADOW_PAD_T,
                            right: SHADOW_PAD_L + lw as f32,
                            bottom: SHADOW_PAD_T + lh as f32,
                        };
                        let _clip = paint_widget_surface(
                            &d2d,
                            rt,
                            card_rect,
                            radius,
                            mat,
                            opacity,
                            grain_ref,
                            peek,
                        );
                        let drop_sh = mat == WidgetMaterial::Frameless;
                        let cached_ref = inst_ro.cached_bmp.as_ref().map(|(_, b)| b);
                        match inst_ro.kind {
                            WidgetKind::ClockDepth => render_clocks::render_clock_depth(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                use_24h,
                                drop_sh,
                                cached_ref,
                            ),
                            WidgetKind::ClockFlip => render_clocks::render_clock_flip(
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                use_24h,
                                cur_flip_phase,
                            ),
                            WidgetKind::ClockAnalog => render_clocks::render_clock_analog(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                accent,
                            ),
                            WidgetKind::ClockWorld => render_clocks::render_clock_world(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                use_24h,
                            ),
                            WidgetKind::CalendarMonth => render_clocks::render_calendar_month(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                inst_ro.cal_month_offset,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::ProgressTime => render_productivity::render_progress_time(
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                accent,
                            ),
                            WidgetKind::PomodoroFocus => render_productivity::render_pomodoro_focus(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                focus_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::CountdownEvent => {
                                render_productivity::render_countdown_event(
                                    &dw,
                                    rt,
                                    card_rect,
                                    &inst_ro.cfg.settings,
                                    pack_ctx_ref,
                                    accent,
                                )
                            }
                            WidgetKind::TasksChecklist => {
                                render_productivity::render_tasks_checklist(
                                    &d2d,
                                    &dw,
                                    rt,
                                    card_rect,
                                    &inst_ro.cfg.settings,
                                    storage_ref,
                                    inst_ro.scroll_offset,
                                    accent,
                                    &mut hits,
                                )
                            }
                            WidgetKind::NotesScratchpad => {
                                render_productivity::render_notes_scratchpad(
                                    &dw,
                                    rt,
                                    card_rect,
                                    &inst_ro.cfg.settings,
                                    storage_ref,
                                    copied_active,
                                    inst_ro.scroll_offset,
                                )
                            }
                            WidgetKind::HabitsGrid => render_productivity::render_habits_grid(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                storage_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::CalendarUpnext => {
                                render_productivity::render_calendar_upnext(
                                    &d2d,
                                    &dw,
                                    rt,
                                    card_rect,
                                    &inst_ro.cfg.settings,
                                    bus_ref,
                                    accent,
                                    &mut hits,
                                )
                            }
                            WidgetKind::QuotesDaily => render_productivity::render_quotes_daily(
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                pack_ctx_ref,
                                inst_ro.quote_index,
                                drop_sh,
                            ),
                            WidgetKind::MediaVinyl => render_media::render_media_vinyl(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                &media_snap,
                                cached_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::MediaLyrics => render_media::render_media_lyrics(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &media_snap,
                                accent,
                                drop_sh,
                            ),
                            WidgetKind::PhotoFrame => render_media::render_photo_frame(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                cached_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::WeatherCurrent => render_weather::render_weather_current(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                weather_def_ref,
                                bus_ref,
                                accent,
                            ),
                            WidgetKind::WeatherForecast => render_weather::render_weather_forecast(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                weather_def_ref,
                                bus_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::BatteriesRing => render_system::render_batteries_ring(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                bus_ref,
                            ),
                            WidgetKind::SystemTelemetry => render_system::render_system_telemetry(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                bus_ref,
                                accent,
                            ),
                            WidgetKind::NetworkSpeed => render_system::render_network_speed(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                bus_ref,
                                accent,
                            ),
                            WidgetKind::StorageDrives => render_system::render_storage_drives(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                bus_ref,
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::QuickLaunch => render_system::render_quick_launch(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                inst_ro.hover_region.as_deref(),
                                accent,
                                &mut hits,
                            ),
                            WidgetKind::GithubContrib => render_system::render_github_contrib(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                bus_ref,
                                accent,
                            ),
                            WidgetKind::ClockAesthetic => render_aesthetic::render_clock_aesthetic(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                use_24h,
                            ),
                            WidgetKind::VisualizerEdge => render_aesthetic::render_visualizer_edge(
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                &self.spectrum_bands,
                                self.spectrum_silent,
                                accent,
                            ),
                            WidgetKind::MediaBadge => render_aesthetic::render_media_badge(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                &inst_ro.cfg.settings,
                                &media_snap,
                                inst_ro.hover_region.is_some() || inst_ro.cfg.locked == false,
                                &mut hits,
                            ),
                            WidgetKind::GamingFpsHud => render_gaming::render_gaming_fps_hud(
                                &d2d,
                                &dw,
                                rt,
                                card_rect,
                                bus_ref,
                                accent,
                                &inst_ro.cfg.settings,
                            ),
                            WidgetKind::GamingSystemRings => {
                                render_gaming::render_gaming_system_rings(
                                    &d2d,
                                    &dw,
                                    rt,
                                    card_rect,
                                    bus_ref,
                                    accent,
                                    &inst_ro.cfg.settings,
                                )
                            }
                            WidgetKind::GamingAudioReactive => {
                                let st_now = unsafe { GetLocalTime() };
                                render_gaming::render_gaming_audio_reactive(
                                    &d2d,
                                    &dw,
                                    rt,
                                    card_rect,
                                    &self.spectrum_bands,
                                    !self.spectrum_silent,
                                    &st_now,
                                    accent,
                                    &inst_ro.cfg.settings,
                                )
                            }
                            WidgetKind::GamingQuickLaunch => {
                                render_gaming::render_gaming_quick_launch(
                                    &d2d,
                                    &dw,
                                    rt,
                                    card_rect,
                                    &inst_ro.cfg.settings,
                                    &mut hits,
                                    inst_ro.hover_region.as_deref(),
                                )
                            }
                            WidgetKind::LegacyManifest(_) => {}
                        }
                    }
                },
            );
            if ok {
                let locked = self.v2.lock_all || self.instances[idx].cfg.locked;
                let scrollable = matches!(
                    self.instances[idx].kind,
                    WidgetKind::TasksChecklist | WidgetKind::NotesScratchpad | WidgetKind::CalendarUpnext
                );
                let hwnd_c = self.instances[idx].hwnd;
                let sc_c = self.instances[idx].cfg.scale;
                let vis_c = self.v2.enabled && self.instances[idx].cfg.visible;
                self.instances[idx].hit_regions = hits.clone();
                self.instances[idx].last_render_key = key;
                self.instances[idx].dirty = false;
                self.renders_total = self.renders_total.saturating_add(1);
                update_hwnd_state(
                    hwnd_c,
                    locked,
                    peek,
                    vis_c,
                    scrollable,
                    dpi_scale,
                    sc_c,
                    lw as f32,
                    lh as f32,
                    hits,
                );
            }
        }
    }

    pub fn render_matching_widgets(
        &mut self,
        id_prefix: &str,
        providers: &DataProviders,
        extras: &WidgetLiveExtras<'_>,
    ) {
        for inst in &mut self.instances {
            if inst.cfg.instance_id.starts_with(id_prefix) || inst.cfg.kind.starts_with(id_prefix) {
                inst.dirty = true;
            }
        }
        self.render_dirty_widgets_with_extras(providers, false, extras);
    }
}

pub fn log_widget_ready() {
    log_info("WidgetRuntime v2 initialized (modular D2D + UpdateLayeredWindow + Snap Canvas)");
}

#[allow(clippy::too_many_arguments)]
fn compute_v2_render_key(
    inst: &WidgetInstance,
    lt: &windows::Win32::Foundation::SYSTEMTIME,
    copied_active: bool,
    flip_phase: u8,
    focus: &FocusSnapshot,
    storage: &WidgetStorage,
    bus: &WidgetDataBus,
    weather_def: &WeatherDefaultConfig,
    media: &crate::media_controller::MediaSnapshot,
) -> String {
    let base = format!(
        "v2:{}:{}:{}:{:04}{:02}{:02}{:02}{:02}:{:?}:{}:{}:{}",
        inst.cfg.size,
        inst.cfg.material,
        inst.cfg.opacity,
        lt.wYear,
        lt.wMonth,
        lt.wDay,
        lt.wHour,
        lt.wMinute,
        inst.hover_region,
        inst.scroll_offset,
        inst.quote_index,
        inst.cal_month_offset,
    );
    match inst.kind {
        WidgetKind::ClockDepth | WidgetKind::ClockAnalog => {
            if inst
                .cfg
                .settings
                .get("show_seconds")
                .and_then(|v| v.as_bool())
                .unwrap_or(matches!(inst.kind, WidgetKind::ClockAnalog))
            {
                format!("{base}:s{}", lt.wSecond)
            } else {
                base
            }
        }
        WidgetKind::ClockFlip => {
            if inst
                .cfg
                .settings
                .get("show_seconds")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                format!("{base}:s{}:f{flip_phase}", lt.wSecond)
            } else {
                format!("{base}:f{flip_phase}")
            }
        }
        WidgetKind::PomodoroFocus => format!(
            "{base}:p{}:{}:{}",
            focus.pomodoro_running, focus.pomodoro_phase, focus.remaining_sec
        ),
        WidgetKind::NotesScratchpad => format!("{base}:c{copied_active}"),
        WidgetKind::TasksChecklist => {
            let list_id = inst
                .cfg
                .settings
                .get("list_id")
                .and_then(|v| v.as_str())
                .unwrap_or("default");
            let list = storage.tasks_for(list_id);
            let done_cnt = list.iter().filter(|t| t.done).count();
            format!("{base}:t{}:{}", list.len(), done_cnt)
        }
        WidgetKind::HabitsGrid => {
            let total_marks: usize = storage.habits.entries.values().map(|v| v.len()).sum();
            format!("{base}:h{total_marks}")
        }
        WidgetKind::CalendarUpnext => {
            let p = inst.cfg.settings.get("ics_path").and_then(|v| v.as_str()).unwrap_or("");
            let u = inst.cfg.settings.get("ics_url").and_then(|v| v.as_str()).unwrap_or("");
            format!("{base}:cal{}", bus.ics_for(p, u).len())
        }
        WidgetKind::MediaVinyl | WidgetKind::MediaLyrics => format!(
            "{base}:m{}:{}:{}:{}:{}",
            media.status,
            media.title,
            media.artwork_gen,
            media.lyrics_status,
            media.effective_position_sec() as u64
        ),
        WidgetKind::WeatherCurrent | WidgetKind::WeatherForecast => {
            let (lat, lon, city, unit) =
                render_weather::resolve_weather_coords(&inst.cfg.settings, weather_def);
            let w = bus.weather_for(lat, lon, &city);
            format!("{base}:w{}:{}:{:.1}", w.fetched_epoch_sec, unit, w.temp_c)
        }
        WidgetKind::BatteriesRing => {
            let sum: u32 = bus.batteries.iter().map(|d| d.percent as u32).sum();
            format!("{base}:bat{}:{sum}", bus.batteries.len())
        }
        WidgetKind::SystemTelemetry
        | WidgetKind::GamingFpsHud
        | WidgetKind::GamingSystemRings => format!(
            "{base}:sys{:.0}:{:.0}:{}:{}",
            bus.telemetry.cpu_pct,
            bus.telemetry.ram_pct,
            bus.telemetry.gpu_vram_pct,
            bus.telemetry.uptime_sec
        ),
        WidgetKind::NetworkSpeed => format!(
            "{base}:net{:.0}:{:.0}",
            bus.network.down_kbps, bus.network.up_kbps
        ),
        WidgetKind::StorageDrives => {
            let sum: f32 = bus.drives.iter().map(|d| d.used_gb).sum();
            format!("{base}:drv{}:{sum:.1}", bus.drives.len())
        }
        WidgetKind::GithubContrib => {
            let u = inst.cfg.settings.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let g = bus.github_for(u);
            format!("{base}:gh{}:{}", g.fetched_epoch_sec, g.total_contributions)
        }
        _ => base,
    }
}

fn shell_open_safe(target: &str) {
    let tr = target.trim();
    if tr.is_empty() || tr.starts_with("javascript:") || tr.contains('\0') {
        return;
    }
    let wide: Vec<u16> = tr.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn refresh_policy_for(inst: &WidgetInstance) -> RefreshPolicy {
    match inst.kind {
        WidgetKind::ClockDepth => {
            if inst
                .cfg
                .settings
                .get("show_seconds")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                RefreshPolicy::SecondTickActiveOnly
            } else {
                RefreshPolicy::MinuteTick
            }
        }
        WidgetKind::ClockAnalog => {
            if inst
                .cfg
                .settings
                .get("show_seconds")
                .and_then(|v| v.as_bool())
                .unwrap_or(true)
            {
                RefreshPolicy::SecondTickActiveOnly
            } else {
                RefreshPolicy::MinuteTick
            }
        }
        WidgetKind::ClockFlip
        | WidgetKind::ClockWorld
        | WidgetKind::ClockAesthetic
        | WidgetKind::GamingAudioReactive
        | WidgetKind::ProgressTime
        | WidgetKind::CountdownEvent
        | WidgetKind::CalendarUpnext => RefreshPolicy::MinuteTick,
        WidgetKind::VisualizerEdge | WidgetKind::MediaBadge => RefreshPolicy::EventDrivenOnly,
        WidgetKind::SystemTelemetry
        | WidgetKind::NetworkSpeed
        | WidgetKind::GamingFpsHud
        | WidgetKind::GamingSystemRings => RefreshPolicy::SecondTickActiveOnly,
        WidgetKind::WeatherCurrent | WidgetKind::WeatherForecast => RefreshPolicy::SlowInterval(30),
        WidgetKind::BatteriesRing => RefreshPolicy::SlowInterval(1),
        WidgetKind::StorageDrives => RefreshPolicy::SlowInterval(5),
        WidgetKind::GithubContrib => RefreshPolicy::SlowInterval(60),
        WidgetKind::LegacyManifest(_) => RefreshPolicy::EventDrivenOnly,
        _ => RefreshPolicy::EventDrivenOnly,
    }
}

fn calc_phys_rect(
    work_rect: RECT,
    dpi_scale: f32,
    logical_x: i32,
    logical_y: i32,
    logical_w: i32,
    logical_h: i32,
) -> (i32, i32, i32, i32) {
    let pad_l = (SHADOW_PAD_L * dpi_scale).round() as i32;
    let pad_t = (SHADOW_PAD_T * dpi_scale).round() as i32;
    let pad_r = (SHADOW_PAD_R * dpi_scale).round() as i32;
    let pad_b = (SHADOW_PAD_B * dpi_scale).round() as i32;
    let card_px = work_rect.left + ((logical_x as f32) * dpi_scale).round() as i32;
    let card_py = work_rect.top + ((logical_y as f32) * dpi_scale).round() as i32;
    let card_pw = ((logical_w as f32) * dpi_scale).round() as i32;
    let card_ph = ((logical_h as f32) * dpi_scale).round() as i32;
    (card_px - pad_l, card_py - pad_t, card_pw + pad_l + pad_r, card_ph + pad_t + pad_b)
}

fn monitor_dpi_scale(px: i32, py: i32) -> f32 {
    unsafe {
        let hm = MonitorFromPoint(POINT { x: px, y: py }, MONITOR_DEFAULTTONEAREST);
        let mut dx = 96u32;
        let mut dy = 96u32;
        if windows::Win32::UI::HiDpi::GetDpiForMonitor(
            hm,
            windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
            &mut dx,
            &mut dy,
        )
        .is_ok()
            && dx > 0
        {
            return (dx as f32 / 96.0).clamp(1.0, 3.0);
        }
    }
    1.0
}

fn monitor_work_rect(px: i32, py: i32) -> Option<RECT> {
    unsafe {
        let hm = MonitorFromPoint(POINT { x: px, y: py }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hm, &mut mi).as_bool() {
            return Some(mi.rcWork);
        }
    }
    None
}

fn monitor_list_fallback() -> Vec<MonitorDesc> {
    let wr = monitor_work_rect(100, 100).unwrap_or(RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    });
    vec![MonitorDesc {
        info: drop_shared::MonitorInfo {
            id: "primary".to_string(),
            device_name: "DISPLAY1".to_string(),
            width: (wr.right - wr.left).max(640) as u32,
            height: (wr.bottom - wr.top).max(480) as u32,
            x: wr.left,
            y: wr.top,
            is_primary: true,
        },
        hmonitor: 0,
    }]
}

fn launch_studio_on_widget(instance_id: &str) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [
                dir.join("drop_studio.exe"),
                dir.join("../../../studio/src-tauri/target/release/drop_studio.exe"),
                dir.join("../../../studio/src-tauri/target/debug/drop_studio.exe"),
            ] {
                if cand.is_file()
                    && Command::new(&cand)
                        .args(["--tab", "widgets", "--widget", instance_id])
                        .spawn()
                        .is_ok()
                {
                    return;
                }
            }
        }
    }
}

fn copy_text_to_clipboard(text: &str) -> bool {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let bytes = utf16.len() * 2;
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let locked = GlobalLock(hmem) as *mut u16;
            if !locked.is_null() {
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), locked, utf16.len());
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(13u32, windows::Win32::Foundation::HANDLE(hmem.0));
                let _ = CloseClipboard();
                return true;
            }
            let _ = GlobalUnlock(hmem);
            let _ = windows::Win32::Foundation::GlobalFree(HGLOBAL(hmem.0));
        }
        let _ = CloseClipboard();
    }
    false
}
