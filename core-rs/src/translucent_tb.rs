use crate::desktop_host::MonitorDesc;
use crate::logging::{drop_data_root, log_info, log_warn};
use drop_shared::{TbStateRule, TranslucentTbConfig};
use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, HANDLE, HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CLOAKED,
    DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_AUTO, DWMSBT_NONE,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateRoundRectRgn, DeleteDC, DeleteObject,
    GetDC, MonitorFromWindow, ReleaseDC, SelectObject, SetWindowRgn, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HRGN, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
    FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABS_AUTOHIDE, ABM_GETSTATE, ABM_SETSTATE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetForegroundWindow, GetPropW, GetWindowLongW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, SendNotifyMessageW, ShowWindow, GWL_EXSTYLE, HWND_BROADCAST, SW_SHOW, WM_APP,
    WM_SETTINGCHANGE, WS_EX_TOOLWINDOW,
};

pub const TB_CONTRAST_TIMER_ID: usize = 3091;

const SHARED_MAP_NAME: PCWSTR = w!("Local\\DropTbTapShared_v9");
const SHELL_PROP_HWND: PCWSTR = w!("DropTbTapMsgHwnd");
const SHELL_PROP_VER: PCWSTR = w!("DropTbTapVer");
const EXPECTED_TAP_VER: usize = 9;
const SHARED_MAGIC: u32 = 0x4454_4231; // 'DTB1'
const WM_TAP_APPLY: u32 = WM_APP + 10;
const WM_TAP_RESTORE: u32 = WM_APP + 11;

