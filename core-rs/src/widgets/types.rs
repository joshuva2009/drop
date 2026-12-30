use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const SHADOW_PAD_L: f32 = 12.0;
pub const SHADOW_PAD_T: f32 = 8.0;
pub const SHADOW_PAD_R: f32 = 12.0;
pub const SHADOW_PAD_B: f32 = 18.0;
pub const WIDGET_MARGIN_LOGICAL: i32 = 24;
pub const WIDGET_TOP_ISLAND_CLEARANCE: i32 = 56;
pub const WIDGET_GUTTER_LOGICAL: i32 = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    // Clocks & World (5)
    ClockDepth,
    ClockFlip,
    ClockAnalog,
    ClockWorld,
    CalendarMonth,
    // Productivity & Focus (8)
    ProgressTime,
    PomodoroFocus,
    CountdownEvent,
    TasksChecklist,
    NotesScratchpad,
    HabitsGrid,
    CalendarUpnext,
    QuotesDaily,
    // Media & Aesthetics (3)
    MediaVinyl,
    MediaLyrics,
    PhotoFrame,
    // Weather (2)
    WeatherCurrent,
    WeatherForecast,
    // System, Hardware & Dev (6)
    BatteriesRing,
    SystemTelemetry,
    NetworkSpeed,
    StorageDrives,
    QuickLaunch,
    GithubContrib,
    // Aesthetic Signature Suite (3)
    ClockAesthetic,
    VisualizerEdge,
    MediaBadge,
    // Gaming Setup Suite (4)
    GamingFpsHud,
    GamingSystemRings,
    GamingAudioReactive,
    GamingQuickLaunch,
    // Legacy starter/cloud manifests (e.g. Rainmeter legends / custom zip packs)
    LegacyManifest(String),
}

