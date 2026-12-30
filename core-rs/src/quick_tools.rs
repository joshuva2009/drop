use crate::logging::log_warn;
use std::ffi::c_void;
use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GAA_FLAG_SKIP_UNICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY, REG_DWORD, REG_OPTION_NON_VOLATILE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetSystemMetrics,
    GetWindowLongPtrW, LoadCursorW, PostMessageW, RegisterClassExW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongPtrW, UnregisterClassW, CREATESTRUCTW,
    GWLP_USERDATA, IDC_CROSS, LWA_ALPHA, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOWNORMAL, WM_APP, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_NCCREATE, WM_RBUTTONDOWN, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

pub const WM_EYEDROPPER_RESULT: u32 = WM_APP + 212;
const EYEDROPPER_CLASS: PCWSTR = w!("DropEyedropperOverlay");

pub fn launch_screen_snip() {
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), w!("ms-screenclip:"), None, None, SW_SHOWNORMAL);
    }
}

pub fn launch_night_light_settings() {
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:nightlight"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn launch_wifi_settings() {
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:network-wifi"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn launch_bluetooth_settings() {
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:bluetooth"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn launch_sound_settings() {
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:sound"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

const NIGHT_LIGHT_SUBKEY: windows::core::PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
);

pub fn is_night_light_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, NIGHT_LIGHT_SUBKEY, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut size = 0u32;
        let ok = RegQueryValueExW(hkey, w!("Data"), None, None, None, Some(&mut size))
            .is_ok()
            && size > 20
            && size < 512;
        if !ok {
            let _ = RegCloseKey(hkey);
            return false;
        }
        let mut buf = vec![0u8; size as usize];
        let res = RegQueryValueExW(
            hkey,
            w!("Data"),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if res.is_err() || buf.len() <= 18 {
            return false;
        }
        buf[18] == 0x15
    }
}