// {7B8A9C10-4D2E-4F11-9A22-8C11D0B02026}
const CLSID_DROP_TB_TAP: GUID = GUID::from_u128(0x7b8a9c10_4d2e_4f11_9a22_8c11d0b02026);

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct DropTbTapShared {
    magic: u32,
    seq: u32,
    tap_hwnd: u64,
    active: u32,
    clear_bg: u32,
    custom_fill: u32,
    fill_argb: u32,
    hide_border: u32,
    stroke_argb: u32,
    apply_count: u32,
    rounded_active: u32,
    corner_radius: u32,
    margin_x: u32,
    margin_top: u32,
    margin_bottom: u32,
    pill_border_argb: u32,
    brush_kind: u32,
    rounded_mode: u32,
    owner_pid: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_GRADIENT: u32 = 1;
const ACCENT_ENABLE_TRANSPARENTGRADIENT: u32 = 2;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

const DWMWA_COLOR_DEFAULT: u32 = 0xFFFFFFFF;
const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

type InitializeXamlDiagnosticsExFn = unsafe extern "system" fn(
    PCWSTR,
    u32,
    PCWSTR,
    PCWSTR,
    *const GUID,
    PCWSTR,
) -> HRESULT;

static TB_EVER_MODIFIED: AtomicBool = AtomicBool::new(false);

fn get_swca() -> Option<SetWindowCompositionAttributeFn> {
    unsafe {
        let hmod = LoadLibraryW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(hmod, windows::core::s!("SetWindowCompositionAttribute"))?;
        Some(std::mem::transmute::<_, SetWindowCompositionAttributeFn>(proc))
    }
}

fn parse_rgb(hex: &str) -> (u8, u8, u8) {
    let s = hex.trim().trim_start_matches('#');
    let r = u8::from_str_radix(s.get(0..2).unwrap_or("0A"), 16).unwrap_or(10);
    let g = u8::from_str_radix(s.get(2..4).unwrap_or("0A"), 16).unwrap_or(10);
    let b = u8::from_str_radix(s.get(4..6).unwrap_or("0E"), 16).unwrap_or(14);
    (r, g, b)
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), weight_b: f32) -> (u8, u8, u8) {
    let t = weight_b.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        ((x as f32) * (1.0 - t) + (y as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn rgb_luminance(rgb: (u8, u8, u8)) -> f32 {
    (0.2126 * rgb.0 as f32 + 0.7152 * rgb.1 as f32 + 0.0722 * rgb.2 as f32) / 255.0
}

fn pack_abgr(r: u8, g: u8, b: u8, alpha: u8, mode: &str) -> u32 {
    // Windows Acrylic requires non-zero alpha (min 1) or it renders solid black on some builds
    let eff_a = match mode {
        "clear" => alpha.min(190) as u32,
        "blur" => alpha.clamp(24, 150) as u32,
        "acrylic" => alpha.max(1) as u32,
        "opaque" => alpha.max(180) as u32,
        _ => alpha as u32,
    };
    (eff_a << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

fn pack_argb(r: u8, g: u8, b: u8, alpha: u8) -> u32 {
    ((alpha as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

fn collect_windows_taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) {
            if !primary.0.is_null() {
                out.push(primary);
            }
        }
        unsafe extern "system" fn enum_sec(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let list = &mut *(lparam.0 as *mut Vec<HWND>);
            let mut cls = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut cls) as usize;
            if len > 0 {
                let s = String::from_utf16_lossy(&cls[..len]);
                if s == "Shell_SecondaryTrayWnd" {
                    list.push(hwnd);
                }
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(enum_sec), LPARAM(&mut out as *mut Vec<HWND> as isize));
    }
    out
}

/// Fail-safe visibility restore so native Windows taskbars are never stranded hidden.
pub fn ensure_native_taskbar_shown() {
    for hwnd in collect_windows_taskbars() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
}

fn any_live_tap_hwnd_from_shell() -> Option<HWND> {
    unsafe {
        let tb = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        if tb.0.is_null() {
            return None;
        }
        let h_val = GetPropW(tb, SHELL_PROP_HWND);
        if h_val.0.is_null() {
            return None;
        }
        let tap = HWND(h_val.0);
        if IsWindow(tap).as_bool() {
            Some(tap)
        } else {
            None
        }
    }
}

fn live_tap_hwnd_from_shell() -> Option<HWND> {
    unsafe {
        let tb = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        if tb.0.is_null() {
            return None;
        }
        let ver = GetPropW(tb, SHELL_PROP_VER).0 as usize;
        if ver < EXPECTED_TAP_VER {
            return None;
        }
        let h_val = GetPropW(tb, SHELL_PROP_HWND);
        if h_val.0.is_null() {
            return None;
        }
        let tap = HWND(h_val.0);
        if IsWindow(tap).as_bool() {
            Some(tap)
        } else {
            None
        }
    }
}

fn apply_rounded_region_to_hwnd(
    hwnd: HWND,
    rounded_active: bool,
    corner_radius: u16,
    margin_x: u16,
    margin_top: u16,
    margin_bottom: u16,
) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        if !rounded_active {
            let _ = SetWindowRgn(hwnd, HRGN::default(), true);
            return;
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w < 120 || h < 20 {
            return;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        let mx = ((margin_x as f32) * scale).round() as i32;
        let mt = ((margin_top as f32) * scale).round() as i32;
        let mb = ((margin_bottom as f32) * scale).round() as i32;
        let left = mx.clamp(0, (w / 3).max(0));
        let right = (w - mx).max(left + 64).min(w);
        let top = mt.clamp(0, (h / 4).max(0));
        let bottom = (h - mb).max(top + 16).min(h);
        let rad = ((corner_radius as f32) * 2.0 * scale)
            .round()
            .clamp(2.0, (bottom - top) as f32) as i32;
        let rgn = CreateRoundRectRgn(left, top, right + 1, bottom + 1, rad, rad);
        if !rgn.0.is_null() {
            // SetWindowRgn takes ownership of rgn on success.
            if SetWindowRgn(hwnd, rgn, true) == 0 {
                let _ = DeleteObject(rgn);
            }
        }
    }
}

fn apply_rule_to_hwnd(hwnd: HWND, rule: &TbStateRule, tap_attached: bool) {
    if hwnd.0.is_null() {
        return;
    }
    let Some(swca) = get_swca() else {
        return;
    };

    // On Windows 11 22H2+, ACCENT_ENABLE_BLURBEHIND renders unblurred/clear;
    // ACCENT_ENABLE_ACRYLICBLURBEHIND provides reliable frosted blur for both blur and acrylic modes.
    let (accent_state, accent_flags) = match rule.mode.as_str() {
        "clear" => (ACCENT_ENABLE_TRANSPARENTGRADIENT, 2u32),
        "blur" => (ACCENT_ENABLE_ACRYLICBLURBEHIND, 0u32),
        "acrylic" => (ACCENT_ENABLE_ACRYLICBLURBEHIND, 2u32),
        "opaque" => (ACCENT_ENABLE_GRADIENT, 2u32),
        _ => (ACCENT_DISABLED, 0u32),
    };

    let (r, g, b) = parse_rgb(&rule.color_hex);
    let grad = if accent_state == ACCENT_DISABLED {
        0
    } else {
        pack_abgr(r, g, b, rule.alpha, &rule.mode)
    };
    let mut policy = AccentPolicy {
        accent_state,
        accent_flags,
        gradient_color: grad,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: &mut policy as *mut AccentPolicy as *mut c_void,
        cb_data: size_of::<AccentPolicy>(),
    };

    unsafe {
        let _ = swca(hwnd, &mut data);
        if accent_state != ACCENT_DISABLED {
            let bt = DWMSBT_NONE.0;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &bt as *const i32 as *const c_void,
                size_of::<i32>() as u32,
            );
            let border = if rule.show_line {
                DWMWA_COLOR_DEFAULT
            } else {
                DWMWA_COLOR_NONE
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border as *const u32 as *const c_void,
                size_of::<u32>() as u32,
            );
        } else {
            let bt = DWMSBT_AUTO.0;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &bt as *const i32 as *const c_void,
                size_of::<i32>() as u32,
            );
            let border = DWMWA_COLOR_DEFAULT;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border as *const u32 as *const c_void,
                size_of::<u32>() as u32,
            );
        }
    }
    if accent_state != ACCENT_DISABLED || tap_attached {
        TB_EVER_MODIFIED.store(true, Ordering::Release);
    }
}

/// Fail-safe restoration callable from clean shutdown, disable toggle, panic hook, and SEH handler.
pub fn restore_native_tb_appearance() {
    let tap_hwnd = any_live_tap_hwnd_from_shell();
    if let Some(tap) = tap_hwnd {
        unsafe {
            if let Ok(h_map) = OpenFileMappingW(FILE_MAP_WRITE.0, false, SHARED_MAP_NAME) {
                let view = MapViewOfFile(h_map, FILE_MAP_WRITE, 0, 0, size_of::<DropTbTapShared>());
                if !view.Value.is_null() {
                    let sh = &mut *(view.Value as *mut DropTbTapShared);
                    if sh.magic == SHARED_MAGIC {
                        sh.active = 0;
                        sh.clear_bg = 0;
                        sh.custom_fill = 0;
                        sh.hide_border = 0;
                        sh.seq = sh.seq.wrapping_add(1);
                    }
                    let _ = UnmapViewOfFile(view);
                }
                let _ = CloseHandle(h_map);
            }
            let _ = PostMessageW(tap, WM_TAP_RESTORE, WPARAM(0), LPARAM(0));
        }
    }

    if !TB_EVER_MODIFIED.swap(false, Ordering::AcqRel) && tap_hwnd.is_none() {
        return;
    }

    let normal = TbStateRule {
        enabled: true,
        mode: "normal".to_string(),
        color_hex: "#000000".to_string(),
        alpha: 0,
        show_line: true,
    };
    for hwnd in collect_windows_taskbars() {
        apply_rounded_region_to_hwnd(hwnd, false, 0, 0, 0, 0);
        apply_rule_to_hwnd(hwnd, &normal, false);
    }
}

fn process_exe_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&s)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.to_ascii_lowercase())
    }
}

