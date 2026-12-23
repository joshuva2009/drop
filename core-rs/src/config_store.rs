use crate::logging::{drop_data_root, log_warn};
use drop_shared::{
    AgentHubConfig, CalendarConfig, FocusSettings, GameStripConfig, IslandConfig,
    MountedWidgetConfig, NotificationsConfig, PackContext, PlaylistConfig, ReminderItem,
    SetupProfile, StreamToolsConfig, TaskbarConfig, WebDrawerConfig, WidgetProvidersConfig,
    WidgetsV2Config,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreConfig {
    pub active_wallpaper: String,
    pub monitor_mode: String,
    pub monitor_wallpapers: HashMap<String, String>,
    pub scaling: String,
    pub fps: u32,
    pub playback_rate: f32,
    pub muted: bool,
    pub auto_pause_fullscreen: bool,
    pub auto_pause_mode: String,
    pub auto_pause_battery: bool,
    pub cold_pause_sec: u32,
    pub font_family: String,
    pub widgets_locked: bool,
    pub hotkeys_enabled: bool,
    pub pack_context: PackContext,
    pub mounted_widgets: Vec<MountedWidgetConfig>,
    pub widgets_v2: WidgetsV2Config,
    pub playlist: PlaylistConfig,
    pub island: IslandConfig,
    pub profiles: Vec<SetupProfile>,
    pub active_profile: String,
    pub reminders: Vec<ReminderItem>,
    pub focus: FocusSettings,
    pub agent_hub: AgentHubConfig,
    pub game_strip: GameStripConfig,
    pub widget_providers: WidgetProvidersConfig,
    pub notifications: NotificationsConfig,
    pub web_drawer: WebDrawerConfig,
    pub stream_tools: StreamToolsConfig,
    pub taskbar: TaskbarConfig,
    pub calendar: CalendarConfig,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            active_wallpaper: String::new(),
            monitor_mode: "per_monitor".to_string(),
            monitor_wallpapers: HashMap::new(),
            scaling: "fill".to_string(),
            fps: 60,
            playback_rate: 1.0,
            muted: true,
            auto_pause_fullscreen: true,
            auto_pause_mode: "any_window".to_string(),
            auto_pause_battery: true,
            cold_pause_sec: 5,
            font_family: "apple_auto".to_string(),
            widgets_locked: false,
            hotkeys_enabled: true,
            pack_context: PackContext::default(),
            mounted_widgets: Vec::new(),
            widgets_v2: WidgetsV2Config::default(),
            playlist: PlaylistConfig::default(),
            island: IslandConfig::default(),
            profiles: Vec::new(),
            active_profile: String::new(),
            reminders: Vec::new(),
            focus: FocusSettings::default(),
            agent_hub: AgentHubConfig::default(),
            game_strip: GameStripConfig::default(),
            widget_providers: WidgetProvidersConfig::default(),
            notifications: NotificationsConfig::default(),
            web_drawer: WebDrawerConfig::default(),
            stream_tools: StreamToolsConfig::default(),
            taskbar: TaskbarConfig::default(),
            calendar: CalendarConfig::default(),
        }
    }
}

pub fn config_path() -> PathBuf {
    drop_data_root().join("config.json")
}

pub fn load_config() -> CoreConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return CoreConfig::default();
    };
    serde_json::from_str::<CoreConfig>(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
        log_warn(&format!("Failed parsing config.json, using defaults: {e}"));
        CoreConfig::default()
    })
}

pub fn save_config(cfg: &CoreConfig) {
    let path = config_path();
    let tmp = drop_data_root().join("config.json.tmp");

    let Ok(pretty) = serde_json::to_string_pretty(cfg) else {
        log_warn("Failed serializing config.json");
        return;
    };

    if let Err(e) = fs::write(&tmp, pretty.as_bytes()) {
        log_warn(&format!("Failed writing config.json.tmp: {e}"));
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
        if let Err(e) = MoveFileExW(
            PCWSTR(tmp_w.as_ptr()),
            PCWSTR(dst_w.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        ) {
            log_warn(&format!("MoveFileExW config.json failed: {e}"));
        }
    }
}
