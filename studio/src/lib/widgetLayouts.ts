import type { WidgetInstanceInfo, WidgetV2Material, WidgetV2Size } from '../types/drop';
import { WIDGET_DIMS } from './widgetLooks';

type Placed = Pick<
  WidgetInstanceInfo,
  'instance_id' | 'kind' | 'size' | 'x' | 'y' | 'width' | 'height' | 'material' | 'settings'
>;

export interface WidgetLayout {
  id: string;
  label: string;
  /** Backdrop for the picture, when the layout needs a light wallpaper. */
  ground?: string;
  build: (w: number, h: number) => Placed[];
}

const M = 24;
const GAP = 16;
const TOP = 56;
const SMALL = 164;
const MEDIUM = 344;
const WIDE = 524;
const HERO = 480;

const put = (
  kind: string,
  size: Exclude<WidgetV2Size, 'custom'>,
  x: number,
  y: number,
  material: WidgetV2Material = 'inherit',
  settings: Record<string, unknown> = {},
): Placed => ({
  instance_id: `${kind}-${Math.round(x)}-${Math.round(y)}`,
  kind,
  size,
  x: Math.round(x),
  y: Math.round(y),
  width: WIDGET_DIMS[size][0],
  height: WIDGET_DIMS[size][1],
  material,
  settings,
});

const centered = (w: number, width: number) => (w - width) / 2;

