use super::bluetooth_battery::{collect_battery_devices, BatteryDevice};
use super::http_client::http_get;
use super::ics_parser::{load_ics_events, now_unix_epoch_sec, UpcomingEvent};
use super::storage::{widgets_store_dir, write_json_atomic};
use super::weather_cache::{
    coord_key, fetch_open_meteo, is_fresh, load_cached_weather, WeatherData,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::thread;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::NetworkManagement::IpHelper::{GetIfTable, MIB_IFTABLE, MIB_IF_TYPE_LOOPBACK};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const GITHUB_CACHE_FILE: &str = "github_cache.json";
const MAX_GITHUB_AGE_SEC: u64 = 3_600; // 60 minutes

#[derive(Debug, Clone, Default)]
pub struct BusSubscriptions {
    pub telemetry: bool,
    pub network: bool,
    pub drives: bool,
    pub weather_coords: Vec<(f64, f64, String)>,
    pub batteries: bool,
    pub github_users: Vec<String>,
    pub ics_sources: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct SystemTelemetry {
    pub cpu_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_pct: f32,
    pub gpu_vram_pct: u32,
    pub uptime_sec: u64,
    pub cpu_history: [f32; 32],
}

#[derive(Debug, Clone, Default)]
pub struct NetworkCounters {
    pub down_kbps: f32,
    pub up_kbps: f32,
    pub down_history: [f32; 32],
    pub up_history: [f32; 32],
    pub peak_kbps: f32,
    pub session_rx_mb: f32,
    pub session_tx_mb: f32,
}

#[derive(Debug, Clone)]
pub struct DriveSpaceInfo {
    pub letter: String,
    pub label: String,
    pub free_gb: f32,
    pub used_gb: f32,
    pub total_gb: f32,
    pub used_pct: f32,
    pub root_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GithubDayCell {
    pub date: String,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GithubContribData {
    pub username: String,
    pub total_contributions: u32,
    pub current_streak: u32,
    pub cells: Vec<GithubDayCell>,
    pub fetched_epoch_sec: u64,
    pub status_label: String,
}

pub enum PendingBusUpdate {
    Weather(WeatherData),
    Github(GithubContribData),
    Ics(String, Vec<UpcomingEvent>),
}

pub struct WidgetDataBus {
    controller_hwnd: HWND,
    ready_msg: u32,
    subs: BusSubscriptions,

    pub telemetry: SystemTelemetry,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,

    pub network: NetworkCounters,
    prev_net_in: u64,
    prev_net_out: u64,
    prev_net_ms: u64,
    base_net_in: u64,
    base_net_out: u64,
    has_prev_net: bool,

    pub drives: Vec<DriveSpaceInfo>,
    pub batteries: Vec<BatteryDevice>,
    last_battery_epoch: u64,

    pub weather_by_key: std::collections::HashMap<String, WeatherData>,
    in_flight_weather: HashSet<String>,

    pub github_by_user: std::collections::HashMap<String, GithubContribData>,
    in_flight_github: HashSet<String>,

    pub ics_events_by_source: std::collections::HashMap<String, Vec<UpcomingEvent>>,
    in_flight_ics: HashSet<String>,
    last_ics_epoch: u64,
}

impl WidgetDataBus {
    pub fn new(ready_msg: u32) -> Self {
        Self {
            controller_hwnd: HWND::default(),
            ready_msg,
            subs: BusSubscriptions::default(),
            telemetry: SystemTelemetry::default(),
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            network: NetworkCounters::default(),
            prev_net_in: 0,
            prev_net_out: 0,
            prev_net_ms: 0,
            base_net_in: 0,
            base_net_out: 0,
            has_prev_net: false,
            drives: Vec::new(),
            batteries: Vec::new(),
            last_battery_epoch: 0,
            weather_by_key: std::collections::HashMap::new(),
            in_flight_weather: HashSet::new(),
            github_by_user: std::collections::HashMap::new(),
            in_flight_github: HashSet::new(),
            ics_events_by_source: std::collections::HashMap::new(),
            in_flight_ics: HashSet::new(),
            last_ics_epoch: 0,
        }
    }

    pub fn set_controller_hwnd(&mut self, hwnd: HWND) {
        self.controller_hwnd = hwnd;
    }

    pub fn update_subscriptions(&mut self, subs: BusSubscriptions) {
        self.subs = subs;
        if self.subs.telemetry {
            self.poll_telemetry();
        }
        if self.subs.network {
            self.poll_network();
        }
        if self.subs.drives && self.drives.is_empty() {
            self.poll_drives();
        }
        if self.subs.batteries && self.batteries.is_empty() {
            self.poll_batteries();
        }
        for (lat, lon, city) in self.subs.weather_coords.clone() {
            let key = coord_key(lat, lon);
            let entry = self
                .weather_by_key
                .entry(key.clone())
                .or_insert_with(|| load_cached_weather(lat, lon, &city));
            if !city.trim().is_empty() && entry.city != city {
                entry.city = city.clone();
            }
            if !is_fresh(entry) {
                self.trigger_weather_fetch(lat, lon, &city);
            }
        }
        for user in self.subs.github_users.clone() {
            let trimmed = user.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            let entry = self
                .github_by_user
                .entry(trimmed.clone())
                .or_insert_with(|| load_cached_github(&trimmed));
            let age = now_unix_epoch_sec().saturating_sub(entry.fetched_epoch_sec);
            if entry.fetched_epoch_sec == 0 || age >= MAX_GITHUB_AGE_SEC {
                self.trigger_github_fetch(&trimmed);
            }
        }
        for (path, url) in self.subs.ics_sources.clone() {
            let key = format!("{path}|{url}");
            if key == "|" {
                continue;
            }
            if !self.ics_events_by_source.contains_key(&key) {
                self.trigger_ics_fetch(&path, &url);
            }
        }
    }

    pub fn on_second_tick(&mut self) {
        if self.subs.telemetry {
            self.poll_telemetry();
        }
        if self.subs.network {
            self.poll_network();
        }
    }

    pub fn on_slow_tick(&mut self) {
        if self.subs.drives {
            self.poll_drives();
        }
        let now = now_unix_epoch_sec();
        if self.subs.batteries && now.saturating_sub(self.last_battery_epoch) >= 55 {
            self.poll_batteries();
        }
        for (lat, lon, city) in self.subs.weather_coords.clone() {
            let key = coord_key(lat, lon);
            let fresh = self.weather_by_key.get(&key).map(is_fresh).unwrap_or(false);
            if !fresh {
                self.trigger_weather_fetch(lat, lon, &city);
            }
        }
        for user in self.subs.github_users.clone() {
            let trimmed = user.trim();
            if trimmed.is_empty() {
                continue;
            }
            let age = self
                .github_by_user
                .get(trimmed)
                .map(|g| now.saturating_sub(g.fetched_epoch_sec))
                .unwrap_or(u64::MAX);
            if age >= MAX_GITHUB_AGE_SEC {
                self.trigger_github_fetch(trimmed);
            }
        }
        if !self.subs.ics_sources.is_empty() && now.saturating_sub(self.last_ics_epoch) >= 900 {
            self.last_ics_epoch = now;
            for (path, url) in self.subs.ics_sources.clone() {
                if !path.is_empty() || !url.is_empty() {
                    self.trigger_ics_fetch(&path, &url);
                }
            }
        }
    }

    pub fn weather_for(&self, lat: f64, lon: f64, city: &str) -> WeatherData {
        let key = coord_key(lat, lon);
        self.weather_by_key
            .get(&key)
            .cloned()
            .unwrap_or_else(|| load_cached_weather(lat, lon, city))
    }

    pub fn github_for(&self, user: &str) -> GithubContribData {
        let trimmed = user.trim();
        if trimmed.is_empty() {
            return GithubContribData {
                status_label: "Set GitHub username".to_string(),
                ..Default::default()
            };
        }
        self.github_by_user
            .get(trimmed)
            .cloned()
            .unwrap_or_else(|| load_cached_github(trimmed))
    }

    pub fn ics_for(&self, path: &str, url: &str) -> Vec<UpcomingEvent> {
        let key = format!("{path}|{url}");
        self.ics_events_by_source
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    pub fn trigger_weather_fetch(&mut self, lat: f64, lon: f64, city: &str) {
        let key = coord_key(lat, lon);
        if !self.in_flight_weather.insert(key) {
            return;
        }
        let hwnd_raw = self.controller_hwnd.0 as isize;
        let msg = self.ready_msg;
        let city_s = city.to_string();
        thread::spawn(move || {
            let res = fetch_open_meteo(lat, lon, &city_s);
            let data = res.unwrap_or_else(|_| {
                let mut cached = load_cached_weather(lat, lon, &city_s);
                cached.stale = true;
                cached
            });
            post_bus_update(hwnd_raw, msg, PendingBusUpdate::Weather(data));
        });
    }

    pub fn trigger_github_fetch(&mut self, username: &str) {
        let user = username.trim().to_string();
        if user.is_empty() || !self.in_flight_github.insert(user.clone()) {
            return;
        }
        let hwnd_raw = self.controller_hwnd.0 as isize;
        let msg = self.ready_msg;
        thread::spawn(move || {
            let data = fetch_github_contributions(&user).unwrap_or_else(|_| {
                let mut c = load_cached_github(&user);
                if c.fetched_epoch_sec == 0 {
                    c.status_label = "Offline".to_string();
                } else {
                    c.status_label = "Cached".to_string();
                }
                c
            });
            post_bus_update(hwnd_raw, msg, PendingBusUpdate::Github(data));
        });
    }

    pub fn trigger_ics_fetch(&mut self, path: &str, url: &str) {
        let key = format!("{path}|{url}");
        if key == "|" || !self.in_flight_ics.insert(key.clone()) {
            return;
        }
        let p = path.to_string();
        let u = url.to_string();
        let hwnd_raw = self.controller_hwnd.0 as isize;
        let msg = self.ready_msg;
        thread::spawn(move || {
            let events = load_ics_events(&p, &u).unwrap_or_default();
            post_bus_update(hwnd_raw, msg, PendingBusUpdate::Ics(key, events));
        });
    }

    pub fn apply_async_update(&mut self, upd: PendingBusUpdate) -> &'static str {
        match upd {
            PendingBusUpdate::Weather(w) => {
                self.in_flight_weather.remove(&w.key);
                self.weather_by_key.insert(w.key.clone(), w);
                "weather"
            }
            PendingBusUpdate::Github(g) => {
                self.in_flight_github.remove(&g.username);
                self.github_by_user.insert(g.username.clone(), g);
                "github"
            }
            PendingBusUpdate::Ics(key, evs) => {
                self.in_flight_ics.remove(&key);
                self.ics_events_by_source.insert(key, evs);
                "calendar"
            }
        }
    }

    pub fn poll_batteries(&mut self) {
        self.last_battery_epoch = now_unix_epoch_sec();
        self.batteries = collect_battery_devices();
    }

    pub fn poll_telemetry(&mut self) {
        let mut idle_ft = FILETIME::default();
        let mut kernel_ft = FILETIME::default();
        let mut user_ft = FILETIME::default();
        if unsafe { GetSystemTimes(Some(&mut idle_ft), Some(&mut kernel_ft), Some(&mut user_ft)) }
            .is_ok()
        {
            let idle = ft_to_u64(idle_ft);
            let kernel = ft_to_u64(kernel_ft);
            let user = ft_to_u64(user_ft);
            if self.has_prev_cpu {
                let d_idle = idle.saturating_sub(self.prev_idle);
                let d_total = kernel
                    .saturating_sub(self.prev_kernel)
                    .saturating_add(user.saturating_sub(self.prev_user));
                if d_total > 0 {
                    let busy = d_total.saturating_sub(d_idle);
                    let pct = ((busy as f32 * 100.0) / d_total as f32).clamp(0.0, 100.0);
                    self.telemetry.cpu_pct = pct;
                    self.telemetry.cpu_history.rotate_left(1);
                    self.telemetry.cpu_history[31] = pct;
                }
            }
            self.prev_idle = idle;
            self.prev_kernel = kernel;
            self.prev_user = user;
            self.has_prev_cpu = true;
        }

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            let total_gb = mem.ullTotalPhys as f32 / (1024.0 * 1024.0 * 1024.0);
            let used_gb =
                mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys) as f32 / (1024.0 * 1024.0 * 1024.0);
            self.telemetry.ram_total_gb = total_gb;
            self.telemetry.ram_used_gb = used_gb;
            self.telemetry.ram_pct = mem.dwMemoryLoad as f32;
        }

        self.telemetry.uptime_sec = unsafe { GetTickCount64() } / 1000;
        self.telemetry.gpu_vram_pct = query_gpu_vram_pct();
    }

    pub fn poll_network(&mut self) {
        let mut size: u32 = 0;
        let first = unsafe { GetIfTable(None, &mut size, false) };
        if first != 122 && first != 0 {
            return;
        }
        if size < std::mem::size_of::<MIB_IFTABLE>() as u32 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let table_ptr = buf.as_mut_ptr() as *mut MIB_IFTABLE;
        if unsafe { GetIfTable(Some(table_ptr), &mut size, false) } != 0 {
            return;
        }
        let (in_bytes, out_bytes) = unsafe {
            let count = (*table_ptr).dwNumEntries as usize;
            let rows = std::slice::from_raw_parts((*table_ptr).table.as_ptr(), count);
            let mut sum_in = 0u64;
            let mut sum_out = 0u64;
            for r in rows {
                if r.dwType == MIB_IF_TYPE_LOOPBACK {
                    continue;
                }
                sum_in = sum_in.saturating_add(r.dwInOctets as u64);
                sum_out = sum_out.saturating_add(r.dwOutOctets as u64);
            }
            (sum_in, sum_out)
        };
        let now_ms = unsafe { GetTickCount64() };
        if self.has_prev_net {
            let dt_s = ((now_ms.saturating_sub(self.prev_net_ms)) as f32 / 1000.0).max(0.25);
            let down_k = (in_bytes.saturating_sub(self.prev_net_in) as f32 / 1024.0) / dt_s;
            let up_k = (out_bytes.saturating_sub(self.prev_net_out) as f32 / 1024.0) / dt_s;
            self.network.down_kbps = down_k;
            self.network.up_kbps = up_k;
            self.network.down_history.rotate_left(1);
            self.network.down_history[31] = down_k;
            self.network.up_history.rotate_left(1);
            self.network.up_history[31] = up_k;
            self.network.peak_kbps = self.network.peak_kbps.max(down_k).max(up_k).max(16.0);
            self.network.session_rx_mb =
                in_bytes.saturating_sub(self.base_net_in) as f32 / (1024.0 * 1024.0);
            self.network.session_tx_mb =
                out_bytes.saturating_sub(self.base_net_out) as f32 / (1024.0 * 1024.0);
        } else {
            self.base_net_in = in_bytes;
            self.base_net_out = out_bytes;
        }
        self.prev_net_in = in_bytes;
        self.prev_net_out = out_bytes;
        self.prev_net_ms = now_ms;
        self.has_prev_net = true;
    }

    pub fn poll_drives(&mut self) {
        let mask = unsafe { GetLogicalDrives() };
        let mut list = Vec::new();
        for bit in 0..26u32 {
            if (mask & (1 << bit)) == 0 {
                continue;
            }
            let letter = (b'A' + bit as u8) as char;
            let root = format!("{letter}:\\");
            let root_w: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            let dtype = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
            // 3 = DRIVE_FIXED, 2 = DRIVE_REMOVABLE
            if dtype != 3 && dtype != 2 {
                continue;
            }
            let mut free_avail = 0u64;
            let mut total_bytes = 0u64;
            let mut total_free = 0u64;
            let ok = unsafe {
                GetDiskFreeSpaceExW(
                    PCWSTR(root_w.as_ptr()),
                    Some(&mut free_avail),
                    Some(&mut total_bytes),
                    Some(&mut total_free),
                )
                .is_ok()
            };
            if !ok || total_bytes == 0 {
                continue;
            }
            let mut vol_name = [0u16; 64];
            let has_label = unsafe {
                GetVolumeInformationW(
                    PCWSTR(root_w.as_ptr()),
                    Some(&mut vol_name),
                    None,
                    None,
                    None,
                    None,
                )
                .is_ok()
            };
            let label_raw = if has_label {
                let end = vol_name.iter().position(|&c| c == 0).unwrap_or(vol_name.len());
                String::from_utf16_lossy(&vol_name[..end]).trim().to_string()
            } else {
                String::new()
            };
            let label = if label_raw.is_empty() {
                if letter == 'C' {
                    "System".to_string()
                } else {
                    "Local Disk".to_string()
                }
            } else {
                label_raw
            };
            let total_gb = total_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
            let free_gb = total_free as f32 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = (total_gb - free_gb).max(0.0);
            let used_pct = ((used_gb / total_gb) * 100.0).clamp(0.0, 100.0);
            list.push(DriveSpaceInfo {
                letter: format!("{letter}:"),
                label,
                free_gb,
                used_gb,
                total_gb,
                used_pct,
                root_path: root,
            });
            if list.len() >= 4 {
                break;
            }
        }
        self.drives = list;
    }
}

fn post_bus_update(hwnd_raw: isize, msg: u32, upd: PendingBusUpdate) {
    if hwnd_raw == 0 {
        return;
    }
    let ptr = Box::into_raw(Box::new(upd));
    unsafe {
        if PostMessageW(HWND(hwnd_raw as *mut c_void), msg, WPARAM(0), LPARAM(ptr as isize))
            .is_err()
        {
            drop(Box::from_raw(ptr));
        }
    }
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn query_gpu_vram_pct() -> u32 {
    unsafe {
        let Ok(fac) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return 0;
        };
        let Ok(adp1) = fac.EnumAdapters1(0) else {
            return 0;
        };
        let Ok(adp3) = adp1.cast::<IDXGIAdapter3>() else {
            return 0;
        };
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        if adp3
            .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
            .is_ok()
            && info.Budget > 0
        {
            ((info.CurrentUsage.saturating_mul(100)) / info.Budget).min(100) as u32
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct GithubDiskCache {
    users: std::collections::HashMap<String, GithubContribData>,
}

fn load_cached_github(username: &str) -> GithubContribData {
    let path = widgets_store_dir().join(GITHUB_CACHE_FILE);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(disk) = serde_json::from_str::<GithubDiskCache>(&raw) {
            if let Some(found) = disk.users.get(username) {
                return found.clone();
            }
        }
    }
    GithubContribData {
        username: username.to_string(),
        status_label: "Syncing...".to_string(),
        ..Default::default()
    }
}

fn save_cached_github(data: &GithubContribData) {
    let path = widgets_store_dir().join(GITHUB_CACHE_FILE);
    let mut disk = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<GithubDiskCache>(&s).ok())
        .unwrap_or_default();
    disk.users.insert(data.username.clone(), data.clone());
    while disk.users.len() > 6 {
        if let Some(k) = disk.users.keys().next().cloned() {
            disk.users.remove(&k);
        } else {
            break;
        }
    }
    write_json_atomic(&path, &disk);
}

fn fetch_github_contributions(username: &str) -> Result<GithubContribData, String> {
    let url = format!("https://github.com/users/{username}/contributions");
    let (status, html) = http_get(&url, 512 * 1024)?;
    if !(200..300).contains(&status) {
        return Err(format!("GitHub HTTP {status}"));
    }

    let mut cells: Vec<GithubDayCell> = Vec::new();
    // Parse tags containing data-date="YYYY-MM-DD" and data-level="0..4"
    let mut cursor = 0usize;
    while let Some(rel_idx) = html[cursor..].find("data-date=\"") {
        let start = cursor + rel_idx + 11;
        let Some(end_rel) = html[start..].find('"') else {
            break;
        };
        let date = html[start..start + end_rel].to_string();
        let snippet_end = (start + end_rel + 120).min(html.len());
        let snippet = &html[cursor + rel_idx..snippet_end];
        let level = if let Some(lvl_idx) = snippet.find("data-level=\"") {
            let l_start = lvl_idx + 12;
            snippet
                .get(l_start..l_start + 1)
                .and_then(|c| c.parse::<u8>().ok())
                .unwrap_or(0)
                .min(4)
        } else {
            0
        };
        cells.push(GithubDayCell { date, level });
        cursor = start + end_rel;
    }

    cells.sort_by(|a, b| a.date.cmp(&b.date));
    let keep = 26 * 7; // last 182 days (26 weeks)
    if cells.len() > keep {
        let drain_n = cells.len() - keep;
        cells.drain(0..drain_n);
    }

    // Extract total contribution headline if present ("X contributions in the last year")
    let total = extract_github_total(&html).unwrap_or_else(|| {
        cells
            .iter()
            .map(|c| match c.level {
                1 => 1,
                2 => 3,
                3 => 6,
                4 => 10,
                _ => 0,
            })
            .sum()
    });

    // Compute active streak from tail (allow today to be 0 if yesterday > 0)
    let mut streak = 0u32;
    for (idx, cell) in cells.iter().rev().enumerate() {
        if cell.level > 0 {
            streak += 1;
        } else if idx == 0 {
            continue;
        } else {
            break;
        }
    }

    let data = GithubContribData {
        username: username.to_string(),
        total_contributions: total,
        current_streak: streak,
        cells,
        fetched_epoch_sec: now_unix_epoch_sec(),
        status_label: "Live".to_string(),
    };
    save_cached_github(&data);
    Ok(data)
}

fn extract_github_total(html: &str) -> Option<u32> {
    let idx = html.find("contribution")?;
    let win_start = idx.saturating_sub(36);
    let slice = &html[win_start..idx];
    let digits: String = slice
        .chars()
        .rev()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u32>().ok()
}
