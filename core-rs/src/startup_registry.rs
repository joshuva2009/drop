use crate::logging::log_warn;
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "DropCore";

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_launch_at_startup_enabled() -> bool {
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();

    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return false;
        }

        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            None,
            None,
        ) == ERROR_SUCCESS;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_launch_at_startup(enabled: bool) -> Result<(), String> {
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();

    unsafe {
        let open_err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_err != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed: {:?}", open_err));
        }

        let result = if enabled {
            let mut exe_buf = [0u16; 512];
            let len = GetModuleFileNameW(None, &mut exe_buf) as usize;
            if len == 0 {
                let _ = RegCloseKey(hkey);
                return Err("GetModuleFileNameW failed".to_string());
            }
            let exe_path = String::from_utf16_lossy(&exe_buf[..len]);
            let cmd = format!("\"{exe_path}\" --silent");
            let cmd_w = to_wide(&cmd);
            let byte_slice =
                std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2);

            let set_err = RegSetValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                0,
                REG_SZ,
                Some(byte_slice),
            );
            if set_err == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("RegSetValueExW failed: {:?}", set_err))
            }
        } else {
            let del_err = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            if del_err != ERROR_SUCCESS {
                log_warn(&format!("RegDeleteValueW note: {:?}", del_err));
            }
            Ok(())
        };

        let _ = RegCloseKey(hkey);
        result
    }
}
