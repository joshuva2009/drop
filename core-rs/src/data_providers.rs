use crate::media_controller::{winhttp_get_https, MediaSnapshot};
use drop_shared::{PackContext, WidgetProvidersConfig};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use windows::core::Interface;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, FILETIME, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::NetworkManagement::IpHelper::{GetIfTable, MIB_IFTABLE, MIB_IF_TYPE_LOOPBACK};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GetSystemTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP};

pub const SYSTEM_POLL_TIMER_ID: usize = 1003;
pub const WEATHER_POLL_TIMER_ID: usize = 3022;
pub const BATTERY_POLL_TIMER_ID: usize = 3023;
pub const GITHUB_POLL_TIMER_ID: usize = 3024;
pub const SOCIAL_POLL_TIMER_ID: usize = 3051;
pub const TICKER_POLL_TIMER_ID: usize = 3052;
pub const WM_PROVIDER_UPDATED: u32 = WM_APP + 204;

#[derive(Debug, Clone)]
pub struct SocialSnapshot {
    pub platform: String,
    pub label: String,
    pub handle: String,
    pub count: u64,
    pub count_display: String,
}

impl Default for SocialSnapshot {
    fn default() -> Self {
        Self {
            platform: "github".to_string(),
            label: "FOLLOWERS".to_string(),
            handle: "@octocat".to_string(),
            count: 0,
            count_display: "--".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TickerSnapshot {
    pub symbol: String,
    pub price: String,
    pub delta_pct: String,
    pub positive: bool,
}

impl Default for TickerSnapshot {
    fn default() -> Self {
        Self {
            symbol: "BTC".to_string(),
            price: "--.--".to_string(),
            delta_pct: "0.0%".to_string(),
            positive: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub temp: String,
    pub condition: String,
}

impl Default for WeatherSnapshot {
    fn default() -> Self {
        Self {
            temp: "--°C".to_string(),
            condition: "Offline".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GithubSnapshot {
    pub repos: String,
    pub followers: String,
    pub summary: String,
}

impl Default for GithubSnapshot {
    fn default() -> Self {
        Self {
            repos: "--".to_string(),
            followers: "--".to_string(),
            summary: "Offline".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub cpu_pct: u32,
    pub ram_used_mb: u64,
    pub ram_pct: u32,
    pub battery_pct: u32,
    pub gpu_vram_pct: u32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub net_history: [f32; 16],
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            cpu_pct: 0,
            ram_used_mb: 0,
            ram_pct: 0,
            battery_pct: 100,
            gpu_vram_pct: 0,
            net_down_kbps: 0.0,
            net_up_kbps: 0.0,
            net_history: [0.0; 16],
        }
    }
}

pub struct DataProviders {
    controller_hwnd: HWND,
    pack_context: PackContext,
    providers_config: WidgetProvidersConfig,

    clock_refs: usize,
    pack_refs: usize,
    countdown_refs: usize,
    media_refs: usize,
    system_refs: usize,
    weather_refs: usize,
    battery_refs: usize,
    github_refs: usize,
    visualizer_refs: usize,
    gif_refs: usize,
    playtime_refs: usize,
    social_refs: usize,
    ticker_refs: usize,

    media_snapshot: Arc<Mutex<MediaSnapshot>>,
    weather_snapshot: Arc<Mutex<WeatherSnapshot>>,
    github_snapshot: Arc<Mutex<GithubSnapshot>>,
    social_snapshot: Arc<Mutex<SocialSnapshot>>,
    ticker_snapshot: Arc<Mutex<TickerSnapshot>>,
    battery_state_label: String,

    system_snapshot: SystemSnapshot,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
    prev_net_in: u64,
    prev_net_out: u64,
    prev_net_ms: u64,
    has_prev_net: bool,
}

impl DataProviders {
    pub fn new(
        controller_hwnd: HWND,
        pack_context: PackContext,
        media_snapshot: Arc<Mutex<MediaSnapshot>>,
        providers_config: WidgetProvidersConfig,
    ) -> Self {
        let initial_social = SocialSnapshot {
            platform: providers_config.social_platform.clone(),
            label: providers_config.social_label.clone(),
            handle: format!("@{}", providers_config.social_handle.trim_start_matches('@')),
            count: providers_config.social_count,
            count_display: if providers_config.social_count > 0 {
                format_compact_count(providers_config.social_count)
            } else {
                "--".to_string()
            },
        };
        let initial_ticker = TickerSnapshot {
            symbol: providers_config.ticker_symbol.to_uppercase(),
            ..Default::default()
        };
        Self {
            controller_hwnd,
            pack_context,
            providers_config,
            clock_refs: 0,
            pack_refs: 0,
            countdown_refs: 0,
            media_refs: 0,
            system_refs: 0,
            weather_refs: 0,
            battery_refs: 0,
            github_refs: 0,
            visualizer_refs: 0,
            gif_refs: 0,
            playtime_refs: 0,
            social_refs: 0,
            ticker_refs: 0,
            media_snapshot,
            weather_snapshot: Arc::new(Mutex::new(WeatherSnapshot::default())),
            github_snapshot: Arc::new(Mutex::new(GithubSnapshot::default())),
            social_snapshot: Arc::new(Mutex::new(initial_social)),
            ticker_snapshot: Arc::new(Mutex::new(initial_ticker)),
            battery_state_label: "AC · READY".to_string(),
            system_snapshot: SystemSnapshot::default(),
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            prev_net_in: 0,
            prev_net_out: 0,
            prev_net_ms: 0,
            has_prev_net: false,
        }
    }

    pub fn shared_social(&self) -> Arc<Mutex<SocialSnapshot>> {
        Arc::clone(&self.social_snapshot)
    }

    pub fn system_snapshot(&self) -> &SystemSnapshot {
        &self.system_snapshot
    }

    pub fn media_snapshot_clone(&self) -> MediaSnapshot {
        self.media_snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn ticker_snapshot(&self) -> TickerSnapshot {
        self.ticker_snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn social_snapshot(&self) -> SocialSnapshot {
        self.social_snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn set_providers_config(&mut self, cfg: WidgetProvidersConfig) {
        let weather_changed = (self.providers_config.weather_lat - cfg.weather_lat).abs() > 0.001
            || (self.providers_config.weather_lon - cfg.weather_lon).abs() > 0.001;
        let gh_changed = self.providers_config.github_username != cfg.github_username;
        let social_changed = self.providers_config.social_platform != cfg.social_platform
            || self.providers_config.social_handle != cfg.social_handle
            || self.providers_config.social_label != cfg.social_label
            || self.providers_config.social_count != cfg.social_count;
        let ticker_changed = self.providers_config.ticker_symbol != cfg.ticker_symbol;
        self.providers_config = cfg.clone();

        if weather_changed && self.weather_refs > 0 {
            self.fetch_weather_async();
        }
        if gh_changed && self.github_refs > 0 {
            self.fetch_github_async();
        }
        if social_changed {
            if cfg.social_platform.eq_ignore_ascii_case("custom") {
                if let Ok(mut g) = self.social_snapshot.lock() {
                    g.platform = "custom".to_string();
                    g.label = cfg.social_label.to_uppercase();
                    g.handle = format!("@{}", cfg.social_handle.trim_start_matches('@'));
                    g.count = cfg.social_count;
                    g.count_display = format_compact_count(cfg.social_count);
                }
            } else if self.social_refs > 0 {
                self.fetch_social_async();
            }
        }
        if ticker_changed && self.ticker_refs > 0 {
            self.fetch_ticker_async();
        }
    }

    pub fn providers_config(&self) -> &WidgetProvidersConfig {
        &self.providers_config
    }

    pub fn set_pack_context(&mut self, ctx: PackContext) {
        self.pack_context = ctx;
    }

    pub fn pack_context(&self) -> &PackContext {
        &self.pack_context
    }

    pub fn update_subscriptions(&mut self, subs: &[String]) {
        let mut c = 0usize;
        let mut p = 0usize;
        let mut d = 0usize;
        let mut m = 0usize;
        let mut s = 0usize;
        let mut w = 0usize;
        let mut b = 0usize;
        let mut g = 0usize;
        let mut vis = 0usize;
        let mut gif = 0usize;
        let mut pt = 0usize;
        let mut soc = 0usize;
        let mut tck = 0usize;

        for sub in subs {
            match sub.as_str() {
                "clock" | "worldclock" => c += 1,
                "pack" => p += 1,
                "countdown" => d += 1,
                "media" => m += 1,
                "system" | "gpu" => s += 1,
                "weather" => w += 1,
                "battery" => b += 1,
                "github" => g += 1,
                "visualizer" => vis += 1,
                "gif" => gif += 1,
                "playtime" => pt += 1,
                "social" => soc += 1,
                "ticker" => tck += 1,
                _ => {}
            }
        }

        self.clock_refs = c;
        self.pack_refs = p;
        self.countdown_refs = d;
        self.media_refs = m;
        self.visualizer_refs = vis;
        self.gif_refs = gif;
        self.playtime_refs = pt;

        if s > 0 && self.system_refs == 0 {
            self.poll_system();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, SYSTEM_POLL_TIMER_ID, 2500, None);
                }
            }
        } else if s == 0 && self.system_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, SYSTEM_POLL_TIMER_ID);
                }
            }
        }
        self.system_refs = s;

        if w > 0 && self.weather_refs == 0 {
            self.fetch_weather_async();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, WEATHER_POLL_TIMER_ID, 1_800_000, None);
                }
            }
        } else if w == 0 && self.weather_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, WEATHER_POLL_TIMER_ID);
                }
            }
        }
        self.weather_refs = w;

        if b > 0 && self.battery_refs == 0 {
            self.poll_battery();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, BATTERY_POLL_TIMER_ID, 10_000, None);
                }
            }
        } else if b == 0 && self.battery_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, BATTERY_POLL_TIMER_ID);
                }
            }
        }
        self.battery_refs = b;

        if g > 0 && self.github_refs == 0 {
            self.fetch_github_async();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, GITHUB_POLL_TIMER_ID, 1_800_000, None);
                }
            }
        } else if g == 0 && self.github_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, GITHUB_POLL_TIMER_ID);
                }
            }
        }
        self.github_refs = g;

        if soc > 0 && self.social_refs == 0 {
            self.fetch_social_async();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, SOCIAL_POLL_TIMER_ID, 1_800_000, None);
                }
            }
        } else if soc == 0 && self.social_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, SOCIAL_POLL_TIMER_ID);
                }
            }
        }
        self.social_refs = soc;

        if tck > 0 && self.ticker_refs == 0 {
            self.fetch_ticker_async();
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = SetTimer(self.controller_hwnd, TICKER_POLL_TIMER_ID, 300_000, None);
                }
            }
        } else if tck == 0 && self.ticker_refs > 0 {
            if !self.controller_hwnd.0.is_null() {
                unsafe {
                    let _ = KillTimer(self.controller_hwnd, TICKER_POLL_TIMER_ID);
                }
            }
        }
        self.ticker_refs = tck;
    }

    pub fn poll_battery(&mut self) {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
            let has_bat = (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
            self.system_snapshot.battery_pct = if sps.BatteryLifePercent <= 100 {
                sps.BatteryLifePercent as u32
            } else {
                100
            };
            self.battery_state_label = if !has_bat {
                "AC · DESKTOP".to_string()
            } else if sps.ACLineStatus == 1 {
                if (sps.BatteryFlag & 8) != 0 {
                    "AC · CHARGING".to_string()
                } else {
                    "AC · FULL".to_string()
                }
            } else {
                "ON BATTERY".to_string()
            };
        }
    }

    pub fn fetch_weather_async(&self) {
        let lat = self.providers_config.weather_lat;
        let lon = self.providers_config.weather_lon;
        let snap = Arc::clone(&self.weather_snapshot);
        let hwnd_raw = self.controller_hwnd.0 as isize;
        thread::spawn(move || {
            let path = format!(
                "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code"
            );
            if let Ok((200, body)) = winhttp_get_https("api.open-meteo.com", &path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                    let temp = v
                        .pointer("/current/temperature_2m")
                        .and_then(|x| x.as_f64())
                        .map(|t| format!("{t:.0}°C"))
                        .unwrap_or_else(|| "--°C".to_string());
                    let code = v
                        .pointer("/current/weather_code")
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0);
                    let cond = wmo_condition(code).to_string();
                    if let Ok(mut g) = snap.lock() {
                        *g = WeatherSnapshot {
                            temp,
                            condition: cond,
                        };
                    }
                    if hwnd_raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_PROVIDER_UPDATED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
        });
    }

    pub fn fetch_github_async(&self) {
        let user = self.providers_config.github_username.trim().to_string();
        if user.is_empty() {
            return;
        }
        let snap = Arc::clone(&self.github_snapshot);
        let hwnd_raw = self.controller_hwnd.0 as isize;
        thread::spawn(move || {
            let path = format!("/users/{user}");
            if let Ok((200, body)) = winhttp_get_https("api.github.com", &path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                    let repos = v.get("public_repos").and_then(|x| x.as_u64()).unwrap_or(0);
                    let followers = v.get("followers").and_then(|x| x.as_u64()).unwrap_or(0);
                    if let Ok(mut g) = snap.lock() {
                        *g = GithubSnapshot {
                            repos: format!("{repos} REPOS"),
                            followers: format!("{followers} FOLLOWERS"),
                            summary: format!("{repos} repos · {followers} followers"),
                        };
                    }
                    if hwnd_raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_PROVIDER_UPDATED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
        });
    }

    pub fn fetch_social_async(&self) {
        if self
            .providers_config
            .social_platform
            .eq_ignore_ascii_case("custom")
        {
            if let Ok(mut g) = self.social_snapshot.lock() {
                g.platform = "custom".to_string();
                g.label = self.providers_config.social_label.to_uppercase();
                g.handle = format!(
                    "@{}",
                    self.providers_config.social_handle.trim_start_matches('@')
                );
                g.count = self.providers_config.social_count;
                g.count_display = format_compact_count(self.providers_config.social_count);
            }
            return;
        }
        let user = self
            .providers_config
            .social_handle
            .trim()
            .trim_start_matches('@')
            .to_string();
        if user.is_empty() {
            return;
        }
        let label = self.providers_config.social_label.to_uppercase();
        let snap = Arc::clone(&self.social_snapshot);
        let hwnd_raw = self.controller_hwnd.0 as isize;
        thread::spawn(move || {
            let path = format!("/users/{user}");
            if let Ok((200, body)) = winhttp_get_https("api.github.com", &path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                    let followers = v.get("followers").and_then(|x| x.as_u64()).unwrap_or(0);
                    if let Ok(mut g) = snap.lock() {
                        g.platform = "github".to_string();
                        g.label = label;
                        g.handle = format!("@{user}");
                        g.count = followers;
                        g.count_display = format_compact_count(followers);
                    }
                    if hwnd_raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(hwnd_raw as *mut _),
                                WM_PROVIDER_UPDATED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
        });
    }

    pub fn fetch_ticker_async(&self) {
        let sym = self
            .providers_config
            .ticker_symbol
            .trim()
            .to_ascii_uppercase();
        if sym.is_empty() {
            return;
        }
        let snap = Arc::clone(&self.ticker_snapshot);
        let hwnd_raw = self.controller_hwnd.0 as isize;
        thread::spawn(move || {
            let cg_id = match sym.as_str() {
                "BTC" => Some("bitcoin"),
                "ETH" => Some("ethereum"),
                "SOL" => Some("solana"),
                "DOGE" => Some("dogecoin"),
                "XRP" => Some("ripple"),
                _ => None,
            };

            let updated = if let Some(cid) = cg_id {
                let path = format!(
                    "/api/v3/simple/price?ids={cid}&vs_currencies=usd&include_24hr_change=true"
                );
                if let Ok((200, body)) = winhttp_get_https("api.coingecko.com", &path) {
                    serde_json::from_str::<serde_json::Value>(&body)
                        .ok()
                        .and_then(|v| {
                            let price = v.pointer(&format!("/{cid}/usd")).and_then(|x| x.as_f64())?;
                            let chg = v
                                .pointer(&format!("/{cid}/usd_24h_change"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0);
                            Some((price, chg))
                        })
                } else {
                    None
                }
            } else {
                let path = format!("/v8/finance/chart/{sym}?interval=1d&range=2d");
                if let Ok((200, body)) = winhttp_get_https("query1.finance.yahoo.com", &path) {
                    serde_json::from_str::<serde_json::Value>(&body)
                        .ok()
                        .and_then(|v| {
                            let meta = v.pointer("/chart/result/0/meta")?;
                            let price = meta.get("regularMarketPrice")?.as_f64()?;
                            let prev = meta
                                .get("chartPreviousClose")
                                .and_then(|x| x.as_f64())
                                .filter(|&p| p > 0.0)
                                .unwrap_or(price);
                            let chg = ((price - prev) / prev) * 100.0;
                            Some((price, chg))
                        })
                } else {
                    None
                }
            };

            if let Some((price, chg)) = updated {
                let price_str = if price >= 1000.0 {
                    format!("${:.0}", price)
                } else {
                    format!("${:.2}", price)
                };
                let sign = if chg >= 0.0 { "+" } else { "" };
                if let Ok(mut g) = snap.lock() {
                    g.symbol = sym;
                    g.price = price_str;
                    g.delta_pct = format!("{sign}{chg:.2}%");
                    g.positive = chg >= 0.0;
                }
                if hwnd_raw != 0 {
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            WM_PROVIDER_UPDATED,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
        });
    }

    pub fn has_media_subscribers(&self) -> bool {
        self.media_refs > 0
    }

    pub fn has_visualizer_subscribers(&self) -> bool {
        self.visualizer_refs > 0
    }

    pub fn has_gif_subscribers(&self) -> bool {
        self.gif_refs > 0
    }

    pub fn has_playtime_subscribers(&self) -> bool {
        self.playtime_refs > 0
    }

    pub fn shutdown(&mut self) {
        self.update_subscriptions(&[]);
    }

    pub fn has_clock_subscribers(&self) -> bool {
        self.clock_refs > 0
    }

    pub fn poll_system(&mut self) {
        if self.system_refs == 0 && self.has_prev_cpu {
            return;
        }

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
                    self.system_snapshot.cpu_pct = ((busy * 100) / d_total).min(100) as u32;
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
            let used = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
            self.system_snapshot.ram_used_mb = used / (1024 * 1024);
            self.system_snapshot.ram_pct = mem.dwMemoryLoad;
        }

        let mut sps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
            self.system_snapshot.battery_pct = if sps.BatteryLifePercent <= 100 {
                sps.BatteryLifePercent as u32
            } else {
                100
            };
        }

        self.system_snapshot.gpu_vram_pct = query_gpu_vram_pct();
        self.poll_network();
    }

    fn poll_network(&mut self) {
        let mut size: u32 = 0;
        let first = unsafe { GetIfTable(None, &mut size, false) };
        if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 {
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
            let din = in_bytes.saturating_sub(self.prev_net_in) as f32;
            let dout = out_bytes.saturating_sub(self.prev_net_out) as f32;
            let down_k = (din / 1024.0) / dt_s;
            let up_k = (dout / 1024.0) / dt_s;
            self.system_snapshot.net_down_kbps = down_k;
            self.system_snapshot.net_up_kbps = up_k;
            self.system_snapshot.net_history.rotate_left(1);
            self.system_snapshot.net_history[15] = down_k + up_k;
        }
        self.prev_net_in = in_bytes;
        self.prev_net_out = out_bytes;
        self.prev_net_ms = now_ms;
        self.has_prev_net = true;
    }

    pub fn resolve_text(&self, bind: &str, use_24h: bool) -> String {
        let lt = unsafe { GetLocalTime() };

        match bind {
            "clock.time_24h" => {
                if use_24h {
                    format!("{:02}:{:02}", lt.wHour, lt.wMinute)
                } else {
                    let h = match lt.wHour % 12 {
                        0 => 12,
                        v => v,
                    };
                    let ampm = if lt.wHour >= 12 { "PM" } else { "AM" };
                    format!("{h}:{:02} {ampm}", lt.wMinute)
                }
            }
            "clock.time_12h" => {
                let h = match lt.wHour % 12 {
                    0 => 12,
                    v => v,
                };
                let ampm = if lt.wHour >= 12 { "PM" } else { "AM" };
                format!("{h}:{:02} {ampm}", lt.wMinute)
            }
            "clock.time_seconds" => format!("{:02}:{:02}:{:02}", lt.wHour, lt.wMinute, lt.wSecond),
            "clock.weekday" => weekday_name(lt.wDayOfWeek).to_string(),
            "clock.weekday_spaced" => weekday_name(lt.wDayOfWeek)
                .chars()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join("  "),
            "clock.date_long" => format!(
                "{:02} {}, {}",
                lt.wDay,
                month_long(lt.wMonth),
                lt.wYear
            ),
            "clock.date_short" => format!(
                "{} · {} {:02}",
                weekday_short(lt.wDayOfWeek),
                month_short(lt.wMonth),
                lt.wDay
            ),
            "clock.day_progress" => {
                let frac = self.resolve_progress(bind);
                format!("{:.0}%", frac * 100.0)
            }
            "clock.year_progress" => {
                let frac = self.resolve_progress(bind);
                format!("{:.0}%", frac * 100.0)
            }

            "pack.title" => self.pack_context.title.to_uppercase(),
            "pack.quote" => self
                .pack_context
                .quotes
                .first()
                .cloned()
                .unwrap_or_else(|| "Clarity comes from removing everything unnecessary.".to_string()),
            "pack.accent_color" => self.pack_context.accent_color.clone(),

            "countdown.days_label" => {
                let diff = compute_days_diff(&lt, &self.pack_context.countdown_date);
                if diff > 0 {
                    format!("D-{diff:02}")
                } else if diff == 0 {
                    "TODAY".to_string()
                } else {
                    format!("D+{}", diff.abs())
                }
            }
            "countdown.days_remaining" => {
                let diff = compute_days_diff(&lt, &self.pack_context.countdown_date);
                diff.max(0).to_string()
            }
            "countdown.target_label" => self.pack_context.countdown_label.to_uppercase(),

            "media.title" => self
                .media_snapshot
                .lock()
                .map(|g| g.title.clone())
                .unwrap_or_else(|_| "Nothing Playing".to_string()),
            "media.artist" => self
                .media_snapshot
                .lock()
                .map(|g| g.artist.clone())
                .unwrap_or_else(|_| "No active session".to_string()),
            "media.status" => self
                .media_snapshot
                .lock()
                .map(|g| g.status.clone())
                .unwrap_or_else(|_| "Idle".to_string()),

            "system.cpu_pct" => format!("{:02}%", self.system_snapshot.cpu_pct),
            "system.ram_mb" => format!("{} MB", self.system_snapshot.ram_used_mb),
            "system.ram_pct" => format!("{}%", self.system_snapshot.ram_pct),
            "system.gpu_pct" => format!("{}%", self.system_snapshot.gpu_vram_pct),
            "system.net_down" => format!("{:.0} KB/s", self.system_snapshot.net_down_kbps),
            "system.net_up" => format!("{:.0} KB/s", self.system_snapshot.net_up_kbps),
            "system.battery_pct" => format!("{}%", self.system_snapshot.battery_pct),

            "social.handle" => self
                .social_snapshot
                .lock()
                .map(|g| g.handle.clone())
                .unwrap_or_else(|_| "@octocat".to_string()),
            "social.label" => self
                .social_snapshot
                .lock()
                .map(|g| g.label.clone())
                .unwrap_or_else(|_| "FOLLOWERS".to_string()),
            "social.count" => self
                .social_snapshot
                .lock()
                .map(|g| g.count_display.clone())
                .unwrap_or_else(|_| "--".to_string()),
            "social.badge" => self
                .social_snapshot
                .lock()
                .map(|g| format!("SOC {}", g.count_display))
                .unwrap_or_else(|_| "SOC --".to_string()),
            "ticker.symbol" => self
                .ticker_snapshot
                .lock()
                .map(|g| g.symbol.clone())
                .unwrap_or_else(|_| "BTC".to_string()),
            "ticker.price" => self
                .ticker_snapshot
                .lock()
                .map(|g| g.price.clone())
                .unwrap_or_else(|_| "--.--".to_string()),
            "ticker.delta" => self
                .ticker_snapshot
                .lock()
                .map(|g| g.delta_pct.clone())
                .unwrap_or_else(|_| "0.0%".to_string()),

            "weather.city" => self.providers_config.weather_city.to_uppercase(),
            "weather.temp" => self
                .weather_snapshot
                .lock()
                .map(|g| g.temp.clone())
                .unwrap_or_else(|_| "--°C".to_string()),
            "weather.condition" => self
                .weather_snapshot
                .lock()
                .map(|g| g.condition.clone())
                .unwrap_or_else(|_| "Offline".to_string()),

            "worldclock.label_1" => self.providers_config.worldclock_label.to_uppercase(),
            "worldclock.time_1" => {
                let st = unsafe { GetSystemTime() };
                utc_offset_hhmm(&st, self.providers_config.worldclock_offset_hours)
            }
            "worldclock.label_2" => self.providers_config.worldclock_label_2.to_uppercase(),
            "worldclock.time_2" => {
                let st = unsafe { GetSystemTime() };
                utc_offset_hhmm(&st, self.providers_config.worldclock_offset_hours_2)
            }

            "photo.path" => self.providers_config.photo_path.clone(),
            "photo.caption" => {
                if self.providers_config.photo_path.is_empty() {
                    "SELECT PHOTO IN STUDIO".to_string()
                } else {
                    Path::new(&self.providers_config.photo_path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("PHOTO")
                        .to_uppercase()
                }
            }

            "battery.pc_pct" => format!("{}%", self.system_snapshot.battery_pct),
            "battery.pc_state" => self.battery_state_label.clone(),
            "battery.summary" => format!(
                "{}% · {}",
                self.system_snapshot.battery_pct, self.battery_state_label
            ),

            "github.username" => format!("@{}", self.providers_config.github_username),
            "github.repos" => self
                .github_snapshot
                .lock()
                .map(|g| g.repos.clone())
                .unwrap_or_else(|_| "--".to_string()),
            "github.followers" => self
                .github_snapshot
                .lock()
                .map(|g| g.followers.clone())
                .unwrap_or_else(|_| "--".to_string()),
            "github.summary" => self
                .github_snapshot
                .lock()
                .map(|g| g.summary.clone())
                .unwrap_or_else(|_| "Offline".to_string()),

            _ => bind.to_string(),
        }
    }

    pub fn resolve_progress(&self, bind: &str) -> f32 {
        let lt = unsafe { GetLocalTime() };
        match bind {
            "clock.day_progress" => {
                let secs = (lt.wHour as f32) * 3600.0
                    + (lt.wMinute as f32) * 60.0
                    + (lt.wSecond as f32);
                (secs / 86400.0).clamp(0.0, 1.0)
            }
            "clock.year_progress" => {
                let start = days_from_civil(lt.wYear as i32, 1, 1);
                let today = days_from_civil(lt.wYear as i32, lt.wMonth as u32, lt.wDay as u32);
                let end = days_from_civil(lt.wYear as i32 + 1, 1, 1);
                ((today - start) as f32 / (end - start).max(1) as f32).clamp(0.0, 1.0)
            }
            "system.cpu_pct" => (self.system_snapshot.cpu_pct as f32 / 100.0).clamp(0.0, 1.0),
            "system.ram_pct" => (self.system_snapshot.ram_pct as f32 / 100.0).clamp(0.0, 1.0),
            "system.gpu_pct" => (self.system_snapshot.gpu_vram_pct as f32 / 100.0).clamp(0.0, 1.0),
            "system.battery_pct" | "battery.pc_pct" => {
                (self.system_snapshot.battery_pct as f32 / 100.0).clamp(0.0, 1.0)
            }
            _ => 0.65,
        }
    }
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn utc_offset_hhmm(utc: &SYSTEMTIME, offset_hours: f32) -> String {
    let base_min = (utc.wHour as i32) * 60 + (utc.wMinute as i32);
    let off_min = (offset_hours * 60.0).round() as i32;
    let total = (base_min + off_min).rem_euclid(1440);
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn wmo_condition(code: u64) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Partly Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn compute_days_diff(today: &SYSTEMTIME, iso_date: &str) -> i64 {
    let parts: Vec<&str> = iso_date.trim().split('-').collect();
    if parts.len() != 3 {
        return 14;
    }
    let Ok(ty) = parts[0].parse::<i32>() else {
        return 14;
    };
    let Ok(tm) = parts[1].parse::<u32>() else {
        return 14;
    };
    let Ok(td) = parts[2].parse::<u32>() else {
        return 14;
    };

    let target_days = days_from_civil(ty, tm.clamp(1, 12), td.clamp(1, 31));
    let today_days = days_from_civil(today.wYear as i32, today.wMonth as u32, today.wDay as u32);
    target_days - today_days
}

fn weekday_short(dow: u16) -> &'static str {
    match dow {
        0 => "SUN",
        1 => "MON",
        2 => "TUE",
        3 => "WED",
        4 => "THU",
        5 => "FRI",
        _ => "SAT",
    }
}

fn weekday_name(dow: u16) -> &'static str {
    match dow {
        0 => "SUNDAY",
        1 => "MONDAY",
        2 => "TUESDAY",
        3 => "WEDNESDAY",
        4 => "THURSDAY",
        5 => "FRIDAY",
        _ => "SATURDAY",
    }
}

fn month_long(m: u16) -> &'static str {
    match m {
        1 => "JANUARY",
        2 => "FEBRUARY",
        3 => "MARCH",
        4 => "APRIL",
        5 => "MAY",
        6 => "JUNE",
        7 => "JULY",
        8 => "AUGUST",
        9 => "SEPTEMBER",
        10 => "OCTOBER",
        11 => "NOVEMBER",
        _ => "DECEMBER",
    }
}

pub fn format_compact_count(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.1}M", v as f64 / 1_000_000.0)
    } else if v >= 10_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else if v >= 1_000 {
        format!("{},{:03}", v / 1000, v % 1000)
    } else {
        v.to_string()
    }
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

fn month_short(m: u16) -> &'static str {
    match m {
        1 => "JAN",
        2 => "FEB",
        3 => "MAR",
        4 => "APR",
        5 => "MAY",
        6 => "JUN",
        7 => "JUL",
        8 => "AUG",
        9 => "SEP",
        10 => "OCT",
        11 => "NOV",
        _ => "DEC",
    }
}