impl WidgetKind {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clock-depth" | "drop-clock" | "drop-mond" | "mond" => Self::ClockDepth,
            "clock-flip" => Self::ClockFlip,
            "clock-analog" => Self::ClockAnalog,
            "clock-world" | "drop-worldclock" => Self::ClockWorld,
            "calendar-month" => Self::CalendarMonth,
            "progress-time" => Self::ProgressTime,
            "pomodoro-focus" => Self::PomodoroFocus,
            "countdown-event" | "drop-countdown" => Self::CountdownEvent,
            "tasks-checklist" => Self::TasksChecklist,
            "notes-scratchpad" => Self::NotesScratchpad,
            "habits-grid" => Self::HabitsGrid,
            "calendar-upnext" => Self::CalendarUpnext,
            "quotes-daily" | "drop-quote" => Self::QuotesDaily,
            "media-vinyl" => Self::MediaVinyl,
            "media-lyrics" => Self::MediaLyrics,
            "photo-frame" | "drop-photo" => Self::PhotoFrame,
            "weather-current" | "drop-weather" => Self::WeatherCurrent,
            "weather-forecast" => Self::WeatherForecast,
            "batteries-ring" | "drop-batteries" => Self::BatteriesRing,
            "system-telemetry" | "drop-gauges" | "gauges" => Self::SystemTelemetry,
            "network-speed" => Self::NetworkSpeed,
            "storage-drives" => Self::StorageDrives,
            "quick-launch" => Self::QuickLaunch,
            "github-contrib" | "drop-github" => Self::GithubContrib,
            "clock-aesthetic" => Self::ClockAesthetic,
            "visualizer-edge" => Self::VisualizerEdge,
            "media-badge" => Self::MediaBadge,
            "gaming-fps-hud" => Self::GamingFpsHud,
            "gaming-system-rings" => Self::GamingSystemRings,
            "gaming-audio-reactive" => Self::GamingAudioReactive,
            "gaming-quick-launch" => Self::GamingQuickLaunch,
            other => Self::LegacyManifest(other.to_string()),
        }
    }

    pub fn canonical_str(&self) -> String {
        match self {
            Self::ClockDepth => "clock-depth".to_string(),
            Self::ClockFlip => "clock-flip".to_string(),
            Self::ClockAnalog => "clock-analog".to_string(),
            Self::ClockWorld => "clock-world".to_string(),
            Self::CalendarMonth => "calendar-month".to_string(),
            Self::ProgressTime => "progress-time".to_string(),
            Self::PomodoroFocus => "pomodoro-focus".to_string(),
            Self::CountdownEvent => "countdown-event".to_string(),
            Self::TasksChecklist => "tasks-checklist".to_string(),
            Self::NotesScratchpad => "notes-scratchpad".to_string(),
            Self::HabitsGrid => "habits-grid".to_string(),
            Self::CalendarUpnext => "calendar-upnext".to_string(),
            Self::QuotesDaily => "quotes-daily".to_string(),
            Self::MediaVinyl => "media-vinyl".to_string(),
            Self::MediaLyrics => "media-lyrics".to_string(),
            Self::PhotoFrame => "photo-frame".to_string(),
            Self::WeatherCurrent => "weather-current".to_string(),
            Self::WeatherForecast => "weather-forecast".to_string(),
            Self::BatteriesRing => "batteries-ring".to_string(),
            Self::SystemTelemetry => "system-telemetry".to_string(),
            Self::NetworkSpeed => "network-speed".to_string(),
            Self::StorageDrives => "storage-drives".to_string(),
            Self::QuickLaunch => "quick-launch".to_string(),
            Self::GithubContrib => "github-contrib".to_string(),
            Self::ClockAesthetic => "clock-aesthetic".to_string(),
            Self::VisualizerEdge => "visualizer-edge".to_string(),
            Self::MediaBadge => "media-badge".to_string(),
            Self::GamingFpsHud => "gaming-fps-hud".to_string(),
            Self::GamingSystemRings => "gaming-system-rings".to_string(),
            Self::GamingAudioReactive => "gaming-audio-reactive".to_string(),
            Self::GamingQuickLaunch => "gaming-quick-launch".to_string(),
            Self::LegacyManifest(id) => id.clone(),
        }
    }

    pub fn is_legacy_alias_mond(raw: &str) -> bool {
        matches!(raw.trim().to_ascii_lowercase().as_str(), "drop-mond" | "mond")
    }

    pub fn supported_sizes(&self) -> Vec<WidgetSize> {
        match self {
            Self::ClockDepth => vec![WidgetSize::Hero, WidgetSize::Medium, WidgetSize::Wide],
            Self::ClockFlip => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::ClockAnalog => vec![WidgetSize::Small, WidgetSize::Large],
            Self::ClockWorld => vec![WidgetSize::Medium, WidgetSize::Wide, WidgetSize::Small],
            Self::CalendarMonth => vec![WidgetSize::Small, WidgetSize::Medium, WidgetSize::Large],
            Self::ProgressTime => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::PomodoroFocus => vec![WidgetSize::Medium, WidgetSize::Small],
            Self::CountdownEvent => vec![WidgetSize::Small, WidgetSize::Medium, WidgetSize::Wide],
            Self::TasksChecklist => vec![WidgetSize::Medium, WidgetSize::Large, WidgetSize::Small],
            Self::NotesScratchpad => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Large],
            Self::HabitsGrid => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Large],
            Self::CalendarUpnext => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Large],
            Self::QuotesDaily => vec![WidgetSize::Medium, WidgetSize::Wide, WidgetSize::Small],
            Self::MediaVinyl => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::MediaLyrics => vec![WidgetSize::Wide, WidgetSize::Medium, WidgetSize::Hero],
            Self::PhotoFrame => vec![WidgetSize::Small, WidgetSize::Medium, WidgetSize::Large],
            Self::WeatherCurrent => vec![WidgetSize::Small, WidgetSize::Medium],
            Self::WeatherForecast => vec![WidgetSize::Medium, WidgetSize::Wide],
            Self::BatteriesRing => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::SystemTelemetry => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::NetworkSpeed => vec![WidgetSize::Small, WidgetSize::Medium],
            Self::StorageDrives => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Large],
            Self::QuickLaunch => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::GithubContrib => vec![WidgetSize::Medium, WidgetSize::Wide, WidgetSize::Large],
            Self::ClockAesthetic => vec![WidgetSize::Hero, WidgetSize::Medium, WidgetSize::Large, WidgetSize::Wide],
            Self::VisualizerEdge => vec![WidgetSize::Wide, WidgetSize::Medium, WidgetSize::Hero],
            Self::MediaBadge => vec![WidgetSize::Medium, WidgetSize::Small, WidgetSize::Wide],
            Self::GamingFpsHud => vec![WidgetSize::Medium, WidgetSize::Wide],
            Self::GamingSystemRings => vec![WidgetSize::Medium, WidgetSize::Small],
            Self::GamingAudioReactive => vec![WidgetSize::Small, WidgetSize::Large],
            Self::GamingQuickLaunch => vec![WidgetSize::Wide, WidgetSize::Medium],
            Self::LegacyManifest(_) => vec![WidgetSize::Custom(280, 124)],
        }
    }

    pub fn default_size(&self) -> WidgetSize {
        self.supported_sizes()
            .into_iter()
            .next()
            .unwrap_or(WidgetSize::Medium)
    }

    pub fn default_material(&self) -> WidgetMaterial {
        match self {
            Self::ClockDepth
            | Self::QuotesDaily
            | Self::MediaLyrics
            | Self::ClockAesthetic
            | Self::VisualizerEdge
            | Self::MediaBadge
            | Self::GamingAudioReactive => WidgetMaterial::Frameless,
            _ => WidgetMaterial::Inherit,
        }
    }

    pub fn default_settings(&self, raw_id: &str) -> Value {
        match self {
            Self::ClockDepth => {
                let style = if Self::is_legacy_alias_mond(raw_id) {
                    "mond"
                } else {
                    "ios_clean"
                };
                json!({
                    "style": style,
                    "use_24h": false,
                    "show_seconds": false,
                    "show_date": true,
                    "scale": 1.0,
                    "font_weight": "bold",
                    "text_color": "#FFFFFF",
                    "align": "center",
                    "depth_mask_path": null
                })
            }
            Self::ClockFlip => json!({
                "use_24h": false,
                "show_seconds": false,
                "show_ampm_badge": true
            }),
            Self::ClockAnalog => json!({
                "face": "apple_dark",
                "show_numbers": true,
                "show_seconds": true,
                "second_hand_color": "#FF9F0A",
                "city_label": "LOCAL"
            }),
            Self::ClockWorld => json!({
                "use_24h": true,
                "show_mini_dial": true,
                "cities": [
                    { "label": "Chennai", "tz_offset_min": 330 },
                    { "label": "London", "tz_offset_min": 0 },
                    { "label": "New York", "tz_offset_min": -300 },
                    { "label": "Tokyo", "tz_offset_min": 540 }
                ]
            }),
            Self::CalendarMonth => json!({
                "week_starts_monday": true,
                "highlight_color": "auto"
            }),
            Self::ProgressTime => json!({
                "mode": "bars",
                "show_day": true,
                "show_week": true,
                "show_month": true,
                "show_year": true,
                "year_label": null
            }),
            Self::PomodoroFocus => json!({
                "focus_minutes": 25,
                "short_break_minutes": 5,
                "long_break_minutes": 15,
                "sessions_before_long": 4,
                "sync_island": true,
                "label": "Deep Work"
            }),
            Self::CountdownEvent => json!({
                "title": "Launch Day",
                "target_iso": "2027-01-01T00:00:00",
                "start_iso": null,
                "style": "hero_days"
            }),
            Self::TasksChecklist => json!({
                "title": "Today",
                "list_id": "default",
                "hide_completed": false
            }),
            Self::NotesScratchpad => json!({
                "note_id": "default",
                "title": "Scratchpad",
                "content": "# Today's Focus\n- Ship clean widgets\n- Keep idle CPU at 0%",
                "tint": "neutral"
            }),
            Self::HabitsGrid => json!({
                "habits": [
                    { "id": "workout", "name": "Workout", "color": "#30D158" },
                    { "id": "build", "name": "Deep Work", "color": "#0A84FF" }
                ]
            }),
            Self::CalendarUpnext => json!({
                "ics_path": "",
                "ics_url": "",
                "manual_events": []
            }),
            Self::QuotesDaily => json!({
                "rotate": "daily",
                "custom_quotes": [],
                "align": "left"
            }),
            Self::MediaVinyl => json!({
                "art_style": "vinyl",
                "show_scrubber": true,
                "hide_when_idle": false
            }),
            Self::MediaLyrics => json!({}),
            Self::PhotoFrame => json!({
                "source_path": "",
                "interval_minutes": 30,
                "shuffle": true,
                "caption": null,
                "monochrome": false
            }),
            Self::WeatherCurrent => json!({
                "city": "Chennai",
                "lat": 13.0827,
                "lon": 80.2707,
                "unit": "C"
            }),
            Self::WeatherForecast => json!({
                "view": "hourly",
                "city": "Chennai",
                "lat": 13.0827,
                "lon": 80.2707,
                "unit": "C"
            }),
            Self::BatteriesRing => json!({}),
            Self::SystemTelemetry => json!({
                "style": "rings",
                "metrics": ["cpu", "ram", "vram", "uptime"],
                "interval_sec": 2
            }),
            Self::NetworkSpeed => json!({
                "interval_sec": 1
            }),
            Self::StorageDrives => json!({
                "drives": []
            }),
            Self::QuickLaunch => json!({
                "items": [
                    { "label": "Terminal", "target": "wt.exe", "icon": "terminal" },
                    { "label": "Explorer", "target": "explorer.exe", "icon": "folder" },
                    { "label": "Browser", "target": "https://www.google.com", "icon": "globe" },
                    { "label": "Settings", "target": "ms-settings:", "icon": "gear" }
                ]
            }),
            Self::GithubContrib => json!({
                "username": "",
                "theme": "emerald"
            }),
            Self::ClockAesthetic => json!({
                "preset": "mond_stencil",
                "ink": "light",
                "glow": false,
                "glow_color": "#FFFFFF",
                "use_24h": false,
                "show_greeting": true,
                "scale": 1.0,
                "custom_font": null
            }),
            Self::VisualizerEdge => json!({
                "anchor": "top_hanging",
                "bar_count": 48,
                "bar_width": 4.0,
                "ink": "light",
                "smoothing": 0.72,
                "hide_when_silent": true
            }),
            Self::MediaBadge => json!({
                "ink": "light",
                "show_controls_on_hover": true,
                "hide_when_idle": false
            }),
            Self::GamingFpsHud => json!({
                "target_hz": 144,
                "show_graph": true
            }),
            Self::GamingSystemRings => json!({
                "accent_mode": "tactical"
            }),
            Self::GamingAudioReactive => json!({
                "show_clock": true,
                "ink": "accent"
            }),
            Self::GamingQuickLaunch => json!({
                "apps": "Steam,Discord,Spotify,Browser,Terminal"
            }),
            Self::LegacyManifest(_) => json!({}),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetSize {
    Small,
    Medium,
    Large,
    Wide,
    Hero,
    Custom(i32, i32),
}

impl WidgetSize {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "small" | "s" => Self::Small,
            "medium" | "m" => Self::Medium,
            "large" | "l" => Self::Large,
            "wide" | "w" => Self::Wide,
            "hero" => Self::Hero,
            _ => Self::Medium,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Wide => "wide",
            Self::Hero => "hero",
            Self::Custom(_, _) => "custom",
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            Self::Small => "Small (1x1)",
            Self::Medium => "Medium (2x1)",
            Self::Large => "Large (2x2)",
            Self::Wide => "Wide (3x1)",
            Self::Hero => "Hero",
            Self::Custom(_, _) => "Custom",
        }
    }

    pub fn logical_dims(&self, scale: f32) -> (i32, i32) {
        let s = if scale.is_finite() {
            scale.clamp(0.7, 1.6)
        } else {
            1.0
        };
        match *self {
            Self::Small => (164, 164),
            Self::Medium => (344, 164),
            Self::Large => (344, 344),
            Self::Wide => (524, 136),
            Self::Hero => (
                (480.0 * s).round().max(240.0) as i32,
                (210.0 * s).round().max(110.0) as i32,
            ),
            Self::Custom(w, h) => (
                ((w as f32) * s).round().max(48.0) as i32,
                ((h as f32) * s).round().max(48.0) as i32,
            ),
        }
    }

    pub fn corner_radius(&self) -> f32 {
        match self {
            Self::Large | Self::Hero => 28.0,
            Self::Custom(_, _) => 14.0,
            _ => 24.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetMaterial {
    Inherit,
    Obsidian,
    LiquidGlass,
    ClearGlass,
    TexturedGlass,
    Frameless,
}

impl WidgetMaterial {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "obsidian" | "smoke" => Self::Obsidian,
            "liquid_glass" | "liquidglass" | "glass" | "acrylic" => Self::LiquidGlass,
            "clear_glass" | "clearglass" | "clear" | "aero" => Self::ClearGlass,
            "textured_glass" | "texturedglass" | "paper" => Self::TexturedGlass,
            "frameless" | "none" => Self::Frameless,
            _ => Self::Inherit,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Inherit => "inherit",
            Self::Obsidian => "obsidian",
            Self::LiquidGlass => "liquid_glass",
            Self::ClearGlass => "clear_glass",
            Self::TexturedGlass => "textured_glass",
            Self::Frameless => "frameless",
        }
    }

    pub fn resolve(self, global_material: &str) -> Self {
        match self {
            Self::Inherit => match Self::parse(global_material) {
                Self::Inherit => Self::Obsidian,
                other => other,
            },
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetAccent {
    Auto,
    Monochrome,
    Custom(String),
}

impl WidgetAccent {
    pub fn parse(raw: &str) -> Self {
        let t = raw.trim();
        if t.eq_ignore_ascii_case("monochrome") || t.eq_ignore_ascii_case("mono") {
            Self::Monochrome
        } else if t.starts_with('#') && t.len() >= 7 {
            Self::Custom(t.to_string())
        } else {
            Self::Auto
        }
    }

    pub fn resolve_color(&self, wallpaper_rgb: [u8; 3]) -> D2D1_COLOR_F {
        match self {
            Self::Monochrome => D2D1_COLOR_F {
                r: 0.96,
                g: 0.96,
                b: 0.97,
                a: 1.0,
            },
            Self::Custom(hex) => parse_hex_color(hex, 1.0),
            Self::Auto => D2D1_COLOR_F {
                r: wallpaper_rgb[0] as f32 / 255.0,
                g: wallpaper_rgb[1] as f32 / 255.0,
                b: wallpaper_rgb[2] as f32 / 255.0,
                a: 1.0,
            },
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshPolicy {
    EventDrivenOnly,
    MinuteTick,
    SecondTickActiveOnly,
    SlowInterval(u32),
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub cursor_hand: bool,
}

impl HitRegion {
    pub fn new(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            id: id.into(),
            x,
            y,
            w,
            h,
            cursor_hand: true,
        }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= (self.x + self.w) && py >= self.y && py <= (self.y + self.h)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetCatalogMeta {
    pub kind: String,
    pub display_name: String,
    pub category: String,
    pub description: String,
    pub supported_sizes: Vec<String>,
    pub default_size: String,
    pub default_material: String,
    pub default_settings: Value,
}

pub fn parse_hex_color(hex: &str, alpha: f32) -> D2D1_COLOR_F {
    let clean = hex.trim().trim_start_matches('#');
    let full = if clean.len() == 3 {
        let mut s = String::with_capacity(6);
        for c in clean.chars() {
            s.push(c);
            s.push(c);
        }
        s
    } else {
        clean.chars().take(6).collect()
    };
    let rgb = u32::from_str_radix(&full, 16).unwrap_or(0xFFFFFF);
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: alpha.clamp(0.0, 1.0),
    }
}

pub fn widgets_catalog() -> Vec<WidgetCatalogMeta> {
    let specs: &[(&str, &str, &str, &str)] = &[
        ("clock-depth", "Depth Hero Clock", "Clocks", "Oversized iOS-style Lock Screen clock with optional foreground depth mask."),
        ("clock-flip", "Flip Clock", "Clocks", "Twin mechanical split-flap tiles with tabular digits and smooth minute flip."),
        ("clock-analog", "Analog Dial", "Clocks", "Minimalist Braun & Apple dial precision clock with sweep second hand."),
        ("clock-world", "World Clocks", "Clocks", "Multi-city timezone strip with day/night sun/moon indicators."),
        ("calendar-month", "Monthly Calendar", "Clocks", "Clean Apple monthly grid with interactive month navigation."),
        ("progress-time", "Time Progress", "Productivity", "Day, Week, Month, and Year progress bars or 365-day dot matrix."),
        ("pomodoro-focus", "Focus Timer", "Productivity", "Interactive Pomodoro ring synced directly with Dynamic Island."),
        ("countdown-event", "Event Countdown", "Productivity", "Clean milestone countdown showing remaining days, hours, and bar."),
        ("tasks-checklist", "Quick Checklist", "Productivity", "Interactive desktop to-do list with instant single-click completion."),
        ("notes-scratchpad", "Scratchpad Note", "Productivity", "Minimal glass sticky note with headings, bullets, and double-click copy."),
        ("habits-grid", "Habit Streaks", "Productivity", "Contribution matrix streak tracker with one-click daily check-in."),
        ("calendar-upnext", "Up Next Agenda", "Productivity", "Upcoming local or .ics calendar schedule with relative countdown pills."),
        ("quotes-daily", "Daily Quote", "Productivity", "Typographic builder & stoic mantra card with offline curated deck."),
        ("media-vinyl", "Vinyl Now Playing", "Media", "Spinning album art vinyl card synced live with Windows SMTC playback."),
        ("media-lyrics", "Floating Lyrics", "Media", "Minimalist synced 3-line lyrics strip following active media playback."),
        ("photo-frame", "Photo Frame", "Media", "Low-memory G2 squircle photo gallery for local artwork or folders."),
        ("weather-current", "Weather & Sun Arc", "Weather", "Live Open-Meteo temperature, condition vector icon, and solar arc."),
        ("weather-forecast", "Hourly & 5-Day", "Weather", "Interactive hourly or 5-day range forecast sharing the weather cache."),
        ("batteries-ring", "Batteries Ring", "System & Dev", "Circular battery rings for PC power and connected Bluetooth devices."),
        ("system-telemetry", "System Telemetry", "System & Dev", "Apple-grade CPU, RAM, VRAM, and uptime rings with occlusion freeze."),
        ("network-speed", "Network Speed", "System & Dev", "Live download/upload throughput meter and 30-point throughput sparkline."),
        ("storage-drives", "Drive Capacity", "System & Dev", "Horizontal capacity bars for local volumes with click-to-open Explorer."),
        ("quick-launch", "Quick Launch", "System & Dev", "Monochrome app, folder, and URL launcher tiles cleanly on desktop."),
        ("github-contrib", "GitHub Graph", "System & Dev", "Public GitHub contributions heatmap with 60-minute cached refresh."),
        ("clock-aesthetic", "Signature Clock", "Clocks", "6 viral aesthetic clock presets: Mond Stencil, Milk Editorial, Anime Glow, Nothing Dots, Vogue Serif, Tokyo Vertical."),
        ("visualizer-edge", "Edge Visualizer", "Media", "Minimalist inverted top-hanging, bottom-rising, or mirrored WASAPI audio spectrum with 0% silence CPU."),
        ("media-badge", "Corner Media Badge", "Media", "Ultra-minimal icon, artist, and track badge with hover playback controls."),
        ("gaming-fps-hud", "FPS & Perf HUD", "Gaming", "Live FPS, frametime, GPU VRAM, CPU, RAM and frame-pacing graph."),
        ("gaming-system-rings", "Tri-Ring Monitor", "Gaming", "NZXT/Activity-style triple radial rings for CPU, GPU VRAM, and RAM."),
        ("gaming-audio-reactive", "VisBubble Spectrum", "Gaming", "360-degree circular WASAPI audio spectrum with centered clock."),
        ("gaming-quick-launch", "Game Dock", "Gaming", "1-click launcher dock for Steam, Discord, Spotify, Browser and Terminal."),
    ];

    specs.iter()
        .map(|&(k_str, name, cat, desc)| {
            let kind = WidgetKind::parse(k_str);
            WidgetCatalogMeta {
                kind: k_str.to_string(),
                display_name: name.to_string(),
                category: cat.to_string(),
                description: desc.to_string(),
                supported_sizes: kind
                    .supported_sizes()
                    .iter()
                    .map(|s| s.as_str().to_string())
                    .collect(),
                default_size: kind.default_size().as_str().to_string(),
                default_material: kind.default_material().as_str().to_string(),
                default_settings: kind.default_settings(k_str),
            }
        })
        .collect()
}
