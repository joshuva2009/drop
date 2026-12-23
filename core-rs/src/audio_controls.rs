use crate::logging::log_warn;
use crate::quick_tools::launch_sound_settings;
use serde::Serialize;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use windows::core::{implement, GUID, HRESULT, PCWSTR};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, AudioSessionDisconnectReason,
    AudioSessionStateActive, EDataFlow, ERole, IAudioSessionControl, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionManager2, IAudioSessionNotification,
    IAudioSessionNotification_Impl, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA,
    DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::Media::MediaFoundation::{
    MFCreateAttributes, MFEnumDeviceSources, IMFActivate,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, CLSCTX_INPROC_SERVER, STGM_READ,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_AUDIO_EVENT: u32 = WM_APP + 211;
pub const AUDIO_EVT_VOLUME: usize = 1;
pub const AUDIO_EVT_CALL: usize = 2;
pub const AUDIO_EVT_DEVICE: usize = 3;
pub const AUDIO_EVT_SESSION_CREATED: usize = 4;

// Unique event context GUID so Drop ignores its own SetMasterVolumeLevelScalar callbacks
const DROP_AUDIO_CONTEXT: GUID = GUID::from_u128(0x6D72_6F70_4175_6469_6F43_7478_3230_3236);

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    hwnd_raw: isize,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if !pnotify.is_null() {
            let ctx = unsafe { (*pnotify).guidEventContext };
            if ctx == DROP_AUDIO_CONTEXT {
                return Ok(());
            }
        }
        post_audio_evt(self.hwnd_raw, AUDIO_EVT_VOLUME);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceNotifyClient {
    hwnd_raw: isize,
    last_default_tick: Arc<AtomicU32>,
}

impl IMMNotificationClient_Impl for DeviceNotifyClient_Impl {
    fn OnDeviceStateChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _dwnewstate: DEVICE_STATE,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        _role: ERole,
        _pwstrdefaultdeviceid: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender || flow == eCapture {
            let now = unsafe { (GetTickCount64() & 0xFFFF_FFFF) as u32 };
            let prev = self.last_default_tick.swap(now, Ordering::Relaxed);
            if now.wrapping_sub(prev) > 250 {
                post_audio_evt(self.hwnd_raw, AUDIO_EVT_DEVICE);
            }
        }
        Ok(())
    }
    fn OnPropertyValueChanged(
        &self,
        _pwstrdeviceid: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

#[implement(IAudioSessionNotification)]
struct CaptureSessionNotify {
    hwnd_raw: isize,
}

impl IAudioSessionNotification_Impl for CaptureSessionNotify_Impl {
    fn OnSessionCreated(
        &self,
        _newsession: Option<&IAudioSessionControl>,
    ) -> windows::core::Result<()> {
        post_audio_evt(self.hwnd_raw, AUDIO_EVT_SESSION_CREATED);
        Ok(())
    }
}

#[implement(IAudioSessionEvents)]
struct CaptureSessionEvents {
    hwnd_raw: isize,
}

impl IAudioSessionEvents_Impl for CaptureSessionEvents_Impl {
    fn OnDisplayNameChanged(
        &self,
        _newdisplayname: &PCWSTR,
        _eventcontext: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(
        &self,
        _newiconpath: &PCWSTR,
        _eventcontext: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(
        &self,
        _newvolume: f32,
        _newmute: BOOL,
        _eventcontext: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(
        &self,
        _channelcount: u32,
        _newchannelvolumearray: *const f32,
        _changedchannel: u32,
        _eventcontext: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(
        &self,
        _newgroupingparam: *const GUID,
        _eventcontext: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnStateChanged(
        &self,
        _newstate: windows::Win32::Media::Audio::AudioSessionState,
    ) -> windows::core::Result<()> {
        post_audio_evt(self.hwnd_raw, AUDIO_EVT_CALL);
        Ok(())
    }
    fn OnSessionDisconnected(
        &self,
        _disconnectreason: AudioSessionDisconnectReason,
    ) -> windows::core::Result<()> {
        post_audio_evt(self.hwnd_raw, AUDIO_EVT_CALL);
        Ok(())
    }
}

fn post_audio_evt(hwnd_raw: isize, evt: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_AUDIO_EVENT,
                WPARAM(evt),
                LPARAM(0),
            );
        }
    }
}

pub struct AudioControls {
    controller_hwnd: HWND,
    primary_hmonitor: HMONITOR,

    enumerator: Option<IMMDeviceEnumerator>,
    device_notify: Option<IMMNotificationClient>,

    render_ep: Option<IAudioEndpointVolume>,
    render_cb: Option<IAudioEndpointVolumeCallback>,

    capture_ep: Option<IAudioEndpointVolume>,
    capture_mgr: Option<IAudioSessionManager2>,
    capture_notify: Option<IAudioSessionNotification>,
    session_watchers: Vec<(IAudioSessionControl, IAudioSessionEvents)>,

    mic_muted: bool,
    volume: f32,
    volume_muted: bool,
    call_active: bool,
    call_start_tick: u64,

    brightness_supported: bool,
    brightness_pct: u32,
}

impl AudioControls {
    pub fn new() -> Self {
        Self {
            controller_hwnd: HWND::default(),
            primary_hmonitor: HMONITOR::default(),
            enumerator: None,
            device_notify: None,
            render_ep: None,
            render_cb: None,
            capture_ep: None,
            capture_mgr: None,
            capture_notify: None,
            session_watchers: Vec::new(),
            mic_muted: false,
            volume: 0.5,
            volume_muted: false,
            call_active: false,
            call_start_tick: 0,
            brightness_supported: false,
            brightness_pct: 80,
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND, primary_hmonitor: isize) {
        self.controller_hwnd = controller_hwnd;
        self.primary_hmonitor = HMONITOR(primary_hmonitor as *mut c_void);

        unsafe {
            match CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                Ok(enum_) => {
                    let cb: IMMNotificationClient = DeviceNotifyClient {
                        hwnd_raw: controller_hwnd.0 as isize,
                        last_default_tick: Arc::new(AtomicU32::new(0)),
                    }
                    .into();
                    if enum_.RegisterEndpointNotificationCallback(&cb).is_ok() {
                        self.device_notify = Some(cb);
                    }
                    self.enumerator = Some(enum_);
                }
                Err(e) => {
                    log_warn(&format!("AudioControls: CoCreateInstance MMDeviceEnumerator failed: {e}"));
                }
            }
        }

        self.rebind_endpoints();
        self.refresh_brightness(primary_hmonitor);
    }

    pub fn shutdown(&mut self) {
        self.detach_endpoints();
        if let (Some(ref enum_), Some(ref cb)) = (&self.enumerator, &self.device_notify) {
            unsafe {
                let _ = enum_.UnregisterEndpointNotificationCallback(cb);
            }
        }
        self.device_notify = None;
        self.enumerator = None;
        self.controller_hwnd = HWND::default();
    }

    pub fn rebind_endpoints(&mut self) {
        self.detach_endpoints();
        let Some(ref enum_) = self.enumerator else {
            return;
        };
        let hwnd_raw = self.controller_hwnd.0 as isize;

        unsafe {
            if let Ok(dev) = enum_.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let cb: IAudioEndpointVolumeCallback = VolumeCallback { hwnd_raw }.into();
                    if ep.RegisterControlChangeNotify(&cb).is_ok() {
                        self.render_cb = Some(cb);
                    }
                    if let Ok(v) = ep.GetMasterVolumeLevelScalar() {
                        self.volume = v.clamp(0.0, 1.0);
                    }
                    if let Ok(m) = ep.GetMute() {
                        self.volume_muted = m.as_bool();
                    }
                    self.render_ep = Some(ep);
                }
            }

            if let Ok(dev) = enum_.GetDefaultAudioEndpoint(eCapture, eCommunications) {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Ok(m) = ep.GetMute() {
                        self.mic_muted = m.as_bool();
                    }
                    self.capture_ep = Some(ep);
                }
                if let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                    let notify: IAudioSessionNotification =
                        CaptureSessionNotify { hwnd_raw }.into();
                    if mgr.RegisterSessionNotification(&notify).is_ok() {
                        self.capture_notify = Some(notify);
                    }
                    self.capture_mgr = Some(mgr);
                }
            }
        }

        self.rescan_capture_sessions();
    }

    fn detach_endpoints(&mut self) {
        unsafe {
            for (ctrl, ev) in self.session_watchers.drain(..) {
                let _ = ctrl.UnregisterAudioSessionNotification(&ev);
            }
            if let (Some(ref mgr), Some(ref notify)) = (&self.capture_mgr, &self.capture_notify) {
                let _ = mgr.UnregisterSessionNotification(notify);
            }
            if let (Some(ref ep), Some(ref cb)) = (&self.render_ep, &self.render_cb) {
                let _ = ep.UnregisterControlChangeNotify(cb);
            }
        }
        self.capture_notify = None;
        self.capture_mgr = None;
        self.capture_ep = None;
        self.render_cb = None;
        self.render_ep = None;
    }

    pub fn rescan_capture_sessions(&mut self) -> bool {
        unsafe {
            for (ctrl, ev) in self.session_watchers.drain(..) {
                let _ = ctrl.UnregisterAudioSessionNotification(&ev);
            }
        }

        let mut any_active = false;
        let hwnd_raw = self.controller_hwnd.0 as isize;
        if let Some(ref mgr) = self.capture_mgr {
            unsafe {
                if let Ok(enum_sessions) = mgr.GetSessionEnumerator() {
                    let count = enum_sessions.GetCount().unwrap_or(0);
                    for i in 0..count {
                        if let Ok(ctrl) = enum_sessions.GetSession(i) {
                            let ev: IAudioSessionEvents =
                                CaptureSessionEvents { hwnd_raw }.into();
                            if ctrl.RegisterAudioSessionNotification(&ev).is_ok() {
                                self.session_watchers.push((ctrl.clone(), ev));
                            }
                            if let Ok(st) = ctrl.GetState() {
                                if st == AudioSessionStateActive {
                                    any_active = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        let changed = self.call_active != any_active;
        if any_active && !self.call_active {
            self.call_start_tick = unsafe { GetTickCount64() };
        } else if !any_active {
            self.call_start_tick = 0;
        }
        self.call_active = any_active;
        changed
    }

    pub fn evaluate_capture_state_only(&mut self) -> bool {
        let mut any_active = false;
        for (ctrl, _) in &self.session_watchers {
            if let Ok(st) = unsafe { ctrl.GetState() } {
                if st == AudioSessionStateActive {
                    any_active = true;
                    break;
                }
            }
        }
        let changed = self.call_active != any_active;
        if any_active && !self.call_active {
            self.call_start_tick = unsafe { GetTickCount64() };
        } else if !any_active {
            self.call_start_tick = 0;
        }
        self.call_active = any_active;
        changed
    }

    pub fn sync_render_state(&mut self) {
        if let Some(ref ep) = self.render_ep {
            unsafe {
                if let Ok(v) = ep.GetMasterVolumeLevelScalar() {
                    self.volume = v.clamp(0.0, 1.0);
                }
                if let Ok(m) = ep.GetMute() {
                    self.volume_muted = m.as_bool();
                }
            }
        }
        if let Some(ref ep) = self.capture_ep {
            unsafe {
                if let Ok(m) = ep.GetMute() {
                    self.mic_muted = m.as_bool();
                }
            }
        }
    }

    pub fn toggle_mic_mute(&mut self, explicit: Option<bool>) -> bool {
        let target = explicit.unwrap_or(!self.mic_muted);
        if let Some(ref ep) = self.capture_ep {
            unsafe {
                if ep.SetMute(target, &DROP_AUDIO_CONTEXT).is_ok() {
                    self.mic_muted = target;
                    return true;
                }
            }
        }
        self.mic_muted = target;
        false
    }

    pub fn set_master_volume(&mut self, vol: f32) -> bool {
        let clamped = vol.clamp(0.0, 1.0);
        self.volume = clamped;
        if let Some(ref ep) = self.render_ep {
            unsafe {
                return ep
                    .SetMasterVolumeLevelScalar(clamped, &DROP_AUDIO_CONTEXT)
                    .is_ok();
            }
        }
        false
    }

    pub fn set_master_mute(&mut self, muted: bool) -> bool {
        self.volume_muted = muted;
        if let Some(ref ep) = self.render_ep {
            unsafe {
                return ep.SetMute(muted, &DROP_AUDIO_CONTEXT).is_ok();
            }
        }
        false
    }

    pub fn refresh_brightness(&mut self, hmonitor_raw: isize) {
        if hmonitor_raw != 0 {
            self.primary_hmonitor = HMONITOR(hmonitor_raw as *mut c_void);
        }
        let hm = self.primary_hmonitor;
        if hm.0.is_null() {
            self.brightness_supported = false;
            return;
        }
        unsafe {
            let mut count: u32 = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut count).is_err() || count == 0 {
                self.brightness_supported = false;
                return;
            }
            let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hm, &mut mons).is_err() {
                self.brightness_supported = false;
                return;
            }
            let mut min_b = 0u32;
            let mut cur_b = 0u32;
            let mut max_b = 0u32;
            if GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
                != 0
                && max_b > min_b
            {
                self.brightness_supported = true;
                self.brightness_pct = (((cur_b - min_b) * 100) / (max_b - min_b)).min(100);
            } else {
                self.brightness_supported = false;
            }
            let _ = DestroyPhysicalMonitors(&mons);
        }
    }

    pub fn set_brightness(&mut self, level_pct: u32) -> bool {
        let clamped = level_pct.min(100);
        self.brightness_pct = clamped;
        let hm = self.primary_hmonitor;
        if hm.0.is_null() {
            return false;
        }
        unsafe {
            let mut count: u32 = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut count).is_err() || count == 0 {
                self.brightness_supported = false;
                return false;
            }
            let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hm, &mut mons).is_err() {
                self.brightness_supported = false;
                return false;
            }
            let mut min_b = 0u32;
            let mut cur_b = 0u32;
            let mut max_b = 0u32;
            let mut ok = false;
            if GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
                != 0
                && max_b > min_b
            {
                let target = min_b + ((max_b - min_b) * clamped) / 100;
                ok = SetMonitorBrightness(mons[0].hPhysicalMonitor, target) != 0;
                self.brightness_supported = ok;
            }
            let _ = DestroyPhysicalMonitors(&mons);
            ok
        }
    }

    pub fn mic_muted(&self) -> bool {
        self.mic_muted
    }
    pub fn volume(&self) -> f32 {
        self.volume
    }
    pub fn volume_muted(&self) -> bool {
        self.volume_muted
    }
    pub fn call_active(&self) -> bool {
        self.call_active
    }
    pub fn call_seconds(&self) -> u64 {
        if !self.call_active || self.call_start_tick == 0 {
            return 0;
        }
        let now = unsafe { GetTickCount64() };
        now.saturating_sub(self.call_start_tick) / 1000
    }
pub fn brightness_pct(&self) -> u32 {
        self.brightness_pct
    }
    pub fn brightness_supported(&self) -> bool {
        self.brightness_supported
    }

    pub fn list_audio_devices(&self) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>) {
        let Some(ref enum_) = self.enumerator else {
            return (Vec::new(), Vec::new());
        };
        let render = enumerate_flow_devices(enum_, eRender, "render");
        let capture = enumerate_flow_devices(enum_, eCapture, "capture");
        (render, capture)
    }

    pub fn set_default_audio_device(&mut self, device_id: &str) -> bool {
        let ok = set_default_endpoint_via_policy_config(device_id);
        if ok {
            self.rebind_endpoints();
        } else {
            launch_sound_settings();
        }
        ok
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub flow: String,
    pub is_default: bool,
}

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

fn enumerate_flow_devices(
    enum_: &IMMDeviceEnumerator,
    flow: EDataFlow,
    flow_label: &str,
) -> Vec<AudioDeviceInfo> {
    let mut out = Vec::new();
    unsafe {
        let default_id = enum_
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| {
                d.GetId().ok().map(|pw| {
                    let s = pw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pw.0 as *const c_void));
                    s
                })
            })
            .unwrap_or_default();

        let Ok(col) = enum_.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let count = col.GetCount().unwrap_or(0);
        for i in 0..count.min(16) {
            let Ok(dev) = col.Item(i) else {
                continue;
            };
            let Ok(pw) = dev.GetId() else {
                continue;
            };
            let id = pw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pw.0 as *const c_void));

            let mut name = format!("Audio Device {}", i + 1);
            if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                if let Ok(mut pv) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) {
                    let s = pv.to_string();
                    if !s.is_empty() {
                        name = s;
                    }
                    let _ = PropVariantClear(&mut pv);
                }
            }

            out.push(AudioDeviceInfo {
                is_default: !default_id.is_empty() && id.eq_ignore_ascii_case(&default_id),
                id,
                name,
                flow: flow_label.to_string(),
            });
        }
    }
    out
}