fn is_battery_saver_or_unplugged() -> bool {
    unsafe {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut sps).is_ok() {
            return sps.SystemStatusFlag == 1 || sps.ACLineStatus == 0;
        }
    }
    false
}

fn is_start_or_search_open() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if let Some(exe) = process_exe_name(pid) {
            if matches!(
                exe.as_str(),
                "startmenuexperiencehost.exe" | "searchhost.exe" | "searchapp.exe"
            ) {
                return true;
            }
        }
        let mut cls = [0u16; 128];
        let len = GetClassNameW(fg, &mut cls) as usize;
        if len > 0 {
            let s = String::from_utf16_lossy(&cls[..len]);
            if s == "Windows.UI.Core.CoreWindow" {
                return true;
            }
        }
    }
    false
}

struct TbMonitorScanCtx {
    current_pid: u32,
    ignored: HashSet<String>,
    visible_hmon: HashSet<isize>,
    max_hmon: HashSet<isize>,
}

unsafe extern "system" fn tb_scan_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut TbMonitorScanCtx);
    if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.current_pid {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return BOOL(1);
    }

    let mut cls_buf = [0u16; 96];
    let len = GetClassNameW(hwnd, &mut cls_buf) as usize;
    if len == 0 {
        return BOOL(1);
    }
    let cls = String::from_utf16_lossy(&cls_buf[..len]);
    if cls.starts_with("Drop")
        || matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "ForegroundStaging"
                | "MultitaskingViewFrame"
        )
    {
        return BOOL(1);
    }

    let mut r = RECT::default();
    let got_rect = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut RECT as *mut c_void,
        size_of::<RECT>() as u32,
    )
    .is_ok()
        || GetWindowRect(hwnd, &mut r).is_ok();
    if !got_rect || (r.right - r.left) < 120 || (r.bottom - r.top) < 120 {
        return BOOL(1);
    }

    if let Some(exe) = process_exe_name(pid) {
        if exe == "drop_studio.exe" || ctx.ignored.contains(&exe) {
            return BOOL(1);
        }
    }

    let hm = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
    if hm != 0 {
        ctx.visible_hmon.insert(hm);
        if IsZoomed(hwnd).as_bool() {
            ctx.max_hmon.insert(hm);
        }
    }
    BOOL(1)
}

