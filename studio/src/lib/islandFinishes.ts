import type { IslandTheme } from '../types/drop';

export interface IslandFinish {
  id: IslandTheme;
  label: string;
  swatch: string;
  /** The finish's own accent, used while the accent setting is left on default. */
  accent?: string;
  light?: boolean;
}

/** Colors mirror core-rs/src/finishes.rs and resolve_colors in core-rs/src/island.rs. */
export const FINISH_GROUPS: { title: string; finishes: IslandFinish[] }[] = [
  {
    title: 'Dark',
    finishes: [
      {
        id: 'obsidian',
        label: 'Obsidian',
        swatch: 'linear-gradient(160deg, #26272b, #050506)',
      },
      {
        id: 'graphite',
        label: 'Graphite',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #1b1b20 88%, white), #1b1b20)',
      },
      {
        id: 'titanium',
        label: 'Titanium',
        swatch: 'linear-gradient(160deg, #6b6c71, #242427)',
        accent: '#E4E4E7',
      },
      {
        id: 'slate',
        label: 'Slate',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #1E252E 88%, white), #1E252E)',
        accent: '#9CC3F0',
      },
      {
        id: 'midnight',
        label: 'Midnight',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #0b1220 88%, white), #0b1220)',
        accent: '#60A5FA',
      },
      {
        id: 'ocean',
        label: 'Ocean',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #08212A 88%, white), #08212A)',
        accent: '#5FD3DE',
      },
      {
        id: 'forest',
        label: 'Forest',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #0b1914 88%, white), #0b1914)',
        accent: '#34D399',
      },
      {
        id: 'olive',
        label: 'Olive',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #1D2013 88%, white), #1D2013)',
        accent: '#CBD86A',
      },
    ],
  },
  {
    title: 'Warm',
    finishes: [
      {
        id: 'espresso',
        label: 'Espresso',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #211712 88%, white), #211712)',
        accent: '#E0B58A',
      },
      {
        id: 'peach',
        label: 'Peach',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #2b1f18 88%, white), #2b1f18)',
        accent: '#FB923C',
      },
      {
        id: 'sunset',
        label: 'Sunset',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #231215 88%, white), #231215)',
        accent: '#FB923C',
      },
      {
        id: 'wine',
        label: 'Wine',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #2C0F18 88%, white), #2C0F18)',
        accent: '#F0899D',
      },
      {
        id: 'rose',
        label: 'Rosé',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #2b1822 88%, white), #2b1822)',
        accent: '#FB7185',
      },
      {
        id: 'sakura',
        label: 'Sakura',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #2e1e28 88%, white), #2e1e28)',
        accent: '#F472B6',
      },
      {
        id: 'plum',
        label: 'Plum',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #1E152B 88%, white), #1E152B)',
        accent: '#BDA0F5',
      },
      {
        id: 'play',
        label: 'Play',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #151518 88%, white), #151518)',
        accent: '#D2F345',
      },
    ],
  },
  {
    title: 'Light',
    finishes: [
      {
        id: 'paper',
        label: 'Paper',
        swatch: '#f3f2ec',
        accent: '#0A0A0C',
        light: true,
      },
      {
        id: 'pearl',
        label: 'Pearl',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #E8EAED 88%, white), #E8EAED)',
        accent: '#2F3A48',
        light: true,
      },
      {
        id: 'sand',
        label: 'Sand',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #E6DCCB 88%, white), #E6DCCB)',
        accent: '#8A5A2B',
        light: true,
      },
      {
        id: 'sage',
        label: 'Sage',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #D3DCCF 88%, white), #D3DCCF)',
        accent: '#3F6B4B',
        light: true,
      },
      {
        id: 'blush',
        label: 'Blush',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #F1DEDB 88%, white), #F1DEDB)',
        accent: '#A5485A',
        light: true,
      },
    ],
  },
  {
    title: 'Glass and wallpaper',
    finishes: [
      {
        id: 'liquid_glass',
        label: 'Liquid glass',
        swatch: 'linear-gradient(145deg, #9aa7b8, #4d5a6c 52%, #8593a6)',
      },
      {
        id: 'clear_glass',
        label: 'Clear glass',
        swatch: 'linear-gradient(145deg, #eef1f4, #a9b2bd 52%, #dde2e8)',
      },
      {
        id: 'textured_glass',
        label: 'Textured',
        swatch: 'linear-gradient(145deg, #7a7b86, #484852)',
      },
      {
        id: 'clear',
        label: 'Crystal',
        swatch: 'linear-gradient(145deg, #ffffff, #d5dae0)',
      },
      {
        id: 'acrylic',
        label: 'Acrylic',
        swatch: 'linear-gradient(160deg, color-mix(in oklab, #45454d 88%, white), #45454d)',
      },
      {
        id: 'aero',
        label: 'Aero',
        swatch: 'linear-gradient(160deg, #bfdbfe, #1e293b)',
        accent: '#60A5FA',
      },
      {
        id: 'sync',
        label: 'Match wallpaper',
        swatch: 'linear-gradient(135deg, #2f55c8, #f0a27e)',
      },
    ],
  },
];

