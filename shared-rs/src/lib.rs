use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcRequest {
    #[serde(default)]
    pub id: String,
    pub cmd: String,
    #[serde(default)]
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl IpcResponse {
    pub fn ok(id: String, data: serde_json::Value) -> Self {
        Self {
            id,
            ok: true,
            error: None,
            data: Some(data),
        }
    }

    pub fn err(id: String, msg: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            error: Some(msg.into()),
            data: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_engine_version")]
    pub min_engine_version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_skin")]
    pub skin: String,
    #[serde(default = "default_surface")]
    pub surface: String,
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default)]
    pub subscriptions: Vec<String>,
    #[serde(default)]
    pub elements: Vec<WidgetElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetElement {
    #[serde(rename = "type")]
    pub kind: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub w: f32,
    #[serde(default)]
    pub h: f32,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub bind: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub font_weight: Option<u32>,
    #[serde(default)]
    pub italic: Option<bool>,
    #[serde(default)]
    pub align: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default)]
    pub stroke_width: Option<f32>,
    #[serde(default)]
    pub wavy: Option<bool>,
    #[serde(default)]
    pub style: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountedWidgetConfig {
    pub widget_id: String,
    pub manifest_path: String,
    pub x: i32,
    pub y: i32,
    #[serde(default = "default_skin")]
    pub skin: String,
    #[serde(default = "default_surface")]
    pub surface: String,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default = "default_scale")]
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackContext {
    #[serde(default)]
    pub pack_id: String,
    #[serde(default = "default_pack_title")]
    pub title: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    #[serde(default)]
    pub quotes: Vec<String>,
    #[serde(default = "default_countdown_label")]
    pub countdown_label: String,
    #[serde(default = "default_countdown_date")]
    pub countdown_date: String,
}

