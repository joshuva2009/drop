import type { NavTab } from '../types/drop';

export interface NavItemDef {
  id: NavTab;
  label: string;
}

/** The header. "Settings" opens General; the rest of SETTINGS_NAV lives inside it. */
export const TOP_NAV: NavItemDef[] = [
  { id: 'wallpapers', label: 'Wallpapers' },
  { id: 'island', label: 'Island' },
  { id: 'widgets', label: 'Widgets' },
  { id: 'taskbar', label: 'Taskbar' },
  { id: 'general', label: 'Settings' },
];

export const SETTINGS_NAV: NavItemDef[] = [
  { id: 'general', label: 'General' },
  { id: 'creators', label: 'Creators' },
  { id: 'calls', label: 'Calls' },
  { id: 'streaming', label: 'Streaming' },
  { id: 'gaming', label: 'Gaming' },
  { id: 'agents', label: 'AI agents' },
  { id: 'tools', label: 'Tools' },
  { id: 'keys', label: 'Shortcuts' },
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
  { id: 'row-monitor-mode', label: 'Multiple displays', keywords: 'per-monitor clone span multi display', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-playback-speed', label: 'Wallpaper speed', keywords: 'rate 0.5x 1.0x 1.5x slow fast motion', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-fps-scaling', label: 'Frame rate and fit', keywords: '30 60 fps fill fit mute audio', tab: 'wallpapers', section: 'Wallpapers' },
  { id: 'row-playlist-rotation', label: 'Change wallpaper on a timer', keywords: 'shuffle interval timer next wallpaper change wallpaper on a timer', tab: 'wallpapers', section: 'Wallpapers' },

  // Appearance
  { id: 'row-island-tabs', label: 'What the island shows', keywords: 'tabs icons music controls today files shelf clipboard sound agents alerts capture web declutter', tab: 'island', section: 'Island' },
  { id: 'row-island-lyrics', label: 'Show lyrics', keywords: 'lyrics lrclib synced song words', tab: 'island', section: 'Island' },
  { id: 'row-island-shape', label: 'Island shape', keywords: 'notch pill stealth line shape island shape', tab: 'island', section: 'Island' },
  { id: 'row-island-surface', label: 'Island finish', keywords: 'liquid glass clear textured acrylic aero obsidian graphite midnight titanium forest sunset rose peach sakura paper play sync pearl sand sage blush slate ocean espresso wine plum olive light dark island finish', tab: 'island', section: 'Island' },
  { id: 'row-island-accent', label: 'Island accent color', keywords: 'accent hex color emerald blue amber rose monochrome island accent color', tab: 'island', section: 'Island' },
  { id: 'row-scrubber-style', label: 'Music bar', keywords: 'wave waveform bars dots line progress scrubber timeline visualizer', tab: 'island', section: 'Island' },
  { id: 'row-island-motion', label: 'Island motion', keywords: 'motion fluid 120hz balanced 60fps battery saver spring island motion', tab: 'island', section: 'Island' },
  { id: 'row-typography', label: 'Island and widget font', keywords: 'font sf pro geist segoe typography', tab: 'general', section: 'General' },

  // Island
  { id: 'row-island-enable', label: 'Show the island', keywords: 'dynamic island toggle ctrl alt i', tab: 'island', section: 'Island' },
  { id: 'row-island-offset', label: 'Island position', keywords: 'center offset drag notch bezel island position', tab: 'island', section: 'Island' },
  { id: 'row-island-fullscreen', label: 'Hide in full screen', keywords: 'fullscreen reminders games overlay', tab: 'island', section: 'Island' },
  { id: 'row-island-behavior', label: 'Show what I copy', keywords: 'clipboard copied text toast alert', tab: 'island', section: 'Island' },
  { id: 'row-island-hydration', label: 'Water reminder', keywords: 'pomodoro timer hydration break reminder', tab: 'island', section: 'Island' },
  { id: 'row-island-quick-apps', label: 'Quick apps', keywords: 'launcher shortcuts slots apps', tab: 'island', section: 'Island' },
  { id: 'row-island-bento', label: 'Today cards', keywords: 'quick cards bento world clock todo weather battery focus timer pc load calendar', tab: 'island', section: 'Island' },
  { id: 'row-island-calendar', label: 'Calendar link', keywords: 'calendar meeting countdown ics feed google outlook zoom teams join', tab: 'island', section: 'Island' },

  // Taskbar
  { id: 'row-taskbar-translucent', label: 'Style the taskbar', keywords: 'translucenttb translucent transparent blur acrylic clear liquid glass opaque windows taskbar xaml tap enable translucent windows taskbar', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-presets', label: 'Taskbar finish', keywords: 'finish gradient fade blend clear blur acrylic opaque liquid glass aero midnight paper normal taskbar preset oneclick taskbar presets', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-rounded', label: 'Taskbar shape', keywords: 'dock floating rounded capsule shelf corners edge taskbar shape', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-enhancements', label: 'Keep taskbar icons readable', keywords: 'auto contrast white wallpaper legibility sync pack tint center left alignment auto hide smart contrast sync tint  alignment', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-rules', label: 'Taskbar looks for different moments', keywords: 'desktop visible window maximized start menu battery saver top border hairline opacity dynamic taskbar state rules', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-taskbar-ignored', label: 'Apps the taskbar ignores', keywords: 'ignored apps process exclude taskbar trigger ignored executables', tab: 'taskbar', section: 'Taskbar' },
  { id: 'row-start-launcher', label: 'Drop launcher', keywords: 'spotlight search launcher ctrl alt space drop start launcher', tab: 'taskbar', section: 'Taskbar' },

  // Widgets
  { id: 'row-widget-grid', label: 'Widget gallery', keywords: 'mond nothing visualizer bars circle gauges cleartext gif playtime social ticker clock weather desktop widgets grid', tab: 'widgets', section: 'Widgets' },
  { id: 'row-widget-finish', label: 'Widget finish', keywords: 'finish glass paper sand outline frameless accent corners edge border widget look', tab: 'widgets', section: 'Widgets' },
  { id: 'row-widget-lock', label: 'Lock and snap widgets', keywords: 'click through lock unlock sync apply share code lock layout  sync', tab: 'widgets', section: 'Widgets' },
  { id: 'row-widget-content', label: 'Widgets on your desktop', keywords: 'quote countdown photo gif weather city worldclock github social stock ticker widget content  data feeds', tab: 'widgets', section: 'Widgets' },

  // Calls
  { id: 'row-mic-mute', label: 'Microphone', keywords: 'mic mute ctrl alt m headset call global microphone mute', tab: 'calls', section: 'Calls' },
  { id: 'row-camera-mirror', label: 'Camera check', keywords: 'webcam camera mirror video check call island camera mirror preview', tab: 'calls', section: 'Calls' },
  { id: 'row-master-volume', label: 'Volume', keywords: 'speaker mute volume audio chime system output volume', tab: 'calls', section: 'Calls' },
  { id: 'row-audio-devices', label: 'Speakers and microphones', keywords: 'speakers headphones microphone switch default device output  input devices', tab: 'calls', section: 'Calls' },

  // Streaming
  { id: 'row-obs-ws', label: 'Connect to OBS', keywords: 'obs record stream 4455 password rec live pill obs websocket v5', tab: 'streaming', section: 'Streaming' },
  { id: 'row-export-watcher', label: 'Export progress', keywords: 'davinci blender ffmpeg webhook /v1/progress render  export progress', tab: 'streaming', section: 'Streaming' },
  { id: 'row-twitch-chat', label: 'Twitch chat', keywords: 'twitch channel chat island twitch irc chat feed', tab: 'streaming', section: 'Streaming' },
  { id: 'row-screen-capture', label: 'Capture the screen', keywords: 'record mp4 screenshot shelf capture screen recorder  screenshot', tab: 'streaming', section: 'Streaming' },

  // Gaming
  { id: 'row-auto-pause', label: 'Pause wallpaper by itself', keywords: 'fullscreen maximized battery 0% gpu smart autopause rules', tab: 'gaming', section: 'Gaming' },
  { id: 'row-cold-pause', label: 'Free up memory after', keywords: 'cold pause sec decoder memory ram coldpause decoder release', tab: 'gaming', section: 'Gaming' },
  { id: 'row-game-strip', label: 'FPS bar', keywords: 'fps 1% low etw dxgi dwm cpu ram vram overlay etw fps  frametime strip', tab: 'gaming', section: 'Gaming' },

  // AI Agents
  { id: 'row-agent-hub', label: 'Listen for agents', keywords: 'claude codex antigravity gemini hermes opencode hook ai agent hub  process watcher', tab: 'agents', section: 'AI Agents' },
  { id: 'row-agent-sessions', label: 'Running agents', keywords: 'focus dismiss tokens progress active agent sessions', tab: 'agents', section: 'AI Agents' },

  // Tools
  { id: 'row-drop-beam', label: 'Drop Beam', keywords: 'qr pin phone wifi upload download trackpad remote drop beam wifi pc deck', tab: 'tools', section: 'Tools' },
  { id: 'row-file-shelf', label: 'File shelf', keywords: 'shelf drag drop parked files ole drag file shelf', tab: 'tools', section: 'Tools' },
  { id: 'row-clipboard', label: 'Clipboard and snippets', keywords: 'dpapi clipboard history snippets pin recopy encrypted clipboard  snippets', tab: 'tools', section: 'Tools' },
  { id: 'row-notifications', label: 'Collect notifications', keywords: 'windows toast notifications unread webhook notifications mirror', tab: 'tools', section: 'Tools' },
  { id: 'row-web-drawer', label: 'Web drawer', keywords: 'youtube music twitch chat claude url zeroram web drawer', tab: 'tools', section: 'Tools' },
  { id: 'row-profiles-backup', label: 'Profiles and backup', keywords: 'profiles exe export import dropbackup app profiles  backup', tab: 'tools', section: 'Tools' },

  // Keys
  { id: 'row-hotkeys-toggle', label: 'Keyboard shortcuts', keywords: 'shortcuts ctrl alt p l n i m g space global hotkeys master switch', tab: 'keys', section: 'Shortcuts' },

  // Creators
  { id: 'row-creators-workshop', label: 'Creators Workshop', keywords: 'upload video mp4 8k creator scene editor publish pack', tab: 'creators', section: 'Creators' },

  // General
  { id: 'row-updates', label: 'Updates', keywords: 'check for updates version github release', tab: 'general', section: 'General' },
  { id: 'row-studio-theme', label: 'Light or dark', keywords: 'dark mode light mode night theme black white system studio', tab: 'general', section: 'General' },
  { id: 'row-startup', label: 'Start with Windows', keywords: 'windows boot login registry launch drop on startup', tab: 'general', section: 'General' },
  { id: 'row-video-quality', label: 'Wallpaper quality', keywords: 'balanced 1080p ultra 4k av1 hevc streaming video quality tier', tab: 'general', section: 'General' },
  { id: 'row-gpu-diagnostics', label: 'Graphics card and video formats', keywords: 'adapter av1 hevc h264 dxgi ram gpu  hardware codec diagnostics', tab: 'general', section: 'General' },
  { id: 'row-core-engine', label: 'Engine', keywords: 'restart drop_core logs cache storage engine control  logs', tab: 'general', section: 'General' },
  { id: 'row-cloud-account', label: 'Account', keywords: 'supabase sign in out account cloud account  sign in', tab: 'general', section: 'General' },
];
