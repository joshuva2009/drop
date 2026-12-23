import type { User } from '@supabase/supabase-js';
import { create } from 'zustand';
import { MOCK_CLOUD_WIDGETS, MOCK_SETUP_PACKS } from '../data/mockCatalog';
import {
  checkWidgetUpdatesRpc,
  fetchCloudWidgets,
  fetchSetupPacks,
  getCurrentUser,
  incrementWidgetInstallRpc,
  signOutSupabase,
} from '../lib/supabase';
import { selectPackVideoUrl } from '../lib/quality';
import { decodeShareCode, encodeShareCode } from '../lib/shareCode';
import {
  DEFAULT_WIDGETS_V2_SNAPSHOT,
  OFFLINE_WIDGET_CATALOG,
  fetchTasksListIpc,
  fetchWidgetsCatalogIpc,
  getLaunchIntent,
} from '../lib/widgetsApi';
import {
  clearCache,
  deleteCachedFile,
  downloadPackAsset,
  ensureCoreRunning,
  generateMediaThumbnail,
  getCacheInfo,
  importLocalMedia,
  installWidgetBundle,
  ipcSend,
  listImportedMedia,
  listInstalledWidgets,
  listenDownloadProgress,
  pickBackupOpenPath,
  pickBackupSavePath,
  pickGifFile,
  pickImageFile,
  pickMediaFile,
  uninstallWidgetBundle,
} from '../lib/tauriBridge';
import type {
  AgentHubConfig,
  AgentSession,
  AudioDeviceItem,
  AudioState,
  AutoPauseMode,
  BeamStatus,
  CacheInfo,
  ClipboardItemView,
  CalendarSnapshot,
  CloudWidget,
  FilterCategory,
  FocusState,
  FontFamilyOption,
  GameStripConfig,
  GameStripSnapshot,
  ImportedMedia,
  InstalledWidget,
  IslandConfig,
  MediaKind,
  MonitorInfo,
  MonitorMode,
  MonoSurface,
  NavTab,
  NotificationItem,
  NotificationsConfig,
  PlayShape,
  PlayTimeRecord,
  PlaylistConfig,
  ReminderItem,
  ScalingMode,
  SetupPack,
  SetupProfileSummary,
  ShelfItem,
  StreamToolsConfig,
  StreamToolsSnapshot,
  TaskbarConfig,
  TranslucentTbConfig,
  VideoQuality,
  WebDrawerConfig,
  WebDrawerPreset,
  WidgetCatalogItem,
  WidgetProvidersConfig,
  WidgetSkin,
  WidgetTaskEntry,
  WidgetUpdateInfo,
  WidgetsV2Snapshot,
} from '../types/drop';

const BOOKMARKS_KEY = 'drop_bookmarked_pack_slugs';
const QUALITY_KEY = 'drop_video_quality';

function loadVideoQuality(): VideoQuality {
  try {
    return localStorage.getItem(QUALITY_KEY) === 'ultra' ? 'ultra' : 'balanced';
  } catch {
    return 'balanced';
  }
}

function saveVideoQuality(q: VideoQuality): void {
  try {
    localStorage.setItem(QUALITY_KEY, q);
  } catch {
    // Ignore storage errors
  }
}

function loadBookmarkedSlugs(): string[] {
  try {
    const raw = localStorage.getItem(BOOKMARKS_KEY);
    return raw ? (JSON.parse(raw) as string[]) : ['solitude', 'kinetic-04'];
  } catch {
    return ['solitude', 'kinetic-04'];
  }
}

function saveBookmarkedSlugs(slugs: string[]): void {
  try {
    localStorage.setItem(BOOKMARKS_KEY, JSON.stringify(slugs));
  } catch {
    // Ignore storage errors
  }
}

export interface ToastActionItem {
  label: string;
  onClick: () => void;
}

interface DropState {
  // Navigation & Modals
  activeTab: NavTab;
  discoverFilter: FilterCategory;
  sidebarQuery: string;
  highlightedAnchor: string | null;
  searchOpen: boolean;
  inspectorPack: SetupPack | null;
  cloudStoreOpen: boolean;
  authModalOpen: boolean;
  toastMessage: string | null;
  toastActions: ToastActionItem[];

  // Catalog
  packs: SetupPack[];
  cloudWidgets: CloudWidget[];
  installedWidgets: InstalledWidget[];
  widgetUpdates: WidgetUpdateInfo[];
  widgetsCatalog: WidgetCatalogItem[];
  widgetsV2: WidgetsV2Snapshot;
  selectedWidgetInstanceId: string | null;
  widgetTasks: WidgetTaskEntry[];
  bookmarkedSlugs: string[];

  // Engine Telemetry
  coreConnected: boolean;
  engineState: string;
  paused: boolean;
  fps: number;
  ramMb: number;
  privateMb: number;
  videoWidth: number;
  videoHeight: number;
  supportedCodecs: string[];
  gpuAdapter: string;
  mediaKind: MediaKind;
  monitors: MonitorInfo[];
  monitorMode: MonitorMode;
  selectedMonitorId: string | null;
  playbackRate: number;
  hotkeysEnabled: boolean;
  playlist: PlaylistConfig;
  widgetsLocked: boolean;
  activePackSlug: string;
  activeWallpaperPath: string;
  applyingPackId: string | null;
  downloadProgress: number;

  // Studio Customizer State
  studioSkin: WidgetSkin;
  monoSurface: MonoSurface;
  clock24h: boolean;
  playPaletteId: string;
  playShape: PlayShape;
  activeWidgetIds: string[];
  widgetScales: Record<string, number>;
  quoteText: string;
  countdownLabel: string;
  countdownDate: string;

  // Saved & Imports
  cacheInfo: CacheInfo;
  importedMedia: ImportedMedia[];
  mediaThumbnails: Record<string, string | null>;

  // Settings
  autoPauseFullscreen: boolean;
  autoPauseMode: AutoPauseMode;
  pauseReason: string;
  autoPauseBattery: boolean;
  coldPauseSec: number;
  fontFamily: FontFamilyOption;
  activeFontName: string;
  sfProInstalled: boolean;
  mutedDefault: boolean;
  fpsCap: 30 | 60;
  scalingMode: ScalingMode;
  videoQuality: VideoQuality;
  launchAtStartup: boolean;
  powerMode: string;
  audioState: AudioState;
  audioRenderDevices: AudioDeviceItem[];
  audioCaptureDevices: AudioDeviceItem[];
  hasCamera: boolean;
  captureState: { recording: boolean; elapsed_sec: number };
  clipboardCount: number;
  clipboardItems: ClipboardItemView[];
  playtimeRecords: PlayTimeRecord[];
  playtimeTotalLabel: string;
  island: IslandConfig;
  shelfItems: ShelfItem[];
  beamStatus: BeamStatus;
  focusState: FocusState;
  reminders: ReminderItem[];
  profiles: SetupProfileSummary[];
  activeProfile: string;
  agentHubConfig: AgentHubConfig;
  agentHookUrl: string;
  agentSessions: AgentSession[];
  gameStripConfig: GameStripConfig;
  gameStripSnapshot: GameStripSnapshot;
  widgetProviders: WidgetProvidersConfig;
  notificationsConfig: NotificationsConfig;
  notifications: NotificationItem[];
  unreadNotifications: number;
  webDrawerConfig: WebDrawerConfig;
  webDrawerOpen: boolean;
  webDrawerActiveUrl: string | null;
  streamToolsConfig: StreamToolsConfig;
  streamTools: StreamToolsSnapshot;
  taskbarConfig: TaskbarConfig;
  nativeTbState: string;
  nativeTbBackend: string;
  nativeTbContrastBoost: boolean;
  taskbarAlignment: 'center' | 'left';
  taskbarAutohide: boolean;
  calendar: CalendarSnapshot;
  cameraMirrorActive: boolean;
  startMenuOpen: boolean;
  user: User | null;

  // Actions
  setActiveTab: (tab: NavTab) => void;
  setDiscoverFilter: (filter: FilterCategory) => void;
  setSidebarQuery: (q: string) => void;
  jumpToSetting: (tab: NavTab, anchor?: string) => void;
  setSearchOpen: (open: boolean) => void;
  setInspectorPack: (pack: SetupPack | null) => void;
  setCloudStoreOpen: (open: boolean) => void;
  setAuthModalOpen: (open: boolean) => void;
  showToast: (msg: string, actions?: ToastActionItem[]) => void;
  clearToast: () => void;

  bootstrap: () => Promise<void>;
  pollStats: () => Promise<void>;
  toggleBookmark: (slug: string) => void;

  applySetupPack: (
    pack: SetupPack,
    options?: { applyWallpaper?: boolean; applyWidgets?: boolean },
  ) => Promise<void>;

  installCloudWidget: (widget: CloudWidget, autoMount?: boolean) => Promise<void>;
  uninstallCloudWidget: (widgetId: string) => Promise<void>;
  checkOtaUpdates: () => Promise<void>;
  applyOtaUpdate: (update: WidgetUpdateInfo) => Promise<void>;

  setStudioSkin: (skin: WidgetSkin) => void;
  setMonoSurface: (surface: MonoSurface) => void;
  setClock24h: (use24h: boolean) => void;
  setPlayPaletteId: (id: string) => void;
  setPlayShape: (shape: PlayShape) => void;
  toggleWidgetActive: (widgetId: string) => void;
  setWidgetScale: (widgetId: string, scale: number) => void;
  setQuoteText: (text: string) => void;
  setCountdownLabel: (label: string) => void;
  setCountdownDate: (date: string) => void;
  applyStudioToDesktop: () => Promise<void>;

  togglePause: () => Promise<void>;
  toggleWidgetsLocked: () => Promise<void>;

