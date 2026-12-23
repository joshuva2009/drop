use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::c_void;
use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryDevice {
    pub name: String,
    pub kind: String,
    pub percent: u8,
    pub charging: bool,
    pub status_label: String,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SpDevinfoData {
    cb_size: u32,
    class_guid: GUID,
    dev_inst: u32,
    reserved: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DevPropKey {
    fmtid: GUID,
    pid: u32,
}

const DEVPKEY_BATTERY_LEVEL: DevPropKey = DevPropKey {
    fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
    pid: 2,
};
const DEVPKEY_FRIENDLY_NAME: DevPropKey = DevPropKey {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 14,
};
const DEVPKEY_DEVICE_DESC: DevPropKey = DevPropKey {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 2,
};

const DIGCF_PRESENT: u32 = 0x0000_0002;
const DIGCF_ALLCLASSES: u32 = 0x0000_0004;

type FnSetupDiGetClassDevsW =
    unsafe extern "system" fn(*const GUID, PCWSTR, *mut c_void, u32) -> HANDLE;
type FnSetupDiEnumDeviceInfo =
    unsafe extern "system" fn(HANDLE, u32, *mut SpDevinfoData) -> BOOL;
type FnSetupDiGetDevicePropertyW = unsafe extern "system" fn(
    HANDLE,
    *const SpDevinfoData,
    *const DevPropKey,
    *mut u32,
    *mut u8,
    u32,
    *mut u32,
    u32,
) -> BOOL;
type FnSetupDiDestroyDeviceInfoList = unsafe extern "system" fn(HANDLE) -> BOOL;

pub fn collect_battery_devices() -> Vec<BatteryDevice> {
    let mut out = Vec::new();
    let mut seen_names = HashSet::new();

    // 1. Primary host PC / laptop battery via GetSystemPowerStatus
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        let has_bat = (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
        if has_bat && sps.BatteryLifePercent <= 100 {
            let charging = sps.ACLineStatus == 1 && (sps.BatteryFlag & 8) != 0;
            let status_label = if charging {
                "Charging".to_string()
            } else if sps.ACLineStatus == 1 {
                "Plugged in".to_string()
            } else if sps.BatteryLifeTime != u32::MAX && sps.BatteryLifeTime >= 60 {
                let mins = sps.BatteryLifeTime / 60;
                format!("{}h {}m left", mins / 60, mins % 60)
            } else {
                "On battery".to_string()
            };
            seen_names.insert("this pc".to_string());
            out.push(BatteryDevice {
                name: "This PC".to_string(),
                kind: "laptop".to_string(),
                percent: sps.BatteryLifePercent,
                charging,
                status_label,
            });
        }
    }

    // 2. Bluetooth / PnP peripherals exposing DEVPKEY_Device_BatteryLevel
    collect_pnp_batteries(&mut out, &mut seen_names);

    if out.is_empty() {
        out.push(BatteryDevice {
            name: "This PC".to_string(),
            kind: "desktop".to_string(),
            percent: 100,
            charging: true,
            status_label: "AC Power".to_string(),
        });
    }

    out.truncate(8);
    out
}

fn collect_pnp_batteries(out: &mut Vec<BatteryDevice>, seen_names: &mut HashSet<String>) {
    unsafe {
        let Ok(hmod): Result<HMODULE, _> = LoadLibraryW(w!("setupapi.dll")) else {
            return;
        };
        if hmod.is_invalid() {
            return;
        }
        let Some(p_get_devs) = GetProcAddress(hmod, windows::core::s!("SetupDiGetClassDevsW"))
        else {
            return;
        };
        let Some(p_enum) = GetProcAddress(hmod, windows::core::s!("SetupDiEnumDeviceInfo")) else {
            return;
        };
        let Some(p_get_prop) = GetProcAddress(hmod, windows::core::s!("SetupDiGetDevicePropertyW"))
        else {
            return;
        };
        let Some(p_destroy) =
            GetProcAddress(hmod, windows::core::s!("SetupDiDestroyDeviceInfoList"))
        else {
            return;
        };

        let get_devs: FnSetupDiGetClassDevsW = std::mem::transmute(p_get_devs);
        let enum_info: FnSetupDiEnumDeviceInfo = std::mem::transmute(p_enum);
        let get_prop: FnSetupDiGetDevicePropertyW = std::mem::transmute(p_get_prop);
        let destroy_list: FnSetupDiDestroyDeviceInfoList = std::mem::transmute(p_destroy);

        let dev_info = get_devs(
            std::ptr::null(),
            PCWSTR::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_ALLCLASSES,
        );
        if dev_info.0.is_null() || dev_info.0 as isize == -1 {
            return;
        }

        let mut idx = 0u32;
        while idx < 1024 {
            let mut data = SpDevinfoData {
                cb_size: std::mem::size_of::<SpDevinfoData>() as u32,
                class_guid: GUID::zeroed(),
                dev_inst: 0,
                reserved: 0,
            };
            if !enum_info(dev_info, idx, &mut data).as_bool() {
                break;
            }
            idx += 1;

            let mut prop_type = 0u32;
            let mut level_buf = [0u8; 4];
            let mut req = 0u32;
            let has_pct = get_prop(
                dev_info,
                &data,
                &DEVPKEY_BATTERY_LEVEL,
                &mut prop_type,
                level_buf.as_mut_ptr(),
                level_buf.len() as u32,
                &mut req,
                0,
            )
            .as_bool();
            if !has_pct || req == 0 {
                continue;
            }
            let pct = level_buf[0];
            if pct > 100 {
                continue;
            }

            let name = read_pnp_string(get_prop, dev_info, &data, &DEVPKEY_FRIENDLY_NAME)
                .or_else(|| read_pnp_string(get_prop, dev_info, &data, &DEVPKEY_DEVICE_DESC))
                .unwrap_or_else(|| "Wireless Device".to_string());
            let clean = clean_bt_name(&name);
            let norm = clean.to_ascii_lowercase();
            if norm.contains("microsoft acpi") || seen_names.contains(&norm) {
                continue;
            }
            seen_names.insert(norm);

            let kind = classify_device_kind(&clean);
            out.push(BatteryDevice {
                name: clean,
                kind: kind.to_string(),
                percent: pct,
                charging: false,
                status_label: "Bluetooth".to_string(),
            });
            if out.len() >= 8 {
                break;
            }
        }

        let _ = destroy_list(dev_info);
    }
}

unsafe fn read_pnp_string(
    get_prop: FnSetupDiGetDevicePropertyW,
    dev_info: HANDLE,
    data: &SpDevinfoData,
    key: &DevPropKey,
) -> Option<String> {
    let mut prop_type = 0u32;
    let mut buf = vec![0u16; 160];
    let mut req = 0u32;
    let ok = get_prop(
        dev_info,
        data,
        key,
        &mut prop_type,
        buf.as_mut_ptr() as *mut u8,
        (buf.len() * 2) as u32,
        &mut req,
        0,
    )
    .as_bool();
    if !ok || req < 2 {
        return None;
    }
    let chars = (req as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars]);
    let trimmed = s.trim_matches('\0').trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn clean_bt_name(raw: &str) -> String {
    let trimmed = raw
        .trim_end_matches(" Hands-Free AG Audio")
        .trim_end_matches(" Stereo")
        .trim_end_matches(" Avrcp Transport")
        .trim();
    if trimmed.len() > 26 {
        format!("{}...", trimmed.chars().take(23).collect::<String>())
    } else {
        trimmed.to_string()
    }
}

fn classify_device_kind(name: &str) -> &'static str {
    let low = name.to_ascii_lowercase();
    if low.contains("airpod")
        || low.contains("bud")
        || low.contains("headphone")
        || low.contains("headset")
        || low.contains("xm4")
        || low.contains("xm5")
        || low.contains("xm6")
        || low.contains("quietcomfort")
        || low.contains("beats")
        || low.contains("audio")
    {
        "headphones"
    } else if low.contains("mouse")
        || low.contains("mx master")
        || low.contains("superlight")
        || low.contains("viper")
    {
        "mouse"
    } else if low.contains("keyboard") || low.contains("keychron") || low.contains("nuphy") {
        "keyboard"
    } else if low.contains("xbox")
        || low.contains("dualsense")
        || low.contains("controller")
        || low.contains("gamepad")
    {
        "controller"
    } else {
        "bluetooth"
    }
}
