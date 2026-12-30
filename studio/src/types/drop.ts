export type NavTab =
  | 'wallpapers'
  | 'creators'
  | 'appearance'
  | 'island'
  | 'taskbar'
  | 'widgets'
  | 'calls'
  | 'streaming'
  | 'gaming'
  | 'agents'
  | 'tools'
  | 'keys'
  | 'general';
export type FilterCategory = 'All' | 'Mono' | 'Play' | 'Focus' | 'Study' | 'Minimal';
export type WidgetSkin = 'mono' | 'play';
export type MonoSurface = 'obsidian' | 'smoke' | 'paper';
export type PlayShape = 'pill' | 'scallop' | 'soft';
export type ScalingMode = 'fill' | 'fit';
export type VideoQuality = 'balanced' | 'ultra';
export type MonitorMode = 'per_monitor' | 'clone' | 'span';
export type MediaKind = 'video' | 'image' | 'none';
export type IslandStyle = 'notch' | 'pill' | 'line';
export type IslandTheme =
  | 'obsidian'
  | 'graphite'
  | 'liquid_glass'
  | 'clear_glass'
  | 'textured_glass'
  | 'acrylic'
  | 'aero'
  | 'clear'
  | 'midnight'
  | 'titanium'
  | 'forest'
  | 'sunset'
  | 'glass'
  | 'rose'
  | 'peach'
  | 'sakura'
  | 'paper'
  | 'play'
  | 'pearl'
  | 'sand'
  | 'sage'
  | 'blush'
  | 'slate'
  | 'ocean'
  | 'espresso'
  | 'wine'
  | 'plum'
  | 'olive'
  | 'sync';
export type IslandScrubberStyle = 'wave' | 'waveform' | 'dots' | 'bar';
export type RestingMusicStyle = 'vinyl' | 'waveform';
export type IslandMotionMode = 'fluid' | 'balanced' | 'battery_saver';
export type AutoPauseMode = 'any_window' | 'maximized_or_fullscreen' | 'fullscreen_only';
export type FontFamilyOption = 'apple_auto' | 'sf_pro' | 'geist' | 'segoe_variable';

export interface BentoTodoItem {
  id: number;
  text: string;
  done: boolean;
}

export interface IslandConfig {
  enabled: boolean;
  style: IslandStyle;
  theme: IslandTheme;
  accent_hex?: string;
  scrubber_style?: IslandScrubberStyle;
  resting_music_style?: RestingMusicStyle;
  motion_mode?: IslandMotionMode;
  acrylic_backdrop: boolean;
  hide_on_fullscreen: boolean;
  smart_dodge?: boolean;
  reminders_over_fullscreen?: boolean;
  clipboard_alerts: boolean;
  lyrics_enabled: boolean;
  offset_x: number;
  pinned: boolean;
  quick_apps?: PinnedApp[];
  nav_tabs?: string[];
  bento_cards?: string[];
  todo_items?: BentoTodoItem[];
  state?: string;
  active_tab?: string;
  tucked?: boolean;
}

export interface SetupProfileSummary {
  name: string;
  bound_apps: string[];
  is_default: boolean;
}

export interface ShelfItem {
  id: number;
  name: string;
  path: string;
  size_bytes: number;
  ext: string;
  added_at: number;
  is_temp: boolean;
}

export interface BeamStatus {
  active: boolean;
  url: string;
  port: number;
  pin: string;
  pending_device: { request_id: string; device: string } | null;
  paired_count: number;
  mac_address: string;
  lan_ip: string;
}

export interface ReminderItem {
  id: number;
  title: string;
  due_epoch_ms: number;
  repeat: string;
  done: boolean;
  snoozed_until_ms: number;
}

export interface FocusState {
  pomodoro_running: boolean;
  pomodoro_phase: string;
  remaining_sec: number;
  focus_min: number;
  break_min: number;
  stopwatch_running: boolean;
  stopwatch_ms: number;
  laps: number[];
  hydration_interval_min: number;
  pending_reminders: number;
}

export interface MonitorInfo {
  id: string;
  device_name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  is_primary: boolean;
}

export interface PlaylistConfig {
  enabled: boolean;
  interval_minutes: number;
  shuffle: boolean;
  items: string[];
  current_index: number;
}

export interface PlayPalette {
  id: string;
  name: string;
  ink: string;
  paper: string;
  accent: string;
}