/// Toggles Windows 10/11 Night Light via CloudStore registry state; returns `Some(new_state)`
/// or `None` if the Night Light key hasn't been initialized yet.
pub fn toggle_night_light() -> Option<bool> {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            NIGHT_LIGHT_SUBKEY,
            0,
            KEY_READ | KEY_WRITE,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let mut size = 0u32;
        if RegQueryValueExW(hkey, w!("Data"), None, None, None, Some(&mut size)).is_err()
            || size < 26
            || size > 512
        {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if RegQueryValueExW(
            hkey,
            w!("Data"),
            None,
            None,
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
        .is_err()
        {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let currently_on = data.len() > 18 && data[18] == 0x15;
        let mut next: Vec<u8> = if currently_on {
            let mut v = Vec::with_capacity(data.len().saturating_sub(2));
            v.extend_from_slice(&data[..23.min(data.len())]);
            if data.len() > 25 {
                v.extend_from_slice(&data[25..]);
            }
            if v.len() > 18 {
                v[18] = 0x13;
            }
            v
        } else {
            let mut v = Vec::with_capacity(data.len() + 2);
            let split = 23.min(data.len());
            v.extend_from_slice(&data[..split]);
            v.push(0x10);
            v.push(0x00);
            v.extend_from_slice(&data[split..]);
            if v.len() > 18 {
                v[18] = 0x15;
            }
            v
        };
        for b in next.iter_mut().take(15).skip(10) {
            if *b != 0xFF {
                *b = b.wrapping_add(1);
                break;
            }
        }
        let set_res = RegSetValueExW(hkey, w!("Data"), 0, REG_BINARY, Some(&next));
        let _ = RegCloseKey(hkey);
        if set_res.is_ok() {
            Some(!currently_on)
        } else {
            None
        }
    }
}

struct ComMtaGuard(bool);
impl ComMtaGuard {
    fn enter() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}
impl Drop for ComMtaGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[link(name = "wlanapi")]
extern "system" {
    fn WlanOpenHandle(
        dw_client_version: u32,
        p_reserved: *const std::ffi::c_void,
        pdw_negotiated_version: *mut u32,
        ph_client_handle: *mut isize,
    ) -> u32;
    fn WlanCloseHandle(h_client_handle: isize, p_reserved: *const std::ffi::c_void) -> u32;
    fn WlanEnumInterfaces(
        h_client_handle: isize,
        p_reserved: *const std::ffi::c_void,
        pp_interface_list: *mut *mut WlanInterfaceInfoList,
    ) -> u32;
    fn WlanQueryInterface(
        h_client_handle: isize,
        p_interface_guid: *const GUID,
        op_code: u32,
        p_reserved: *const std::ffi::c_void,
        pdw_data_size: *mut u32,
        pp_data: *mut *mut std::ffi::c_void,
        p_wlan_opcode_value_type: *mut u32,
    ) -> u32;
    fn WlanSetInterface(
        h_client_handle: isize,
        p_interface_guid: *const GUID,
        op_code: u32,
        dw_data_size: u32,
        p_data: *const std::ffi::c_void,
        p_reserved: *const std::ffi::c_void,
    ) -> u32;
    fn WlanFreeMemory(p_memory: *mut std::ffi::c_void);
}

#[repr(C)]
struct WlanInterfaceInfo {
    interface_guid: GUID,
    str_interface_description: [u16; 256],
    is_state: u32,
}

#[repr(C)]
struct WlanInterfaceInfoList {
    dw_number_of_items: u32,
    dw_index: u32,
    interface_info: [WlanInterfaceInfo; 1],
}

#[repr(C)]
struct WlanRadioState {
    dw_number_of_phys: u32,
    phy_radio_state: [Dot11PhyRadioState; 64],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Dot11PhyRadioState {
    dw_phy_index: u32,
    dot11_software_radio_state: u32, // 1 = on, 2 = off
    dot11_hardware_radio_state: u32,
}

const WLAN_INTF_OPCODE_RADIO_STATE: u32 = 7;
const WLAN_CONNECTION_MODE_PROFILE: u32 = 0;

#[derive(Debug, Clone)]
pub struct WifiNetworkEntry {
    pub ssid: String,
    pub profile_name: String,
    pub connected: bool,
    pub signal_pct: u32,
    pub secured: bool,
}

#[derive(Debug, Clone)]
pub struct BtDeviceEntry {
    pub name: String,
    pub address: u64,
    pub connected: bool,
}

#[repr(C)]
struct Dot11Ssid {
    u_ssid_length: u32,
    uc_ssid: [u8; 32],
}

#[repr(C)]
struct WlanAvailableNetwork {
    str_profile_name: [u16; 256],
    dot11_ssid: Dot11Ssid,
    dot11_bss_type: u32,
    u_number_of_bssids: u32,
    b_network_connectable: i32,
    wlan_not_connectable_reason: u32,
    u_number_of_phy_types: u32,
    dot11_phy_types: [u32; 8],
    b_more_phy_types: i32,
    wlan_signal_quality: u32,
    b_security_enabled: i32,
    dot11_default_auth_algorithm: u32,
    dot11_default_cipher_algorithm: u32,
    dw_flags: u32,
    dw_reserved: u32,
}

#[repr(C)]
struct WlanAvailableNetworkList {
    dw_number_of_items: u32,
    dw_index: u32,
    network: [WlanAvailableNetwork; 1],
}

#[repr(C)]
struct WlanConnectionParameters {
    wlan_connection_mode: u32,
    str_profile: *const u16,
    p_dot11_ssid: *const Dot11Ssid,
    p_desired_bssid_list: *const std::ffi::c_void,
    dot11_bss_type: u32,
    dw_flags: u32,
}

#[link(name = "wlanapi")]
extern "system" {
    fn WlanGetAvailableNetworkList(
        h_client_handle: isize,
        p_interface_guid: *const GUID,
        dw_flags: u32,
        p_reserved: *const std::ffi::c_void,
        pp_available_network_list: *mut *mut WlanAvailableNetworkList,
    ) -> u32;
    fn WlanConnect(
        h_client_handle: isize,
        p_interface_guid: *const GUID,
        p_connection_parameters: *const WlanConnectionParameters,
        p_reserved: *const std::ffi::c_void,
    ) -> u32;
    fn WlanDisconnect(
        h_client_handle: isize,
        p_interface_guid: *const GUID,
        p_reserved: *const std::ffi::c_void,
    ) -> u32;
}

#[repr(C)]
struct BluetoothDeviceSearchParams {
    dw_size: u32,
    f_return_authenticated: i32,
    f_return_remembered: i32,
    f_return_unknown: i32,
    f_return_connected: i32,
    f_issue_inquiry: i32,
    c_timeout_multiplier: u8,
    h_radio: isize,
}

#[repr(C)]
struct SystemTimeRaw {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[repr(C)]
struct BluetoothDeviceInfo {
    dw_size: u32,
    address: u64,
    ul_class_of_device: u32,
    f_connected: i32,
    f_remembered: i32,
    f_authenticated: i32,
    st_last_seen: SystemTimeRaw,
    st_last_used: SystemTimeRaw,
    sz_name: [u16; 248],
}

#[link(name = "bthprops")]
extern "system" {
    fn BluetoothFindFirstDevice(
        pbtsp: *const BluetoothDeviceSearchParams,
        pbtdi: *mut BluetoothDeviceInfo,
    ) -> isize;
    fn BluetoothFindNextDevice(h_find: isize, pbtdi: *mut BluetoothDeviceInfo) -> i32;
    fn BluetoothFindDeviceClose(h_find: isize) -> i32;
    fn BluetoothSetServiceState(
        h_radio: isize,
        pbtdi: *const BluetoothDeviceInfo,
        p_guid_service: *const GUID,
        dw_service_flags: u32,
    ) -> u32;
}

const BLUETOOTH_SERVICE_DISABLE: u32 = 0x00;
const BLUETOOTH_SERVICE_ENABLE: u32 = 0x01;
const GUID_AUDIO_SINK: GUID = GUID::from_u128(0x0000110b_0000_1000_8000_00805f9b34fb);
const GUID_HANDSFREE: GUID = GUID::from_u128(0x0000111e_0000_1000_8000_00805f9b34fb);

pub fn list_wifi_networks() -> Vec<WifiNetworkEntry> {
    let mut out = Vec::new();
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = 0isize;
        if WlanOpenHandle(2, std::ptr::null(), &mut neg_ver, &mut handle) != 0 || handle == 0 {
            return out;
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        if WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dw_number_of_items as usize;
            let infos = std::slice::from_raw_parts((*list_ptr).interface_info.as_ptr(), count);
            if let Some(first) = infos.first() {
                let mut net_ptr: *mut WlanAvailableNetworkList = std::ptr::null_mut();
                if WlanGetAvailableNetworkList(handle, &first.interface_guid, 0, std::ptr::null(), &mut net_ptr) == 0
                    && !net_ptr.is_null()
                {
                    let n_count = (*net_ptr).dw_number_of_items as usize;
                    let nets = std::slice::from_raw_parts((*net_ptr).network.as_ptr(), n_count);
                    let mut seen = std::collections::HashSet::new();
                    for n in nets {
                        let len = (n.dot11_ssid.u_ssid_length as usize).min(32);
                        let ssid = String::from_utf8_lossy(&n.dot11_ssid.uc_ssid[..len]).trim().to_string();
                        if ssid.is_empty() || !seen.insert(ssid.clone()) {
                            continue;
                        }
                        let plen = n.str_profile_name.iter().position(|&c| c == 0).unwrap_or(256);
                        let profile_name = String::from_utf16_lossy(&n.str_profile_name[..plen]);
                        out.push(WifiNetworkEntry {
                            ssid,
                            profile_name,
                            connected: (n.dw_flags & 1) != 0,
                            signal_pct: n.wlan_signal_quality,
                            secured: n.b_security_enabled != 0,
                        });
                    }
                    WlanFreeMemory(net_ptr as *mut std::ffi::c_void);
                }
            }
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
        }
        WlanCloseHandle(handle, std::ptr::null());
    }
    out.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| (!b.profile_name.is_empty()).cmp(&(!a.profile_name.is_empty())))
            .then_with(|| b.signal_pct.cmp(&a.signal_pct))
    });
    out.truncate(6);
    out
}

