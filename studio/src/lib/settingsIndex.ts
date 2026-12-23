import type { NavTab } from '../types/drop';

export interface NavItemDef {
  id: NavTab;
  label: string;
  description: string;
}

export const NAV_ITEMS: NavItemDef[] = [
  { id: 'wallpapers', label: 'Wallpapers', description: 'Live video & image library, playlists & monitor scaling' },
  { id: 'appearance', label: 'Appearance', description: 'Island shape, surface material, accent & widget skin' },
  { id: 'island', label: 'Island', description: 'Dynamic bezel controls, quick apps & bento layout' },
  { id: 'taskbar', label: 'Taskbar', description: 'Windows 10/11 taskbar transparency, contrast & alignment' },
  { id: 'widgets', label: 'Widgets', description: 'Native & Rainmeter desktop widgets, scale & data' },
  { id: 'calls', label: 'Calls', description: 'Mic mute hotkey, speaker/mic switcher & live timer' },
  { id: 'streaming', label: 'Streaming', description: 'OBS WebSocket v5, export progress, Twitch & capture' },
  { id: 'gaming', label: 'Gaming', description: 'Auto-pause rules, cold-pause RAM saver & FPS strip' },
  { id: 'agents', label: 'AI Agents', description: 'Live coding agent sessions, hooks & window focus' },
  { id: 'tools', label: 'Tools', description: 'Drop Beam QR, File Shelf, Clipboard, Alerts & Profiles' },
  { id: 'keys', label: 'Keys', description: 'Global Windows hotkeys & emergency shortcuts' },
  { id: 'general', label: 'General', description: 'Startup, quality tier, GPU codecs, cache & account' },
];

export interface SearchableSetting {
  id: string;
  label: string;
  keywords: string;
  tab: NavTab;
  section: string;
}