export interface SetupPack {
  id: string;
  slug: string;
  edition_code: string;
  title: string;
  subtitle: string;
  skin: WidgetSkin;
  tags: string[];
  pc_video_url: string;
  pc_video_ultra_url?: string;
  pc_video_hevc10_url?: string;
  pc_video_av1_url?: string;
  pc_preview_url?: string;
  pc_poster_url?: string;
  pc_resolution: string;
  pc_fps: number;
  pc_file_size_mb: number;
  accent_hex: string;
  quotes: string[];
  default_widget_theme: {
    surface?: MonoSurface;
    palette?: string;
    shape?: PlayShape;
    widgets?: string[];
  };
  creator_label: string;
  is_featured: boolean;
  sort_order: number;
}

export interface CloudWidget {
  id: string;
  slug: string;
  name: string;
  description: string;
  skin: 'mono' | 'play' | 'both';
  category: string;
  latest_version: string;
  min_engine_version: string;
  required_providers: string[];
  install_count: number;
  bundle_url?: string;
  sha256?: string;
  bundle_size_kb: number;
  changelog?: string;
  manifest: Record<string, unknown>;
}

export interface InstalledWidget {
  id: string;
  name: string;
  version: string;
  skin: string;
  manifest_path: string;
}

export interface WidgetUpdateInfo {
  slug: string;
  latest_version: string;
  bundle_url: string;
  sha256: string;
  bundle_size_kb: number;
  changelog: string;
}

export interface CachedFileInfo {
  filename: string;
  path: string;
  size_mb: number;
}

export interface CacheInfo {
  total_mb: number;
  files: CachedFileInfo[];
}

export interface ImportedMedia {
  filename: string;
  path: string;
  size_mb: number;
  media_type: 'video' | 'image' | string;
}

export interface CoreStats {
  state?: string;
  paused: boolean;
  pause_flags: number;
  auto_pause_mode?: AutoPauseMode;
  pause_reason?: string;
  font_family?: FontFamilyOption;
  active_font_name?: string;
  sf_pro_installed?: boolean;
  fps: number;
  ram_mb: number;
  private_mb?: number;
  active_wallpaper: string;
  media_kind?: MediaKind;
  playback_rate?: number;
  hotkeys_enabled?: boolean;
  cold_pause_sec?: number;
  monitor_mode?: MonitorMode;
  monitors?: MonitorInfo[];
  monitor_wallpapers?: Record<string, string>;
  playlist?: PlaylistConfig;
  video_width?: number;
  video_height?: number;
  supported_codecs?: string[];
  gpu_adapter?: string;
  launch_at_startup?: boolean;
  power_mode?: 'battery' | 'balanced' | 'performance' | string;
  quick_apps?: PinnedApp[];
  audio?: AudioState;
  capture?: {
    recording: boolean;
    elapsed_sec: number;
  };
  widgets_locked: boolean;
  mounted_widgets: string[];
  mounted_widget_scales?: Record<string, number>;
  widget_count?: number;
  widget_renders_total?: number;
  widget_occluded?: boolean;
  active_widget_kinds?: string[];
  desktop_peek_active?: boolean;
  widgets_v2?: WidgetsV2Snapshot;
  island?: IslandConfig;
  clipboard_count?: number;
  shelf_count?: number;
  shelf_items?: ShelfItem[];
  beam?: BeamStatus;
  focus?: FocusState;
  reminders?: ReminderItem[];
  profiles?: SetupProfileSummary[];
  active_profile?: string;
  auto_matched_profile?: string | null;
  agent_hub?: {
    config: AgentHubConfig;
    hook_url: string;
    sessions: AgentSession[];
  };
  game_strip?: GameStripSnapshot;
  game_strip_config?: GameStripConfig;
  widget_providers?: WidgetProvidersConfig;
  notifications?: {
    config: NotificationsConfig;
    unread_count: number;
    items: NotificationItem[];
  };
  web_drawer?: {
    open: boolean;
    active_url: string | null;
    config: WebDrawerConfig;
  };
  stream_tools?: StreamToolsSnapshot;
  stream_tools_config?: StreamToolsConfig;
  taskbar?: {
    config: TaskbarConfig;
    native_tb?: TranslucentTbConfig;
    native_tb_state?: string;
    backend?: 'win11_xaml_tap' | 'win32_dwm_only' | string;
    contrast_boost?: boolean;
    alignment?: 'center' | 'left' | string;
    autohide?: boolean;
  };
  calendar?: CalendarSnapshot;
  camera_mirror_active?: boolean;
  start_menu_open?: boolean;
}