pub fn connect_wifi_profile(profile_name: &str) -> bool {
    if profile_name.trim().is_empty() {
        return false;
    }
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = 0isize;
        if WlanOpenHandle(2, std::ptr::null(), &mut neg_ver, &mut handle) != 0 || handle == 0 {
            return false;
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let mut ok = false;
        if WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dw_number_of_items as usize;
            let infos = std::slice::from_raw_parts((*list_ptr).interface_info.as_ptr(), count);
            if let Some(first) = infos.first() {
                let wide: Vec<u16> = profile_name.encode_utf16().chain(std::iter::once(0)).collect();
                let params = WlanConnectionParameters {
                    wlan_connection_mode: WLAN_CONNECTION_MODE_PROFILE,
                    str_profile: wide.as_ptr(),
                    p_dot11_ssid: std::ptr::null(),
                    p_desired_bssid_list: std::ptr::null(),
                    dot11_bss_type: 1, // dot11_BSS_type_infrastructure
                    dw_flags: 0,
                };
                ok = WlanConnect(handle, &first.interface_guid, &params, std::ptr::null()) == 0;
            }
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
        }
        WlanCloseHandle(handle, std::ptr::null());
        ok
    }
}

pub fn disconnect_wifi() -> bool {
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = 0isize;
        if WlanOpenHandle(2, std::ptr::null(), &mut neg_ver, &mut handle) != 0 || handle == 0 {
            return false;
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let mut ok = false;
        if WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dw_number_of_items as usize;
            let infos = std::slice::from_raw_parts((*list_ptr).interface_info.as_ptr(), count);
            if let Some(first) = infos.first() {
                ok = WlanDisconnect(handle, &first.interface_guid, std::ptr::null()) == 0;
            }
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
        }
        WlanCloseHandle(handle, std::ptr::null());
        ok
    }
}