impl Default for PackContext {
    fn default() -> Self {
        Self {
            pack_id: "solitude".to_string(),
            title: default_pack_title(),
            accent_color: default_accent(),
            quotes: vec!["Clarity comes from removing everything unnecessary.".to_string()],
            countdown_label: default_countdown_label(),
            countdown_date: default_countdown_date(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: String,
    pub device_name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistConfig {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub shuffle: bool,
    pub items: Vec<String>,
    pub current_index: usize,
}

impl Default for PlaylistConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: 15,
            shuffle: false,
            items: Vec::new(),
            current_index: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BentoTodoItem {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

impl Default for BentoTodoItem {
    fn default() -> Self {
        Self {
            id: 0,
            text: String::new(),
            done: false,
        }
    }
}

fn default_tuck_mode() -> String {
    "any_app".to_string()
}

fn default_nav_tabs() -> Vec<String> {
    vec![
        "music".to_string(),
        "controls".to_string(),
        "bento".to_string(),
        "shelf".to_string(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandConfig {
    pub enabled: bool,
    pub style: String,
    pub theme: String,
    pub accent_hex: String,
    pub scrubber_style: String,
    pub resting_music_style: String,
    pub motion_mode: String,
    pub acrylic_backdrop: bool,
    pub hide_on_fullscreen: bool,
    pub smart_dodge: bool,
    #[serde(default = "default_tuck_mode")]
    pub tuck_mode: String,
    #[serde(default = "default_nav_tabs")]
    pub nav_tabs: Vec<String>,
    pub reminders_over_fullscreen: bool,
    pub clipboard_alerts: bool,
    pub lyrics_enabled: bool,
    pub offset_x: i32,
    pub pinned: bool,
    pub quick_apps: Vec<PinnedApp>,
    pub bento_cards: Vec<String>,
    pub todo_items: Vec<BentoTodoItem>,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style: "notch".to_string(),
            theme: "liquid_glass".to_string(),
            accent_hex: "#FFFFFF".to_string(),
            scrubber_style: "waveform".to_string(),
            resting_music_style: "vinyl".to_string(),
            motion_mode: "fluid".to_string(),
            acrylic_backdrop: false,
            hide_on_fullscreen: true,
            smart_dodge: true,
            tuck_mode: default_tuck_mode(),
            nav_tabs: default_nav_tabs(),
            reminders_over_fullscreen: true,
            clipboard_alerts: true,
            lyrics_enabled: false,
            offset_x: 0,
            pinned: false,
            quick_apps: Vec::new(),
            bento_cards: vec![
                "worldclock".to_string(),
                "todo".to_string(),
                "weather".to_string(),
                "battery".to_string(),
            ],
            todo_items: vec![
                BentoTodoItem {
                    id: 1,
                    text: "Review active pack".to_string(),
                    done: false,
                },
                BentoTodoItem {
                    id: 2,
                    text: "Pin top widgets".to_string(),
                    done: false,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ReminderItem {
    pub id: u64,
    pub title: String,
    pub due_epoch_ms: u64,
    pub repeat: String,
    pub done: bool,
    pub snoozed_until_ms: u64,
}

impl Default for ReminderItem {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            due_epoch_ms: 0,
            repeat: "none".to_string(),
            done: false,
            snoozed_until_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FocusSettings {
    pub focus_min: u32,
    pub break_min: u32,
    pub hydration_interval_min: u32,
}

impl Default for FocusSettings {
    fn default() -> Self {
        Self {
            focus_min: 25,
            break_min: 5,
            hydration_interval_min: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfItem {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub ext: String,
    pub added_at: u64,
    pub is_temp: bool,
}

impl Default for ShelfItem {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            path: String::new(),
            size_bytes: 0,
            ext: String::new(),
            added_at: 0,
            is_temp: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SetupProfile {
    pub name: String,
    pub active_wallpaper: String,
    pub monitor_mode: String,
    pub monitor_wallpapers: std::collections::HashMap<String, String>,
    pub scaling: String,
    pub fps: u32,
    pub playback_rate: f32,
    pub muted: bool,
    pub widgets_locked: bool,
    pub pack_context: PackContext,
    pub mounted_widgets: Vec<MountedWidgetConfig>,
    pub island: IslandConfig,
    pub bound_apps: Vec<String>,
    pub is_default: bool,
}

impl Default for SetupProfile {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            active_wallpaper: String::new(),
            monitor_mode: "per_monitor".to_string(),
            monitor_wallpapers: std::collections::HashMap::new(),
            scaling: "fill".to_string(),
            fps: 60,
            playback_rate: 1.0,
            muted: true,
            widgets_locked: false,
            pack_context: PackContext::default(),
            mounted_widgets: Vec::new(),
            island: IslandConfig::default(),
            bound_apps: Vec::new(),
            is_default: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentHubConfig {
    pub enabled: bool,
    pub watch_processes: bool,
}

impl Default for AgentHubConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            watch_processes: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameStripConfig {
    pub enabled: bool,
    pub auto_on_fullscreen: bool,
}

impl Default for GameStripConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_on_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetProvidersConfig {
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    pub worldclock_label: String,
    pub worldclock_offset_hours: f32,
    pub worldclock_label_2: String,
    pub worldclock_offset_hours_2: f32,
    pub photo_path: String,
    pub github_username: String,
    pub visualizer_style: String,
    pub visualizer_accent: String,
    pub gif_path: String,
    pub social_platform: String,
    pub social_label: String,
    pub social_handle: String,
    pub social_count: u64,
    pub ticker_symbol: String,
}

impl Default for WidgetProvidersConfig {
    fn default() -> Self {
        Self {
            weather_city: "San Francisco".to_string(),
            weather_lat: 37.7749,
            weather_lon: -122.4194,
            worldclock_label: "TOKYO".to_string(),
            worldclock_offset_hours: 9.0,
            worldclock_label_2: "LONDON".to_string(),
            worldclock_offset_hours_2: 0.0,
            photo_path: String::new(),
            github_username: "octocat".to_string(),
            visualizer_style: "bars".to_string(),
            visualizer_accent: "#D2F345".to_string(),
            gif_path: String::new(),
            social_platform: "github".to_string(),
            social_label: "FOLLOWERS".to_string(),
            social_handle: "octocat".to_string(),
            social_count: 0,
            ticker_symbol: "BTC".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub enabled: bool,
    pub island_toasts: bool,
    pub observe_os_toasts: bool,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            island_toasts: true,
            observe_os_toasts: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebDrawerPreset {
    pub id: String,
    pub name: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl Default for WebDrawerPreset {
    fn default() -> Self {
        Self {
            id: "ytm".to_string(),
            name: "YouTube Music".to_string(),
            url: "https://music.youtube.com".to_string(),
            width: 440,
            height: 580,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebDrawerConfig {
    pub over_games: bool,
    pub active_preset_id: String,
    pub presets: Vec<WebDrawerPreset>,
}

impl Default for WebDrawerConfig {
    fn default() -> Self {
        Self {
            over_games: true,
            active_preset_id: "ytm".to_string(),
            presets: vec![
                WebDrawerPreset::default(),
                WebDrawerPreset {
                    id: "twitch".to_string(),
                    name: "Twitch Chat".to_string(),
                    url: "https://www.twitch.tv".to_string(),
                    width: 420,
                    height: 600,
                },
                WebDrawerPreset {
                    id: "claude".to_string(),
                    name: "Claude".to_string(),
                    url: "https://claude.ai".to_string(),
                    width: 480,
                    height: 640,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamToolsConfig {
    pub obs_enabled: bool,
    pub obs_host: String,
    pub obs_port: u16,
    pub obs_password: String,
    pub watch_exports: bool,
    pub twitch_enabled: bool,
    pub twitch_channel: String,
}

impl Default for StreamToolsConfig {
    fn default() -> Self {
        Self {
            obs_enabled: false,
            obs_host: "127.0.0.1".to_string(),
            obs_port: 4455,
            obs_password: String::new(),
            watch_exports: false,
            twitch_enabled: false,
            twitch_channel: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedApp {
    pub name: String,
    pub exe_path: String,
    pub args: String,
}

impl Default for PinnedApp {
    fn default() -> Self {
        Self {
            name: String::new(),
            exe_path: String::new(),
            args: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TbStateRule {
    pub enabled: bool,
    pub mode: String, // "normal" | "opaque" | "clear" | "blur" | "acrylic"
    pub color_hex: String,
    pub alpha: u8,
    pub show_line: bool,
}

impl Default for TbStateRule {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: "clear".to_string(),
            color_hex: "#000000".to_string(),
            alpha: 0,
            show_line: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslucentTbConfig {
    pub enabled: bool,
    pub auto_contrast: bool,
    pub sync_pack_tint: bool,
    pub rounded_enabled: bool,
    pub rounded_mode: String, // "full" | "dock"
    pub round_on_maximized: bool,
    pub corner_radius: u16,
    pub margin_x: u16,
    pub margin_top: u16,
    pub margin_bottom: u16,
    pub show_pill_border: bool,
    pub pill_border_hex: String,
    pub pill_border_alpha: u8,
    pub desktop: TbStateRule,
    pub visible_window: TbStateRule,
    pub maximized_window: TbStateRule,
    pub start_opened: TbStateRule,
    pub battery_saver: TbStateRule,
    pub ignored_apps: Vec<String>,
}

impl Default for TranslucentTbConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_contrast: true,
            sync_pack_tint: false,
            rounded_enabled: false,
            rounded_mode: "dock".to_string(),
            round_on_maximized: true,
            corner_radius: 14,
            margin_x: 10,
            margin_top: 2,
            margin_bottom: 4,
            show_pill_border: true,
            pill_border_hex: "#FFFFFF".to_string(),
            pill_border_alpha: 38,
            desktop: TbStateRule {
                enabled: true,
                mode: "clear".to_string(),
                color_hex: "#000000".to_string(),
                alpha: 0,
                show_line: false,
            },
            visible_window: TbStateRule {
                enabled: true,
                mode: "blur".to_string(),
                color_hex: "#0D0D12".to_string(),
                alpha: 90,
                show_line: false,
            },
            maximized_window: TbStateRule {
                enabled: true,
                mode: "acrylic".to_string(),
                color_hex: "#0A0A0E".to_string(),
                alpha: 165,
                show_line: true,
            },
            start_opened: TbStateRule {
                enabled: true,
                mode: "acrylic".to_string(),
                color_hex: "#0A0A0E".to_string(),
                alpha: 185,
                show_line: true,
            },
            battery_saver: TbStateRule {
                enabled: false,
                mode: "opaque".to_string(),
                color_hex: "#09090B".to_string(),
                alpha: 235,
                show_line: true,
            },
            ignored_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarEventItem {
    pub id: u64,
    pub title: String,
    pub start_epoch_sec: u64,
    pub duration_min: u32,
    pub meeting_url: String,
    pub from_ics: bool,
}

impl Default for CalendarEventItem {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            start_epoch_sec: 0,
            duration_min: 30,
            meeting_url: String::new(),
            from_ics: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarConfig {
    pub ics_url: String,
    pub events: Vec<CalendarEventItem>,
}

impl Default for CalendarConfig {
    fn default() -> Self {
        Self {
            ics_url: String::new(),
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub position: String,
    pub layout: String,
    pub hide_native_taskbar: bool,
    pub auto_hide_fullscreen: bool,
    pub auto_hide_idle: bool,
    pub mac_minimize: bool,
    pub window_previews: bool,
    pub multi_monitor: bool,
    pub magnification: bool,
    pub skin: String,
    pub surface: String,
    pub palette: String,
    pub widgets: Vec<String>,
    pub pinned_apps: Vec<PinnedApp>,
    pub native_tb: TranslucentTbConfig,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            position: "bottom".to_string(),
            layout: "floating".to_string(),
            hide_native_taskbar: false,
            auto_hide_fullscreen: true,
            auto_hide_idle: false,
            mac_minimize: true,
            window_previews: true,
            multi_monitor: true,
            magnification: true,
            skin: "mono".to_string(),
            surface: "obsidian".to_string(),
            palette: "acid-lime".to_string(),
            widgets: vec![
                "media".to_string(),
                "clock".to_string(),
                "battery".to_string(),
            ],
            pinned_apps: Vec::new(),
            native_tb: TranslucentTbConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherDefaultConfig {
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub unit: String,
}

impl Default for WeatherDefaultConfig {
    fn default() -> Self {
        Self {
            city: "Chennai".to_string(),
            lat: 13.0827,
            lon: 80.2707,
            unit: "C".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetInstanceConfig {
    pub instance_id: String,
    pub kind: String,
    pub size: String,
    pub monitor_id: String,
    pub x: i32,
    pub y: i32,
    pub material: String,
    pub opacity: f32,
    pub accent: String,
    pub locked: bool,
    pub visible: bool,
    pub z_order: i32,
    pub scale: f32,
    pub settings: serde_json::Value,
}

impl Default for WidgetInstanceConfig {
    fn default() -> Self {
        Self {
            instance_id: String::new(),
            kind: "clock-depth".to_string(),
            size: "hero".to_string(),
            monitor_id: "primary".to_string(),
            x: 72,
            y: 72,
            material: "inherit".to_string(),
            opacity: 1.0,
            accent: "auto".to_string(),
            locked: false,
            visible: true,
            z_order: 0,
            scale: 1.0,
            settings: serde_json::Value::Object(serde_json::Map::new()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsV2Config {
    pub enabled: bool,
    pub lock_all: bool,
    pub snap_to_grid: bool,
    pub sync_material_with_island: bool,
    pub global_material: String,
    pub peek_hotkey_enabled: bool,
    pub weather_default: WeatherDefaultConfig,
    pub instances: Vec<WidgetInstanceConfig>,
}

impl Default for WidgetsV2Config {
    fn default() -> Self {
        Self {
            enabled: true,
            lock_all: false,
            snap_to_grid: true,
            sync_material_with_island: true,
            global_material: "obsidian".to_string(),
            peek_hotkey_enabled: true,
            weather_default: WeatherDefaultConfig::default(),
            instances: Vec::new(),
        }
    }
}

fn default_scale() -> f32 {
    1.0
}

fn default_engine_version() -> String {
    "1.0.0".to_string()
}
fn default_skin() -> String {
    "mono".to_string()
}
fn default_surface() -> String {
    "obsidian".to_string()
}
fn default_shape() -> String {
    "rect".to_string()
}
fn default_palette() -> String {
    "acid-lime".to_string()
}
fn default_pack_title() -> String {
    "Solitude".to_string()
}
fn default_accent() -> String {
    "#FFFFFF".to_string()
}
fn default_countdown_label() -> String {
    "MILESTONE".to_string()
}
fn default_countdown_date() -> String {
    "2026-12-31".to_string()
}