export interface PinnedApp {
  name: string;
  exe_path: string;
  args: string;
}

/** 'fade' melts upward into the wallpaper, 'across' blends left to right. */
export type TbGradientMode = 'none' | 'fade' | 'across';

export type TbStateMode = 'normal' | 'opaque' | 'clear' | 'blur' | 'acrylic';

export interface TbStateRule {
  enabled: boolean;
  mode: TbStateMode;
  color_hex: string;
  alpha: number;
  show_line: boolean;
}

export interface TranslucentTbConfig {
  enabled: boolean;
  auto_contrast?: boolean;
  sync_pack_tint?: boolean;
  rounded_enabled?: boolean;
  rounded_mode?: 'full' | 'dock';
  round_on_maximized?: boolean;
  corner_radius?: number;
  margin_x?: number;
  margin_top?: number;
  margin_bottom?: number;
  show_pill_border?: boolean;
  pill_border_hex?: string;
  pill_border_alpha?: number;
  /** Second outline color, empty for a single color. */
  pill_border2_hex?: string;
  pill_border_px?: number;
  gradient_mode?: TbGradientMode;
  gradient_hex?: string;
  desktop: TbStateRule;
  visible_window: TbStateRule;
  maximized_window: TbStateRule;
  start_opened: TbStateRule;
  battery_saver: TbStateRule;
  ignored_apps: string[];
}

export interface CalendarEventItem {
  id: number;
  title: string;
  start_epoch_sec: number;
  duration_min: number;
  meeting_url: string;
  from_ics?: boolean;
}

export interface CalendarNextEvent {
  id: number;
  title: string;
  start_epoch_sec: number;
  duration_min: number;
  meeting_url: string;
  countdown_label: string;
  is_live: boolean;
  is_soon: boolean;
}

export interface CalendarSnapshot {
  ics_url: string;
  events_count: number;
  next_event?: CalendarNextEvent | null;
  upcoming: CalendarEventItem[];
}

export interface TaskbarConfig {
  enabled: boolean;
  position: 'bottom' | 'left' | 'right' | string;
  layout: 'floating' | 'edge' | string;
  hide_native_taskbar: boolean;
  auto_hide_fullscreen: boolean;
  auto_hide_idle?: boolean;
  mac_minimize?: boolean;
  window_previews?: boolean;
  multi_monitor: boolean;
  magnification: boolean;
  skin: string;
  surface: IslandTheme | string;
  palette: string;
  widgets: string[];
  pinned_apps: PinnedApp[];
  native_tb?: TranslucentTbConfig;
}

export interface TaskbarAppItem {
  key: string;
  name: string;
  exe_path: string;
  args: string;
  pinned: boolean;
  running: boolean;
  active: boolean;
  hwnd: number;
}

export interface NotificationsConfig {
  enabled: boolean;
  island_toasts: boolean;
  observe_os_toasts: boolean;
}

export interface NotificationItem {
  id: number;
  app: string;
  title: string;
  body: string;
  timestamp_hhmm: string;
  unread: boolean;
}

export interface WebDrawerPreset {
  id: string;
  name: string;
  url: string;
  width: number;
  height: number;
}

export interface WebDrawerConfig {
  over_games: boolean;
  active_preset_id: string;
  presets: WebDrawerPreset[];
}

export interface StreamToolsConfig {
  obs_enabled: boolean;
  obs_host: string;
  obs_port: number;
  obs_password: string;
  watch_exports: boolean;
  twitch_enabled: boolean;
  twitch_channel: string;
}

export interface ExportProgressItem {
  id: string;
  app: string;
  label: string;
  progress: number;
  eta: string;
  status: string;
}

export interface StreamToolsSnapshot {
  obs_enabled: boolean;
  obs_connected: boolean;
  obs_status: string;
  recording: boolean;
  record_paused: boolean;
  record_timecode: string;
  streaming: boolean;
  stream_timecode: string;
  watch_exports: boolean;
  active_export: ExportProgressItem | null;
  exports: ExportProgressItem[];
  twitch_enabled: boolean;
  twitch_connected: boolean;
  twitch_channel: string;
}