pub fn list_bluetooth_devices() -> Vec<BtDeviceEntry> {
    let mut out = Vec::new();
    unsafe {
        let params = BluetoothDeviceSearchParams {
            dw_size: std::mem::size_of::<BluetoothDeviceSearchParams>() as u32,
            f_return_authenticated: 1,
            f_return_remembered: 1,
            f_return_unknown: 0,
            f_return_connected: 1,
            f_issue_inquiry: 0,
            c_timeout_multiplier: 1,
            h_radio: 0,
        };
        let mut info: BluetoothDeviceInfo = std::mem::zeroed();
        info.dw_size = std::mem::size_of::<BluetoothDeviceInfo>() as u32;
        let h_find = BluetoothFindFirstDevice(&params, &mut info);
        if h_find != 0 && h_find != -1 {
            loop {
                let nlen = info.sz_name.iter().position(|&c| c == 0).unwrap_or(248);
                let name = String::from_utf16_lossy(&info.sz_name[..nlen]).trim().to_string();
                if !name.is_empty() {
                    out.push(BtDeviceEntry {
                        name,
                        address: info.address,
                        connected: info.f_connected != 0,
                    });
                }
                if BluetoothFindNextDevice(h_find, &mut info) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(h_find);
        }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    out.truncate(6);
    out
}

pub fn toggle_bluetooth_device_audio(address: u64, currently_connected: bool) -> bool {
    unsafe {
        let mut info: BluetoothDeviceInfo = std::mem::zeroed();
        info.dw_size = std::mem::size_of::<BluetoothDeviceInfo>() as u32;
        info.address = address;
        let flag = if currently_connected {
            BLUETOOTH_SERVICE_DISABLE
        } else {
            BLUETOOTH_SERVICE_ENABLE
        };
        let r1 = BluetoothSetServiceState(0, &info, &GUID_AUDIO_SINK, flag);
        let r2 = BluetoothSetServiceState(0, &info, &GUID_HANDSFREE, flag);
        r1 == 0 || r2 == 0
    }
}

fn query_wifi_wlanapi() -> Option<bool> {
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = 0isize;
        if WlanOpenHandle(2, std::ptr::null(), &mut neg_ver, &mut handle) != 0 || handle == 0 {
            return None;
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let rc = WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr);
        let mut res = None;
        if rc == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dw_number_of_items as usize;
            let infos = std::slice::from_raw_parts((*list_ptr).interface_info.as_ptr(), count);
            if let Some(first) = infos.first() {
                let mut data_sz = 0u32;
                let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
                let mut val_type = 0u32;
                if WlanQueryInterface(
                    handle,
                    &first.interface_guid,
                    WLAN_INTF_OPCODE_RADIO_STATE,
                    std::ptr::null(),
                    &mut data_sz,
                    &mut data_ptr,
                    &mut val_type,
                ) == 0
                    && !data_ptr.is_null()
                {
                    let rs = &*(data_ptr as *const WlanRadioState);
                    if rs.dw_number_of_phys > 0 {
                        let sw_on = rs.phy_radio_state[0].dot11_software_radio_state == 1;
                        let hw_on = rs.phy_radio_state[0].dot11_hardware_radio_state == 1;
                        res = Some(sw_on && hw_on);
                    }
                    WlanFreeMemory(data_ptr);
                }
            }
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
        }
        WlanCloseHandle(handle, std::ptr::null());
        res
    }
}