export const FINISHES = FINISH_GROUPS.flatMap((g) => g.finishes);
export const FEATURED_FINISHES: IslandTheme[] = ['obsidian', 'liquid_glass', 'ocean', 'sand'];

/** Finishes that need Windows to blur what is behind the island. */
export const SEE_THROUGH = new Set<string>([
  'liquid_glass',
  'clear_glass',
  'textured_glass',
  'acrylic',
  'aero',
  'clear',
]);

/** Stored value that means "use the finish's own accent". */
export const DEFAULT_ACCENT = '#FFFFFF';

export const ACCENTS = [
  { hex: '#E3C16F', name: 'Gold' },
  { hex: '#F59E0B', name: 'Amber' },
  { hex: '#FB923C', name: 'Orange' },
  { hex: '#FB7A5C', name: 'Coral' },
  { hex: '#EF4444', name: 'Red' },
  { hex: '#F43F5E', name: 'Rose' },
  { hex: '#F472B6', name: 'Pink' },
  { hex: '#A78BFA', name: 'Violet' },
  { hex: '#818CF8', name: 'Indigo' },
  { hex: '#3B82F6', name: 'Blue' },
  { hex: '#7CC4FF', name: 'Sky' },
  { hex: '#22D3EE', name: 'Cyan' },
  { hex: '#14B8A6', name: 'Teal' },
  { hex: '#7EE0B8', name: 'Mint' },
  { hex: '#10B981', name: 'Green' },
  { hex: '#D2F345', name: 'Lime' },
];

/** Same rule as readable_accent in core-rs/src/island.rs. */
export function readable(hex: string, light: boolean): string {
  const rgb = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const lum = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
  let next = rgb;
  if (light && lum > 0.45) {
    next = rgb.map((c) => (c * 0.45) / lum);
  } else if (!light && lum < 0.4) {
    const t = (0.4 - lum) / (1 - lum);
    next = rgb.map((c) => c + (1 - c) * t);
  }
  return `rgb(${next.map((c) => Math.round(c * 255)).join(' ')})`;
}

/** The accent as the island really draws it. */
export function islandAccent(theme: string, accentHex = DEFAULT_ACCENT, wallpaper?: string): string {
  const finish = FINISHES.find((f) => f.id === theme);
  const own = finish?.accent ?? DEFAULT_ACCENT;
  const valid = /^#[0-9a-f]{6}$/i;
  let hex = accentHex.toUpperCase() === DEFAULT_ACCENT ? own : accentHex;
  if (theme === 'sync') hex = wallpaper ?? DEFAULT_ACCENT;
  return readable(valid.test(hex) ? hex : own, Boolean(finish?.light));
}
