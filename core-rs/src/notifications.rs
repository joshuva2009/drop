use crate::logging::{log_info, log_warn};
use drop_shared::NotificationsConfig;
use serde::Serialize;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, SetWinEventHook, TreeScope_Subtree, UnhookWinEvent,
    HWINEVENTHOOK, UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, PostMessageW, EVENT_OBJECT_SHOW,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
};
use windows::core::PWSTR;

pub const WM_NOTIFY_EVENT: u32 = WM_APP + 218;
pub const NOTIFY_EVT_NEW: usize = 1;
pub const NOTIFY_EVT_UPDATED: usize = 2;

const MAX_NOTIFICATIONS: usize = 30;
const OBJID_WINDOW: i32 = 0;

#[derive(Debug, Clone, Serialize)]
pub struct NotificationItem {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub body: String,
    pub timestamp_hhmm: String,
    pub unread: bool,
    #[serde(skip_serializing)]
    pub created_ms: u64,
}

#[derive(Default)]
struct HookBridge {
    controller_hwnd: isize,
    items: Option<Arc<Mutex<Vec<NotificationItem>>>>,
    enabled: bool,
    observe_os: bool,
    island_toasts: bool,
}

static HOOK_BRIDGE: OnceLock<Mutex<HookBridge>> = OnceLock::new();
static NEXT_NOTIFY_ID: AtomicU64 = AtomicU64::new(1);
static UIA_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

fn bridge_lock() -> &'static Mutex<HookBridge> {
    HOOK_BRIDGE.get_or_init(|| Mutex::new(HookBridge::default()))
}

pub struct NotificationsMirror {
    controller_hwnd: HWND,
    config: NotificationsConfig,
    items: Arc<Mutex<Vec<NotificationItem>>>,
    hook: Option<HWINEVENTHOOK>,
}

impl NotificationsMirror {
    pub fn new(config: NotificationsConfig) -> Self {
        Self {
            controller_hwnd: HWND::default(),
            config,
            items: Arc::new(Mutex::new(Vec::with_capacity(MAX_NOTIFICATIONS))),
            hook: None,
        }
    }

    pub fn initialize(&mut self, controller_hwnd: HWND) {
        self.controller_hwnd = controller_hwnd;
        if let Ok(mut b) = bridge_lock().lock() {
            b.controller_hwnd = controller_hwnd.0 as isize;
            b.items = Some(Arc::clone(&self.items));
            b.enabled = self.config.enabled;
            b.observe_os = self.config.observe_os_toasts;
            b.island_toasts = self.config.island_toasts;
        }
        self.sync_hook();
    }

    pub fn shared_items(&self) -> Arc<Mutex<Vec<NotificationItem>>> {
        Arc::clone(&self.items)
    }

    pub fn config(&self) -> NotificationsConfig {
        self.config.clone()
    }

    pub fn apply_config(&mut self, cfg: NotificationsConfig) {
        self.config = cfg;
        if let Ok(mut b) = bridge_lock().lock() {
            b.enabled = self.config.enabled;
            b.observe_os = self.config.observe_os_toasts;
            b.island_toasts = self.config.island_toasts;
        }
        self.sync_hook();
    }

    pub fn push(&self, app: &str, title: &str, body: &str) -> Option<NotificationItem> {
        if !self.config.enabled {
            return None;
        }
        let item = push_notification_shared(
            &self.items,
            self.controller_hwnd.0 as isize,
            app,
            title,
            body,
            self.config.island_toasts,
        );
        item
    }