fn toggle_wifi_wlanapi() -> Result<bool, String> {
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = 0isize;
        let rc_open = WlanOpenHandle(2, std::ptr::null(), &mut neg_ver, &mut handle);
        if rc_open != 0 || handle == 0 {
            return Err(format!("WlanOpenHandle failed: {rc_open}"));
        }
        let mut list_ptr: *mut WlanInterfaceInfoList = std::ptr::null_mut();
        let rc_enum = WlanEnumInterfaces(handle, std::ptr::null(), &mut list_ptr);
        if rc_enum != 0 || list_ptr.is_null() {
            WlanCloseHandle(handle, std::ptr::null());
            return Err(format!("WlanEnumInterfaces failed: {rc_enum}"));
        }
        let count = (*list_ptr).dw_number_of_items as usize;
        if count == 0 {
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
            WlanCloseHandle(handle, std::ptr::null());
            return Err("No Wi-Fi interface found".to_string());
        }
        let infos = std::slice::from_raw_parts((*list_ptr).interface_info.as_ptr(), count);
        let guid = infos[0].interface_guid;
        let mut data_sz = 0u32;
        let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut val_type = 0u32;
        let rc_q = WlanQueryInterface(
            handle,
            &guid,
            WLAN_INTF_OPCODE_RADIO_STATE,
            std::ptr::null(),
            &mut data_sz,
            &mut data_ptr,
            &mut val_type,
        );
        if rc_q != 0 || data_ptr.is_null() {
            WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
            WlanCloseHandle(handle, std::ptr::null());
            return Err(format!("WlanQueryInterface failed: {rc_q}"));
        }
        let rs = &*(data_ptr as *const WlanRadioState);
        let cur_on = rs.dw_number_of_phys > 0 && rs.phy_radio_state[0].dot11_software_radio_state == 1;
        let next_state = if cur_on { 2u32 } else { 1u32 };
        let phys = rs.dw_number_of_phys.min(64);
        let mut new_phy = Dot11PhyRadioState {
            dw_phy_index: 0,
            dot11_software_radio_state: next_state,
            dot11_hardware_radio_state: 1,
        };
        let mut last_rc = 0u32;
        for idx in 0..phys {
            new_phy.dw_phy_index = idx;
            last_rc = WlanSetInterface(
                handle,
                &guid,
                WLAN_INTF_OPCODE_RADIO_STATE,
                std::mem::size_of::<Dot11PhyRadioState>() as u32,
                &new_phy as *const Dot11PhyRadioState as *const std::ffi::c_void,
                std::ptr::null(),
            );
        }
        WlanFreeMemory(data_ptr);
        WlanFreeMemory(list_ptr as *mut std::ffi::c_void);
        WlanCloseHandle(handle, std::ptr::null());
        if last_rc == 0 {
            Ok(!cur_on)
        } else {
            Err(format!("WlanSetInterface failed: {last_rc}"))
        }
    }
}