  importMediaFromDialog: () => Promise<void>;
  importMediaByPath: (
    path: string,
    options?: { applyNow?: boolean },
  ) => Promise<ImportedMedia | null>;
  ensureMediaThumbnail: (path: string) => Promise<string | null>;
  applyLocalMediaWallpaper: (path: string, title?: string) => Promise<void>;
  exportStudioShareCode: () => string;
  importStudioShareCode: (code: string) => Promise<void>;

  refreshCacheInfo: () => Promise<void>;
  removeCachedFile: (filename: string) => Promise<void>;
  clearAllCache: () => Promise<void>;

  updateAutoPauseSettings: (next: {
    fullscreen?: boolean;
    mode?: AutoPauseMode;
    battery?: boolean;
    coldPauseSec?: number;
  }) => Promise<void>;
  setFontFamily: (fontFamily: FontFamilyOption) => Promise<void>;
  openFontsFolder: () => Promise<void>;
  updatePlaybackSettings: (next: {
    muted?: boolean;
    fpsCap?: 30 | 60;
    scaling?: ScalingMode;
  }) => Promise<void>;
  setVideoQuality: (quality: VideoQuality) => void;
  setMonitorMode: (mode: MonitorMode) => Promise<void>;
  setSelectedMonitorId: (id: string | null) => void;
  setPlaybackRate: (rate: number) => Promise<void>;
  setHotkeysEnabled: (enabled: boolean) => Promise<void>;
  updatePlaylist: (patch: Partial<PlaylistConfig>) => Promise<void>;
  addToPlaylist: (path: string) => Promise<void>;
  removeFromPlaylist: (path: string) => Promise<void>;
  nextWallpaper: () => Promise<void>;
  setLaunchAtStartup: (enabled: boolean) => Promise<void>;
  updateIslandConfig: (patch: Partial<IslandConfig>) => Promise<void>;
  setIslandQuickApp: (slot: number, name: string, exePath: string, args?: string) => Promise<void>;
  removeIslandQuickApp: (slot: number) => Promise<void>;
  setPowerMode: (mode: 'battery' | 'balanced' | 'performance') => Promise<void>;
  toggleIslandExpand: () => Promise<void>;
  resetIslandCenter: () => Promise<void>;
  testIslandAlert: () => Promise<void>;
  saveProfile: (name: string, boundApps: string[], isDefault: boolean) => Promise<void>;
  applyProfile: (name: string) => Promise<void>;
  deleteProfile: (name: string) => Promise<void>;
  exportBackup: () => Promise<void>;
  importBackup: () => Promise<void>;
  startBeam: () => Promise<void>;
  stopBeam: () => Promise<void>;
  approveBeamPair: (requestId?: string) => Promise<void>;
  denyBeamPair: (requestId?: string) => Promise<void>;
  clearShelf: () => Promise<void>;
  addReminder: (title: string, inSeconds: number, repeat: string) => Promise<void>;
  completeReminder: (id: number) => Promise<void>;
  deleteReminder: (id: number) => Promise<void>;
  configureFocus: (next: { focus_min?: number; break_min?: number; hydration_interval_min?: number }) => Promise<void>;
  updateAgentHubConfig: (patch: Partial<AgentHubConfig>) => Promise<void>;
  clearAgentSessions: (sessionId?: string) => Promise<void>;
  focusAgentSession: (sessionId: string) => Promise<void>;
  updateGameStripConfig: (patch: Partial<GameStripConfig>) => Promise<void>;
  toggleGameStrip: (active?: boolean) => Promise<void>;
  updateWidgetProviders: (patch: Partial<WidgetProvidersConfig>, pushLive?: boolean) => Promise<void>;
  pickPhotoForWidget: () => Promise<void>;
  pickGifForWidget: () => Promise<void>;
  updateNotificationsConfig: (patch: Partial<NotificationsConfig>) => Promise<void>;
  clearNotifications: () => Promise<void>;
  dismissNotification: (id: number) => Promise<void>;
  updateWebDrawerConfig: (patch: Partial<WebDrawerConfig>) => Promise<void>;
  addWebDrawerPreset: (name: string, url: string) => Promise<void>;
  removeWebDrawerPreset: (id: string) => Promise<void>;
  openWebDrawer: (url?: string, presetId?: string) => Promise<void>;
  closeWebDrawer: () => Promise<void>;
  updateStreamToolsConfig: (patch: Partial<StreamToolsConfig>) => Promise<void>;
  toggleObsRecord: () => Promise<void>;
  toggleObsStream: () => Promise<void>;
  updateTaskbarConfig: (patch: Partial<TaskbarConfig>) => Promise<void>;
  updateNativeTbConfig: (patch: Partial<TranslucentTbConfig>) => Promise<void>;
  applyTranslucentTbPreset: (
    preset: string,
    options?: {
      alpha?: number;
      color_hex?: string;
      show_line?: boolean;
      state?: string;
      enabled?: boolean;
      auto_contrast?: boolean;
      sync_pack_tint?: boolean;
    },
  ) => Promise<void>;
  setTaskbarAlignment: (alignment: 'center' | 'left') => Promise<void>;
  setTaskbarAutohide: (autohide: boolean) => Promise<void>;
  addCalendarEvent: (
    title: string,
    startEpochSec: number,
    durationMin: number,
    meetingUrl?: string,
  ) => Promise<void>;
  removeCalendarEvent: (id: number) => Promise<void>;
  setCalendarIcsUrl: (icsUrl: string) => Promise<void>;
  refreshCalendar: () => Promise<void>;
  toggleCameraMirror: (active?: boolean) => Promise<void>;
  restoreNativeTaskbar: () => Promise<void>;
  toggleStartMenu: () => Promise<void>;
  toggleMicMute: (muted?: boolean) => Promise<void>;
  setMasterVolume: (volume: number) => Promise<void>;
  toggleVolumeMuted: (muted?: boolean) => Promise<void>;
  refreshAudioDevices: () => Promise<void>;
  setDefaultAudioDevice: (deviceId: string) => Promise<void>;
  playAudioTestChime: () => Promise<void>;
  toggleScreenRecording: () => Promise<void>;
  takeScreenshot: () => Promise<void>;
  refreshClipboard: (filter?: string) => Promise<void>;
  clipboardAction: (action: 'recopy' | 'pin' | 'unpin' | 'delete' | 'clear_unpinned', id?: number) => Promise<void>;
  addClipboardSnippet: (title: string, text: string) => Promise<void>;
  deleteClipboardSnippet: (id: number) => Promise<void>;
  refreshPlaytime: () => Promise<void>;
  resetPlaytime: () => Promise<void>;
  updateSocialConfig: (patch: { platform?: string; label?: string; handle?: string; count?: number }) => Promise<void>;
  restartCoreEngine: () => Promise<void>;
  setUser: (user: User | null) => void;
  signOut: () => Promise<void>;

  // Widgets v2 Ecosystem
  setSelectedWidgetInstanceId: (instanceId: string | null) => void;
  refreshWidgetsV2: () => Promise<void>;
  addWidgetV2: (kind: string, options?: { size?: string; monitorId?: string; settings?: Record<string, unknown> }) => Promise<void>;
  updateWidgetV2: (instanceId: string, patch: Record<string, unknown>) => Promise<void>;
  removeWidgetV2: (instanceId: string) => Promise<void>;
  setWidgetsGlobalV2: (patch: Record<string, unknown>) => Promise<void>;
  applyWidgetPresetV2: (presetId: string) => Promise<void>;
  exportWidgetLayoutV2: () => Promise<string | null>;
  importWidgetLayoutV2: (bundle: string) => Promise<void>;
  toggleWidgetPeekV2: () => Promise<void>;
  refreshWidgetTasks: (listId?: string) => Promise<void>;
  taskActionV2: (action: 'add' | 'toggle' | 'delete' | 'clear_completed', payload?: Record<string, unknown>) => Promise<void>;
  noteActionV2: (patch: { note_id?: string; title?: string; content?: string; tint?: string }) => Promise<void>;
  habitActionV2: (habitId: string) => Promise<void>;
  quoteNextV2: () => Promise<void>;
}

const DEFAULT_WIDGET_POSITIONS: Record<string, { x: number; y: number }> = {
  'drop-clock': { x: 72, y: 64 },
  'drop-quote': { x: 72, y: 208 },
  'drop-countdown': { x: 72, y: 344 },
  'drop-media': { x: 392, y: 64 },
  'drop-system': { x: 392, y: 180 },
  'drop-weather': { x: 392, y: 288 },
  'drop-worldclock': { x: 660, y: 64 },
  'drop-photo': { x: 660, y: 200 },
  'drop-batteries': { x: 960, y: 64 },
  'drop-github': { x: 960, y: 200 },
  'drop-visualizer-bars': { x: 72, y: 500 },
  'drop-visualizer-circle': { x: 432, y: 440 },
  'drop-mond': { x: 420, y: 48 },
  'drop-nothing': { x: 72, y: 480 },
  'drop-gauges': { x: 680, y: 340 },
  'drop-cleartext': { x: 680, y: 500 },
  'drop-gif': { x: 1040, y: 340 },
  'drop-playtime': { x: 960, y: 500 },
  'drop-social': { x: 1260, y: 64 },
  'drop-ticker': { x: 1260, y: 196 },
};

