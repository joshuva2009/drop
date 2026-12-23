use crate::logging::log_warn;
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPV5HEADER, BI_BITFIELDS,
    DIB_RGB_COLORS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NONE, NIIF_NOSOUND, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    LoadIconW, PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON, ICONINFO, IDI_APPLICATION,
    MF_CHECKED, MF_DISABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN,
    TPM_LEFTBUTTON, TPM_RIGHTALIGN, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_NULL,
    WM_RBUTTONUP,
};

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 207;
const TRAY_ICON_ID: u32 = 1;

pub mod tray_cmd {
    pub const TOGGLE_PAUSE: u16 = 40001;
    pub const TOGGLE_LOCK_WIDGETS: u16 = 40002;
    pub const TOGGLE_PAUSE_BATTERY: u16 = 40003;
    pub const NEXT_WALLPAPER: u16 = 40004;
    pub const OPEN_STUDIO: u16 = 40005;
    pub const QUIT: u16 = 40006;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TrayState {
    pub paused: bool,
    pub manual_paused: bool,
    pub widgets_locked: bool,
    pub pause_on_battery: bool,
    pub has_playlist_next: bool,
    pub working_set_mb: f64,
    pub private_mb: f64,
}

pub struct TrayIcon {
    owner_hwnd: HWND,
    icon: HICON,
    added: bool,
    state: TrayState,
}

impl TrayIcon {
    pub fn new() -> Self {
        Self {
            owner_hwnd: HWND::default(),
            icon: HICON::default(),
            added: false,
            state: TrayState::default(),
        }
    }

    pub fn initialize(&mut self, owner_hwnd: HWND) -> bool {
        self.owner_hwnd = owner_hwnd;
        self.icon = create_drop_tray_icon();
        self.recreate()
    }

    pub fn shutdown(&mut self) {
        unsafe {
            if self.added && !self.owner_hwnd.0.is_null() {
                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.owner_hwnd,
                    uID: TRAY_ICON_ID,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
                self.added = false;
            }
            if !self.icon.0.is_null() {
                let _ = DestroyIcon(self.icon);
                self.icon = HICON::default();
            }
        }
        self.owner_hwnd = HWND::default();
    }

    pub fn recreate(&mut self) -> bool {
        if self.owner_hwnd.0.is_null() {
            return false;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.owner_hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY_CALLBACK,
                hIcon: self.icon,
                ..Default::default()
            };
            copy_wide_fixed(&mut nid.szTip, "Drop — Live Wallpapers");
            if !Shell_NotifyIconW(NIM_ADD, &mut nid).as_bool() {
                log_warn("Shell_NotifyIconW(NIM_ADD) failed");
                self.added = false;
                return false;
            }
        }
        self.added = true;
        self.refresh_tooltip();
        true
    }

    pub fn update_state(&mut self, state: TrayState) {
        self.state = state;
        self.refresh_tooltip();
    }