/// Samples a compact strip right above the primary taskbar so white wallpapers / windows
/// never wash out white taskbar icons when `auto_contrast` is enabled.
fn sample_above_taskbar_luminance(tb_hwnd: HWND) -> Option<f32> {
    if tb_hwnd.0.is_null() {
        return None;
    }
    unsafe {
        let mut rc = RECT::default();
        if GetWindowRect(tb_hwnd, &mut rc).is_err() {
            return None;
        }
        let width = (rc.right - rc.left).max(64);
        let sample_y = if rc.top >= 18 { rc.top - 10 } else { rc.bottom + 4 };
        const W: i32 = 16;
        const H: i32 = 2;

        let hdc_screen = GetDC(None);
        if hdc_screen.0.is_null() {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.0.is_null() {
            let _ = ReleaseDC(None, hdc_screen);
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: W,
                biHeight: -H,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) else {
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(None, hdc_screen);
            return None;
        };
        if bits_ptr.is_null() {
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(None, hdc_screen);
            return None;
        }
        let old = SelectObject(hdc_mem, hbmp);
        // Sample center-right + center-left strip across the taskbar top horizon
        let step_x = (width / W).max(16);
        for x in 0..W {
            let sx = rc.left + x * step_x + step_x / 2;
            let _ = BitBlt(hdc_mem, x, 0, 1, H, hdc_screen, sx, sample_y, SRCCOPY);
        }

        let px = std::slice::from_raw_parts(bits_ptr as *const u8, (W * H * 4) as usize);
        let mut lum_sum = 0.0f32;
        let count = (W * H) as f32;
        for chunk in px.chunks_exact(4) {
            let b = chunk[0] as f32 / 255.0;
            let g = chunk[1] as f32 / 255.0;
            let r = chunk[2] as f32 / 255.0;
            lum_sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        }

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc_mem);
        let _ = ReleaseDC(None, hdc_screen);

        Some((lum_sum / count).clamp(0.0, 1.0))
    }
}

pub fn rule_from_surface_preset(surface: &str) -> TbStateRule {
    match surface {
        "normal" => TbStateRule {
            enabled: true,
            mode: "normal".to_string(),
            color_hex: "#000000".to_string(),
            alpha: 0,
            show_line: true,
        },
        "clear" => TbStateRule {
            enabled: true,
            mode: "clear".to_string(),
            color_hex: "#000000".to_string(),
            alpha: 0,
            show_line: false,
        },
        "clear_glass" => TbStateRule {
            enabled: true,
            mode: "clear".to_string(),
            color_hex: "#101014".to_string(),
            alpha: 48,
            show_line: false,
        },
        "blur" => TbStateRule {
            enabled: true,
            mode: "blur".to_string(),
            color_hex: "#14161D".to_string(),
            alpha: 96,
            show_line: false,
        },
        "aero" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#386898".to_string(),
            alpha: 135,
            show_line: true,
        },
        "textured_glass" | "acrylic" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#121216".to_string(),
            alpha: 155,
            show_line: false,
        },
        "liquid_glass" | "glass" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#2A2E38".to_string(),
            alpha: 110,
            show_line: true,
        },
        "paper" => TbStateRule {
            enabled: true,
            mode: "opaque".to_string(),
            color_hex: "#F3F2EC".to_string(),
            alpha: 245,
            show_line: true,
        },
        "midnight" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#0D1526".to_string(),
            alpha: 185,
            show_line: false,
        },
        "forest" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#0B1914".to_string(),
            alpha: 180,
            show_line: false,
        },
        "sunset" => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#231215".to_string(),
            alpha: 180,
            show_line: false,
        },
        "opaque" => TbStateRule {
            enabled: true,
            mode: "opaque".to_string(),
            color_hex: "#0A0A0D".to_string(),
            alpha: 245,
            show_line: true,
        },
        _ => TbStateRule {
            enabled: true,
            mode: "acrylic".to_string(),
            color_hex: "#0A0A0D".to_string(),
            alpha: 145,
            show_line: false,
        },
    }
}

pub fn get_taskbar_alignment() -> &'static str {
    let mut val = 1u32;
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_ok()
        {
            let mut sz = size_of::<u32>() as u32;
            let mut ty = REG_DWORD;
            let _ = RegQueryValueExW(
                hkey,
                w!("TaskbarAl"),
                None,
                Some(&mut ty),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut sz),
            );
            let _ = RegCloseKey(hkey);
        }
    }
    if val == 0 { "left" } else { "center" }
}

pub fn set_taskbar_alignment(align: &str) -> bool {
    let val: u32 = if align.eq_ignore_ascii_case("left") { 0 } else { 1 };
    let mut ok = false;
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_ok()
        {
            let bytes = val.to_le_bytes();
            ok = RegSetValueExW(hkey, w!("TaskbarAl"), 0, REG_DWORD, Some(&bytes)).is_ok();
            let _ = RegCloseKey(hkey);
        }
        if ok {
            let param = w!("TraySettings");
            let _ = SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(param.as_ptr() as isize),
            );
        }
    }
    ok
}

