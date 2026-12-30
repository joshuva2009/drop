use crate::desktop_host::{HostEntry, MonitorMode};
use crate::logging::{log_error, log_info, log_warn};
use crate::pause_monitor::PauseMonitor;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use windows::core::{implement, Interface, IUnknown, BSTR, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface, IDCompositionTarget,
    IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice, IDXGIDevice3, IDXGIFactory1,
    IDXGIFactory6, IDXGISurface, DXGI_GPU_PREFERENCE_MINIMUM_POWER,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFMediaEngine, IMFMediaEngineClassFactory, IMFMediaEngineEx,
    IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, IMFDXGIDeviceManager, MFARGB,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFVideoNormalizedRect,
    MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_CANPLAY_NOT_SUPPORTED, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_EVENT_CANPLAY, MF_MEDIA_ENGINE_EVENT_ERROR,
    MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY, MF_MEDIA_ENGINE_EVENT_FORMATCHANGE,
    MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA, MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, KillTimer, PostMessageW, SetTimer, WM_APP};

pub const WM_MEDIA_ENGINE_EVENT: u32 = WM_APP + 203;
pub const COLD_PAUSE_TIMER_ID: usize = 1002;
const SHARED_SLOT_KEY: &str = "__shared__";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalingMode {
    Fill,
    Fit,
}

impl ScalingMode {
    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("fit") {
            Self::Fit
        } else {
            Self::Fill
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    None,
    Video,
    Image,
}

impl MediaKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Video => "video",
            Self::Image => "image",
        }
    }
}

pub fn is_image_path(path: &str) -> bool {
    let Some(ext) = Path::new(path.trim()).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp"
    )
}

#[implement(IMFMediaEngineNotify)]
struct MediaNotify {
    target_hwnd: Arc<AtomicIsize>,
    slot_token: u16,
}

impl MediaNotify {
    fn new(target_hwnd: Arc<AtomicIsize>, slot_token: u16) -> Self {
        Self {
            target_hwnd,
            slot_token,
        }
    }
}

impl IMFMediaEngineNotify_Impl for MediaNotify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, _param2: u32) -> windows::core::Result<()> {
        let raw = self.target_hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            let packed = ((self.slot_token as usize) << 16) | (event as usize & 0xFFFF);
            unsafe {
                let _ = PostMessageW(
                    HWND(raw as *mut _),
                    WM_MEDIA_ENGINE_EVENT,
                    WPARAM(packed),
                    LPARAM(param1 as isize),
                );
            }
        }
        Ok(())
    }
}

struct TargetBinding {
    monitor_id: String,
    hmonitor: isize,
    host_hwnd: HWND,
    width: u32,
    height: u32,
    slot_key: String,
    _dcomp_target: IDCompositionTarget,
    dcomp_visual: IDCompositionVisual,
}

struct PipelineSlot {
    token: u16,
    source_path: String,
    media_kind: MediaKind,
    video_width: u32,
    video_height: u32,
    paused: bool,
    cold_paused: bool,
    can_play: bool,

    notify_target: Option<Arc<AtomicIsize>>,
    notify_unk: Option<IMFMediaEngineNotify>,
    media_engine: Option<IMFMediaEngine>,
    media_engine_ex: Option<IMFMediaEngineEx>,

    video_surface: Option<IUnknown>,
    bound_swapchain: isize,
    image_surface: Option<IDCompositionSurface>,
}

impl PipelineSlot {
    fn new(token: u16) -> Self {
        Self {
            token,
            source_path: String::new(),
            media_kind: MediaKind::None,
            video_width: 0,
            video_height: 0,
            paused: false,
            cold_paused: false,
            can_play: false,
            notify_target: None,
            notify_unk: None,
            media_engine: None,
            media_engine_ex: None,
            video_surface: None,
            bound_swapchain: 0,
            image_surface: None,
        }
    }

    fn active_content(&self) -> Option<IUnknown> {
        match self.media_kind {
            MediaKind::Video => self.video_surface.clone(),
            MediaKind::Image => self.image_surface.as_ref().and_then(|s| s.cast().ok()),
            MediaKind::None => None,
        }
    }
}

pub struct VideoEngine {
    controller_hwnd: HWND,
    scaling: ScalingMode,
    muted: bool,
    auto_muted: bool,
    target_fps: u32,
    playback_rate: f32,
    cold_pause_sec: u32,
    gpu_adapter: String,
    supported_codecs: Vec<String>,
    next_slot_token: u16,

    primary_wallpaper: String,
    monitor_wallpapers: HashMap<String, String>,
    monitor_mode: MonitorMode,

    d3d_device: Option<ID3D11Device>,
    d3d_context: Option<ID3D11DeviceContext>,
    dxgi_manager: Option<IMFDXGIDeviceManager>,
    dxgi_reset_token: u32,
    dcomp_device: Option<IDCompositionDevice>,
    wic_factory: Option<IWICImagingFactory>,
    d2d_factory: Option<ID2D1Factory>,

    targets: Vec<TargetBinding>,
    slots: HashMap<String, PipelineSlot>,
}

impl VideoEngine {
    pub fn new() -> Self {
        Self {
            controller_hwnd: HWND::default(),
            scaling: ScalingMode::Fill,
            muted: true,
            auto_muted: false,
            target_fps: 60,
            playback_rate: 1.0,
            cold_pause_sec: 5,
            gpu_adapter: "Default Adapter".to_string(),
            supported_codecs: Vec::new(),
            next_slot_token: 1,
            primary_wallpaper: String::new(),
            monitor_wallpapers: HashMap::new(),
            monitor_mode: MonitorMode::PerMonitor,
            d3d_device: None,
            d3d_context: None,
            dxgi_manager: None,
            dxgi_reset_token: 0,
            dcomp_device: None,
            wic_factory: None,
            d2d_factory: None,
            targets: Vec::new(),
            slots: HashMap::new(),
        }
    }

