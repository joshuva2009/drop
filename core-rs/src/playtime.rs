use crate::logging::{drop_data_root, log_warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PlayTimeRecord {
    pub exe_name: String,
    pub display_name: String,
    pub today_sec: u64,
    pub total_sec: u64,
    pub last_seen_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PlayTimeStore {
    daily_date: String,
    apps: HashMap<String, PlayTimeRecord>,
}

pub struct PlayTimeTracker {
    store: PlayTimeStore,
    current_exe: String,
    current_display: String,
    segment_start_ms: u64,
    dirty: bool,
}

impl PlayTimeTracker {
    pub fn new() -> Self {
        let mut store = load_store();
        let today = today_iso();
        if store.daily_date != today {
            for r in store.apps.values_mut() {
                r.today_sec = 0;
            }
            store.daily_date = today;
        }
        Self {
            store,
            current_exe: String::new(),
            current_display: String::new(),
            segment_start_ms: unsafe { GetTickCount64() },
            dirty: false,
        }
    }

    pub fn on_foreground_changed(&mut self, locked: bool) {
        self.flush_current(locked);
        if locked {
            self.current_exe.clear();
            self.current_display.clear();
            return;
        }
        if let Some((exe, display)) = query_foreground_app() {
            if is_ignored_shell_exe(&exe) {
                self.current_exe.clear();
                self.current_display.clear();
            } else {
                self.current_exe = exe;
                self.current_display = display;
                self.segment_start_ms = unsafe { GetTickCount64() };
            }
        } else {
            self.current_exe.clear();
            self.current_display.clear();
        }
    }

    pub fn on_session_lock_changed(&mut self, locked: bool) {
        if locked {
            self.flush_current(false);
            self.current_exe.clear();
            self.current_display.clear();
            self.save_if_dirty();
        } else {
            self.on_foreground_changed(false);
        }
    }

    pub fn flush_current(&mut self, locked: bool) {
        let now = unsafe { GetTickCount64() };
        if locked || self.current_exe.is_empty() {
            self.segment_start_ms = now;
            return;
        }
        let elapsed_ms = now.saturating_sub(self.segment_start_ms);
        self.segment_start_ms = now;
        let elapsed_sec = (elapsed_ms / 1000).min(1800);
        if elapsed_sec == 0 {
            return;
        }

        let today = today_iso();
        if self.store.daily_date != today {
            for r in self.store.apps.values_mut() {
                r.today_sec = 0;
            }
            self.store.daily_date = today;
        }

        let key = self.current_exe.to_ascii_lowercase();
        let entry = self
            .store
            .apps
            .entry(key.clone())
            .or_insert_with(|| PlayTimeRecord {
                exe_name: self.current_exe.clone(),
                display_name: self.current_display.clone(),
                today_sec: 0,
                total_sec: 0,
                last_seen_unix: 0,
            });
        entry.today_sec = entry.today_sec.saturating_add(elapsed_sec);
        entry.total_sec = entry.total_sec.saturating_add(elapsed_sec);
        entry.last_seen_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.dirty = true;
    }

    pub fn save_if_dirty(&mut self) {
        if self.dirty {
            save_store(&self.store);
            self.dirty = false;
        }
    }

    pub fn reset(&mut self) {
        self.store.apps.clear();
        self.store.daily_date = today_iso();
        self.segment_start_ms = unsafe { GetTickCount64() };
        self.dirty = true;
        self.save_if_dirty();
    }

    pub fn snapshot(&mut self, locked: bool) -> (Vec<PlayTimeRecord>, u64) {
        self.flush_current(locked);
        let mut list: Vec<PlayTimeRecord> = self.store.apps.values().cloned().collect();
        list.sort_by(|a, b| b.today_sec.cmp(&a.today_sec).then(b.total_sec.cmp(&a.total_sec)));
        let total_today: u64 = list.iter().map(|r| r.today_sec).sum();
        list.truncate(12);
        (list, total_today)
    }

    pub fn top_summary_rows(&self) -> Vec<(String, String, f32)> {
        let mut list: Vec<&PlayTimeRecord> = self.store.apps.values().collect();
        list.sort_by(|a, b| b.today_sec.cmp(&a.today_sec).then(b.total_sec.cmp(&a.total_sec)));
        let top_val = list
            .first()
            .map(|r| r.today_sec.max(60))
            .unwrap_or(60) as f32;
        list.into_iter()
            .take(3)
            .map(|r| {
                let dur = format_duration(r.today_sec);
                let frac = (r.today_sec as f32 / top_val).clamp(0.08, 1.0);
                (r.display_name.clone(), dur, frac)
            })
            .collect()
    }
}

pub fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{secs}s")
    }
}

fn is_ignored_shell_exe(exe: &str) -> bool {
    matches!(
        exe.to_ascii_lowercase().as_str(),
        "explorer.exe"
            | "searchhost.exe"
            | "shellexperiencehost.exe"
            | "startmenuexperiencehost.exe"
            | "lockapp.exe"
            | "drop_core.exe"
            | "drop_studio.exe"
            | "dwm.exe"
    )
}

fn query_foreground_app() -> Option<(String, String)> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())?
            .to_string();
        let stem = Path::new(&full)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&exe);
        let nice = match stem.to_ascii_lowercase().as_str() {
            "code" => "VS Code".to_string(),
            "windowsterminal" | "wt" => "Terminal".to_string(),
            "chrome" => "Chrome".to_string(),
            "msedge" => "Edge".to_string(),
            "discord" => "Discord".to_string(),
            "spotify" => "Spotify".to_string(),
            _ => {
                let mut chs = stem.chars();
                match chs.next() {
                    Some(c) => format!("{}{}", c.to_ascii_uppercase(), chs.as_str()),
                    None => exe.clone(),
                }
            }
        };
        Some((exe, nice))
    }
}

fn today_iso() -> String {
    let lt = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", lt.wYear, lt.wMonth, lt.wDay)
}

fn playtime_path() -> PathBuf {
    drop_data_root().join("playtime.json")
}

fn load_store() -> PlayTimeStore {
    let path = playtime_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return PlayTimeStore {
            daily_date: today_iso(),
            apps: HashMap::new(),
        };
    };
    serde_json::from_str::<PlayTimeStore>(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
        log_warn(&format!("Failed reading playtime.json: {e}"));
        PlayTimeStore {
            daily_date: today_iso(),
            apps: HashMap::new(),
        }
    })
}

fn save_store(store: &PlayTimeStore) {
    let path = playtime_path();
    let tmp = drop_data_root().join("playtime.json.tmp");
    let Ok(pretty) = serde_json::to_string_pretty(store) else {
        return;
    };
    if fs::write(&tmp, pretty.as_bytes()).is_err() {
        return;
    }
    let tmp_w: Vec<u16> = tmp
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = MoveFileExW(
            PCWSTR(tmp_w.as_ptr()),
            PCWSTR(dst_w.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        );
    }
}