const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

fn set_default_endpoint_via_policy_config(device_id: &str) -> bool {
    let w_id: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        #[link(name = "ole32")]
        extern "system" {
            fn CoCreateInstance(
                rclsid: *const GUID,
                punkouter: *mut c_void,
                dwclscontext: u32,
                riid: *const GUID,
                ppv: *mut *mut c_void,
            ) -> HRESULT;
        }
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_POLICY_CONFIG_CLIENT,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER.0,
            &IID_IPOLICY_CONFIG,
            &mut raw,
        );
        if hr.is_err() || raw.is_null() {
            return false;
        }

        // IPolicyConfig vtable: [QueryInterface, AddRef, Release, 10x methods, SetDefaultEndpoint (13)]
        let vtbl = *(raw as *const *const *const c_void);
        let set_default_fn: extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT =
            std::mem::transmute(*vtbl.add(13));
        let release_fn: extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtbl.add(2));

        let ok_console = set_default_fn(raw, PCWSTR(w_id.as_ptr()), eConsole).is_ok();
        let _ = set_default_fn(raw, PCWSTR(w_id.as_ptr()), eMultimedia);
        let _ = set_default_fn(raw, PCWSTR(w_id.as_ptr()), eCommunications);
        let _ = release_fn(raw);
        ok_console
    }
}

pub fn play_test_chime() {
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBeep(u_type: u32) -> i32;
        }
        let _ = MessageBeep(0);
    }
}

pub fn has_camera_device() -> bool {
    unsafe {
        let mut attrs_opt = None;
        if MFCreateAttributes(&mut attrs_opt, 1).is_err() {
            return false;
        }
        let Some(attrs) = attrs_opt else {
            return false;
        };
        if attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .is_err()
        {
            return false;
        }
        let mut raw_ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count: u32 = 0;
        let res = MFEnumDeviceSources(&attrs, &mut raw_ptr, &mut count);
        if !raw_ptr.is_null() {
            let slice = std::slice::from_raw_parts_mut(raw_ptr, count as usize);
            for slot in slice.iter_mut() {
                drop(slot.take());
            }
            CoTaskMemFree(Some(raw_ptr as *const c_void));
        }
        res.is_ok() && count > 0
    }
}