    pub fn initialize(
        &mut self,
        controller_hwnd: HWND,
        hosts: &[HostEntry],
        monitor_mode: MonitorMode,
        cold_pause_sec: u32,
    ) -> bool {
        self.controller_hwnd = controller_hwnd;
        self.monitor_mode = monitor_mode;
        self.cold_pause_sec = cold_pause_sec.max(1);

        if !self.init_d3d_and_factories() {
            return false;
        }
        if !self.rebind_hosts(hosts, monitor_mode) {
            return false;
        }
        self.probe_supported_codecs();
        true
    }

    pub fn shared_gpu_devices(&self) -> (Option<ID3D11Device>, Option<IDCompositionDevice>) {
        (self.d3d_device.clone(), self.dcomp_device.clone())
    }

    pub fn shutdown(&mut self) {
        self.cancel_cold_pause_timer();
        let keys: Vec<String> = self.slots.keys().cloned().collect();
        for key in keys {
            self.teardown_slot(&key);
        }
        self.slots.clear();

        for t in &self.targets {
            unsafe {
                let _ = t.dcomp_visual.SetContent(None);
            }
        }
        if let Some(ref dc) = self.dcomp_device {
            unsafe {
                let _ = dc.Commit();
            }
        }

        self.targets.clear();
        self.d2d_factory = None;
        self.wic_factory = None;
        self.dcomp_device = None;
        self.dxgi_manager = None;
        self.d3d_context = None;
        self.d3d_device = None;
        self.controller_hwnd = HWND::default();
    }

    pub fn rebind_hosts(&mut self, hosts: &[HostEntry], monitor_mode: MonitorMode) -> bool {
        self.monitor_mode = monitor_mode;
        let Some(ref dc) = self.dcomp_device else {
            return false;
        };

        for t in &self.targets {
            unsafe {
                let _ = t.dcomp_visual.SetContent(None);
            }
        }
        self.targets.clear();

        for host in hosts {
            if host.hwnd.0.is_null() {
                continue;
            }
            unsafe {
                let target = match dc.CreateTargetForHwnd(host.hwnd, true) {
                    Ok(t) => t,
                    Err(e) => {
                        log_warn(&format!(
                            "CreateTargetForHwnd(0x{:X}) failed: {e}",
                            host.hwnd.0 as usize
                        ));
                        continue;
                    }
                };
                let visual = match dc.CreateVisual() {
                    Ok(v) => v,
                    Err(e) => {
                        log_warn(&format!("DComposition CreateVisual failed: {e}"));
                        continue;
                    }
                };
                if let Err(e) = target.SetRoot(&visual) {
                    log_warn(&format!("DCompositionTarget SetRoot failed: {e}"));
                    continue;
                }
                let slot_key = self.resolve_slot_key_for_monitor(&host.monitor_id);
                self.targets.push(TargetBinding {
                    monitor_id: host.monitor_id.clone(),
                    hmonitor: host.hmonitor,
                    host_hwnd: host.hwnd,
                    width: host.width.max(1),
                    height: host.height.max(1),
                    slot_key,
                    _dcomp_target: target,
                    dcomp_visual: visual,
                });
            }
        }

        unsafe {
            let _ = dc.Commit();
        }

        self.reconcile_all_slots();
        true
    }

    pub fn load_wallpaper(&mut self, path: &str, monitor_id: Option<&str>) -> bool {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return false;
        }

        if let Some(mid) = monitor_id.map(str::trim).filter(|s| !s.is_empty()) {
            self.monitor_wallpapers
                .insert(mid.to_ascii_lowercase(), trimmed.to_string());
        } else {
            self.primary_wallpaper = trimmed.to_string();
        }