pub fn query_radios_state() -> (Option<bool>, Option<bool>) {
    let _com = ComMtaGuard::enter();
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let mut wifi = query_wifi_wlanapi();
    let mut bt = None;
    if let Ok(op) = Radio::GetRadiosAsync() {
        if let Ok(list) = op.get() {
            for r in list {
                if let Ok(kind) = r.Kind() {
                    let is_on = r.State().map(|s| s == RadioState::On).unwrap_or(false);
                    if kind == RadioKind::WiFi && wifi.is_none() {
                        wifi = Some(is_on);
                    } else if kind == RadioKind::Bluetooth {
                        bt = Some(is_on);
                    }
                }
            }
        }
    }
    (wifi, bt)
}

pub fn toggle_radio_kind(is_wifi: bool) -> Result<bool, String> {
    if is_wifi {
        if let Ok(next) = toggle_wifi_wlanapi() {
            return Ok(next);
        }
    }
    let _com = ComMtaGuard::enter();
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
    let _ = Radio::RequestAccessAsync().and_then(|op| op.get());
    let target_kind = if is_wifi {
        RadioKind::WiFi
    } else {
        RadioKind::Bluetooth
    };
    let list = Radio::GetRadiosAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    for r in list {
        if r.Kind().ok() == Some(target_kind) {
            let cur = r.State().unwrap_or(RadioState::Off) == RadioState::On;
            let next = if cur { RadioState::Off } else { RadioState::On };
            let status = r
                .SetStateAsync(next)
                .map_err(|e| e.to_string())?
                .get()
                .map_err(|e| e.to_string())?;
            if status == RadioAccessStatus::Allowed {
                return Ok(!cur);
            }
            return Err(format!("Radio switch returned {:?}", status));
        }
    }
    Err(if is_wifi {
        "No Wi-Fi adapter found".to_string()
    } else {
        "No Bluetooth adapter found".to_string()
    })
}

#[link(name = "powrprof")]
extern "system" {
    fn PowerGetActiveScheme(user_root_power_key: isize, active_policy_guid: *mut *mut GUID) -> u32;
    fn PowerSetActiveScheme(user_root_power_key: isize, scheme_guid: *const GUID) -> u32;
}

const GUID_POWER_SAVER: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);
const GUID_BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
const GUID_HIGH_PERF: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);

pub fn get_power_mode() -> &'static str {
    let mut ptr: *mut GUID = std::ptr::null_mut();
    let status = unsafe { PowerGetActiveScheme(0, &mut ptr) };
    if status != 0 || ptr.is_null() {
        return "balanced";
    }
    let active = unsafe { *ptr };
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn LocalFree(hmem: *mut c_void) -> *mut c_void;
        }
        let _ = LocalFree(ptr as *mut c_void);
    }
    if active == GUID_POWER_SAVER {
        "battery"
    } else if active == GUID_HIGH_PERF {
        "performance"
    } else {
        "balanced"
    }
}

pub fn set_power_mode(mode: &str) -> Result<&'static str, String> {
    let (canonical, guid) = match mode.to_ascii_lowercase().as_str() {
        "battery" | "power_saver" | "saver" => ("battery", &GUID_POWER_SAVER),
        "performance" | "high" | "high_performance" => ("performance", &GUID_HIGH_PERF),
        _ => ("balanced", &GUID_BALANCED),
    };
    let status = unsafe { PowerSetActiveScheme(0, guid as *const GUID) };
    if status == 0 {
        Ok(canonical)
    } else {
        Err(format!("PowerSetActiveScheme failed with Win32 code {status}"))
    }
}

/// Returns `(has_battery, battery_pct, ac_online)` via GetSystemPowerStatus.
pub fn get_battery_summary() -> (bool, u32, bool) {
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_err() {
        return (false, 100, true);
    }
    let has_bat = (st.BatteryFlag & 128) == 0 && st.BatteryLifePercent != 255;
    let pct = if st.BatteryLifePercent <= 100 {
        st.BatteryLifePercent as u32
    } else {
        100
    };
    let ac = st.ACLineStatus == 1;
    (has_bat, pct, ac)
}