export const useDropStore = create<DropState>((set, get) => ({
  activeTab: 'wallpapers',
  discoverFilter: 'All',
  sidebarQuery: '',
  highlightedAnchor: null,
  searchOpen: false,
  inspectorPack: null,
  cloudStoreOpen: false,
  authModalOpen: false,
  toastMessage: null,
  toastActions: [],

  packs: MOCK_SETUP_PACKS,
  cloudWidgets: MOCK_CLOUD_WIDGETS,
  installedWidgets: [],
  widgetUpdates: [],
  widgetsCatalog: OFFLINE_WIDGET_CATALOG,
  widgetsV2: DEFAULT_WIDGETS_V2_SNAPSHOT,
  selectedWidgetInstanceId: null,
  widgetTasks: [],
  bookmarkedSlugs: loadBookmarkedSlugs(),

  coreConnected: false,
  engineState: 'offline',
  paused: false,
  fps: 60,
  ramMb: 0,
  privateMb: 0,
  videoWidth: 0,
  videoHeight: 0,
  supportedCodecs: [],
  gpuAdapter: '',
  mediaKind: 'none',
  monitors: [],
  monitorMode: 'per_monitor',
  selectedMonitorId: null,
  playbackRate: 1.0,
  hotkeysEnabled: true,
  playlist: {
    enabled: false,
    interval_minutes: 15,
    shuffle: false,
    items: [],
    current_index: 0,
  },
  widgetsLocked: false,
  activePackSlug: 'solitude',
  activeWallpaperPath: '',
  applyingPackId: null,
  downloadProgress: 0,

  studioSkin: 'mono',
  monoSurface: 'obsidian',
  clock24h: true,
  playPaletteId: 'acid-lime',
  playShape: 'scallop',
  activeWidgetIds: ['drop-clock', 'drop-quote'],
  widgetScales: {},
  quoteText: 'Clarity comes from removing everything unnecessary.',
  countdownLabel: 'LAUNCH DAY',
  countdownDate: '2026-12-31',

  cacheInfo: { total_mb: 0, files: [] },
  importedMedia: [],
  mediaThumbnails: {},

  autoPauseFullscreen: true,
  autoPauseMode: 'any_window',
  pauseReason: 'none',
  autoPauseBattery: true,
  coldPauseSec: 30,
  fontFamily: 'apple_auto',
  activeFontName: 'Geist',
  sfProInstalled: false,
  mutedDefault: true,
  fpsCap: 60,
  scalingMode: 'fill',
  videoQuality: loadVideoQuality(),
  launchAtStartup: false,
  powerMode: 'balanced',
  audioState: {
    mic_muted: false,
    call_active: false,
    call_seconds: 0,
    volume: 0.6,
    volume_muted: false,
    brightness: 80,
    brightness_supported: false,
  },
  audioRenderDevices: [],
  audioCaptureDevices: [],
  hasCamera: false,
  captureState: {
    recording: false,
    elapsed_sec: 0,
  },
  clipboardCount: 0,
  clipboardItems: [],
  playtimeRecords: [],
  playtimeTotalLabel: '0m',
  island: {
    enabled: true,
    style: 'notch',
    theme: 'obsidian',
    accent_hex: '#FFFFFF',
    scrubber_style: 'waveform',
    motion_mode: 'fluid',
    acrylic_backdrop: false,
    hide_on_fullscreen: true,
    reminders_over_fullscreen: true,
    clipboard_alerts: true,
    lyrics_enabled: false,
    offset_x: 0,
    pinned: false,
    quick_apps: [],
    bento_cards: ['worldclock', 'todo', 'weather', 'battery'],
    todo_items: [],
  },
  shelfItems: [],
  beamStatus: {
    active: false,
    url: '',
    port: 0,
    pin: '',
    pending_device: null,
    paired_count: 0,
    mac_address: '',
    lan_ip: '',
  },
  focusState: {
    pomodoro_running: false,
    pomodoro_phase: 'focus',
    remaining_sec: 1500,
    focus_min: 25,
    break_min: 5,
    stopwatch_running: false,
    stopwatch_ms: 0,
    laps: [],
    hydration_interval_min: 0,
    pending_reminders: 0,
  },
  reminders: [],
  profiles: [],
  activeProfile: '',
  agentHubConfig: {
    enabled: true,
    watch_processes: false,
  },
  agentHookUrl: 'http://127.0.0.1:47832/v1/agent/event',
  agentSessions: [],
  gameStripConfig: {
    enabled: true,
    auto_on_fullscreen: true,
  },
  gameStripSnapshot: {
    active: false,
    fps: 0,
    frame_ms: 0,
    low_1pct_fps: 0,
    cpu_pct: 0,
    ram_pct: 0,
    vram_mb: 0,
    fps_source: 'idle',
    etw_available: false,
  },
  widgetProviders: {
    weather_city: 'San Francisco',
    weather_lat: 37.7749,
    weather_lon: -122.4194,
    worldclock_label: 'UTC',
    worldclock_offset_hours: 0,
    worldclock_label_2: 'TYO',
    worldclock_offset_hours_2: 9,
    photo_path: '',
    github_username: 'torvalds',
    visualizer_style: 'bars',
    visualizer_accent: '#D2F345',
    gif_path: '',
    social_platform: 'github',
    social_label: 'FOLLOWERS',
    social_handle: 'octocat',
    social_count: 0,
    ticker_symbol: 'BTC',
  },
  notificationsConfig: {
    enabled: true,
    island_toasts: true,
    observe_os_toasts: true,
  },
  notifications: [],
  unreadNotifications: 0,
  webDrawerConfig: {
    over_games: true,
    active_preset_id: 'ytm',
    presets: [
      { id: 'ytm', name: 'YouTube Music', url: 'https://music.youtube.com', width: 440, height: 580 },
      { id: 'twitch', name: 'Twitch Chat', url: 'https://www.twitch.tv', width: 420, height: 600 },
      { id: 'claude', name: 'Claude', url: 'https://claude.ai', width: 480, height: 640 },
    ],
  },
  webDrawerOpen: false,
  webDrawerActiveUrl: null,
  streamToolsConfig: {
    obs_enabled: false,
    obs_host: '127.0.0.1',
    obs_port: 4455,
    obs_password: '',
    watch_exports: false,
    twitch_enabled: false,
    twitch_channel: '',
  },
  streamTools: {
    obs_enabled: false,
    obs_connected: false,
    obs_status: 'disabled',
    recording: false,
    record_paused: false,
    record_timecode: '',
    streaming: false,
    stream_timecode: '',
    watch_exports: false,
    active_export: null,
    exports: [],
    twitch_enabled: false,
    twitch_connected: false,
    twitch_channel: '',
  },
  taskbarConfig: {
    enabled: false,
    position: 'bottom',
    layout: 'floating',
    hide_native_taskbar: false,
    auto_hide_fullscreen: true,
    auto_hide_idle: false,
    mac_minimize: true,
    window_previews: true,
    multi_monitor: true,
    magnification: true,
    skin: 'mono',
    surface: 'obsidian',
    palette: 'acid-lime',
    widgets: ['media', 'clock', 'battery'],
    pinned_apps: [],
    native_tb: {
      enabled: false,
      auto_contrast: true,
      sync_pack_tint: false,
      rounded_enabled: false,
      rounded_mode: 'dock',
      round_on_maximized: true,
      corner_radius: 14,
      margin_x: 10,
      margin_top: 2,
      margin_bottom: 4,
      show_pill_border: true,
      pill_border_hex: '#FFFFFF',
      pill_border_alpha: 38,
      desktop: { enabled: true, mode: 'clear', color_hex: '#0A0A0E', alpha: 0, show_line: false },
      visible_window: { enabled: true, mode: 'blur', color_hex: '#0D0D12', alpha: 90, show_line: false },
      maximized_window: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 165, show_line: true },
      start_opened: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 185, show_line: true },
      battery_saver: { enabled: false, mode: 'opaque', color_hex: '#09090B', alpha: 235, show_line: true },
      ignored_apps: [],
    },
  },
  nativeTbState: 'normal',
  nativeTbBackend: 'win11_xaml_tap',
  nativeTbContrastBoost: false,
  taskbarAlignment: 'center',
  taskbarAutohide: false,
  calendar: {
    ics_url: '',
    events_count: 0,
    next_event: null,
    upcoming: [],
  },
  cameraMirrorActive: false,
  startMenuOpen: false,
  user: null,

  setActiveTab: (tab) => set({ activeTab: tab }),
  setDiscoverFilter: (filter) => set({ discoverFilter: filter }),
  setSidebarQuery: (q) => set({ sidebarQuery: q }),
  jumpToSetting: (tab, anchor) => {
    set({ activeTab: tab, highlightedAnchor: anchor ?? null });
    if (anchor) {
      window.setTimeout(() => {
        const el = document.getElementById(anchor);
        el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }, 60);
      window.setTimeout(() => {
        if (get().highlightedAnchor === anchor) {
          set({ highlightedAnchor: null });
        }
      }, 1800);
    }
  },
  setSearchOpen: (open) => set({ searchOpen: open }),
  setInspectorPack: (pack) => set({ inspectorPack: pack }),
  setCloudStoreOpen: (open) => set({ cloudStoreOpen: open }),
  setAuthModalOpen: (open) => set({ authModalOpen: open }),
  showToast: (msg, actions = []) => {
    set({ toastMessage: msg, toastActions: actions });
    window.setTimeout(() => {
      if (get().toastMessage === msg) {
        set({ toastMessage: null, toastActions: [] });
      }
    }, actions.length > 0 ? 5200 : 3200);
  },
  clearToast: () => set({ toastMessage: null, toastActions: [] }),

  bootstrap: async () => {
    await listenDownloadProgress((evt) => {
      if (get().applyingPackId === evt.id) {
        set({ downloadProgress: evt.progress });
      }
    });

    const [packs, widgets, installed, cache, imports, user] = await Promise.all([
      fetchSetupPacks(),
      fetchCloudWidgets(),
      listInstalledWidgets(),
      getCacheInfo(),
      listImportedMedia(),
      getCurrentUser(),
    ]);

    set({
      packs,
      cloudWidgets: widgets,
      installedWidgets: installed,
      cacheInfo: cache,
      importedMedia: imports,
      user,
    });

    // Ensure starter widgets exist locally on first run
    if (installed.length === 0) {
      const starters = widgets.filter((w) =>
        ['drop-clock', 'drop-quote', 'drop-countdown'].includes(w.slug),
      );
      for (const starter of starters) {
        try {
          await installWidgetBundle({
            widgetId: starter.slug,
            version: starter.latest_version,
            bundleUrl: starter.bundle_url,
            expectedSha256: starter.sha256,
            fallbackManifest: starter.manifest,
          });
        } catch {
          // Ignore in browser preview
        }
      }
      const refreshed = await listInstalledWidgets();
      set({ installedWidgets: refreshed });
    }

    try {
      const status = await ensureCoreRunning();
      set({ coreConnected: status.running });
      if (status.running) {
        const [catalog] = await Promise.all([
          fetchWidgetsCatalogIpc(),
          get().pollStats(),
          get().refreshWidgetTasks('default'),
        ]);
        set({ widgetsCatalog: catalog });
      }
    } catch {
      set({ coreConnected: false });
    }

    const intent = await getLaunchIntent();
    if (intent?.tab === 'widgets') {
      set({
        activeTab: 'widgets',
        ...(intent.widget ? { selectedWidgetInstanceId: intent.widget } : {}),
      });
    }

    await get().checkOtaUpdates();
  },

  pollStats: async () => {
    try {
      const stats = await ipcSend('get_stats');
      if (stats) {
        set({
          coreConnected: true,
          engineState: stats.state ?? (stats.paused ? 'paused_manual' : 'playing'),
          paused: stats.paused,
          fps: stats.fps || get().fpsCap,
          ramMb: Number((stats.ram_mb ?? 0).toFixed(1)),
          privateMb: Number((stats.private_mb ?? stats.ram_mb ?? 0).toFixed(1)),
          videoWidth: stats.video_width ?? 0,
          videoHeight: stats.video_height ?? 0,
          supportedCodecs: Array.isArray(stats.supported_codecs)
            ? stats.supported_codecs
            : get().supportedCodecs,
          gpuAdapter: stats.gpu_adapter ?? get().gpuAdapter,
          mediaKind: stats.media_kind ?? get().mediaKind,
          monitors: Array.isArray(stats.monitors) ? stats.monitors : get().monitors,
          monitorMode: stats.monitor_mode ?? get().monitorMode,
          playbackRate: stats.playback_rate ?? get().playbackRate,
          hotkeysEnabled:
            typeof stats.hotkeys_enabled === 'boolean'
              ? stats.hotkeys_enabled
              : get().hotkeysEnabled,
          playlist: stats.playlist ?? get().playlist,
          launchAtStartup:
            typeof stats.launch_at_startup === 'boolean'
              ? stats.launch_at_startup
              : get().launchAtStartup,
          widgetsLocked: stats.widgets_locked,
          ...(stats.widgets_v2 ? { widgetsV2: stats.widgets_v2 } : {}),
          activeWallpaperPath: stats.active_wallpaper || get().activeWallpaperPath,
          activeWidgetIds:
            stats.mounted_widgets && stats.mounted_widgets.length > 0
              ? stats.mounted_widgets
              : get().activeWidgetIds,
          widgetScales: stats.mounted_widget_scales ?? get().widgetScales,
          powerMode: stats.power_mode ?? get().powerMode,
          autoPauseMode: stats.auto_pause_mode ?? get().autoPauseMode,
          pauseReason: stats.pause_reason ?? get().pauseReason,
          coldPauseSec: stats.cold_pause_sec ?? get().coldPauseSec,
          fontFamily: stats.font_family ?? get().fontFamily,
          activeFontName: stats.active_font_name ?? get().activeFontName,
          sfProInstalled:
            typeof stats.sf_pro_installed === 'boolean'
              ? stats.sf_pro_installed
              : get().sfProInstalled,
          audioState: stats.audio ?? get().audioState,
          captureState: stats.capture ?? get().captureState,
          clipboardCount: stats.clipboard_count ?? get().clipboardCount,
          island: stats.island ?? get().island,
          shelfItems: Array.isArray(stats.shelf_items) ? stats.shelf_items : get().shelfItems,
          beamStatus: stats.beam ?? get().beamStatus,
          focusState: stats.focus ?? get().focusState,
          reminders: Array.isArray(stats.reminders) ? stats.reminders : get().reminders,
          profiles: Array.isArray(stats.profiles) ? stats.profiles : get().profiles,
          activeProfile: stats.active_profile ?? get().activeProfile,
          agentHubConfig: stats.agent_hub?.config ?? get().agentHubConfig,
          agentHookUrl: stats.agent_hub?.hook_url ?? get().agentHookUrl,
          agentSessions: Array.isArray(stats.agent_hub?.sessions)
            ? stats.agent_hub.sessions
            : get().agentSessions,
          gameStripConfig: stats.game_strip_config ?? get().gameStripConfig,
          gameStripSnapshot: stats.game_strip ?? get().gameStripSnapshot,
          widgetProviders: stats.widget_providers ?? get().widgetProviders,
          notificationsConfig: stats.notifications?.config ?? get().notificationsConfig,
          notifications: Array.isArray(stats.notifications?.items)
            ? stats.notifications.items
            : get().notifications,
          unreadNotifications: stats.notifications?.unread_count ?? get().unreadNotifications,
          webDrawerConfig: stats.web_drawer?.config ?? get().webDrawerConfig,
          webDrawerOpen: stats.web_drawer?.open ?? get().webDrawerOpen,
          webDrawerActiveUrl: stats.web_drawer?.active_url ?? get().webDrawerActiveUrl,
          streamToolsConfig: stats.stream_tools_config ?? get().streamToolsConfig,
          streamTools: stats.stream_tools ?? get().streamTools,
          taskbarConfig: stats.taskbar?.config
            ? {
                ...stats.taskbar.config,
                native_tb:
                  stats.taskbar.native_tb ??
                  stats.taskbar.config.native_tb ??
                  get().taskbarConfig.native_tb,
              }
            : stats.taskbar?.native_tb
              ? { ...get().taskbarConfig, native_tb: stats.taskbar.native_tb }
              : get().taskbarConfig,
          nativeTbState: stats.taskbar?.native_tb_state ?? get().nativeTbState,
          nativeTbBackend: stats.taskbar?.backend ?? get().nativeTbBackend,
          nativeTbContrastBoost: stats.taskbar?.contrast_boost ?? get().nativeTbContrastBoost,
          taskbarAlignment:
            stats.taskbar?.alignment === 'left'
              ? 'left'
              : stats.taskbar?.alignment === 'center'
                ? 'center'
                : get().taskbarAlignment,
          taskbarAutohide: stats.taskbar?.autohide ?? get().taskbarAutohide,
          calendar: stats.calendar ?? get().calendar,
          cameraMirrorActive: stats.camera_mirror_active ?? get().cameraMirrorActive,
          startMenuOpen: stats.start_menu_open ?? get().startMenuOpen,
        });
      }
    } catch {
      set({ coreConnected: false, engineState: 'offline' });
    }
  },

  toggleBookmark: (slug) => {
    const current = get().bookmarkedSlugs;
    const next = current.includes(slug)
      ? current.filter((s) => s !== slug)
      : [...current, slug];
    saveBookmarkedSlugs(next);
    set({ bookmarkedSlugs: next });
  },

  applySetupPack: async (pack, options) => {
    const applyWallpaper = options?.applyWallpaper ?? true;
    const applyWidgets = options?.applyWidgets ?? true;

    set({ applyingPackId: pack.id, downloadProgress: 10 });

    try {
      await ensureCoreRunning().catch(() => null);

      if (applyWallpaper) {
        const selectedTier = selectPackVideoUrl(
          pack,
          get().videoQuality,
          get().supportedCodecs,
        );
        const localPath = await downloadPackAsset(
          pack.id,
          selectedTier.url,
          selectedTier.filename,
        );
        set({ downloadProgress: 85, activeWallpaperPath: localPath });

        try {
          await ipcSend('set_wallpaper', {
            path: localPath,
            ...(get().selectedMonitorId ? { monitor_id: get().selectedMonitorId } : {}),
            scaling: get().scalingMode,
            fps: get().fpsCap,
            muted: get().mutedDefault,
          });
          set({ coreConnected: true });
        } catch {
          // Graceful fallback if core IPC pipe is offline
        }
      }

      if (applyWidgets) {
        const nextSkin = pack.skin;
        const nextSurface = pack.default_widget_theme.surface ?? 'obsidian';
        const nextPalette = pack.default_widget_theme.palette ?? 'acid-lime';
        const nextShape = pack.default_widget_theme.shape ?? 'scallop';
        const nextQuote = pack.quotes[0] ?? get().quoteText;
        const nextWidgets = pack.default_widget_theme.widgets ?? get().activeWidgetIds;

        set({
          studioSkin: nextSkin,
          monoSurface: nextSurface,
          playPaletteId: nextPalette,
          playShape: nextShape,
          quoteText: nextQuote,
          activeWidgetIds: nextWidgets,
        });

        await get().applyStudioToDesktop();
      }

      set({
        activePackSlug: pack.slug,
        downloadProgress: 100,
      });
      await get().refreshCacheInfo();
      get().showToast(`Applied ${pack.title}`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to apply pack';
      get().showToast(
        msg.includes('Local asset not found')
          ? 'Local pack video not found — import an .mp4 or connect Supabase.'
          : msg,
      );
    } finally {
      set({ applyingPackId: null, downloadProgress: 0 });
    }
  },

  installCloudWidget: async (widget, autoMount = true) => {
    try {
      const manifestPath = await installWidgetBundle({
        widgetId: widget.slug,
        version: widget.latest_version,
        bundleUrl: widget.bundle_url,
        expectedSha256: widget.sha256,
        fallbackManifest: widget.manifest,
      });

      const installed = await listInstalledWidgets();
      const nextActive = get().activeWidgetIds.includes(widget.slug)
        ? get().activeWidgetIds
        : [...get().activeWidgetIds, widget.slug];

      set({
        installedWidgets: installed,
        activeWidgetIds: autoMount ? nextActive : get().activeWidgetIds,
      });

      if (autoMount) {
        const pos = DEFAULT_WIDGET_POSITIONS[widget.slug] ?? { x: 120, y: 120 };
        await ipcSend('mount_widget', {
          widget_id: widget.slug,
          manifest_path: manifestPath,
          x: pos.x,
          y: pos.y,
          skin: get().studioSkin,
          surface: get().monoSurface,
          palette: get().playPaletteId,
          shape: get().playShape,
        }).catch(() => null);
      }

      await incrementWidgetInstallRpc(widget.slug);
      get().showToast(`Installed ${widget.name} v${widget.latest_version}`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Widget install failed');
    }
  },

  uninstallCloudWidget: async (widgetId) => {
    try {
      await uninstallWidgetBundle(widgetId);
      const installed = await listInstalledWidgets();
      set({
        installedWidgets: installed,
        activeWidgetIds: get().activeWidgetIds.filter((id) => id !== widgetId),
      });
      get().showToast(`Uninstalled ${widgetId}`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Uninstall failed');
    }
  },

  checkOtaUpdates: async () => {
    const updates = await checkWidgetUpdatesRpc(
      get().installedWidgets,
      get().cloudWidgets,
    );
    set({ widgetUpdates: updates });
  },

  applyOtaUpdate: async (update) => {
    const catalogItem = get().cloudWidgets.find((w) => w.slug === update.slug);
    try {
      await installWidgetBundle({
        widgetId: update.slug,
        version: update.latest_version,
        bundleUrl: update.bundle_url || catalogItem?.bundle_url,
        expectedSha256: update.sha256 || catalogItem?.sha256,
        fallbackManifest: catalogItem?.manifest,
      });
      await ipcSend('reload_widget', { widget_id: update.slug }).catch(() => null);
      const installed = await listInstalledWidgets();
      set({
        installedWidgets: installed,
        widgetUpdates: get().widgetUpdates.filter((u) => u.slug !== update.slug),
      });
      get().showToast(`Updated ${update.slug} to v${update.latest_version}`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'OTA update failed');
    }
  },

  setStudioSkin: (skin) => set({ studioSkin: skin }),
  setMonoSurface: (surface) => set({ monoSurface: surface }),
  setClock24h: (use24h) => set({ clock24h: use24h }),
  setPlayPaletteId: (id) => set({ playPaletteId: id }),
  setPlayShape: (shape) => set({ playShape: shape }),
  toggleWidgetActive: (widgetId) => {
    const cur = get().activeWidgetIds;
    const next = cur.includes(widgetId)
      ? cur.filter((id) => id !== widgetId)
      : [...cur, widgetId];
    set({ activeWidgetIds: next });
  },
  setWidgetScale: (widgetId, scale) => {
    const clamped = Math.max(0.75, Math.min(1.5, Number(scale.toFixed(2))));
    set((s) => ({
      widgetScales: { ...s.widgetScales, [widgetId]: clamped },
    }));
  },
  setQuoteText: (text) => set({ quoteText: text }),
  setCountdownLabel: (label) => set({ countdownLabel: label }),
  setCountdownDate: (date) => set({ countdownDate: date }),

  applyStudioToDesktop: async () => {
    const state = get();
    const activePack =
      state.packs.find((p) => p.slug === state.activePackSlug) ?? state.packs[0];

    try {
      await ipcSend('set_pack_context', {
        pack_id: activePack?.slug ?? 'custom',
        title: activePack?.title ?? 'Drop Setup',
        accent_color: activePack?.accent_hex ?? '#FFFFFF',
        quotes: [state.quoteText],
        countdown_label: state.countdownLabel,
        countdown_date: state.countdownDate,
      }).catch(() => null);

      await ipcSend('set_widget_providers_config', {
        ...state.widgetProviders,
      }).catch(() => null);

      const allIds = Array.from(
        new Set([...state.installedWidgets.map((w) => w.id), ...state.activeWidgetIds]),
      );
      for (const wid of allIds) {
        const installed = state.installedWidgets.find((w) => w.id === wid);
        const shouldMount = state.activeWidgetIds.includes(wid);
        if (shouldMount) {
          const pos = DEFAULT_WIDGET_POSITIONS[wid] ?? { x: 120, y: 120 };
          await ipcSend('mount_widget', {
            widget_id: wid,
            manifest_path: installed?.manifest_path ?? '',
            x: pos.x,
            y: pos.y,
            scale: state.widgetScales[wid] ?? 1.0,
            skin: state.studioSkin,
            surface: state.monoSurface,
            palette: state.playPaletteId,
            shape: state.playShape,
          }).catch(() => null);
          await ipcSend('reload_widget', { widget_id: wid }).catch(() => null);
        } else if (installed) {
          await ipcSend('unmount_widget', { widget_id: wid }).catch(() => null);
        }
      }

      await ipcSend('set_widgets_locked', { locked: state.widgetsLocked }).catch(() => null);
      get().showToast('Synced widget layout to desktop');
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed syncing desktop widgets');
    }
  },

  togglePause: async () => {
    const nextPaused = !get().paused;
    set({ paused: nextPaused });
    try {
      await ipcSend(nextPaused ? 'pause' : 'resume');
      await get().pollStats();
    } catch {
      // Optimistic state kept if pipe unavailable
    }
  },

  toggleWidgetsLocked: async () => {
    const nextLocked = !get().widgetsLocked;
    set({ widgetsLocked: nextLocked });
    try {
      await ipcSend('set_widgets_locked', { locked: nextLocked });
    } catch {
      // Optimistic state kept if pipe unavailable
    }
  },

  importMediaFromDialog: async () => {
    const path = await pickMediaFile();
    if (!path) return;
    await get().importMediaByPath(path);
  },

  importMediaByPath: async (path, options) => {
    try {
      const imported = await importLocalMedia(path);
      const list = await listImportedMedia();
      set({
        importedMedia: list.length > 0 ? list : [imported, ...get().importedMedia],
      });
      if (imported.media_type === 'video') {
        void get().ensureMediaThumbnail(imported.path);
      }
      if (options?.applyNow !== false) {
        await get().applyLocalMediaWallpaper(imported.path, imported.filename);
      }
      return imported;
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed importing media');
      return null;
    }
  },

  ensureMediaThumbnail: async (path) => {
    const cached = get().mediaThumbnails[path];
    if (cached !== undefined) {
      return cached;
    }
    try {
      const thumb = await generateMediaThumbnail(path);
      set((state) => ({
        mediaThumbnails: { ...state.mediaThumbnails, [path]: thumb },
      }));
      return thumb;
    } catch {
      return null;
    }
  },

  exportStudioShareCode: () => {
    const state = get();
    return encodeShareCode({
      v: 1,
      skin: state.studioSkin,
      surface: state.monoSurface,
      palette: state.playPaletteId,
      shape: state.playShape,
      clock24h: state.clock24h,
      widgets: state.activeWidgetIds.map((id, idx) => {
        const fallbackPos = DEFAULT_WIDGET_POSITIONS[id] ?? { x: 72 + idx * 40, y: 72 };
        return {
          id,
          x: fallbackPos.x,
          y: fallbackPos.y,
          scale: state.widgetScales[id] ?? 1.0,
          opacity: 1.0,
        };
      }),
      island: {
        style: state.island.style,
        theme: state.island.theme,
      },
      taskbar: {
        layout: state.taskbarConfig.layout === 'edge' ? 'edge' : 'floating',
        position:
          state.taskbarConfig.position === 'left' || state.taskbarConfig.position === 'right'
            ? state.taskbarConfig.position
            : 'bottom',
        widgets: state.taskbarConfig.widgets.slice(0, 3),
      },
    });
  },

  importStudioShareCode: async (rawCode) => {
    const decoded = decodeShareCode(rawCode);
    const nextIds = decoded.widgets.map((w) => w.id);
    const nextScales: Record<string, number> = { ...get().widgetScales };
    for (const w of decoded.widgets) {
      nextScales[w.id] = w.scale;
    }

    set({
      studioSkin: decoded.skin,
      monoSurface: decoded.surface,
      playPaletteId: decoded.palette,
      playShape: decoded.shape,
      clock24h: decoded.clock24h,
      activeWidgetIds: nextIds,
      widgetScales: nextScales,
      island: {
        ...get().island,
        style: decoded.island.style,
        theme: decoded.island.theme,
      },
      taskbarConfig: {
        ...get().taskbarConfig,
        layout: decoded.taskbar.layout,
        position: decoded.taskbar.position,
        widgets: decoded.taskbar.widgets,
      },
    });

    const state = get();
    await ipcSend('set_island_config', {
      style: decoded.island.style,
      theme: decoded.island.theme,
    }).catch(() => null);
    await ipcSend('set_taskbar_config', {
      layout: decoded.taskbar.layout,
      position: decoded.taskbar.position,
      widgets: decoded.taskbar.widgets,
    }).catch(() => null);

    const allIds = Array.from(
      new Set([...state.installedWidgets.map((w) => w.id), ...nextIds]),
    );
    for (const wid of allIds) {
      const entry = decoded.widgets.find((w) => w.id === wid);
      const installed = state.installedWidgets.find((w) => w.id === wid);
      if (entry) {
        await ipcSend('mount_widget', {
          widget_id: wid,
          manifest_path: installed?.manifest_path ?? '',
          x: entry.x,
          y: entry.y,
          scale: entry.scale,
          skin: decoded.skin,
          surface: decoded.surface,
          palette: decoded.palette,
          shape: decoded.shape,
        }).catch(() => null);
        await ipcSend('reload_widget', { widget_id: wid }).catch(() => null);
      } else if (installed) {
        await ipcSend('unmount_widget', { widget_id: wid }).catch(() => null);
      }
    }

    get().showToast(`Imported layout code (${decoded.skin.toUpperCase()} · ${nextIds.length} widgets)`);
  },

  applyLocalMediaWallpaper: async (path, title) => {
    try {
      await ensureCoreRunning().catch(() => null);
      await ipcSend('set_wallpaper', {
        path,
        scaling: get().scalingMode,
        fps: get().fpsCap,
        muted: get().mutedDefault,
      }).catch(() => null);
      set({ activeWallpaperPath: path });
      get().showToast(`Applied ${title ?? 'local media'}`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed applying wallpaper');
    }
  },

  refreshCacheInfo: async () => {
    const cacheInfo = await getCacheInfo();
    set({ cacheInfo });
  },

  removeCachedFile: async (filename) => {
    await deleteCachedFile(filename);
    await get().refreshCacheInfo();
    get().showToast(`Removed ${filename}`);
  },

  clearAllCache: async () => {
    await clearCache();
    await get().refreshCacheInfo();
    get().showToast('Cleared local cache');
  },

  updateAutoPauseSettings: async (next) => {
    const fullscreen = next.fullscreen ?? get().autoPauseFullscreen;
    const mode = next.mode ?? get().autoPauseMode;
    const battery = next.battery ?? get().autoPauseBattery;
    const coldPauseSec = next.coldPauseSec ?? get().coldPauseSec;
    set({
      autoPauseFullscreen: fullscreen,
      autoPauseMode: mode,
      autoPauseBattery: battery,
      coldPauseSec,
    });
    const res = await ipcSend<{ pause_reason?: string }>('set_auto_pause', {
      fullscreen_or_maximized: fullscreen,
      auto_pause_mode: mode,
      battery,
      cold_pause_sec: coldPauseSec,
    }).catch(() => null);
    if (res?.pause_reason) {
      set({ pauseReason: res.pause_reason });
    }
  },

  setFontFamily: async (fontFamily) => {
    set({ fontFamily });
    const res = await ipcSend<{
      font_family?: FontFamilyOption;
      active_font_name?: string;
      sf_pro_installed?: boolean;
    }>('set_font_family', { font_family: fontFamily }).catch(() => null);
    if (res) {
      set({
        fontFamily: res.font_family ?? fontFamily,
        activeFontName: res.active_font_name ?? get().activeFontName,
        sfProInstalled:
          typeof res.sf_pro_installed === 'boolean'
            ? res.sf_pro_installed
            : get().sfProInstalled,
      });
    }
  },

  openFontsFolder: async () => {
    await ipcSend('open_fonts_folder', {}).catch(() => null);
    get().showToast('Opened local Drop fonts folder');
  },

  updatePlaybackSettings: async (next) => {
    const muted = next.muted ?? get().mutedDefault;
    const fpsCap = next.fpsCap ?? get().fpsCap;
    const scaling = next.scaling ?? get().scalingMode;
    set({ mutedDefault: muted, fpsCap, scalingMode: scaling, fps: fpsCap });

    if (get().activeWallpaperPath) {
      await ipcSend('set_wallpaper', {
        path: get().activeWallpaperPath,
        scaling,
        fps: fpsCap,
        muted,
      }).catch(() => null);
    }
  },

  setVideoQuality: (quality) => {
    saveVideoQuality(quality);
    set({ videoQuality: quality });
  },

  setMonitorMode: async (mode) => {
    set({ monitorMode: mode });
    await ipcSend('set_monitor_mode', { mode }).catch(() => null);
  },

  setSelectedMonitorId: (id) => set({ selectedMonitorId: id }),

  setPlaybackRate: async (rate) => {
    set({ playbackRate: rate });
    await ipcSend('set_playback_rate', { rate }).catch(() => null);
  },

  setHotkeysEnabled: async (enabled) => {
    set({ hotkeysEnabled: enabled });
    await ipcSend('set_hotkeys_enabled', { enabled }).catch(() => null);
  },

  updatePlaylist: async (patch) => {
    const next = { ...get().playlist, ...patch };
    set({ playlist: next });
    await ipcSend('set_playlist', next).catch(() => null);
  },

  addToPlaylist: async (path) => {
    const cur = get().playlist;
    if (cur.items.includes(path)) return;
    const nextItems = [...cur.items, path];
    const next = { ...cur, items: nextItems, enabled: nextItems.length > 1 ? true : cur.enabled };
    set({ playlist: next });
    await ipcSend('set_playlist', next).catch(() => null);
    get().showToast('Added to playlist');
  },

  removeFromPlaylist: async (path) => {
    const cur = get().playlist;
    const nextItems = cur.items.filter((i) => i !== path);
    const next = {
      ...cur,
      items: nextItems,
      current_index: Math.min(cur.current_index, Math.max(0, nextItems.length - 1)),
    };
    set({ playlist: next });
    await ipcSend('set_playlist', next).catch(() => null);
  },

  nextWallpaper: async () => {
    try {
      await ipcSend('next_wallpaper');
      await get().pollStats();
    } catch {
      get().showToast('Add at least one item to the playlist first');
    }
  },

  setLaunchAtStartup: async (enabled) => {
    set({ launchAtStartup: enabled });
    await ipcSend('set_launch_at_startup', { enabled }).catch(() => null);
  },

  updateIslandConfig: async (patch) => {
    const next = { ...get().island, ...patch };
    set({ island: next });
    await ipcSend('set_island_config', patch as Record<string, unknown>).catch(() => null);
  },

  setIslandQuickApp: async (slot, name, exePath, args = '') => {
    try {
      const res = await ipcSend('island_set_quick_app', {
        slot,
        name,
        exe_path: exePath,
        args,
      });
      set({
        island: {
          ...get().island,
          quick_apps: res?.quick_apps ?? get().island.quick_apps ?? [],
        },
      });
      get().showToast(`Updated Quick App slot ${slot + 1}`);
    } catch {
      get().showToast('Start drop_core.exe to edit Quick Apps');
    }
  },

  removeIslandQuickApp: async (slot) => {
    try {
      const res = await ipcSend('island_remove_quick_app', { slot });
      set({
        island: {
          ...get().island,
          quick_apps: res?.quick_apps ?? [],
        },
      });
    } catch {
      // ignore when offline
    }
  },

  setPowerMode: async (mode) => {
    set({ powerMode: mode });
    await ipcSend('power_mode_set', { mode }).catch(() => null);
  },

  toggleIslandExpand: async () => {
    await ipcSend('island_toggle_expand').catch(() => null);
  },

  resetIslandCenter: async () => {
    await get().updateIslandConfig({ offset_x: 0 });
    get().showToast('Centered Drop Island along top bezel');
  },

  testIslandAlert: async () => {
    try {
      await ensureCoreRunning().catch(() => null);
      await ipcSend('island_alert', {
        title: 'Drop Island Active',
        subtitle: 'Spring alert · 0% resting CPU',
        accent: '#FFFFFF',
      });
    } catch {
      get().showToast('Start drop_core.exe to preview live Island alerts');
    }
  },

  saveProfile: async (name, boundApps, isDefault) => {
    try {
      await ipcSend('save_profile', {
        name,
        bound_apps: boundApps,
        is_default: isDefault,
      });
      await get().pollStats();
      get().showToast(`Saved profile "${name}"`);
    } catch {
      get().showToast('Connect drop_core.exe to save profiles');
    }
  },

  applyProfile: async (name) => {
    try {
      await ipcSend('apply_profile', { name });
      await get().pollStats();
      get().showToast(`Applied profile "${name}"`);
    } catch {
      get().showToast(`Failed applying profile "${name}"`);
    }
  },

  deleteProfile: async (name) => {
    await ipcSend('delete_profile', { name }).catch(() => null);
    await get().pollStats();
  },

  exportBackup: async () => {
    const path = await pickBackupSavePath();
    if (!path) return;
    try {
      await ipcSend('export_backup', { path });
      get().showToast('Exported Drop backup');
    } catch {
      get().showToast('Failed exporting backup');
    }
  },

  importBackup: async () => {
    const path = await pickBackupOpenPath();
    if (!path) return;
    try {
      await ipcSend('import_backup', { path });
      await get().bootstrap();
      get().showToast('Restored Drop backup');
    } catch {
      get().showToast('Failed importing backup');
    }
  },

  startBeam: async () => {
    try {
      await ipcSend('beam_start');
      await get().pollStats();
      get().showToast('Drop Beam Wi-Fi bridge started');
    } catch {
      get().showToast('Connect drop_core.exe to start Drop Beam');
    }
  },

  stopBeam: async () => {
    await ipcSend('beam_stop').catch(() => null);
    await get().pollStats();
    get().showToast('Drop Beam stopped');
  },

  approveBeamPair: async (requestId) => {
    await ipcSend('beam_approve', requestId ? { request_id: requestId } : {}).catch(() => null);
    await get().pollStats();
  },

  denyBeamPair: async (requestId) => {
    await ipcSend('beam_deny', requestId ? { request_id: requestId } : {}).catch(() => null);
    await get().pollStats();
  },

  clearShelf: async () => {
    await ipcSend('shelf_clear').catch(() => null);
    await get().pollStats();
    get().showToast('File Shelf cleared');
  },

  addReminder: async (title, inSeconds, repeat) => {
    try {
      await ipcSend('reminder_add', { title, in_seconds: inSeconds, repeat });
      await get().pollStats();
      get().showToast('Reminder scheduled');
    } catch {
      get().showToast('Connect drop_core.exe to schedule reminders');
    }
  },

  completeReminder: async (id) => {
    await ipcSend('reminder_complete', { id }).catch(() => null);
    await get().pollStats();
  },

  deleteReminder: async (id) => {
    await ipcSend('reminder_delete', { id }).catch(() => null);
    await get().pollStats();
  },

  configureFocus: async (next) => {
    await ipcSend('timer_action', { action: 'configure', ...next }).catch(() => null);
    await get().pollStats();
  },

  updateAgentHubConfig: async (patch) => {
    const next = { ...get().agentHubConfig, ...patch };
    set({ agentHubConfig: next });
    await ipcSend('set_agent_hub_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  clearAgentSessions: async (sessionId) => {
    await ipcSend('agent_clear', sessionId ? { session_id: sessionId } : {}).catch(() => null);
    await get().pollStats();
  },

  focusAgentSession: async (sessionId) => {
    await ipcSend('agent_focus', { session_id: sessionId }).catch(() => null);
  },

  updateGameStripConfig: async (patch) => {
    const next = { ...get().gameStripConfig, ...patch };
    set({ gameStripConfig: next });
    await ipcSend('set_game_strip_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  toggleGameStrip: async (active) => {
    await ipcSend(
      'game_strip_toggle',
      typeof active === 'boolean' ? { active } : {},
    ).catch(() => null);
    await get().pollStats();
  },

  updateWidgetProviders: async (patch, pushLive = true) => {
    const next = { ...get().widgetProviders, ...patch };
    set({ widgetProviders: next });
    if (pushLive) {
      await ipcSend('set_widget_providers_config', patch as Record<string, unknown>).catch(
        () => null,
      );
    }
  },

  pickPhotoForWidget: async () => {
    const path = await pickImageFile();
    if (!path) return;
    await get().updateWidgetProviders({ photo_path: path }, true);
    get().showToast('Updated Photo Frame image');
  },

  pickGifForWidget: async () => {
    const path = await pickGifFile();
    if (!path) return;
    await get().updateWidgetProviders({ gif_path: path }, true);
    get().showToast('Updated Animated GIF source');
  },

  updateNotificationsConfig: async (patch) => {
    const next = { ...get().notificationsConfig, ...patch };
    set({ notificationsConfig: next });
    await ipcSend('set_notifications_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  clearNotifications: async () => {
    await ipcSend('notify_clear').catch(() => null);
    await get().pollStats();
  },

  dismissNotification: async (id) => {
    await ipcSend('notify_dismiss', { id }).catch(() => null);
    await get().pollStats();
  },

  updateWebDrawerConfig: async (patch) => {
    const next = { ...get().webDrawerConfig, ...patch };
    set({ webDrawerConfig: next });
    await ipcSend('set_web_drawer_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  addWebDrawerPreset: async (name, url) => {
    const trimmed = url.trim();
    if (!/^https?:\/\//i.test(trimmed)) {
      get().showToast('Only http:// or https:// URLs are allowed');
      return;
    }
    const id = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || `web-${Date.now()}`;
    const preset: WebDrawerPreset = { id, name: name.trim() || trimmed, url: trimmed, width: 440, height: 580 };
    const nextPresets = [...get().webDrawerConfig.presets, preset];
    await get().updateWebDrawerConfig({ presets: nextPresets, active_preset_id: id });
    get().showToast(`Pinned ${preset.name}`);
  },

  removeWebDrawerPreset: async (id) => {
    const nextPresets = get().webDrawerConfig.presets.filter((p) => p.id !== id);
    const active_preset_id =
      get().webDrawerConfig.active_preset_id === id
        ? nextPresets[0]?.id ?? ''
        : get().webDrawerConfig.active_preset_id;
    await get().updateWebDrawerConfig({ presets: nextPresets, active_preset_id });
  },

  openWebDrawer: async (url, presetId) => {
    try {
      await ipcSend('web_drawer_open', {
        ...(url ? { url } : {}),
        ...(presetId ? { preset_id: presetId } : {}),
      });
      await get().pollStats();
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed opening Web Drawer');
    }
  },

  closeWebDrawer: async () => {
    await ipcSend('web_drawer_close').catch(() => null);
    await get().pollStats();
  },

  updateStreamToolsConfig: async (patch) => {
    const next = { ...get().streamToolsConfig, ...patch };
    set({ streamToolsConfig: next });
    await ipcSend('set_stream_tools_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  toggleObsRecord: async () => {
    await ipcSend('obs_record_toggle').catch(() => null);
  },

  toggleObsStream: async () => {
    await ipcSend('obs_stream_toggle').catch(() => null);
  },

  updateTaskbarConfig: async (patch) => {
    const next = { ...get().taskbarConfig, ...patch };
    set({ taskbarConfig: next });
    await ipcSend('set_taskbar_config', patch as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  updateNativeTbConfig: async (patch) => {
    const cur = get().taskbarConfig.native_tb ?? {
      enabled: false,
      auto_contrast: true,
      sync_pack_tint: false,
      rounded_enabled: false,
      rounded_mode: 'dock',
      round_on_maximized: true,
      corner_radius: 14,
      margin_x: 10,
      margin_top: 2,
      margin_bottom: 4,
      show_pill_border: true,
      pill_border_hex: '#FFFFFF',
      pill_border_alpha: 38,
      desktop: { enabled: true, mode: 'clear', color_hex: '#0A0A0E', alpha: 0, show_line: false },
      visible_window: { enabled: true, mode: 'blur', color_hex: '#0D0D12', alpha: 90, show_line: false },
      maximized_window: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 165, show_line: true },
      start_opened: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 185, show_line: true },
      battery_saver: { enabled: false, mode: 'opaque', color_hex: '#09090B', alpha: 235, show_line: true },
      ignored_apps: [],
    };
    const nextNtb: TranslucentTbConfig = { ...cur, ...patch };
    const nextTb = { ...get().taskbarConfig, native_tb: nextNtb };
    set({ taskbarConfig: nextTb });
    await ipcSend('set_taskbar_config', { native_tb: nextNtb } as Record<string, unknown>).catch(() => null);
    await get().pollStats();
  },

  applyTranslucentTbPreset: async (preset, options) => {
    await ipcSend('translucent_tb_preset', { preset, ...options }).catch(() => null);
    await get().pollStats();
    get().showToast(`Windows Taskbar: ${preset}`);
  },

  setTaskbarAlignment: async (alignment) => {
    set({ taskbarAlignment: alignment });
    await ipcSend('taskbar_set_alignment', { alignment }).catch(() => null);
    await get().pollStats();
    get().showToast(`Windows Taskbar aligned ${alignment === 'left' ? 'Left' : 'Center'}`);
  },

  setTaskbarAutohide: async (autohide) => {
    set({ taskbarAutohide: autohide });
    await ipcSend('taskbar_set_autohide', { autohide }).catch(() => null);
    await get().pollStats();
    get().showToast(`Taskbar Auto-Hide ${autohide ? 'enabled' : 'disabled'}`);
  },

  addCalendarEvent: async (title, startEpochSec, durationMin, meetingUrl) => {
    await ipcSend('calendar_add_event', {
      title,
      start_epoch_sec: startEpochSec,
      duration_min: durationMin,
      meeting_url: meetingUrl ?? '',
    }).catch(() => null);
    await get().pollStats();
    get().showToast(`Scheduled "${title}"`);
  },

  removeCalendarEvent: async (id) => {
    await ipcSend('calendar_remove_event', { id }).catch(() => null);
    await get().pollStats();
  },

  setCalendarIcsUrl: async (icsUrl) => {
    await ipcSend('calendar_set_ics', { ics_url: icsUrl }).catch(() => null);
    await get().pollStats();
    get().showToast(icsUrl.trim() ? 'Calendar ICS feed saved & syncing' : 'Calendar ICS feed cleared');
  },

  refreshCalendar: async () => {
    await ipcSend('calendar_refresh').catch(() => null);
    await get().pollStats();
  },

  toggleCameraMirror: async (active) => {
    const res = await ipcSend<{ active?: boolean; status?: string }>('camera_mirror_toggle', {
      ...(typeof active === 'boolean' ? { active } : {}),
    }).catch(() => null);
    set({ cameraMirrorActive: res?.active ?? !get().cameraMirrorActive });
    if (res?.status && res.status !== 'Idle' && res.status !== 'Live preview') {
      get().showToast(res.status);
    }
  },

  restoreNativeTaskbar: async () => {
    await ipcSend('taskbar_restore_native').catch(() => null);
    await get().pollStats();
    get().showToast('Restored Windows Taskbar');
  },

  toggleStartMenu: async () => {
    await ipcSend('start_menu_toggle').catch(() => null);
    await get().pollStats();
  },

  toggleMicMute: async (muted) => {
    try {
      const res = await ipcSend<{
        mic_muted?: boolean;
        call_active?: boolean;
        call_seconds?: number;
      }>(
        'toggle_mic_mute',
        typeof muted === 'boolean' ? { muted } : {},
      );
      set({
        audioState: {
          ...get().audioState,
          mic_muted: res?.mic_muted ?? !get().audioState.mic_muted,
          call_active: res?.call_active ?? get().audioState.call_active,
          call_seconds: res?.call_seconds ?? get().audioState.call_seconds,
        },
      });
    } catch {
      get().showToast('Connect drop_core.exe to control microphone mute');
    }
  },

  setMasterVolume: async (volume) => {
    const clamped = Math.max(0, Math.min(1, Number(volume.toFixed(2))));
    set({ audioState: { ...get().audioState, volume: clamped } });
    await ipcSend('set_system_audio', { volume: clamped }).catch(() => null);
  },

  toggleVolumeMuted: async (muted) => {
    const nextMuted = typeof muted === 'boolean' ? muted : !get().audioState.volume_muted;
    set({ audioState: { ...get().audioState, volume_muted: nextMuted } });
    await ipcSend('set_system_audio', { muted: nextMuted }).catch(() => null);
  },

  refreshAudioDevices: async () => {
    try {
      const res = await ipcSend<{
        render?: AudioDeviceItem[];
        capture?: AudioDeviceItem[];
        has_camera?: boolean;
      }>('audio_list_devices');
      set({
        audioRenderDevices: Array.isArray(res?.render) ? res.render : [],
        audioCaptureDevices: Array.isArray(res?.capture) ? res.capture : [],
        hasCamera: Boolean(res?.has_camera),
      });
    } catch {
      // Keep existing device cache if core offline
    }
  },

  setDefaultAudioDevice: async (deviceId) => {
    try {
      await ipcSend('audio_set_default_device', { device_id: deviceId });
      await get().refreshAudioDevices();
      get().showToast('Switched default Windows audio device');
    } catch {
      get().showToast('Connect drop_core.exe to switch audio devices');
    }
  },

  playAudioTestChime: async () => {
    try {
      await ipcSend('audio_test_chime');
    } catch {
      get().showToast('Connect drop_core.exe to play audio chime');
    }
  },

  toggleScreenRecording: async () => {
    try {
      const res = await ipcSend<{ recording?: boolean; path?: string }>(
        'capture_record_toggle',
      );
      await get().pollStats();
      get().showToast(
        res?.recording
          ? 'Screen recording started'
          : res?.path
            ? `Saved recording to File Shelf`
            : 'Screen recording stopped',
      );
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Screen recording failed');
    }
  },

  takeScreenshot: async () => {
    try {
      await ipcSend('capture_screenshot');
      await get().pollStats();
      get().showToast('Screenshot saved & pinned to File Shelf');
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Screenshot capture failed');
    }
  },

  refreshClipboard: async (filter = 'all') => {
    try {
      const res = await ipcSend<{
        total_count?: number;
        items?: ClipboardItemView[];
      }>('get_clipboard_history', { filter });
      set({
        clipboardCount: res?.total_count ?? get().clipboardCount,
        clipboardItems: Array.isArray(res?.items) ? res.items : [],
      });
    } catch {
      // Ignore if core offline
    }
  },

  clipboardAction: async (action, id) => {
    try {
      await ipcSend('clipboard_action', { action, ...(typeof id === 'number' ? { id } : {}) });
      await get().refreshClipboard();
      if (action === 'recopy') {
        get().showToast('Copied item back to clipboard');
      } else if (action === 'clear_unpinned') {
        get().showToast('Cleared unpinned clipboard entries');
      }
    } catch {
      get().showToast('Connect drop_core.exe to manage clipboard');
    }
  },

  addClipboardSnippet: async (title, text) => {
    if (!text.trim()) return;
    try {
      await ipcSend('clipboard_add_snippet', { title: title.trim() || 'Snippet', text });
      await get().refreshClipboard();
      get().showToast('Saved pinned snippet');
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed saving snippet');
    }
  },

  deleteClipboardSnippet: async (id) => {
    await ipcSend('clipboard_delete_snippet', { id }).catch(() => null);
    await get().refreshClipboard();
  },

  refreshPlaytime: async () => {
    try {
      const res = await ipcSend<{
        records?: PlayTimeRecord[];
        total_today_label?: string;
      }>('playtime_get');
      set({
        playtimeRecords: Array.isArray(res?.records) ? res.records : [],
        playtimeTotalLabel: res?.total_today_label ?? '0m',
      });
    } catch {
      // Ignore offline
    }
  },

  resetPlaytime: async () => {
    await ipcSend('playtime_reset').catch(() => null);
    await get().refreshPlaytime();
    get().showToast('Reset daily Play Time stats');
  },

  updateSocialConfig: async (patch) => {
    set((s) => ({
      widgetProviders: {
        ...s.widgetProviders,
        ...(patch.platform !== undefined ? { social_platform: patch.platform } : {}),
        ...(patch.label !== undefined ? { social_label: patch.label } : {}),
        ...(patch.handle !== undefined ? { social_handle: patch.handle } : {}),
        ...(patch.count !== undefined ? { social_count: patch.count } : {}),
      },
    }));
    await ipcSend('social_update', patch).catch(() => null);
  },

  restartCoreEngine: async () => {
    set({ coreConnected: false, engineState: 'restarting' });
    await ipcSend('shutdown').catch(() => null);
    await new Promise((r) => window.setTimeout(r, 700));
    try {
      const status = await ensureCoreRunning();
      set({ coreConnected: status.running });
      if (status.running) {
        await get().pollStats();
        get().showToast('drop_core.exe restarted cleanly');
      } else {
        get().showToast('Unable to start drop_core.exe');
      }
    } catch {
      get().showToast('Unable to start drop_core.exe');
    }
  },

  setUser: (user) => set({ user }),

  signOut: async () => {
    await signOutSupabase();
    set({ user: null });
    get().showToast('Signed out');
  },

  setSelectedWidgetInstanceId: (instanceId) => set({ selectedWidgetInstanceId: instanceId }),

  refreshWidgetsV2: async () => {
    try {
      const [listRes, catalog] = await Promise.all([
        ipcSend<WidgetsV2Snapshot>('widgets_list'),
        fetchWidgetsCatalogIpc(),
      ]);
      if (listRes && Array.isArray(listRes.instances)) {
        set({
          widgetsV2: listRes,
          widgetsCatalog: catalog,
          widgetsLocked: listRes.lock_all,
        });
      }
    } catch {
      // Keep offline defaults
    }
  },

  addWidgetV2: async (kind, options) => {
    try {
      await ensureCoreRunning().catch(() => null);
      const res = await ipcSend<{ instance?: { instance_id: string }; instances?: WidgetsV2Snapshot['instances'] }>(
        'widget_add',
        {
          kind,
          ...(options?.size ? { size: options.size } : {}),
          ...(options?.monitorId ? { monitor_id: options.monitorId } : {}),
          ...(options?.settings ? { settings: options.settings } : {}),
        },
      );
      await get().refreshWidgetsV2();
      if (res?.instance?.instance_id) {
        set({ selectedWidgetInstanceId: res.instance.instance_id });
      }
      get().showToast(`Added ${kind} to desktop`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed adding widget');
    }
  },

  updateWidgetV2: async (instanceId, patch) => {
    try {
      await ipcSend('widget_update', { instance_id: instanceId, ...patch });
      await get().refreshWidgetsV2();
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed updating widget');
    }
  },

  removeWidgetV2: async (instanceId) => {
    try {
      await ipcSend('widget_remove', { instance_id: instanceId });
      if (get().selectedWidgetInstanceId === instanceId) {
        set({ selectedWidgetInstanceId: null });
      }
      await get().refreshWidgetsV2();
      get().showToast('Removed widget');
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed removing widget');
    }
  },

  setWidgetsGlobalV2: async (patch) => {
    set((s) => ({
      widgetsV2: { ...s.widgetsV2, ...patch } as WidgetsV2Snapshot,
      ...(typeof patch.lock_all === 'boolean' ? { widgetsLocked: patch.lock_all } : {}),
    }));
    try {
      const res = await ipcSend<WidgetsV2Snapshot>('widgets_set_global', patch);
      if (res && Array.isArray(res.instances)) {
        set({ widgetsV2: res, widgetsLocked: res.lock_all });
      }
    } catch {
      // Optimistic
    }
  },

  applyWidgetPresetV2: async (presetId) => {
    try {
      await ensureCoreRunning().catch(() => null);
      await ipcSend('widgets_apply_preset', { preset_id: presetId });
      await get().refreshWidgetsV2();
      const firstId = get().widgetsV2.instances[0]?.instance_id ?? null;
      set({ selectedWidgetInstanceId: firstId });
      get().showToast(presetId === 'clean_slate' ? 'Cleared desktop widgets' : `Applied ${presetId.replace('_', ' ')} setup`);
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Failed applying preset');
    }
  },

  exportWidgetLayoutV2: async () => {
    try {
      const res = await ipcSend<{ bundle?: string }>('widgets_export_layout');
      return res?.bundle ?? null;
    } catch {
      return null;
    }
  },

  importWidgetLayoutV2: async (bundle) => {
    try {
      await ensureCoreRunning().catch(() => null);
      const res = await ipcSend<WidgetsV2Snapshot>('widgets_import_layout', { bundle });
      if (res && Array.isArray(res.instances)) {
        set({
          widgetsV2: res,
          selectedWidgetInstanceId: res.instances[0]?.instance_id ?? null,
        });
      }
      get().showToast('Imported widget layout');
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Invalid widget layout JSON');
    }
  },

  toggleWidgetPeekV2: async () => {
    try {
      const res = await ipcSend<{ desktop_peek_active?: boolean }>('widgets_toggle_peek', {});
      const active = Boolean(res?.desktop_peek_active);
      set((s) => ({
        widgetsV2: { ...s.widgetsV2, desktop_peek_active: active },
      }));
    } catch {
      // Core offline
    }
  },

  refreshWidgetTasks: async (listId = 'default') => {
    try {
      const list = await fetchTasksListIpc(listId);
      set({ widgetTasks: list });
    } catch {
      // Offline
    }
  },

  taskActionV2: async (action, payload = {}) => {
    try {
      const res = await ipcSend<{ tasks?: WidgetTaskEntry[] }>('widgets_data_action', {
        target: 'tasks',
        action,
        list_id: 'default',
        ...payload,
      });
      if (Array.isArray(res?.tasks)) {
        set({ widgetTasks: res.tasks });
      }
    } catch (err) {
      get().showToast(err instanceof Error ? err.message : 'Task update failed');
    }
  },

  noteActionV2: async (patch) => {
    try {
      await ipcSend('widgets_data_action', {
        target: 'notes',
        action: 'update',
        note_id: patch.note_id ?? 'default',
        ...(patch.title !== undefined ? { title: patch.title } : {}),
        ...(patch.content !== undefined ? { content: patch.content } : {}),
        ...(patch.tint !== undefined ? { tint: patch.tint } : {}),
      });
    } catch {
      // Core offline
    }
  },

  habitActionV2: async (habitId) => {
    try {
      const res = await ipcSend<{ streak?: number; completed?: boolean }>('widgets_data_action', {
        target: 'habits',
        action: 'toggle_today',
        habit_id: habitId,
      });
      get().showToast(
        res?.completed ? `Checked in · ${res.streak ?? 1}d streak` : 'Unchecked today',
      );
    } catch {
      // Offline
    }
  },

  quoteNextV2: async () => {
    await ipcSend('widgets_data_action', { target: 'quotes', action: 'next' }).catch(() => null);
  },
}));