        self.reconcile_all_slots();
        true
    }

    pub fn set_monitor_wallpapers(&mut self, map: HashMap<String, String>) {
        self.monitor_wallpapers = map
            .into_iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v))
            .collect();
        self.reconcile_all_slots();
    }

    pub fn monitor_wallpapers(&self) -> &HashMap<String, String> {
        &self.monitor_wallpapers
    }

    pub fn sync_pause_states(&mut self, pause_monitor: &PauseMonitor, mode: MonitorMode) {
        self.monitor_mode = mode;

        let slot_keys: Vec<String> = self.slots.keys().cloned().collect();
        let mut any_newly_paused_video = false;
        let mut any_video_paused = false;

        for key in slot_keys {
            let should_pause = if key == SHARED_SLOT_KEY {
                if mode == MonitorMode::PerMonitor {
                    let matching: Vec<isize> = self
                        .targets
                        .iter()
                        .filter(|t| t.slot_key == SHARED_SLOT_KEY)
                        .map(|t| t.hmonitor)
                        .collect();
                    if matching.is_empty() {
                        pause_monitor.is_paused()
                    } else {
                        matching
                            .iter()
                            .all(|&hm| pause_monitor.is_monitor_paused(hm, MonitorMode::PerMonitor))
                    }
                } else {
                    let primary_hm = self.targets.first().map(|t| t.hmonitor).unwrap_or(0);
                    pause_monitor.is_monitor_paused(primary_hm, mode)
                }
            } else {
                let hm = self
                    .targets
                    .iter()
                    .find(|t| t.monitor_id == key)
                    .map(|t| t.hmonitor)
                    .unwrap_or(0);
                pause_monitor.is_monitor_paused(hm, MonitorMode::PerMonitor)
            };

            let became_paused = self.set_slot_paused(&key, should_pause);
            if let Some(slot) = self.slots.get(&key) {
                if slot.media_kind == MediaKind::Video && slot.paused && !slot.cold_paused {
                    any_video_paused = true;
                    if became_paused {
                        any_newly_paused_video = true;
                    }
                }
            }
        }

        if any_newly_paused_video {
            self.arm_cold_pause_timer();
        } else if !any_video_paused {
            self.cancel_cold_pause_timer();
        }
    }

    pub fn on_cold_pause_timer(&mut self) {
        self.cancel_cold_pause_timer();
        let keys: Vec<String> = self
            .slots
            .iter()
            .filter_map(|(k, s)| {
                if s.media_kind == MediaKind::Video
                    && s.paused
                    && !s.cold_paused
                    && !s.source_path.is_empty()
                {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect();

        for key in keys {
            log_info(&format!("VideoEngine Stage 2 Cold Pause on slot '{key}'"));
            self.teardown_slot_media_only(&key);
            if let Some(slot) = self.slots.get_mut(&key) {
                slot.cold_paused = true;
            }
            self.bind_slot_visuals(&key);
        }
        // Return GPU + decoded pages to Windows immediately after cold pause.
        self.trim_d3d();
        self.release_working_set();
    }

    pub fn resize_host(&mut self, host_hwnd: HWND, width: u32, height: u32) {
        let sw = width.max(1);
        let sh = height.max(1);
        let mut affected_slot: Option<String> = None;

        for t in &mut self.targets {
            if t.host_hwnd == host_hwnd && (t.width != sw || t.height != sh) {
                t.width = sw;
                t.height = sh;
                affected_slot = Some(t.slot_key.clone());
            }
        }

        if let Some(key) = affected_slot {
            self.refresh_slot_output(&key);
        }
    }

    pub fn resize_all(&mut self, hosts: &[HostEntry]) {
        let mut dirty_slots = Vec::new();
        for host in hosts {
            for t in &mut self.targets {
                if t.host_hwnd == host.hwnd {
                    let nw = host.width.max(1);
                    let nh = host.height.max(1);
                    if t.width != nw || t.height != nh {
                        t.width = nw;
                        t.height = nh;
                        if !dirty_slots.contains(&t.slot_key) {
                            dirty_slots.push(t.slot_key.clone());
                        }
                    }
                }
            }
        }
        for key in dirty_slots {
            self.refresh_slot_output(&key);
        }
    }

    pub fn set_scaling(&mut self, mode: ScalingMode) {
        if self.scaling == mode {
            return;
        }
        self.scaling = mode;
        let keys: Vec<String> = self.slots.keys().cloned().collect();
        for key in keys {
            self.refresh_slot_output(&key);
        }
    }

    pub fn effective_muted(&self) -> bool {
        self.muted || self.auto_muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        let eff = self.effective_muted();
        for slot in self.slots.values() {
            if let Some(ref engine) = slot.media_engine {
                unsafe {
                    let _ = engine.SetMuted(eff);
                }
            }
        }
    }

    pub fn set_auto_muted(&mut self, auto_muted: bool) {
        if self.auto_muted == auto_muted {
            return;
        }
        self.auto_muted = auto_muted;
        let eff = self.effective_muted();
        for slot in self.slots.values() {
            if let Some(ref engine) = slot.media_engine {
                unsafe {
                    let _ = engine.SetMuted(eff);
                }
            }
        }
    }

    pub fn set_target_fps(&mut self, fps: u32) {
        self.target_fps = if fps == 30 { 30 } else { 60 };
    }

    pub fn set_playback_rate(&mut self, rate: f32) {
        let clamped = rate.clamp(0.5, 1.5);
        self.playback_rate = clamped;
        for slot in self.slots.values() {
            if let Some(ref engine) = slot.media_engine {
                unsafe {
                    let _ = engine.SetDefaultPlaybackRate(clamped as f64);
                    let _ = engine.SetPlaybackRate(clamped as f64);
                }
            }
        }
    }

    pub fn handle_media_event(&mut self, packed_wparam: usize, param1: usize) {
        let slot_token = (packed_wparam >> 16) as u16;
        let event = (packed_wparam & 0xFFFF) as u32;

        let Some(slot_key) = self
            .slots
            .iter()
            .find(|(_, s)| s.token == slot_token)
            .map(|(k, _)| k.clone())
        else {
            return;
        };

        let Some(engine) = self
            .slots
            .get(&slot_key)
            .and_then(|s| s.media_engine.clone())
        else {
            return;
        };

        if event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_FORMATCHANGE.0 as u32
        {
            let mut vw = 0u32;
            let mut vh = 0u32;
            unsafe {
                let _ = engine.SetMuted(self.effective_muted());
                if engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)).is_ok()
                    && vw > 0
                    && vh > 0
                {
                    if let Some(slot) = self.slots.get_mut(&slot_key) {
                        slot.video_width = vw;
                        slot.video_height = vh;
                    }
                }
            }
            self.update_video_slot_stream(&slot_key);
        } else if event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32
            || event == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY.0 as u32
        {
            let mut paused_now = false;
            if let Some(slot) = self.slots.get_mut(&slot_key) {
                slot.can_play = true;
                paused_now = slot.paused;
                if slot.video_width == 0 || slot.video_height == 0 {
                    let mut vw = 0u32;
                    let mut vh = 0u32;
                    unsafe {
                        if engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)).is_ok()
                            && vw > 0
                            && vh > 0
                        {
                            slot.video_width = vw;
                            slot.video_height = vh;
                        }
                    }
                }
            }
            self.update_video_slot_stream(&slot_key);
            unsafe {
                let _ = engine.SetMuted(self.effective_muted());
                let _ = engine.SetDefaultPlaybackRate(self.playback_rate as f64);
                let _ = engine.SetPlaybackRate(self.playback_rate as f64);
                if !paused_now {
                    if let Err(e) = engine.Play() {
                        log_warn(&format!("IMFMediaEngine::Play(CANPLAY) failed: {e}"));
                    }
                }
            }
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            log_warn(&format!("MediaEngine reported error code={param1}"));
        }
    }

    pub fn is_cold_paused(&self) -> bool {
        !self.slots.is_empty()
            && self
                .slots
                .values()
                .all(|s| s.media_kind != MediaKind::Video || s.cold_paused)
            && self
                .slots
                .values()
                .any(|s| s.media_kind == MediaKind::Video && s.cold_paused)
    }

    pub fn has_wallpaper(&self) -> bool {
        !self.primary_wallpaper.is_empty() || !self.monitor_wallpapers.is_empty()
    }

    pub fn active_wallpaper(&self) -> &str {
        &self.primary_wallpaper
    }

    pub fn media_kind(&self) -> MediaKind {
        if let Some(shared) = self.slots.get(SHARED_SLOT_KEY) {
            if shared.media_kind != MediaKind::None {
                return shared.media_kind;
            }
        }
        self.slots
            .values()
            .find(|s| s.media_kind != MediaKind::None)
            .map(|s| s.media_kind)
            .unwrap_or(MediaKind::None)
    }

    pub fn target_fps(&self) -> u32 {
        self.target_fps
    }

    pub fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    pub fn set_cold_pause_sec(&mut self, sec: u32) {
        self.cold_pause_sec = sec.max(1);
    }

    pub fn gpu_adapter(&self) -> &str {
        &self.gpu_adapter
    }

    pub fn supported_codecs(&self) -> &[String] {
        &self.supported_codecs
    }

    pub fn video_width(&self) -> u32 {
        self.primary_slot().map(|s| s.video_width).unwrap_or(0)
    }

    pub fn video_height(&self) -> u32 {
        self.primary_slot().map(|s| s.video_height).unwrap_or(0)
    }

    pub fn swapchain_handle(&self) -> isize {
        self.primary_slot().map(|s| s.bound_swapchain).unwrap_or(0)
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    fn primary_slot(&self) -> Option<&PipelineSlot> {
        if let Some(first_t) = self.targets.first() {
            if let Some(s) = self.slots.get(&first_t.slot_key) {
                return Some(s);
            }
        }
        self.slots.get(SHARED_SLOT_KEY).or_else(|| self.slots.values().next())
    }

    fn resolve_slot_key_for_monitor(&self, monitor_id: &str) -> String {
        if self.monitor_mode == MonitorMode::PerMonitor {
            let key = monitor_id.to_ascii_lowercase();
            if let Some(path) = self.monitor_wallpapers.get(&key) {
                if !path.is_empty() && path != &self.primary_wallpaper {
                    return key;
                }
            }
        }
        SHARED_SLOT_KEY.to_string()
    }

    fn resolve_path_for_slot(&self, slot_key: &str) -> String {
        if slot_key == SHARED_SLOT_KEY {
            self.primary_wallpaper.clone()
        } else {
            self.monitor_wallpapers
                .get(slot_key)
                .cloned()
                .unwrap_or_else(|| self.primary_wallpaper.clone())
        }
    }

    fn reconcile_all_slots(&mut self) {
        let mut needed_keys = Vec::new();
        for t in &mut self.targets {
            let sk = if self.monitor_mode == MonitorMode::PerMonitor {
                let k = t.monitor_id.to_ascii_lowercase();
                if let Some(path) = self.monitor_wallpapers.get(&k) {
                    if !path.is_empty() && path != &self.primary_wallpaper {
                        k
                    } else {
                        SHARED_SLOT_KEY.to_string()
                    }
                } else {
                    SHARED_SLOT_KEY.to_string()
                }
            } else {
                SHARED_SLOT_KEY.to_string()
            };
            t.slot_key = sk.clone();
            if !needed_keys.contains(&sk) {
                needed_keys.push(sk);
            }
        }

        let obsolete: Vec<String> = self
            .slots
            .keys()
            .filter(|k| !needed_keys.contains(k))
            .cloned()
            .collect();
        for k in obsolete {
            self.teardown_slot(&k);
            self.slots.remove(&k);
        }

        for key in needed_keys {
            let path = self.resolve_path_for_slot(&key);
            if path.is_empty() {
                self.teardown_slot(&key);
                self.slots.remove(&key);
                self.bind_slot_visuals(&key);
                continue;
            }
            let same_source = self
                .slots
                .get(&key)
                .map(|s| s.source_path == path && s.media_kind != MediaKind::None)
                .unwrap_or(false);

            if same_source {
                self.bind_slot_visuals(&key);
            } else {
                let _ = self.load_into_slot(&key, &path);
            }
        }
    }

    fn load_into_slot(&mut self, slot_key: &str, path: &str) -> bool {
        if !self.slots.contains_key(slot_key) {
            let tok = self.next_slot_token;
            self.next_slot_token = self.next_slot_token.wrapping_add(1).max(1);
            self.slots.insert(slot_key.to_string(), PipelineSlot::new(tok));
        }

        if is_image_path(path) {
            self.teardown_slot_media_only(slot_key);
            return self.load_static_image_into_slot(slot_key, path);
        }

        // Video path
        if let Some(slot) = self.slots.get_mut(slot_key) {
            slot.image_surface = None;
            slot.source_path = path.to_string();
            slot.media_kind = MediaKind::Video;
            slot.video_width = 0;
            slot.video_height = 0;
            slot.can_play = false;

            if slot.paused {
                slot.cold_paused = true;
                self.teardown_slot_media_only(slot_key);
                self.bind_slot_visuals(slot_key);
                return true;
            }
            slot.cold_paused = false;
        }

        // Detach previous visual surfaces & trim DXVA buffers before swapping in-place
        for t in &self.targets {
            if t.slot_key == slot_key {
                unsafe {
                    let _ = t.dcomp_visual.SetContent(None);
                }
            }
        }
        if let Some(slot) = self.slots.get_mut(slot_key) {
            slot.video_surface = None;
            slot.bound_swapchain = 0;
        }
        if let Some(ref dc) = self.dcomp_device {
            unsafe {
                let _ = dc.Commit();
                let _ = dc.WaitForCommitCompletion();
            }
        }
        self.trim_d3d();

        let has_engine = self
            .slots
            .get(slot_key)
            .map(|s| s.media_engine.is_some())
            .unwrap_or(false);
        if !has_engine && !self.recreate_slot_media_engine(slot_key) {
            return false;
        }

        let Some(engine) = self
            .slots
            .get(slot_key)
            .and_then(|s| s.media_engine.clone())
        else {
            return false;
        };

        let bstr = BSTR::from(path);
        let hr = unsafe { engine.SetSource(&bstr) };
        if let Err(e) = hr {
            log_error(&format!("IMFMediaEngine::SetSource failed for '{path}': {e}"));
            return false;
        }
        true
    }

    fn load_static_image_into_slot(&mut self, slot_key: &str, path: &str) -> bool {
        let (Some(ref wic), Some(ref d2d), Some(ref dc)) =
            (&self.wic_factory, &self.d2d_factory, &self.dcomp_device)
        else {
            return false;
        };

        let (target_w, target_h) = self
            .targets
            .iter()
            .filter(|t| t.slot_key == slot_key)
            .fold((0u32, 0u32), |(mw, mh), t| (mw.max(t.width), mh.max(t.height)));
        let dst_w = target_w.max(1);
        let dst_h = target_h.max(1);

        let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let Ok(decoder) = wic.CreateDecoderFromFilename(
                PCWSTR(path_w.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            ) else {
                log_error(&format!("WIC failed decoding image '{path}'"));
                return false;
            };
            let Ok(frame) = decoder.GetFrame(0) else {
                return false;
            };
            let Ok(converter) = wic.CreateFormatConverter() else {
                return false;
            };
            if converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .is_err()
            {
                return false;
            }

            let mut iw = 0u32;
            let mut ih = 0u32;
            if converter.GetSize(&mut iw, &mut ih).is_err() || iw == 0 || ih == 0 {
                return false;
            }

            let Ok(surface) = dc.CreateSurface(
                dst_w,
                dst_h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            ) else {
                return false;
            };

            let mut offset = POINT::default();
            let Ok(dxgi_surface) = surface.BeginDraw::<IDXGISurface>(None, &mut offset) else {
                return false;
            };

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };

            let draw_ok = if let Ok(rt) = d2d.CreateDxgiSurfaceRenderTarget(&dxgi_surface, &rt_props) {
                if let Ok(d2d_bmp) = rt.CreateBitmapFromWicBitmap(&converter, None) {
                    let (src_rect, dst_rect) = compute_image_rects(iw, ih, dst_w, dst_h, self.scaling);
                    let clip_rect = D2D_RECT_F {
                        left: offset.x as f32,
                        top: offset.y as f32,
                        right: (offset.x + dst_w as i32) as f32,
                        bottom: (offset.y + dst_h as i32) as f32,
                    };
                    let shifted_dst = D2D_RECT_F {
                        left: dst_rect.left + offset.x as f32,
                        top: dst_rect.top + offset.y as f32,
                        right: dst_rect.right + offset.x as f32,
                        bottom: dst_rect.bottom + offset.y as f32,
                    };

                    rt.BeginDraw();
                    rt.PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_ALIASED);
                    rt.Clear(Some(&D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }));
                    rt.DrawBitmap(
                        &d2d_bmp,
                        Some(&shifted_dst),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        Some(&src_rect),
                    );
                    rt.PopAxisAlignedClip();
                    rt.EndDraw(None, None).is_ok()
                } else {
                    false
                }
            } else {
                false
            };

            drop(dxgi_surface);
            if surface.EndDraw().is_err() || !draw_ok {
                return false;
            }

            if let Some(slot) = self.slots.get_mut(slot_key) {
                slot.source_path = path.to_string();
                slot.media_kind = MediaKind::Image;
                slot.video_width = iw;
                slot.video_height = ih;
                slot.cold_paused = false;
                slot.image_surface = Some(surface);
            }
        }

        self.bind_slot_visuals(slot_key);
        self.trim_d3d();
        log_info(&format!("Loaded static image wallpaper '{path}' (0% video decode)"));
        true
    }

    fn refresh_slot_output(&mut self, slot_key: &str) {
        let Some((kind, path)) = self
            .slots
            .get(slot_key)
            .map(|s| (s.media_kind, s.source_path.clone()))
        else {
            return;
        };

        match kind {
            MediaKind::Video => self.update_video_slot_stream(slot_key),
            MediaKind::Image if !path.is_empty() => {
                let _ = self.load_static_image_into_slot(slot_key, &path);
            }
            _ => {}
        }
    }

    fn set_slot_paused(&mut self, slot_key: &str, paused: bool) -> bool {
        let Some(slot) = self.slots.get_mut(slot_key) else {
            return false;
        };
        if slot.paused == paused {
            return false;
        }
        slot.paused = paused;
        if slot.media_kind != MediaKind::Video {
            return true;
        }

        if paused {
            if let Some(ref engine) = slot.media_engine {
                unsafe {
                    if let Err(e) = engine.Pause() {
                        log_warn(&format!("IMFMediaEngine::Pause failed: {e}"));
                    }
                }
            }
        } else if slot.cold_paused && !slot.source_path.is_empty() {
            let path = slot.source_path.clone();
            slot.cold_paused = false;
            let _ = self.load_into_slot(slot_key, &path);
        } else if let Some(ref engine) = slot.media_engine {
            if slot.can_play {
                unsafe {
                    if let Err(e) = engine.Play() {
                        log_warn(&format!("IMFMediaEngine::Play failed: {e}"));
                    }
                }
            }
        }
        true
    }

    fn bind_slot_visuals(&self, slot_key: &str) {
        let content = self.slots.get(slot_key).and_then(|s| s.active_content());
        for t in &self.targets {
            if t.slot_key == slot_key {
                unsafe {
                    if let Some(ref c) = content {
                        let _ = t.dcomp_visual.SetContent(c);
                    } else {
                        let _ = t.dcomp_visual.SetContent(None);
                    }
                }
            }
        }
        if let Some(ref dc) = self.dcomp_device {
            let hr = unsafe { dc.Commit() };
            if let Err(ref e) = hr {
                log_warn(&format!("DCompositionDevice::Commit failed: {e}"));
            } else if content.is_some() {
                log_info(&format!(
                    "VideoEngine dcomp_commit slot='{}' ok targets={}",
                    slot_key,
                    self.targets.iter().filter(|t| t.slot_key == slot_key).count()
                ));
            }
        }
    }

    fn update_video_slot_stream(&mut self, slot_key: &str) {
        let mut target_w = 1u32;
        let mut target_h = 1u32;
        for t in &mut self.targets {
            if t.slot_key == slot_key {
                let mut client_rc = RECT::default();
                if unsafe { GetClientRect(t.host_hwnd, &mut client_rc) }.is_ok() {
                    let cw = (client_rc.right - client_rc.left).max(0) as u32;
                    let ch = (client_rc.bottom - client_rc.top).max(0) as u32;
                    if cw > 0 && ch > 0 {
                        t.width = cw;
                        t.height = ch;
                    }
                }
                target_w = target_w.max(t.width);
                target_h = target_h.max(t.height);
            }
        }

        let Some(slot) = self.slots.get_mut(slot_key) else {
            return;
        };
        let (Some(ref ex), Some(ref dc)) = (&slot.media_engine_ex, &self.dcomp_device) else {
            return;
        };

        let mut src = MFVideoNormalizedRect {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let mut dst = RECT {
            left: 0,
            top: 0,
            right: target_w as i32,
            bottom: target_h as i32,
        };

        if slot.video_width > 0 && slot.video_height > 0 {
            let va = slot.video_width as f64 / slot.video_height as f64;
            let ha = target_w as f64 / target_h as f64;
            match self.scaling {
                ScalingMode::Fill => {
                    if va > ha {
                        let visible_w = (ha / va) as f32;
                        let margin = (1.0 - visible_w) * 0.5;
                        src = MFVideoNormalizedRect {
                            left: margin,
                            top: 0.0,
                            right: 1.0 - margin,
                            bottom: 1.0,
                        };
                    } else if va < ha {
                        let visible_h = (va / ha) as f32;
                        let margin = (1.0 - visible_h) * 0.5;
                        src = MFVideoNormalizedRect {
                            left: 0.0,
                            top: margin,
                            right: 1.0,
                            bottom: 1.0 - margin,
                        };
                    }
                }
                ScalingMode::Fit => {
                    if va > ha {
                        let scaled_h = ((target_w as f64 / va).round() as i32).max(1);
                        let top = (target_h as i32 - scaled_h) / 2;
                        dst = RECT {
                            left: 0,
                            top,
                            right: target_w as i32,
                            bottom: top + scaled_h,
                        };
                    } else if va < ha {
                        let scaled_w = ((target_h as f64 * va).round() as i32).max(1);
                        let left = (target_w as i32 - scaled_w) / 2;
                        dst = RECT {
                            left,
                            top: 0,
                            right: left + scaled_w,
                            bottom: target_h as i32,
                        };
                    }
                }
            }
        }

        let border = MFARGB {
            rgbBlue: 0,
            rgbGreen: 0,
            rgbRed: 0,
            rgbAlpha: 255,
        };

        unsafe {
            if let Err(e) = ex.UpdateVideoStream(Some(&src), Some(&dst), Some(&border)) {
                log_warn(&format!("UpdateVideoStream failed: {e}"));
                return;
            }

            match ex.GetVideoSwapchainHandle() {
                Ok(handle) => {
                    let raw = handle.0 as isize;
                    if raw != 0 {
                        if raw != slot.bound_swapchain || slot.video_surface.is_none() {
                            match dc.CreateSurfaceFromHandle(handle) {
                                Ok(surface) => {
                                    slot.video_surface = Some(surface);
                                    slot.bound_swapchain = raw;
                                    log_info(&format!(
                                        "VideoEngine UpdateVideoStream slot='{}' video={}x{} dst=({},{},{},{}) swapchain_handle=0x{:X} muted={}",
                                        slot_key,
                                        slot.video_width,
                                        slot.video_height,
                                        dst.left,
                                        dst.top,
                                        dst.right,
                                        dst.bottom,
                                        raw as usize,
                                        self.muted
                                    ));
                                }
                                Err(e) => {
                                    log_warn(&format!(
                                        "DComposition CreateSurfaceFromHandle(0x{:X}) failed: {e}",
                                        raw as usize
                                    ));
                                }
                            }
                        }
                        // Always close the duplicated swapchain NT handle after binding.
                        let _ = CloseHandle(handle);
                    } else {
                        log_warn(&format!(
                            "GetVideoSwapchainHandle returned null for slot '{}'",
                            slot_key
                        ));
                    }
                }
                Err(e) => {
                    log_warn(&format!("GetVideoSwapchainHandle failed: {e}"));
                }
            }
        }

        self.bind_slot_visuals(slot_key);
    }

    fn arm_cold_pause_timer(&self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(
                    self.controller_hwnd,
                    COLD_PAUSE_TIMER_ID,
                    self.cold_pause_sec * 1000,
                    None,
                );
            }
        }
    }

    fn cancel_cold_pause_timer(&self) {
        if !self.controller_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(self.controller_hwnd, COLD_PAUSE_TIMER_ID);
            }
        }
    }

    fn select_low_power_adapter(&mut self) -> Option<IDXGIAdapter> {
        unsafe {
            let factory1: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            if let Ok(factory6) = factory1.cast::<IDXGIFactory6>() {
                if let Ok(adapter1) = factory6.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                    0,
                    DXGI_GPU_PREFERENCE_MINIMUM_POWER,
                ) {
                    if let Ok(desc) = adapter1.GetDesc1() {
                        let end = desc
                            .Description
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(desc.Description.len());
                        self.gpu_adapter = String::from_utf16_lossy(&desc.Description[..end]);
                    }
                    return adapter1.cast::<IDXGIAdapter>().ok();
                }
            }

            if let Ok(adapter1) = factory1.EnumAdapters1(0) {
                if let Ok(desc) = adapter1.GetDesc1() {
                    let end = desc
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.Description.len());
                    self.gpu_adapter = String::from_utf16_lossy(&desc.Description[..end]);
                }
                return adapter1.cast::<IDXGIAdapter>().ok();
            }
        }
        None
    }

    fn init_d3d_and_factories(&mut self) -> bool {
        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];

        let adapter = self.select_low_power_adapter();
        let driver_type = if adapter.is_some() {
            D3D_DRIVER_TYPE_UNKNOWN
        } else {
            D3D_DRIVER_TYPE_HARDWARE
        };

        log_info(&format!("VideoEngine selected GPU adapter: {}", self.gpu_adapter));

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;

        let hr = unsafe {
            D3D11CreateDevice(
                adapter.as_ref(),
                driver_type,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        };

        if hr.is_err() {
            let hr2 = unsafe {
                D3D11CreateDevice(
                    adapter.as_ref(),
                    driver_type,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
            };
            if let Err(e) = hr2 {
                log_error(&format!("D3D11CreateDevice failed: {e}"));
                return false;
            }
        }

        let Some(dev) = device else {
            return false;
        };

        if let Ok(mt) = dev.cast::<ID3D11Multithread>() {
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }

        let mut token = 0u32;
        let mut manager: Option<IMFDXGIDeviceManager> = None;
        unsafe {
            if let Err(e) = MFCreateDXGIDeviceManager(&mut token, &mut manager) {
                log_error(&format!("MFCreateDXGIDeviceManager failed: {e}"));
                return false;
            }
            if let Some(ref mgr) = manager {
                if let Err(e) = mgr.ResetDevice(&dev, token) {
                    log_error(&format!("IMFDXGIDeviceManager::ResetDevice failed: {e}"));
                    return false;
                }
            }

            let Ok(dxgi_dev) = dev.cast::<IDXGIDevice>() else {
                return false;
            };
            match DCompositionCreateDevice(&dxgi_dev) {
                Ok(dc) => self.dcomp_device = Some(dc),
                Err(e) => {
                    log_error(&format!("DCompositionCreateDevice failed: {e}"));
                    return false;
                }
            }

            self.wic_factory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            self.d2d_factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok();
        }

        self.d3d_device = Some(dev);
        self.d3d_context = context;
        self.dxgi_manager = manager;
        self.dxgi_reset_token = token;
        true
    }

    fn probe_supported_codecs(&mut self) {
        if !self.supported_codecs.is_empty() {
            return;
        }
        self.slots.insert(SHARED_SLOT_KEY.to_string(), PipelineSlot::new(1));
        if self.recreate_slot_media_engine(SHARED_SLOT_KEY) {
            if let Some(engine) = self
                .slots
                .get(SHARED_SLOT_KEY)
                .and_then(|s| s.media_engine.as_ref())
            {
                let candidates = [
                    ("avc1.640033", r#"video/mp4; codecs="avc1.640033""#),
                    ("hvc1.2.4.L150.B0", r#"video/mp4; codecs="hvc1.2.4.L150.B0""#),
                    ("av01.0.12M.10", r#"video/mp4; codecs="av01.0.12M.10""#),
                ];
                for (label, mime) in candidates {
                    let bstr = BSTR::from(mime);
                    if let Ok(answer) = unsafe { engine.CanPlayType(&bstr) } {
                        let supported = answer != MF_MEDIA_ENGINE_CANPLAY_NOT_SUPPORTED;
                        log_info(&format!("Codec probe {label}: {:?}", answer));
                        if supported {
                            self.supported_codecs.push(label.to_string());
                        }
                    }
                }
            }
            self.teardown_slot(SHARED_SLOT_KEY);
        }
        self.slots.remove(SHARED_SLOT_KEY);
    }

    fn recreate_slot_media_engine(&mut self, slot_key: &str) -> bool {
        self.teardown_slot_media_only(slot_key);
        let eff_muted = self.effective_muted();
        let Some(ref mgr) = self.dxgi_manager else {
            return false;
        };
        let Some(slot) = self.slots.get_mut(slot_key) else {
            return false;
        };

        unsafe {
            let Ok(factory) = CoCreateInstance::<_, IMFMediaEngineClassFactory>(
                &CLSID_MFMediaEngineClassFactory,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                log_error("CoCreateInstance(MediaEngineClassFactory) failed");
                return false;
            };

            let target = Arc::new(AtomicIsize::new(self.controller_hwnd.0 as isize));
            let notify = MediaNotify::new(Arc::clone(&target), slot.token);
            let notify_unk: IMFMediaEngineNotify = notify.into();

            let mut attrs = None;
            if MFCreateAttributes(&mut attrs, 4).is_err() {
                return false;
            }
            let Some(attrs) = attrs else {
                return false;
            };

            if attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify_unk).is_err()
                || attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, mgr).is_err()
                || attrs
                    .SetUINT32(
                        &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                        DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
                    )
                    .is_err()
            {
                return false;
            }

            let Ok(engine) = factory.CreateInstance(0, &attrs) else {
                return false;
            };
            let Ok(engine_ex) = engine.cast::<IMFMediaEngineEx>() else {
                return false;
            };
            if engine_ex.EnableWindowlessSwapchainMode(true).is_err() {
                return false;
            }

            let _ = engine.SetLoop(true);
            let _ = engine.SetMuted(eff_muted);
            let _ = engine.SetDefaultPlaybackRate(self.playback_rate as f64);
            let _ = engine.SetPlaybackRate(self.playback_rate as f64);

            slot.notify_target = Some(target);
            slot.notify_unk = Some(notify_unk);
            slot.media_engine = Some(engine);
            slot.media_engine_ex = Some(engine_ex);
        }

        true
    }

    fn teardown_slot(&mut self, slot_key: &str) {
        self.teardown_slot_media_only(slot_key);
        if let Some(slot) = self.slots.get_mut(slot_key) {
            slot.image_surface = None;
            slot.source_path.clear();
            slot.media_kind = MediaKind::None;
        }
    }

    fn teardown_slot_media_only(&mut self, slot_key: &str) {
        for t in &self.targets {
            if t.slot_key == slot_key {
                unsafe {
                    let _ = t.dcomp_visual.SetContent(None);
                }
            }
        }
        if let Some(ref dc) = self.dcomp_device {
            unsafe {
                let _ = dc.Commit();
                let _ = dc.WaitForCommitCompletion();
            }
        }

        if let Some(slot) = self.slots.get_mut(slot_key) {
            slot.video_surface = None;
            slot.bound_swapchain = 0;

            if let Some(ref target) = slot.notify_target {
                target.store(0, Ordering::Relaxed);
            }
            slot.notify_target = None;

            // Take once: Shutdown runs exactly once, before IMFMediaEngineEx is dropped.
            let engine = slot.media_engine.take();
            let engine_ex = slot.media_engine_ex.take();
            if let Some(ref engine) = engine {
                unsafe {
                    let _ = engine.Shutdown();
                }
            }
            drop(engine_ex);
            drop(engine);
            slot.notify_unk = None;
            slot.can_play = false;
            slot.video_width = 0;
            slot.video_height = 0;
        }

        if let Some(ref dc) = self.dcomp_device {
            unsafe {
                let _ = dc.Commit();
                let _ = dc.WaitForCommitCompletion();
            }
        }
        self.trim_d3d();
    }

    pub fn trim_working_set(&self) {
        let any_playing_video = self
            .slots
            .values()
            .any(|s| s.media_kind == MediaKind::Video && !s.paused && !s.cold_paused && !s.source_path.is_empty());
        if !any_playing_video {
            self.trim_d3d();
        }
        self.release_working_set();
    }

    fn release_working_set(&self) {
        unsafe {
            let _ = SetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                usize::MAX,
                usize::MAX,
                windows::Win32::System::Memory::SETPROCESSWORKINGSETSIZEEX_FLAGS(0),
            );
        }
    }

    fn trim_d3d(&self) {
        if let Some(ref ctx) = self.d3d_context {
            unsafe {
                ctx.ClearState();
                ctx.Flush();
            }
        }
        if let Some(ref dev) = self.d3d_device {
            if let Ok(dxgi3) = dev.cast::<IDXGIDevice3>() {
                unsafe {
                    dxgi3.Trim();
                }
            }
        }
    }
}