    pub fn items(&self) -> Vec<NotificationItem> {
        self.items.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn unread_count(&self) -> usize {
        self.items
            .lock()
            .map(|g| g.iter().filter(|n| n.unread).count())
            .unwrap_or(0)
    }

    pub fn dismiss(&self, id: u64) -> bool {
        let Ok(mut g) = self.items.lock() else {
            return false;
        };
        let before = g.len();
        g.retain(|n| n.id != id);
        let removed = g.len() != before;
        if removed {
            post_notify_evt(self.controller_hwnd.0 as isize, NOTIFY_EVT_UPDATED);
        }
        removed
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.items.lock() {
            g.clear();
        }
        post_notify_evt(self.controller_hwnd.0 as isize, NOTIFY_EVT_UPDATED);
    }

    pub fn mark_all_read(&self) {
        if let Ok(mut g) = self.items.lock() {
            for item in g.iter_mut() {
                item.unread = false;
            }
        }
    }

    pub fn latest(&self) -> Option<NotificationItem> {
        self.items.lock().ok().and_then(|g| g.first().cloned())
    }

    pub fn shutdown(&mut self) {
        if let Some(h) = self.hook.take() {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
        if let Ok(mut b) = bridge_lock().lock() {
            b.controller_hwnd = 0;
            b.enabled = false;
            b.observe_os = false;
            b.items = None;
        }
        self.controller_hwnd = HWND::default();
    }

    fn sync_hook(&mut self) {
        let want_hook = self.config.enabled && self.config.observe_os_toasts;
        if want_hook && self.hook.is_none() {
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_SHOW,
                    EVENT_OBJECT_SHOW,
                    None,
                    Some(notify_winevent_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.is_invalid() {
                log_warn("NotificationsMirror: SetWinEventHook failed");
            } else {
                self.hook = Some(hook);
                log_info("NotificationsMirror: lazy OS toast observer armed");
            }
        } else if !want_hook {
            if let Some(h) = self.hook.take() {
                unsafe {
                    let _ = UnhookWinEvent(h);
                }
                log_info("NotificationsMirror: OS toast observer unhooked");
            }
        }
    }
}

pub fn push_notification_shared(
    items: &Arc<Mutex<Vec<NotificationItem>>>,
    hwnd_raw: isize,
    app: &str,
    title: &str,
    body: &str,
    trigger_toast: bool,
) -> Option<NotificationItem> {
    let clean_app = if app.trim().is_empty() {
        "System"
    } else {
        app.trim()
    };
    let clean_title = title.trim();
    let clean_body = body.trim();
    if clean_title.is_empty() && clean_body.is_empty() {
        return None;
    }

    let now_ms = unsafe { GetTickCount64() };
    let lt = unsafe { GetLocalTime() };
    let hhmm = format!("{:02}:{:02}", lt.wHour, lt.wMinute);

    let item = NotificationItem {
        id: NEXT_NOTIFY_ID.fetch_add(1, Ordering::Relaxed),
        app: clean_app.to_string(),
        title: if clean_title.is_empty() {
            clean_body.to_string()
        } else {
            clean_title.to_string()
        },
        body: clean_body.to_string(),
        timestamp_hhmm: hhmm,
        unread: true,
        created_ms: now_ms,
    };

    if let Ok(mut g) = items.lock() {
        if let Some(first) = g.first() {
            if first.app == item.app
                && first.title == item.title
                && first.body == item.body
                && now_ms.saturating_sub(first.created_ms) < 2000
            {
                return None;
            }
        }
        g.insert(0, item.clone());
        if g.len() > MAX_NOTIFICATIONS {
            g.truncate(MAX_NOTIFICATIONS);
        }
    }

    post_notify_evt(
        hwnd_raw,
        if trigger_toast {
            NOTIFY_EVT_NEW
        } else {
            NOTIFY_EVT_UPDATED
        },
    );
    Some(item)
}

fn post_notify_evt(hwnd_raw: isize, evt: usize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut c_void),
                WM_NOTIFY_EVENT,
                WPARAM(evt),
                LPARAM(0),
            );
        }
    }
}

unsafe extern "system" fn notify_winevent_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW || hwnd.0.is_null() {
        return;
    }

    let mut cls_buf = [0u16; 64];
    let cls_len = GetClassNameW(hwnd, &mut cls_buf) as usize;
    if cls_len == 0 {
        return;
    }
    let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
    if cls != "Windows.UI.Core.CoreWindow" {
        return;
    }

    let mut title_buf = [0u16; 128];
    let t_len = GetWindowTextW(hwnd, &mut title_buf) as usize;
    let w_title = String::from_utf16_lossy(&title_buf[..t_len]);
    let is_toast_host = w_title.to_ascii_lowercase().contains("notification")
        || is_shell_experience_host(hwnd);
    if !is_toast_host {
        return;
    }

    if UIA_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let hwnd_raw = hwnd.0 as isize;
    thread::spawn(move || {
        extract_toast_uia(hwnd_raw);
        UIA_IN_FLIGHT.store(false, Ordering::Release);
    });
}

unsafe fn is_shell_experience_host(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return false;
    }
    let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        proc_h,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(proc_h);
    if !ok || len == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
    path.ends_with("shellexperiencehost.exe")
}

fn extract_toast_uia(hwnd_raw: isize) {
    thread::sleep(Duration::from_millis(140));
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let texts = read_uia_texts(HWND(hwnd_raw as *mut c_void));
        CoUninitialize();

        if texts.is_empty() {
            return;
        }
        let (app, title, body) = match texts.len() {
            1 => ("Windows", texts[0].as_str(), ""),
            2 => ("Windows", texts[0].as_str(), texts[1].as_str()),
            _ => (texts[0].as_str(), texts[1].as_str(), texts[2].as_str()),
        };

        if let Ok(b) = bridge_lock().lock() {
            if b.enabled && b.observe_os {
                if let Some(ref items) = b.items {
                    push_notification_shared(
                        items,
                        b.controller_hwnd,
                        app,
                        title,
                        body,
                        b.island_toasts,
                    );
                }
            }
        }
    }
}

unsafe fn read_uia_texts(hwnd: HWND) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(uia): Result<IUIAutomation, _> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
        return out;
    };
    let Ok(root) = uia.ElementFromHandle(hwnd) else {
        return out;
    };
    let Ok(cond) = uia.CreateTrueCondition() else {
        return out;
    };
    let Ok(arr) = root.FindAll(TreeScope_Subtree, &cond) else {
        return out;
    };
    let count = arr.Length().unwrap_or(0).min(24);
    for i in 0..count {
        if let Ok(el) = arr.GetElement(i) {
            if el.CurrentControlType().ok() == Some(UIA_TextControlTypeId) {
                if let Ok(name) = el.CurrentName() {
                    let s = name.to_string().trim().to_string();
                    if !s.is_empty()
                        && !s.eq_ignore_ascii_case("New notification")
                        && !out.contains(&s)
                    {
                        out.push(s);
                        if out.len() >= 4 {
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}
