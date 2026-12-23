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
    RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_DWORD, REG_OPTION_NON_VOLATILE,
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