export const SEARCHABLE_SETTINGS: SearchableSetting[] = [
  // Wallpapers
  { id: 'row-monitor-mode', label: 'Monitor Display Mode', keywords: 'per-monitor clone span multi display', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-playback-speed', label: 'Playback Speed', keywords: 'rate 0.5x 1.0x 1.5x slow fast motion', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-fps-scaling', label: 'Frame Cap & Fit/Fill Scaling', keywords: '30 60 fps fill fit mute audio', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-playlist-rotation', label: 'Playlist Auto-Rotate', keywords: 'shuffle interval timer next wallpaper', tab: 'wallpapers', section: 'Wallpapers' },

  // Appearance
  { id: 'row-island-shape', label: 'Island Geometry Style', keywords: 'notch pill stealth line shape', tab: 'appearance', section: 'Appearance' },
  { id: 'row-island-surface', label: 'Island Surface Theme', keywords: 'liquid glass clear textured acrylic aero obsidian graphite midnight titanium forest sunset rose peach sakura paper play sync', tab: 'appearance', section: 'Appearance' },
  { id: 'row-island-accent', label: 'Accent Tint', keywords: 'accent hex color emerald blue amber rose monochrome', tab: 'appearance', section: 'Appearance' },
  { id: 'row-scrubber-style', label: 'Media Scrubber Style', keywords: 'waveform bar dots timeline visualizer', tab: 'appearance', section: 'Appearance' },
  { id: 'row-island-motion', label: 'Island Motion Physics', keywords: 'motion fluid 120hz balanced 60fps battery saver spring', tab: 'appearance', section: 'Appearance' },
  { id: 'row-widget-skin', label: 'Default Widget Skin & Palette', keywords: 'mono play obsidian smoke paper scallop acid lime', tab: 'appearance', section: 'Appearance' },

  // Island
  { id: 'row-island-enable', label: 'Enable Drop Island', keywords: 'dynamic island toggle ctrl alt i', tab: 'island', section: 'Island' },
  { id: 'row-island-offset', label: 'Horizontal Offset & Position', keywords: 'center offset drag notch bezel', tab: 'island', section: 'Island' },
  { id: 'row-island-fullscreen', label: 'Hide During Fullscreen', keywords: 'fullscreen reminders games overlay', tab: 'island', section: 'Island' },
  { id: 'row-island-behavior', label: 'Lyrics & Clipboard Alerts', keywords: 'lrclib synced lyrics clipboard toast alert', tab: 'island', section: 'Island' },
  { id: 'row-island-hydration', label: 'Hydration & Focus Reminders', keywords: 'pomodoro timer hydration break reminder', tab: 'island', section: 'Island' },
  { id: 'row-island-quick-apps', label: 'Capture & Quick App Slots', keywords: 'launcher shortcuts slots apps', tab: 'island', section: 'Island' },
  { id: 'row-island-bento', label: 'Bento Utility Slots', keywords: 'worldclock todo weather battery calculator notes calendar', tab: 'island', section: 'Island' },
  { id: 'row-island-calendar', label: 'Calendar & Next Meeting (.ics)', keywords: 'calendar meeting countdown ics feed google outlook zoom teams join', tab: 'island', section: 'Island' },

  // Taskbar
  { id: 'row-taskbar-translucent', label: 'Enable Translucent Windows Taskbar', keywords: 'translucenttb translucent transparent blur acrylic clear liquid glass opaque windows taskbar xaml tap', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-presets', label: 'One-Click Taskbar Presets', keywords: 'clear blur acrylic opaque liquid glass aero midnight paper normal taskbar preset', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-enhancements', label: 'Smart Contrast, Sync Tint & Alignment', keywords: 'auto contrast white wallpaper legibility sync pack tint center left alignment auto hide', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-rules', label: 'Dynamic Taskbar State Rules', keywords: 'desktop visible window maximized start menu battery saver top border hairline opacity', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-ignored', label: 'Ignored Executables', keywords: 'ignored apps process exclude taskbar trigger', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-start-launcher', label: 'Drop Start Launcher', keywords: 'spotlight search launcher ctrl alt space', tab: 'taskbar', section: 'Taskbar' },

  // Widgets
  { id: 'row-widget-grid', label: 'Desktop Widgets Grid', keywords: 'mond nothing visualizer bars circle gauges cleartext gif playtime social ticker clock weather', tab: 'widgets', section: 'Widgets' },
  { id: 'row-widget-lock', label: 'Lock Layout & Sync', keywords: 'click through lock unlock sync apply share code', tab: 'widgets', section: 'Widgets' },
  { id: 'row-widget-content', label: 'Widget Content & Data Feeds', keywords: 'quote countdown photo gif weather city worldclock github social stock ticker', tab: 'widgets', section: 'Widgets' },

  // Calls
  { id: 'row-mic-mute', label: 'Global Microphone Mute', keywords: 'mic mute ctrl alt m headset call', tab: 'calls', section: 'Calls' },
  { id: 'row-camera-mirror', label: 'Camera Mirror Preview', keywords: 'webcam camera mirror video check call island', tab: 'calls', section: 'Calls' },
  { id: 'row-master-volume', label: 'System Output Volume', keywords: 'speaker mute volume audio chime', tab: 'calls', section: 'Calls' },
  { id: 'row-audio-devices', label: 'Output & Input Devices', keywords: 'speakers headphones microphone switch default device', tab: 'calls', section: 'Calls' },

  // Streaming
  { id: 'row-obs-ws', label: 'OBS WebSocket v5', keywords: 'obs record stream 4455 password rec live pill', tab: 'streaming', section: 'Streaming' },
  { id: 'row-export-watcher', label: 'Render / Export Progress', keywords: 'davinci blender ffmpeg webhook /v1/progress', tab: 'streaming', section: 'Streaming' },
  { id: 'row-twitch-chat', label: 'Twitch IRC Chat Feed', keywords: 'twitch channel chat island', tab: 'streaming', section: 'Streaming' },
  { id: 'row-screen-capture', label: 'Screen Recorder & Screenshot', keywords: 'record mp4 screenshot shelf capture', tab: 'streaming', section: 'Streaming' },

  // Gaming
  { id: 'row-auto-pause', label: 'Smart Auto-Pause Rules', keywords: 'fullscreen maximized battery 0% gpu', tab: 'gaming', section: 'Gaming' },
  { id: 'row-cold-pause', label: 'Cold-Pause Decoder Release', keywords: 'cold pause sec decoder memory ram', tab: 'gaming', section: 'Gaming' },
  { id: 'row-game-strip', label: 'ETW FPS & Frametime Strip', keywords: 'fps 1% low etw dxgi dwm cpu ram vram overlay', tab: 'gaming', section: 'Gaming' },

  // AI Agents
  { id: 'row-agent-hub', label: 'AI Agent Hub & Process Watcher', keywords: 'claude codex antigravity gemini hermes opencode hook', tab: 'agents', section: 'AI Agents' },
  { id: 'row-agent-sessions', label: 'Active Agent Sessions', keywords: 'focus dismiss tokens progress', tab: 'agents', section: 'AI Agents' },

  // Tools
  { id: 'row-drop-beam', label: 'Drop Beam Wi-Fi PC Deck', keywords: 'qr pin phone wifi upload download trackpad remote', tab: 'tools', section: 'Tools' },
  { id: 'row-file-shelf', label: 'OLE Drag File Shelf', keywords: 'shelf drag drop parked files', tab: 'tools', section: 'Tools' },
  { id: 'row-clipboard', label: 'Encrypted Clipboard & Snippets', keywords: 'dpapi clipboard history snippets pin recopy', tab: 'tools', section: 'Tools' },
  { id: 'row-notifications', label: 'Notifications Mirror', keywords: 'windows toast notifications unread webhook', tab: 'tools', section: 'Tools' },
  { id: 'row-web-drawer', label: 'Zero-RAM Web Drawer', keywords: 'youtube music twitch chat claude url', tab: 'tools', section: 'Tools' },
  { id: 'row-profiles-backup', label: 'App Profiles & Backup', keywords: 'profiles exe export import dropbackup', tab: 'tools', section: 'Tools' },

  // Keys
  { id: 'row-hotkeys-toggle', label: 'Global Hotkeys Master Switch', keywords: 'shortcuts ctrl alt p l n i m g space', tab: 'keys', section: 'Keys' },

  // General
  { id: 'row-startup', label: 'Launch Drop on Startup', keywords: 'windows boot login registry', tab: 'general', section: 'General' },
  { id: 'row-video-quality', label: 'Streaming Video Quality Tier', keywords: 'balanced 1080p ultra 4k av1 hevc', tab: 'general', section: 'General' },
  { id: 'row-gpu-diagnostics', label: 'GPU & Hardware Codec Diagnostics', keywords: 'adapter av1 hevc h264 dxgi ram', tab: 'general', section: 'General' },
  { id: 'row-core-engine', label: 'Engine Control & Logs', keywords: 'restart drop_core logs cache storage', tab: 'general', section: 'General' },
  { id: 'row-cloud-account', label: 'Cloud Account & Sign In', keywords: 'supabase sign in out account', tab: 'general', section: 'General' },
];
