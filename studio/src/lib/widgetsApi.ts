import { invoke } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { ipcSend, isTauriRuntime } from './tauriBridge';
import type {
  GeocodeCityResult,
  LaunchIntent,
  WidgetCatalogItem,
  WidgetTaskEntry,
  WidgetsV2Snapshot,
} from '../types/drop';

export const OFFLINE_WIDGET_CATALOG: WidgetCatalogItem[] = [
  {
    kind: 'clock-depth',
    name: 'Depth Clock',
    category: 'Clocks',
    description: 'Apple lock-screen typography with optional foreground cutout mask and Mond editorial style.',
    supported_sizes: ['medium', 'wide', 'hero'],
    default_size: 'wide',
    default_material: 'frameless',
    default_settings: {
      style: 'ios_clean',
      use_24h: false,
      show_seconds: false,
      show_date: true,
      font_weight: 'bold',
      text_color: '#FFFFFF',
      align: 'center',
      depth_mask_path: null,
    },
  },
  {
    kind: 'clock-flip',
    name: 'Flip Clock',
    category: 'Clocks',
    description: 'Classic split-flap mechanical clock tiles with smooth minute flip transitions.',
    supported_sizes: ['medium', 'wide'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { use_24h: false, show_seconds: false, show_ampm_badge: true },
  },
  {
    kind: 'clock-analog',
    name: 'Analog Dial',
    category: 'Clocks',
    description: 'Swiss railway & Apple dark circular watch dial with precision sweep hand.',
    supported_sizes: ['small', 'large'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: { face: 'apple_dark', show_numbers: true, show_seconds: true, city_label: 'LOCAL' },
  },
  {
    kind: 'clock-world',
    name: 'World Clocks',
    category: 'Clocks',
    description: 'Track up to 4 global timezones with day/night miniature analog dials.',
    supported_sizes: ['small', 'medium', 'wide'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { use_24h: true, show_mini_dial: true },
  },
  {
    kind: 'calendar-month',
    name: 'Month Calendar',
    category: 'Clocks',
    description: 'Clean interactive monthly grid with navigation arrows and today badge.',
    supported_sizes: ['small', 'large'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: { week_starts_monday: true, highlight_color: 'auto' },
  },
  {
    kind: 'progress-time',
    name: 'Time Progress',
    category: 'Productivity',
    description: 'Year, Month, Week and Day progress bars or 365-day dot matrix.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { mode: 'bars', show_day: true, show_week: true, show_month: true, show_year: true },
  },
  {
    kind: 'pomodoro-focus',
    name: 'Focus Timer',
    category: 'Productivity',
    description: 'Interactive Pomodoro ring synced bi-directionally with Dynamic Island.',
    supported_sizes: ['small', 'medium'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { focus_minutes: 25, short_break_minutes: 5, sync_island: true, label: 'Deep Work' },
  },
  {
    kind: 'countdown-event',
    name: 'Countdown',
    category: 'Productivity',
    description: 'Large D-day counter toward a target launch, trip, or exam date.',
    supported_sizes: ['small', 'medium'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: { title: 'Launch Day', target_iso: '2027-01-01T00:00:00' },
  },
  {
    kind: 'tasks-checklist',
    name: 'Tasks Checklist',
    category: 'Productivity',
    description: 'Click checkboxes directly on your desktop; persists across restarts.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { title: 'Today', list_id: 'default', hide_completed: false },
  },
  {
    kind: 'notes-scratchpad',
    name: 'Notes Scratchpad',
    category: 'Productivity',
    description: 'Markdown note card on your desktop; double-click to copy cleanly.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { note_id: 'default', title: 'Scratchpad', tint: 'neutral' },
  },
  {
    kind: 'habits-grid',
    name: 'Habit Streaks',
    category: 'Productivity',
    description: 'One-click daily habit check-ins with streak counters and contribution squares.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: {},
  },
  {
    kind: 'calendar-upnext',
    name: 'Up Next Schedule',
    category: 'Productivity',
    description: 'Next meeting countdown parsed from local/web .ics feeds with 1-click Join.',
    supported_sizes: ['medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { ics_path: '', ics_url: '' },
  },
  {
    kind: 'quotes-daily',
    name: 'Daily Mantra',
    category: 'Productivity',
    description: 'Editorial typography mantra; click on desktop to cycle curated quotes.',
    supported_sizes: ['medium', 'wide'],
    default_size: 'medium',
    default_material: 'frameless',
    default_settings: { align: 'left' },
  },
  {
    kind: 'media-vinyl',
    name: 'Now Playing Vinyl',
    category: 'Media',
    description: 'Spinning vinyl artwork & SMTC playback controls right on your desktop.',
    supported_sizes: ['small', 'medium', 'wide'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { art_style: 'vinyl', show_scrubber: true, hide_when_idle: false },
  },
  {
    kind: 'media-lyrics',
    name: 'Synced Lyrics',
    category: 'Media',
    description: 'Crisp floating 3-line synchronized lyrics powered by live track timeline.',
    supported_sizes: ['medium', 'wide'],
    default_size: 'wide',
    default_material: 'frameless',
    default_settings: {},
  },
  {
    kind: 'photo-frame',
    name: 'Photo Frame',
    category: 'Media',
    description: 'Polaroid frame & folder slideshow with low-RAM WIC image scaling.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: { source_path: '', shuffle: true, monochrome: false, caption: '' },
  },
  {
    kind: 'weather-current',
    name: 'Current Weather',
    category: 'Weather',
    description: 'Live temperature, condition, feels-like & daylight Sun Arc via Open-Meteo.',
    supported_sizes: ['small', 'medium'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: { city: 'Chennai', lat: 13.0827, lon: 80.2707, unit: 'C' },
  },
  {
    kind: 'weather-forecast',
    name: 'Weather Forecast',
    category: 'Weather',
    description: 'Hourly precip & 5-day high/low temperature range strip.',
    supported_sizes: ['medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { view: 'hourly', city: 'Chennai', lat: 13.0827, lon: 80.2707, unit: 'C' },
  },
  {
    kind: 'batteries-ring',
    name: 'Batteries Ring',
    category: 'System & Dev',
    description: 'Native rings for laptop battery & connected Bluetooth headphones/mice.',
    supported_sizes: ['small', 'medium'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: {},
  },
  {
    kind: 'system-telemetry',
    name: 'System Telemetry',
    category: 'System & Dev',
    description: 'CPU, RAM, GPU VRAM radial gauges & uptime with zero-idle-CPU occlusion.',
    supported_sizes: ['small', 'medium', 'large'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { style: 'rings' },
  },
  {
    kind: 'network-speed',
    name: 'Network Speed',
    category: 'System & Dev',
    description: 'Real-time Download / Upload throughput and 32-point dual sparkline.',
    supported_sizes: ['small', 'medium'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: {},
  },
  {
    kind: 'storage-drives',
    name: 'Storage Drives',
    category: 'System & Dev',
    description: 'Fixed disk capacity bars; click any volume to open in File Explorer.',
    supported_sizes: ['small', 'medium'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: {},
  },
  {
    kind: 'quick-launch',
    name: 'Quick Launch Dock',
    category: 'System & Dev',
    description: 'One-click launcher tiles for Terminal, Explorer, Browser, or URLs.',
    supported_sizes: ['small', 'medium', 'wide'],
    default_size: 'small',
    default_material: 'inherit',
    default_settings: {},
  },
  {
    kind: 'github-contrib',
    name: 'GitHub Contributions',
    category: 'System & Dev',
    description: 'Live 26-week contribution heatmap and commit streak counter.',
    supported_sizes: ['medium', 'wide'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: { username: '', theme: 'emerald' },
  },
  {
    kind: 'clock-aesthetic',
    name: 'Signature Clock',
    category: 'Clocks',
    description: 'Ten clock styles, from cut-out letters to the time in words.',
    supported_sizes: ['hero', 'medium', 'large', 'wide'],
    default_size: 'hero',
    default_material: 'frameless',
    default_settings: {
      preset: 'mond_stencil',
      ink: 'light',
      glow: false,
      glow_color: '#FFFFFF',
      use_24h: false,
      show_greeting: true,
      scale: 1.0,
      custom_font: null,
    },
  },
  {
    kind: 'visualizer-edge',
    name: 'Edge Visualizer',
    category: 'Media',
    description: 'Inverted top-hanging, bottom-rising, or mirrored WASAPI audio spectrum with 0% silence CPU.',
    supported_sizes: ['wide', 'medium', 'hero'],
    default_size: 'wide',
    default_material: 'frameless',
    default_settings: {
      anchor: 'top_hanging',
      bar_count: 48,
      bar_width: 4.0,
      ink: 'light',
      smoothing: 0.72,
      hide_when_silent: true,
    },
  },
  {
    kind: 'media-badge',
    name: 'Corner Media Badge',
    category: 'Media',
    description: 'Ultra-minimal icon, artist, and track badge with hover playback controls.',
    supported_sizes: ['medium', 'small', 'wide'],
    default_size: 'medium',
    default_material: 'frameless',
    default_settings: {
      ink: 'light',
      show_controls_on_hover: true,
      hide_when_idle: false,
    },
  },
  {
    kind: 'gaming-fps-hud',
    name: 'FPS & Perf HUD',
    category: 'Gaming',
    description: 'Live FPS, frametime, GPU VRAM, CPU, RAM and frame-pacing graph.',
    supported_sizes: ['medium', 'wide'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: {
      target_hz: 144,
      show_graph: true,
    },
  },
  {
    kind: 'gaming-system-rings',
    name: 'Tri-Ring Monitor',
    category: 'Gaming',
    description: 'NZXT/Activity-style triple radial rings for CPU, GPU VRAM, and RAM.',
    supported_sizes: ['medium', 'small'],
    default_size: 'medium',
    default_material: 'inherit',
    default_settings: {
      accent_mode: 'tactical',
    },
  },
  {
    kind: 'gaming-audio-reactive',
    name: 'VisBubble Spectrum',
    category: 'Gaming',
    description: '360-degree circular WASAPI audio spectrum with centered clock.',
    supported_sizes: ['small', 'large'],
    default_size: 'small',
    default_material: 'frameless',
    default_settings: {
      show_clock: true,
      ink: 'accent',
    },
  },
  {
    kind: 'gaming-quick-launch',
    name: 'Game Dock',
    category: 'Gaming',
    description: '1-click launcher dock for Steam, Discord, Spotify, Browser and Terminal.',
    supported_sizes: ['wide', 'medium'],
    default_size: 'wide',
    default_material: 'inherit',
    default_settings: {
      apps: 'Steam,Discord,Spotify,Browser,Terminal',
    },
  },
];

export const DEFAULT_WIDGETS_V2_SNAPSHOT: WidgetsV2Snapshot = {
  enabled: true,
  lock_all: false,
  snap_to_grid: true,
  sync_material_with_island: true,
  global_material: 'liquid_glass',
  card_shape: 'round',
  card_edge: 'fine',
  global_accent: 'auto',
  peek_hotkey_enabled: true,
  desktop_peek_active: false,
  weather_default: { city: 'Chennai', lat: 13.0827, lon: 80.2707, unit: 'C' },
  instances: [],
};

export async function getLaunchIntent(): Promise<LaunchIntent | null> {
  if (!isTauriRuntime()) return null;
  try {
    return (await invoke<LaunchIntent | null>('get_launch_intent')) ?? null;
  } catch {
    return null;
  }
}

export async function pickFolderPath(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const picked = await openDialog({ directory: true, multiple: false });
  return typeof picked === 'string' ? picked : null;
}

export async function pickIcsFilePath(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const picked = await openDialog({
    multiple: false,
    filters: [{ name: 'Calendar Feed', extensions: ['ics'] }],
  });
  return typeof picked === 'string' ? picked : null;
}

export async function fetchWidgetsCatalogIpc(): Promise<WidgetCatalogItem[]> {
  try {
    const res = await ipcSend<{ catalog?: WidgetCatalogItem[] }>('widgets_catalog');
    if (Array.isArray(res?.catalog) && res.catalog.length > 0) {
      return res.catalog;
    }
  } catch {
    // Fallback to offline catalog when core offline
  }
  return OFFLINE_WIDGET_CATALOG;
}

export async function fetchTasksListIpc(listId = 'default'): Promise<WidgetTaskEntry[]> {
  const res = await ipcSend<{ tasks?: WidgetTaskEntry[] }>('widgets_data_action', {
    target: 'tasks',
    action: 'list',
    list_id: listId,
  });
  return Array.isArray(res?.tasks) ? res.tasks : [];
}

export async function geocodeCityIpc(query: string): Promise<GeocodeCityResult[]> {
  const res = await ipcSend<{ results?: GeocodeCityResult[] }>('widgets_data_action', {
    target: 'weather',
    action: 'geocode',
    query,
  });
  return Array.isArray(res?.results) ? res.results : [];
}

/** What each widget is for, in plain words. */
export const WIDGET_BLURBS: Record<string, string> = {
  'clock-aesthetic': 'Ten clock styles, from cut-out letters to the time in words.',
  'clock-depth': 'Big lock-screen numbers with the date above.',
  'clock-flip': 'Tiles that flip over as the minutes change.',
  'clock-analog': 'A round dial with a sweeping second hand.',
  'clock-world': 'The time in up to four cities.',
  'calendar-month': 'The month at a glance, with today marked.',
  'calendar-upnext': 'Your next event, with a button to join.',
  'progress-time': 'How much of the year, month and day has gone.',
  'pomodoro-focus': 'A focus timer that also shows in your island.',
  'countdown-event': 'Days left until something you care about.',
  'tasks-checklist': 'A short list you can tick off on the desktop.',
  'notes-scratchpad': 'A small card for quick notes.',
  'habits-grid': 'Tick off habits and watch the streaks grow.',
  'quotes-daily': 'A line worth reading. Click for another.',
  'media-vinyl': 'The song that’s playing, with controls.',
  'media-lyrics': 'Lyrics that keep up with the song.',
  'media-badge': 'A tiny note with the song and artist.',
  'visualizer-edge': 'Shapes that move with your music.',
  'photo-frame': 'One photo, or a folder that takes turns.',
  'weather-current': 'The temperature now and where the sun is.',
  'weather-forecast': 'The next few hours and days.',
  'batteries-ring': 'Battery left in your laptop, buds and mouse.',
  'system-telemetry': 'How hard your computer is working.',
  'network-speed': 'Download and upload speed, live.',
  'storage-drives': 'Space left on each drive.',
  'quick-launch': 'Your favorite apps, one click away.',
  'github-contrib': 'Your year of GitHub activity.',
  'gaming-fps-hud': 'Live FPS, frametime, GPU, CPU and frame-pacing graph.',
  'gaming-system-rings': 'Triple radial rings for CPU, GPU VRAM and RAM.',
  'gaming-audio-reactive': '360-degree circular audio spectrum with centered clock.',
  'gaming-quick-launch': 'One-click Game Dock for Steam, Discord, Spotify and more.',
};