    pub fn show_balloon(&self, title: &str, message: &str) {
        if !self.added || self.owner_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.owner_hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_INFO,
                dwInfoFlags: NIIF_NONE | NIIF_NOSOUND,
                ..Default::default()
            };
            copy_wide_fixed(&mut nid.szInfoTitle, title);
            copy_wide_fixed(&mut nid.szInfo, message);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &mut nid);
        }
    }

    pub fn handle_tray_message(&self, lparam: LPARAM) -> Option<u16> {
        let evt = (lparam.0 & 0xFFFF) as u32;
        if evt == WM_RBUTTONUP || evt == WM_CONTEXTMENU {
            self.show_context_menu();
            None
        } else if evt == WM_LBUTTONDBLCLK {
            Some(tray_cmd::OPEN_STUDIO)
        } else {
            None
        }
    }

    fn show_context_menu(&self) {
        if self.owner_hwnd.0.is_null() {
            return;
        }
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };

            let (ws_mb, priv_mb) = get_memory_mb();
            let status_text = format!(
                "Drop · {} · {:.1} MB (Priv {:.1} MB)",
                if self.state.paused {
                    "Paused (0% GPU)"
                } else {
                    "Active"
                },
                ws_mb,
                priv_mb
            );
            let status_w = to_wide(&status_text);
            let _ = AppendMenuW(
                menu,
                MF_STRING | MF_DISABLED | MF_GRAYED,
                0,
                PCWSTR(status_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let pause_label = if self.state.manual_paused {
                w!("Resume Wallpaper")
            } else {
                w!("Pause Wallpaper")
            };
            let _ = AppendMenuW(menu, MF_STRING, tray_cmd::TOGGLE_PAUSE as usize, pause_label);

            let lock_flags = MF_STRING
                | if self.state.widgets_locked {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(
                menu,
                lock_flags,
                tray_cmd::TOGGLE_LOCK_WIDGETS as usize,
                w!("Lock Widgets"),
            );

            let bat_flags = MF_STRING
                | if self.state.pause_on_battery {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(
                menu,
                bat_flags,
                tray_cmd::TOGGLE_PAUSE_BATTERY as usize,
                w!("Pause on Battery"),
            );

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            if self.state.has_playlist_next {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    tray_cmd::NEXT_WALLPAPER as usize,
                    w!("Next Wallpaper"),
                );
            }
            let _ = AppendMenuW(menu, MF_STRING, tray_cmd::OPEN_STUDIO as usize, w!("Open Studio"));
            let _ = AppendMenuW(menu, MF_STRING, tray_cmd::QUIT as usize, w!("Quit"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let _ = SetForegroundWindow(self.owner_hwnd);
            let _ = TrackPopupMenuEx(
                menu,
                (TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_LEFTBUTTON).0,
                pt.x,
                pt.y,
                self.owner_hwnd,
                None,
            );
            let _ = PostMessageW(self.owner_hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }

    fn refresh_tooltip(&self) {
        if !self.added || self.owner_hwnd.0.is_null() {
            return;
        }
        let (ws_mb, priv_mb) = if self.state.working_set_mb > 0.0 {
            (self.state.working_set_mb, self.state.private_mb)
        } else {
            get_memory_mb()
        };

        let tip = format!(
            "Drop — {} ({:.1} / {:.1} MB)",
            if self.state.paused {
                "Paused 0% GPU"
            } else {
                "Active"
            },
            priv_mb,
            ws_mb
        );

        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.owner_hwnd,
                uID: TRAY_ICON_ID,
                uFlags: NIF_TIP,
                ..Default::default()
            };
            copy_wide_fixed(&mut nid.szTip, &tip);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &mut nid);
        }
    }
}

pub fn get_memory_mb() -> (f64, f64) {
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
            pmc.cb,
        )
        .is_ok()
        {
            let ws = pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
            let priv_b = pmc.PrivateUsage as f64 / (1024.0 * 1024.0);
            return (ws, priv_b);
        }
    }
    (0.0, 0.0)
}

fn create_drop_tray_icon() -> HICON {
    const SIZE: i32 = 32;
    let bi = BITMAPV5HEADER {
        bV5Size: std::mem::size_of::<BITMAPV5HEADER>() as u32,
        bV5Width: SIZE,
        bV5Height: -SIZE,
        bV5Planes: 1,
        bV5BitCount: 32,
        bV5Compression: BI_BITFIELDS,
        bV5RedMask: 0x00FF_0000,
        bV5GreenMask: 0x0000_FF00,
        bV5BlueMask: 0x0000_00FF,
        bV5AlphaMask: 0xFF00_0000,
        ..Default::default()
    };

    unsafe {
        let screen_dc = GetDC(None);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color_bmp = CreateDIBSection(
            screen_dc,
            &bi as *const BITMAPV5HEADER as *const _,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        );
        let _ = ReleaseDC(None, screen_dc);

        let Ok(color_bmp) = color_bmp else {
            return LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        };

        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE * SIZE) as usize);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let in_outer = (3..=28).contains(&x) && (3..=28).contains(&y);
                    let on_border = in_outer && (x <= 4 || x >= 27 || y <= 4 || y >= 27);
                    let in_inner = (11..=20).contains(&x) && (11..=20).contains(&y);
                    let px = if on_border || in_inner {
                        0xFFFF_FFFF
                    } else if in_outer {
                        0xFF0D_0D0F
                    } else {
                        0x0000_0000
                    };
                    pixels[(y * SIZE + x) as usize] = px;
                }
            }
        }

        let mask_bmp = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&ii).unwrap_or_else(|_| {
            LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
        });
        let _ = DeleteObject(color_bmp);
        if !mask_bmp.0.is_null() {
            let _ = DeleteObject(mask_bmp);
        }
        icon
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide_fixed(dst: &mut [u16], src: &str) {
    dst.fill(0);
    for (i, ch) in src.encode_utf16().take(dst.len().saturating_sub(1)).enumerate() {
        dst[i] = ch;
    }
}
