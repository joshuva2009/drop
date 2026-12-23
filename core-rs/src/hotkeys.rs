use crate::logging::{log_info, log_warn};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};

pub const HOTKEY_PAUSE: i32 = 1;
pub const HOTKEY_LOCK: i32 = 2;
pub const HOTKEY_NEXT: i32 = 3;
pub const HOTKEY_ISLAND: i32 = 4;
pub const HOTKEY_MIC_MUTE: i32 = 5;
pub const HOTKEY_GAME_STRIP: i32 = 6;
pub const HOTKEY_RESTORE_TASKBAR: i32 = 7;
pub const HOTKEY_START_MENU: i32 = 8;
pub const HOTKEY_PEEK_WIDGETS: i32 = 9;

const VK_P: u32 = 0x50;
const VK_L: u32 = 0x4C;
const VK_N: u32 = 0x4E;
const VK_I: u32 = 0x49;
const VK_M: u32 = 0x4D;
const VK_G: u32 = 0x47;
const VK_T: u32 = 0x54;
const VK_W: u32 = 0x57;
const VK_SPACE: u32 = 0x20;

pub struct GlobalHotkeys {
    hwnd: HWND,
    enabled: bool,
    emergency_taskbar: bool,
    peek_widgets: bool,
    registered_ids: Vec<i32>,
}

impl GlobalHotkeys {
    pub fn new() -> Self {
        Self {
            hwnd: HWND::default(),
            enabled: true,
            emergency_taskbar: false,
            peek_widgets: true,
            registered_ids: Vec::new(),
        }
    }

    pub fn initialize(&mut self, hwnd: HWND, enabled: bool) {
        self.hwnd = hwnd;
        self.set_enabled(enabled);
    }

    pub fn set_peek_hotkey(&mut self, peek_enabled: bool) {
        self.peek_widgets = peek_enabled;
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_PEEK_WIDGETS);
            if peek_enabled && self.enabled {
                let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                if RegisterHotKey(self.hwnd, HOTKEY_PEEK_WIDGETS, mods, VK_W).is_ok() {
                    log_info("Registered global hotkey Ctrl+Alt+W (Desktop Peek)");
                } else {
                    log_warn("Global hotkey Ctrl+Alt+W is already claimed by another app; skipping");
                }
            }
        }
    }

    pub fn set_emergency_taskbar_hotkey(&mut self, taskbar_enabled: bool) {
        self.emergency_taskbar = taskbar_enabled;
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_RESTORE_TASKBAR);
            if taskbar_enabled {
                let mods = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
                if RegisterHotKey(self.hwnd, HOTKEY_RESTORE_TASKBAR, mods, VK_T).is_ok() {
                    log_info("Registered emergency hotkey Ctrl+Alt+Shift+T");
                } else {
                    log_warn("Emergency hotkey Ctrl+Alt+Shift+T unavailable");
                }
            }
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.unregister_all();
        self.enabled = enabled;
        if !enabled || self.hwnd.0.is_null() {
            return;
        }

        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        let bindings = [
            (HOTKEY_PAUSE, VK_P, "Ctrl+Alt+P"),
            (HOTKEY_LOCK, VK_L, "Ctrl+Alt+L"),
            (HOTKEY_NEXT, VK_N, "Ctrl+Alt+N"),
            (HOTKEY_ISLAND, VK_I, "Ctrl+Alt+I"),
            (HOTKEY_MIC_MUTE, VK_M, "Ctrl+Alt+M"),
            (HOTKEY_GAME_STRIP, VK_G, "Ctrl+Alt+G"),
            (HOTKEY_START_MENU, VK_SPACE, "Ctrl+Alt+Space"),
        ];

        for (id, vk, label) in bindings {
            unsafe {
                if RegisterHotKey(self.hwnd, id, mods, vk).is_ok() {
                    self.registered_ids.push(id);
                    log_info(&format!("Registered global hotkey {label}"));
                } else {
                    log_warn(&format!(
                        "Global hotkey {label} is already claimed by another app; skipping"
                    ));
                }
            }
        }
        if self.emergency_taskbar {
            self.set_emergency_taskbar_hotkey(true);
        }
        if self.peek_widgets {
            self.set_peek_hotkey(true);
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn shutdown(&mut self) {
        self.unregister_all();
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, HOTKEY_RESTORE_TASKBAR);
                let _ = UnregisterHotKey(self.hwnd, HOTKEY_PEEK_WIDGETS);
            }
        }
        self.hwnd = HWND::default();
    }

    fn unregister_all(&mut self) {
        if self.hwnd.0.is_null() {
            self.registered_ids.clear();
            return;
        }
        for id in self.registered_ids.drain(..) {
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, id);
            }
        }
    }
}