export interface AgentHubConfig {
  enabled: boolean;
  watch_processes: boolean;
}

export interface AgentSession {
  session_id: string;
  agent: string;
  badge?: string;
  accent_hex?: string;
  status: string;
  task: string;
  progress: number;
  tokens_used: number;
  pid: number;
  hwnd: number;
  last_seen_unix?: number;
}

export interface GameStripConfig {
  enabled: boolean;
  auto_on_fullscreen: boolean;
}

export interface GameStripSnapshot {
  enabled?: boolean;
  auto_on_fullscreen?: boolean;
  active: boolean;
  fps: number;
  frame_ms: number;
  low_1pct_fps: number;
  cpu_pct: number;
  ram_pct: number;
  vram_mb: number;
  battery_pct?: number;
  fps_source: 'etw_dxgi' | 'dwm_fallback' | 'idle' | string;
  etw_available: boolean;
}

export interface WidgetProvidersConfig {
  weather_city: string;
  weather_lat: number;
  weather_lon: number;
  worldclock_label: string;
  worldclock_offset_hours: number;
  worldclock_label_2: string;
  worldclock_offset_hours_2: number;
  photo_path: string;
  github_username: string;
  visualizer_style?: string;
  visualizer_accent?: string;
  gif_path?: string;
  social_platform?: string;
  social_label?: string;
  social_handle?: string;
  social_count?: number;
  ticker_symbol?: string;
}

export interface AudioState {
  mic_muted: boolean;
  call_active: boolean;
  call_seconds: number;
  volume: number;
  volume_muted: boolean;
  brightness: number;
  brightness_supported: boolean;
}

export interface AudioDeviceItem {
  id: string;
  name: string;
  is_default: boolean;
}

export interface ClipboardItemView {
  id: number;
  kind: string;
  title: string;
  preview: string;
  pinned: boolean;
  timestamp_unix: number;
  image_width: number;
  image_height: number;
}

export interface PlayTimeRecord {
  exe: string;
  name: string;
  today_sec: number;
  total_sec: number;
}

export type WidgetV2Size = 'small' | 'medium' | 'large' | 'wide' | 'hero' | 'custom';
/** Any solid island finish works on widgets too. */
export type WidgetV2Material = 'inherit' | 'frameless' | 'outline' | IslandTheme;
export type WidgetCardShape = 'sharp' | 'soft' | 'round' | 'extra';
export type WidgetCardEdge = 'fine' | 'none' | 'accent' | 'double';

export interface WidgetCatalogItem {
  kind: string;
  name: string;
  category: 'Clocks' | 'Productivity' | 'Media' | 'Weather' | 'System & Dev' | string;
  description: string;
  supported_sizes: WidgetV2Size[];
  default_size: WidgetV2Size;
  default_material: WidgetV2Material;
  default_settings: Record<string, unknown>;
}

export interface WidgetInstanceInfo {
  instance_id: string;
  kind: string;
  size: WidgetV2Size;
  monitor_id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  material: WidgetV2Material;
  opacity: number;
  accent: string;
  locked: boolean;
  visible: boolean;
  z_order: number;
  scale: number;
  occluded: boolean;
  settings: Record<string, unknown>;
  dpi_scale?: number;
}

export interface WeatherDefaultConfig {
  city: string;
  lat: number;
  lon: number;
  unit: 'C' | 'F' | string;
}

export interface WidgetsV2Snapshot {
  enabled: boolean;
  lock_all: boolean;
  snap_to_grid: boolean;
  sync_material_with_island: boolean;
  global_material: WidgetV2Material;
  card_shape?: WidgetCardShape;
  card_edge?: WidgetCardEdge;
  /** 'auto' follows the wallpaper. */
  global_accent?: string;
  peek_hotkey_enabled: boolean;
  desktop_peek_active: boolean;
  weather_default: WeatherDefaultConfig;
  instances: WidgetInstanceInfo[];
}

export interface WidgetTaskEntry {
  id: number;
  text: string;
  done: boolean;
}

export interface GeocodeCityResult {
  name: string;
  country: string;
  admin1: string;
  lat: number;
  lon: number;
}

export interface LaunchIntent {
  tab?: string | null;
  widget?: string | null;
}