pub fn get_native_autohide() -> bool {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
        (state & (ABS_AUTOHIDE as usize)) != 0
    }
}

pub fn set_native_autohide(enable: bool) -> bool {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            lParam: LPARAM(if enable { ABS_AUTOHIDE as isize } else { 0 }),
            ..Default::default()
        };
        let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
        true
    }
}

fn find_tap_dll_source() -> Option<PathBuf> {
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("drop_tb_tap.dll"));
            cands.push(dir.join("../../../dist/drop_tb_tap.dll"));
            cands.push(dir.join("../../../tb-tap/build_tap/Release/drop_tb_tap.dll"));
            cands.push(dir.join("../../../tb-tap/build_v4/Release/drop_tb_tap.dll"));
        }
    }
    cands.push(PathBuf::from("q:\\drop\\dist\\drop_tb_tap.dll"));
    cands.push(PathBuf::from("q:\\drop\\tb-tap\\build_tap\\Release\\drop_tb_tap.dll"));
    cands.push(PathBuf::from("q:\\drop\\tb-tap\\build_v4\\Release\\drop_tb_tap.dll"));
    cands.into_iter().find(|p| p.is_file())
}

fn stage_tap_dll() -> Option<PathBuf> {
    let src = find_tap_dll_source()?;
    let bytes = std::fs::read(&src).ok()?;
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in &bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let cache_dir = drop_data_root().join("cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let target = cache_dir.join(format!("drop_tb_tap_{:08x}.dll", (hash >> 32) as u32));
    if !target.is_file() {
        let _ = std::fs::write(&target, &bytes);
    }
    // Prune older unused staged TAP DLLs cleanly (ignore locked ones)
    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p != target {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if name.starts_with("drop_tb_tap_") && name.ends_with(".dll") {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
    }
    Some(target)
}

pub struct TranslucentTbManager {
    config: TranslucentTbConfig,
    last_state_label: String,
    backend_label: &'static str,
    last_luminance: f32,
    contrast_boost_active: bool,
    last_lum_sample: Option<Instant>,
    last_tap_explorer_pid: u32,
    tap_attach_attempted_pid: u32,
    shared_map: HANDLE,
    shared_view: MEMORY_MAPPED_VIEW_ADDRESS,
    last_tap_sig: [u32; 14],
}

impl TranslucentTbManager {
    pub fn new(config: TranslucentTbConfig) -> Self {
        Self {
            config,
            last_state_label: "normal".to_string(),
            backend_label: "win32_dwm_only",
            last_luminance: 0.15,
            contrast_boost_active: false,
            last_lum_sample: None,
            last_tap_explorer_pid: 0,
            tap_attach_attempted_pid: 0,
            shared_map: HANDLE::default(),
            shared_view: MEMORY_MAPPED_VIEW_ADDRESS::default(),
            last_tap_sig: [u32::MAX; 14],
        }
    }

    pub fn config(&self) -> &TranslucentTbConfig {
        &self.config
    }

    pub fn state_label(&self) -> &str {
        &self.last_state_label
    }

    pub fn backend_label(&self) -> &'static str {
        self.backend_label
    }

    pub fn contrast_boost_active(&self) -> bool {
        self.contrast_boost_active
    }

    pub fn force_reapply(&mut self) {
        self.last_tap_sig = [u32::MAX; 14];
    }

    pub fn needs_contrast_timer(&self) -> bool {
        self.config.enabled
            && self.config.auto_contrast
            && !matches!(self.last_state_label.as_str(), "normal" | "battery_saver")
    }

    fn ensure_shared_mapping(&mut self) -> bool {
        if !self.shared_view.Value.is_null() {
            return true;
        }
        unsafe {
            let Ok(h_map) = CreateFileMappingW(
                HANDLE(-1isize as *mut c_void),
                None,
                PAGE_READWRITE,
                0,
                size_of::<DropTbTapShared>() as u32,
                SHARED_MAP_NAME,
            ) else {
                return false;
            };
            let view = MapViewOfFile(h_map, FILE_MAP_ALL_ACCESS, 0, 0, size_of::<DropTbTapShared>());
            if view.Value.is_null() {
                let _ = CloseHandle(h_map);
                return false;
            }
            let sh = &mut *(view.Value as *mut DropTbTapShared);
            if sh.magic != SHARED_MAGIC {
                *sh = DropTbTapShared {
                    magic: SHARED_MAGIC,
                    seq: 1,
                    tap_hwnd: 0,
                    active: 0,
                    clear_bg: 0,
                    custom_fill: 0,
                    fill_argb: 0,
                    hide_border: 0,
                    stroke_argb: 0,
                    apply_count: 0,
                    rounded_active: 0,
                    corner_radius: 14,
                    margin_x: 8,
                    margin_top: 2,
                    margin_bottom: 4,
                    pill_border_argb: 0,
                    brush_kind: 0,
                    rounded_mode: 1,
                    owner_pid: GetCurrentProcessId(),
                };
            }
            self.shared_map = h_map;
            self.shared_view = view;
            true
        }
    }

    fn write_tap_shared(&mut self, sig: [u32; 14]) {
        if !self.ensure_shared_mapping() {
            return;
        }
        let active = sig[0] != 0;
        let my_pid = unsafe { GetCurrentProcessId() };
        unsafe {
            let sh = &mut *(self.shared_view.Value as *mut DropTbTapShared);
            sh.magic = SHARED_MAGIC;
            sh.active = sig[0];
            sh.clear_bg = sig[1];
            sh.custom_fill = sig[2];
            sh.fill_argb = sig[3];
            sh.hide_border = sig[4];
            sh.stroke_argb = sig[5];
            sh.rounded_active = sig[6];
            sh.corner_radius = sig[7];
            sh.margin_x = sig[8];
            sh.margin_top = sig[9];
            sh.margin_bottom = sig[10];
            sh.pill_border_argb = sig[11];
            sh.brush_kind = sig[12];
            sh.rounded_mode = sig[13];
            sh.owner_pid = my_pid;
            sh.seq = sh.seq.wrapping_add(1);
        }
        if sig != self.last_tap_sig {
            self.last_tap_sig = sig;
            if let Some(tap) = live_tap_hwnd_from_shell() {
                unsafe {
                    let msg = if active { WM_TAP_APPLY } else { WM_TAP_RESTORE };
                    let _ = PostMessageW(tap, msg, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    fn ensure_tap_attached(&mut self) -> bool {
        let tb = unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }.unwrap_or_default();
        if tb.0.is_null() {
            return false;
        }
        let mut explorer_pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(tb, Some(&mut explorer_pid));
        }
        if explorer_pid == 0 {
            return false;
        }
        if live_tap_hwnd_from_shell().is_some() {
            self.last_tap_explorer_pid = explorer_pid;
            self.backend_label = "win11_xaml_tap";
            return true;
        }
        if self.tap_attach_attempted_pid == explorer_pid {
            return false;
        }
        self.tap_attach_attempted_pid = explorer_pid;

        let Some(staged_dll) = stage_tap_dll() else {
            log_warn("TranslucentTB: drop_tb_tap.dll missing; falling back to win32_dwm_only");
            self.backend_label = "win32_dwm_only";
            return false;
        };
        let dll_w: Vec<u16> = staged_dll
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let Ok(hmod) = LoadLibraryW(w!("Windows.UI.Xaml.dll")) else {
                self.backend_label = "win32_dwm_only";
                return false;
            };
            let Some(proc_ptr) = GetProcAddress(hmod, windows::core::s!("InitializeXamlDiagnosticsEx"))
            else {
                self.backend_label = "win32_dwm_only";
                return false;
            };
            let init_ex: InitializeXamlDiagnosticsExFn = std::mem::transmute(proc_ptr);
            let mut attached = false;
            for ep in [
                w!("VisualDiagConnection1"),
                w!("VisualDiagConnection2"),
                w!("VisualDiagConnection"),
            ] {
                let hr = init_ex(
                    ep,
                    explorer_pid,
                    PCWSTR::null(),
                    PCWSTR(dll_w.as_ptr()),
                    &CLSID_DROP_TB_TAP,
                    PCWSTR::null(),
                );
                if hr.is_ok() {
                    attached = true;
                    break;
                }
            }
            if attached {
                self.last_tap_explorer_pid = explorer_pid;
                self.backend_label = "win11_xaml_tap";
                log_info(&format!(
                    "TranslucentTB XAML TAP attached to explorer pid={explorer_pid} ({})",
                    staged_dll.display()
                ));
                true
            } else {
                self.backend_label = "win32_dwm_only";
                log_warn("TranslucentTB: InitializeXamlDiagnosticsEx unavailable; using DWM fallback");
                false
            }
        }
    }

    pub fn apply_config(
        &mut self,
        cfg: TranslucentTbConfig,
        drop_start_open: bool,
        pack_accent_hex: &str,
        pack_skin: &str,
    ) {
        self.config = cfg;
        if !self.config.enabled {
            restore_native_tb_appearance();
            self.last_state_label = "normal".to_string();
            self.contrast_boost_active = false;
            self.last_tap_sig = [u32::MAX; 14];
            return;
        }
        log_info(&format!(
            "TranslucentTB enabled: desktop={}({}) auto_contrast={} sync_pack_tint={}",
            self.config.desktop.mode,
            self.config.desktop.alpha,
            self.config.auto_contrast,
            self.config.sync_pack_tint,
        ));
        self.evaluate(drop_start_open, &[], pack_accent_hex, pack_skin);
    }

    fn adapt_rule(
        &self,
        raw: &TbStateRule,
        lum: f32,
        pack_accent_hex: &str,
        pack_skin: &str,
    ) -> (TbStateRule, bool, u32) {
        let mut out = raw.clone();
        if out.mode == "normal" {
            return (out, false, 0);
        }

        let mut rgb = parse_rgb(&out.color_hex);
        let is_light_theme = rgb_luminance(rgb) > 0.70 || pack_skin == "paper";
        let mut stroke_argb = 0u32;

        if self.config.sync_pack_tint {
            let p_rgb = parse_rgb(pack_accent_hex);
            if pack_skin == "play" && rgb_luminance(rgb) < 0.25 {
                rgb = mix_rgb(rgb, (21, 21, 24), 0.35);
            }
            rgb = mix_rgb(rgb, p_rgb, 0.26);
            out.color_hex = format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2);
            if out.show_line {
                stroke_argb = 0x5200_0000
                    | ((p_rgb.0 as u32) << 16)
                    | ((p_rgb.1 as u32) << 8)
                    | (p_rgb.2 as u32);
            }
        }

        // White-Wallpaper & Bright-Window Legibility Guard
        let mut boosted = false;
        if self.config.auto_contrast && !is_light_theme && out.mode != "opaque" && lum > 0.54 {
            let t = ((lum - 0.54) / 0.42).clamp(0.0, 1.0);
            let min_alpha = (68.0 + t * 52.0).round() as u8;
            if out.alpha < min_alpha {
                out.alpha = min_alpha;
                boosted = true;
            }
            if out.mode == "clear" && out.alpha >= 64 {
                rgb = mix_rgb(rgb, (10, 10, 14), 0.55);
                out.color_hex = format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2);
            }
        }

        (out, boosted, stroke_argb)
    }

    pub fn evaluate(
        &mut self,
        drop_start_open: bool,
        _monitors: &[MonitorDesc],
        pack_accent_hex: &str,
        pack_skin: &str,
    ) {
        if !self.config.enabled {
            if TB_EVER_MODIFIED.load(Ordering::Acquire) || live_tap_hwnd_from_shell().is_some() {
                restore_native_tb_appearance();
            }
            self.last_state_label = "normal".to_string();
            self.contrast_boost_active = false;
            return;
        }

        let start_open = drop_start_open || is_start_or_search_open();
        let battery_active = self.config.battery_saver.enabled && is_battery_saver_or_unplugged();

        let mut scan = TbMonitorScanCtx {
            current_pid: unsafe { GetCurrentProcessId() },
            ignored: self
                .config
                .ignored_apps
                .iter()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
            visible_hmon: HashSet::new(),
            max_hmon: HashSet::new(),
        };
        unsafe {
            let _ = EnumWindows(
                Some(tb_scan_proc),
                LPARAM(&mut scan as *mut TbMonitorScanCtx as isize),
            );
        }

        let taskbars = collect_windows_taskbars();
        if let Some(&primary_tb) = taskbars.first() {
            if self.config.auto_contrast {
                let stale = self
                    .last_lum_sample
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(1100));
                if stale {
                    if let Some(l) = sample_above_taskbar_luminance(primary_tb) {
                        self.last_luminance = l;
                    }
                    self.last_lum_sample = Some(Instant::now());
                }
            }
        }

        let lum = self.last_luminance;
        let mut any_tap_active = false;
        let mut any_hide_border = false;
        let mut primary_state = "desktop";
        let mut primary_boosted = false;
        let mut primary_stroke_argb = 0u32;
        let mut primary_rule: Option<TbStateRule> = None;
        let mut primary_rounded = false;

        let mut resolved = Vec::with_capacity(taskbars.len());
        for (idx, tb_hwnd) in taskbars.into_iter().enumerate() {
            let hm = unsafe { MonitorFromWindow(tb_hwnd, MONITOR_DEFAULTTONEAREST).0 as isize };
            let (label, raw_rule): (&str, &TbStateRule) = if battery_active {
                ("battery_saver", &self.config.battery_saver)
            } else if start_open && self.config.start_opened.enabled {
                ("start_opened", &self.config.start_opened)
            } else if self.config.maximized_window.enabled && scan.max_hmon.contains(&hm) {
                ("maximized_window", &self.config.maximized_window)
            } else if self.config.visible_window.enabled && scan.visible_hmon.contains(&hm) {
                ("visible_window", &self.config.visible_window)
            } else {
                ("desktop", &self.config.desktop)
            };
            let (eff_rule, boosted, stroke_argb) =
                self.adapt_rule(raw_rule, lum, pack_accent_hex, pack_skin);
            let rounded_for_state = self.config.rounded_enabled
                && (label != "maximized_window" || self.config.round_on_maximized);
            if eff_rule.mode != "normal" || rounded_for_state {
                any_tap_active = true;
            }
            if !eff_rule.show_line {
                any_hide_border = true;
            }
            if idx == 0 {
                primary_state = label;
                primary_boosted = boosted;
                primary_stroke_argb = stroke_argb;
                primary_rounded = rounded_for_state;
                primary_rule = Some(eff_rule.clone());
            }
            resolved.push((tb_hwnd, eff_rule, rounded_for_state));
        }

        self.last_state_label = primary_state.to_string();
        self.contrast_boost_active = primary_boosted;

        let (clear_bg, custom_fill, fill_argb, brush_kind) = match primary_rule.as_ref() {
            Some(r) if r.mode == "clear" => (true, false, 0, 1u32),
            Some(r) if r.mode == "opaque" => {
                let (rr, gg, bb) = parse_rgb(&r.color_hex);
                (false, true, pack_argb(rr, gg, bb, r.alpha.max(180)), 2u32)
            }
            Some(r) if r.mode == "blur" => {
                let (rr, gg, bb) = parse_rgb(&r.color_hex);
                (false, false, pack_argb(rr, gg, bb, r.alpha.clamp(24, 150)), 3u32)
            }
            Some(r) if r.mode == "acrylic" => {
                let (rr, gg, bb) = parse_rgb(&r.color_hex);
                (false, false, pack_argb(rr, gg, bb, r.alpha.max(16)), 3u32)
            }
            _ => (false, false, 0, 0u32),
        };
        let pill_border_argb = if primary_rounded && self.config.show_pill_border {
            let (br, bg, bb) = if self.config.sync_pack_tint {
                parse_rgb(pack_accent_hex)
            } else {
                parse_rgb(&self.config.pill_border_hex)
            };
            pack_argb(br, bg, bb, self.config.pill_border_alpha.max(1))
        } else {
            0
        };

        let rounded_mode_u32 = if self.config.rounded_mode.eq_ignore_ascii_case("full") {
            0u32
        } else {
            1u32
        };

        // Write shared TAP state BEFORE attaching so initial VisualTree attach applies immediately
        if any_tap_active {
            self.write_tap_shared([
                1,
                u32::from(clear_bg),
                u32::from(custom_fill),
                fill_argb,
                u32::from(any_hide_border),
                primary_stroke_argb,
                u32::from(primary_rounded),
                u32::from(self.config.corner_radius.clamp(2, 28)),
                u32::from(self.config.margin_x.min(32)),
                u32::from(self.config.margin_top.min(12)),
                u32::from(self.config.margin_bottom.min(16)),
                pill_border_argb,
                brush_kind,
                rounded_mode_u32,
            ]);
        } else {
            self.write_tap_shared([0, 0, 0, 0, 0, 0, 0, 14, 10, 2, 4, 0, 0, 1]);
        }

        let tap_ok = if any_tap_active {
            self.ensure_tap_attached()
        } else {
            false
        };

        for (tb_hwnd, eff_rule, rounded_for_state) in resolved {
            if tap_ok {
                // On Win11 XAML TAP v4, rounding + AcrylicBrush are rendered natively with GPU AA
                // inside XAML BackgroundFill; keep the outer Shell_TrayWnd HWND transparent and unclipped.
                apply_rounded_region_to_hwnd(tb_hwnd, false, 0, 0, 0, 0);
                let host_rule = if eff_rule.mode != "normal" || rounded_for_state {
                    TbStateRule {
                        enabled: true,
                        mode: "clear".to_string(),
                        color_hex: "#000000".to_string(),
                        alpha: 0,
                        show_line: false,
                    }
                } else {
                    TbStateRule {
                        enabled: true,
                        mode: "normal".to_string(),
                        color_hex: "#000000".to_string(),
                        alpha: 0,
                        show_line: true,
                    }
                };
                apply_rule_to_hwnd(tb_hwnd, &host_rule, true);
            } else {
                apply_rounded_region_to_hwnd(
                    tb_hwnd,
                    rounded_for_state,
                    self.config.corner_radius.clamp(2, 28),
                    self.config.margin_x.min(240),
                    self.config.margin_top.min(12),
                    self.config.margin_bottom.min(16),
                );
                apply_rule_to_hwnd(tb_hwnd, &eff_rule, false);
            }
        }
    }

    pub fn shutdown(&mut self) {
        restore_native_tb_appearance();
        self.last_state_label = "normal".to_string();
        self.contrast_boost_active = false;
        unsafe {
            if !self.shared_view.Value.is_null() {
                let _ = UnmapViewOfFile(self.shared_view);
                self.shared_view = MEMORY_MAPPED_VIEW_ADDRESS::default();
            }
            if !self.shared_map.0.is_null() {
                let _ = CloseHandle(self.shared_map);
                self.shared_map = HANDLE::default();
            }
        }
    }
}