fn compute_image_rects(
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
    mode: ScalingMode,
) -> (D2D_RECT_F, D2D_RECT_F) {
    let sw = src_w as f32;
    let sh = src_h as f32;
    let dw = dst_w as f32;
    let dh = dst_h as f32;
    let va = sw / sh;
    let ha = dw / dh;

    let mut src = D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: sw,
        bottom: sh,
    };
    let mut dst = D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: dw,
        bottom: dh,
    };

    match mode {
        ScalingMode::Fill => {
            if va > ha {
                let visible_w = sh * ha;
                let margin = (sw - visible_w) * 0.5;
                src = D2D_RECT_F {
                    left: margin,
                    top: 0.0,
                    right: sw - margin,
                    bottom: sh,
                };
            } else if va < ha {
                let visible_h = sw / ha;
                let margin = (sh - visible_h) * 0.5;
                src = D2D_RECT_F {
                    left: 0.0,
                    top: margin,
                    right: sw,
                    bottom: sh - margin,
                };
            }
        }
        ScalingMode::Fit => {
            if va > ha {
                let scaled_h = (dw / va).max(1.0);
                let top = (dh - scaled_h) * 0.5;
                dst = D2D_RECT_F {
                    left: 0.0,
                    top,
                    right: dw,
                    bottom: top + scaled_h,
                };
            } else if va < ha {
                let scaled_w = (dh * va).max(1.0);
                let left = (dw - scaled_w) * 0.5;
                dst = D2D_RECT_F {
                    left,
                    top: 0.0,
                    right: left + scaled_w,
                    bottom: dh,
                };
            }
        }
    }

    (src, dst)
}