/** Positions mirror build_preset_instances in core-rs/src/widgets/presets.rs. */
export const WIDGET_LAYOUTS: WidgetLayout[] = [
  {
    id: 'quiet_words',
    label: 'In words',
    build: (w, h) => [
      put('clock-aesthetic', 'hero', centered(w, HERO), h * 0.34, 'frameless', { preset: 'words' }),
      put('visualizer-edge', 'wide', centered(w, WIDE), h - M - 136, 'frameless', {
        anchor: 'center_mirror',
        shape: 'ribbon',
      }),
    ],
  },
  {
    id: 'paper_desk',
    label: 'Paper desk',
    build: (w) => {
      const right = w - M - MEDIUM;
      const row = SMALL + GAP;
      return [
        put('calendar-month', 'small', right, TOP, 'paper'),
        put('weather-current', 'small', right + SMALL + GAP, TOP, 'paper'),
        put('tasks-checklist', 'medium', right, TOP + row, 'paper'),
        put('media-vinyl', 'medium', right, TOP + row * 2, 'paper', { bar_style: 'wave' }),
        put('clock-aesthetic', 'hero', M, TOP, 'frameless', { preset: 'hairline' }),
      ];
    },
  },
  {
    id: 'sonoma_glass',
    label: 'Glass cards',
    build: (w) => {
      const right = w - M - MEDIUM;
      const row = TOP + SMALL + GAP;
      return [
        put('weather-current', 'small', M, TOP, 'liquid_glass'),
        put('batteries-ring', 'small', M + SMALL + GAP, TOP, 'liquid_glass'),
        put('clock-world', 'medium', right, TOP, 'liquid_glass'),
        put('media-vinyl', 'medium', M, row, 'liquid_glass'),
        put('system-telemetry', 'medium', right, row, 'liquid_glass'),
      ];
    },
  },
  {
    id: 'mond_dark',
    label: 'Stencil',
    build: (w, h) => [
      put('clock-aesthetic', 'hero', centered(w, HERO), TOP + 16, 'frameless', {
        preset: 'mond_stencil',
      }),
      put('media-badge', 'medium', M, h - M - SMALL, 'frameless'),
      put('visualizer-edge', 'wide', centered(w, WIDE), h - M - 136, 'frameless', {
        anchor: 'bottom_rising',
      }),
    ],
  },
  {
    id: 'milk_manga',
    label: 'Editorial',
    ground: 'linear-gradient(160deg, #ECE7DD, #CFC8BC)',
    build: (w, h) => [
      put('visualizer-edge', 'wide', centered(w, WIDE), TOP, 'frameless', {
        anchor: 'top_hanging',
        ink: 'dark',
      }),
      put('clock-aesthetic', 'hero', M, TOP + 136 + GAP, 'frameless', {
        preset: 'milk_editorial',
        ink: 'dark',
      }),
      put('media-badge', 'medium', M, h - M - SMALL, 'frameless', { ink: 'dark' }),
    ],
  },
  {
    id: 'anime_katana',
    label: 'Glow',
    build: (w, h) => [
      put('clock-aesthetic', 'hero', centered(w, HERO), TOP + 16, 'frameless', {
        preset: 'anime_glow',
        glow: true,
      }),
      put('media-badge', 'medium', M, h - M - SMALL, 'frameless'),
      put('visualizer-edge', 'wide', centered(w, WIDE), h - M - 136, 'frameless', {
        anchor: 'bottom_rising',
      }),
    ],
  },
  {
    id: 'apple_minimal',
    label: 'Minimal',
    build: (w, h) => {
      const bottom = h - M - SMALL;
      return [
        put('clock-depth', 'hero', centered(w, HERO), TOP + 12, 'frameless'),
        put('weather-current', 'small', M, bottom),
        put('batteries-ring', 'small', M + SMALL + GAP, bottom),
        put('media-vinyl', 'medium', w - M - MEDIUM, bottom),
      ];
    },
  },
  {
    id: 'focus_studio',
    label: 'Focus',
    build: (w, h) => {
      const right = w - M - MEDIUM;
      const y0 = TOP + SMALL + GAP;
      const y1 = y0 + SMALL + GAP;
      return [
        put('clock-flip', 'medium', centered(w, MEDIUM), TOP),
        put('pomodoro-focus', 'medium', M, y0),
        put('tasks-checklist', y1 + 344 + M <= h ? 'large' : 'medium', M, y1),
        put('progress-time', 'medium', right, y0),
        put('habits-grid', 'medium', right, y1),
        put('quotes-daily', 'medium', right, y1 + SMALL + GAP, 'frameless'),
      ];
    },
  },
  {
    id: 'developer_cockpit',
    label: 'Cockpit',
    build: (w) => {
      const right = w - M - MEDIUM;
      const rows = [0, 1, 2].map((i) => TOP + i * (SMALL + GAP));
      return [
        put('system-telemetry', 'medium', M, rows[0]),
        put('network-speed', 'medium', M, rows[1]),
        put('storage-drives', 'medium', M, rows[2]),
        put('github-contrib', 'medium', right, rows[0]),
        put('tasks-checklist', 'medium', right, rows[1]),
        put('clock-world', 'medium', right, rows[2]),
      ];
    },
  },
  {
    id: 'aesthetic_music',
    label: 'Music',
    build: (w, h) => [
      put('clock-depth', 'hero', centered(w, HERO), TOP + 16, 'frameless', { style: 'mond' }),
      put('media-vinyl', 'small', M, h - M - SMALL),
      put('media-lyrics', 'wide', centered(w, WIDE), h - M - 136, 'frameless'),
      put('photo-frame', 'small', w - M - SMALL, h - M - SMALL),
    ],
  },
  {
    id: 'gaming_hud',
    label: 'Gaming HUD',
    build: (w, h) => [
      put('clock-aesthetic', 'hero', centered(w, HERO), TOP + 12, 'frameless', {
        preset: 'mond_stencil',
      }),
      put('gaming-fps-hud', 'medium', M, TOP, 'liquid_glass'),
      put('gaming-system-rings', 'medium', w - M - MEDIUM, TOP, 'liquid_glass'),
      put('gaming-quick-launch', 'wide', centered(w, WIDE), h - M - 136, 'liquid_glass'),
    ],
  },
  {
    id: 'gaming_setup',
    label: 'VisBubble',
    build: (w, h) => [
      put('clock-aesthetic', 'hero', centered(w, HERO), TOP + 16, 'frameless', {
        preset: 'anime_glow',
        glow: true,
      }),
      put('gaming-audio-reactive', 'small', M, h - M - SMALL, 'frameless'),
      put('visualizer-edge', 'wide', centered(w, WIDE), h - M - 136, 'frameless', {
        anchor: 'bottom_rising',
      }),
      put('media-badge', 'medium', w - M - MEDIUM, h - M - SMALL, 'frameless'),
    ],
  },
];