/// Lightweight check for an active Wi-Fi interface (IF_TYPE_IEEE80211 = 71).
pub fn is_wifi_connected() -> bool {
    let flags = GAA_FLAG_SKIP_UNICAST
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buf = vec![0u8; size as usize];
    let ret = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut size,
        )
    };
    if ret != 0 {
        return false;
    }
    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        let a = unsafe { &*cur };
        if a.IfType == 71 && a.OperStatus == IfOperStatusUp {
            return true;
        }
        cur = a.Next;
    }
    false
}

pub fn set_windows_toast_dnd(dnd_enabled: bool) {
    let val: u32 = if dnd_enabled { 0 } else { 1 };
    unsafe {
        let mut hkey = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        );
        if status.is_ok() {
            let bytes = val.to_le_bytes();
            let _ = RegSetValueExW(
                hkey,
                w!("NOC_GLOBAL_SETTING_TOASTS_ENABLED"),
                0,
                REG_DWORD,
                Some(&bytes),
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

pub struct Eyedropper {
    instance: HINSTANCE,
    controller_hwnd: HWND,
    overlay_hwnd: HWND,
    class_registered: bool,
}

#[allow(dead_code)]
impl Eyedropper {
    pub fn new() -> Self {
        Self {
            instance: HINSTANCE::default(),
            controller_hwnd: HWND::default(),
            overlay_hwnd: HWND::default(),
            class_registered: false,
        }
    }

    pub fn initialize(&mut self, instance: HINSTANCE, controller_hwnd: HWND) {
        self.instance = instance;
        self.controller_hwnd = controller_hwnd;
    }

    pub fn start(&mut self) {
        if !self.overlay_hwnd.0.is_null() {
            return;
        }
        if !self.class_registered {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(Self::wnd_proc),
                hInstance: self.instance,
                hCursor: unsafe { LoadCursorW(None, IDC_CROSS).unwrap_or_default() },
                lpszClassName: EYEDROPPER_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&wc) } == 0 {
                log_warn("Eyedropper RegisterClassExW failed");
                return;
            }
            self.class_registered = true;
        }

        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1);
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1);

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                EYEDROPPER_CLASS,
                w!("DropEyedropper"),
                WS_POPUP | WS_VISIBLE,
                vx,
                vy,
                vw,
                vh,
                None,
                None,
                self.instance,
                Some(self.controller_hwnd.0 as *const c_void),
            )
        };

        if let Ok(h) = hwnd {
            unsafe {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA);
                let _ = SetForegroundWindow(h);
            }
            self.overlay_hwnd = h;
        }
    }

    pub fn clear_handle(&mut self) {
        self.overlay_hwnd = HWND::default();
    }

    pub fn shutdown(&mut self) {
        if !self.overlay_hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.overlay_hwnd);
            }
            self.overlay_hwnd = HWND::default();
        }
        if self.class_registered && !self.instance.0.is_null() {
            unsafe {
                let _ = UnregisterClassW(EYEDROPPER_CLASS, self.instance);
            }
            self.class_registered = false;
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

        let ctrl_raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let ctrl_hwnd = HWND(ctrl_raw as *mut c_void);

        match msg {
            WM_LBUTTONDOWN => {
                let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_HIDE);
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let hdc = GetDC(None);
                let c = GetPixel(hdc, pt.x, pt.y);
                let _ = ReleaseDC(None, hdc);

                let r = c.0 & 0xFF;
                let g = (c.0 >> 8) & 0xFF;
                let b = (c.0 >> 16) & 0xFF;
                let packed = 0x0100_0000u32 | ((r << 16) | (g << 8) | b);

                if !ctrl_hwnd.0.is_null() {
                    let _ = PostMessageW(
                        ctrl_hwnd,
                        WM_EYEDROPPER_RESULT,
                        WPARAM(packed as usize),
                        LPARAM(0),
                    );
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                if !ctrl_hwnd.0.is_null() {
                    let _ = PostMessageW(ctrl_hwnd, WM_EYEDROPPER_RESULT, WPARAM(0), LPARAM(0));
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    if !ctrl_hwnd.0.is_null() {
                        let _ = PostMessageW(ctrl_hwnd, WM_EYEDROPPER_RESULT, WPARAM(0), LPARAM(0));
                    }
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
