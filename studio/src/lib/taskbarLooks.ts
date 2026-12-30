import type { TbGradientMode, TbStateRule, TranslucentTbConfig } from '../types/drop';
import { FINISH_GROUPS } from './islandFinishes';

/** A look is one tint for the whole bar, optionally blended into a second color. */
export interface TaskbarLook {
  id: string;
  label: string;
  rule: Omit<TbStateRule, 'enabled'>;
  gradient_mode: TbGradientMode;
  gradient_hex: string;
  light?: boolean;
}

const tint = (
  id: string,
  label: string,
  mode: TbStateRule['mode'],
  color_hex: string,
  alpha: number,
  show_line = false,
): TaskbarLook => ({
  id,
  label,
  rule: { mode, color_hex, alpha, show_line },
  gradient_mode: 'none',
  gradient_hex: '',
});

const blend = (id: string, label: string, from: string, to: string, light = false): TaskbarLook => ({
  id,
  label,
  rule: { mode: 'opaque', color_hex: from, alpha: 245, show_line: false },
  gradient_mode: 'across',
  gradient_hex: to,
  light,
});

/** Same solid colors as the island, see core-rs/src/finishes.rs and resolve_colors in island.rs. */
const SOLID_HEX: Record<string, string> = {
  obsidian: '#0A0A0D',
  graphite: '#1B1B20',
  titanium: '#242427',
  slate: '#1E252E',
  midnight: '#0B1220',
  ocean: '#08212A',
  forest: '#0B1914',
  olive: '#1D2013',
  espresso: '#211712',
  peach: '#2B1F18',
  sunset: '#231215',
  wine: '#2C0F18',
  rose: '#2B1822',
  sakura: '#2E1E28',
  plum: '#1E152B',
  paper: '#F3F2EC',
  pearl: '#E8EAED',
  sand: '#E6DCCB',
  sage: '#D3DCCF',
  blush: '#F1DEDB',
};

export const solidHex = (id: string): string | undefined => SOLID_HEX[id];

const solids = (group: string): TaskbarLook[] =>
  (FINISH_GROUPS.find((g) => g.title === group)?.finishes ?? []).flatMap((f) => {
    const hex = SOLID_HEX[f.id];
    return hex ? [{ ...tint(f.id, f.label, 'opaque', hex, 245), light: f.light }] : [];
  });

export const TASKBAR_LOOK_GROUPS: { title: string; looks: TaskbarLook[] }[] = [
  {
    title: 'See-through',
    looks: [
      tint('clear', 'Clear', 'clear', '#000000', 0),
      {
        id: 'fade',
        label: 'Fade',
        rule: { mode: 'opaque', color_hex: '#08080B', alpha: 225, show_line: false },
        gradient_mode: 'fade',
        gradient_hex: '',
      },
      tint('blur', 'Frost', 'blur', '#14161D', 96),
      tint('liquid_glass', 'Liquid glass', 'acrylic', '#2A2E38', 110, true),
      tint('acrylic', 'Acrylic', 'acrylic', '#121216', 155),
      tint('aero', 'Aero', 'acrylic', '#386898', 135, true),
      tint('blush_glass', 'Rose glass', 'acrylic', '#7A3B52', 130),
      tint('moss_glass', 'Moss glass', 'acrylic', '#3D5A45', 130),
    ],
  },
  {
    title: 'Blends',
    looks: [
      blend('dusk', 'Dusk', '#1D1A3F', '#8E3F62'),
      blend('aurora', 'Aurora', '#0A3A3A', '#3D2A70'),
      blend('ember', 'Ember', '#2E1018', '#A24A22'),
      blend('lagoon', 'Lagoon', '#0B2340', '#15706F'),
      blend('orchid', 'Orchid', '#2A1440', '#B0447F'),
      blend('brass', 'Brass', '#1C1712', '#8A6A2C'),
      blend('sherbet', 'Sherbet', '#F6D9C8', '#DFD0EE', true),
      blend('mist', 'Mist', '#DDE8EE', '#E9E2D4', true),
    ],
  },
  { title: 'Dark', looks: solids('Dark') },
  { title: 'Warm', looks: solids('Warm') },
  { title: 'Light', looks: solids('Light') },
];

export const TASKBAR_LOOKS = TASKBAR_LOOK_GROUPS.flatMap((g) => g.looks);
export const FEATURED_LOOKS = ['clear', 'fade', 'liquid_glass', 'dusk'];

export const DEFAULT_NATIVE_TB: TranslucentTbConfig = {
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
  pill_border2_hex: '',
  pill_border_px: 1,
  gradient_mode: 'none',
  gradient_hex: '',
  desktop: { enabled: true, mode: 'clear', color_hex: '#0A0A0E', alpha: 0, show_line: false },
  visible_window: { enabled: true, mode: 'blur', color_hex: '#0D0D12', alpha: 90, show_line: false },
  maximized_window: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 165, show_line: true },
  start_opened: { enabled: true, mode: 'acrylic', color_hex: '#0A0A0E', alpha: 185, show_line: true },
  battery_saver: { enabled: false, mode: 'opaque', color_hex: '#09090B', alpha: 235, show_line: true },
  ignored_apps: [],
};

/** The same look on the desktop, over windows and with Start open. */
export function lookPatch(look: TaskbarLook, ntb: TranslucentTbConfig): Partial<TranslucentTbConfig> {
  const on = (rule: TbStateRule): TbStateRule => ({ ...look.rule, enabled: rule.enabled });
  return {
    enabled: true,
    gradient_mode: look.gradient_mode,
    gradient_hex: look.gradient_hex,
    desktop: { ...look.rule, enabled: true },
    visible_window: on(ntb.visible_window),
    maximized_window: on(ntb.maximized_window),
    start_opened: on(ntb.start_opened),
  };
}

export function currentLook(ntb: TranslucentTbConfig): TaskbarLook | undefined {
  if (!ntb.enabled) return undefined;
  const { mode, color_hex, alpha } = ntb.desktop;
  return TASKBAR_LOOKS.find(
    (l) =>
      l.rule.mode === mode &&
      l.gradient_mode === (ntb.gradient_mode ?? 'none') &&
      l.gradient_hex.toUpperCase() === (ntb.gradient_hex ?? '').toUpperCase() &&
      l.rule.alpha === alpha &&
      (mode === 'clear' || l.rule.color_hex.toUpperCase() === color_hex.toUpperCase()),
  );
}

const rgba = (hex: string, alpha: number) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return `rgb(${r} ${g} ${b} / ${alpha.toFixed(3)})`;
};

/** CSS for one tint, matching how the engine and its taskbar helper paint it. */
export function barFill(
  rule: Pick<TbStateRule, 'mode' | 'color_hex' | 'alpha'>,
  gradientMode: TbGradientMode = 'none',
  gradientHex = '',
): React.CSSProperties {
  const hex = /^#[0-9a-f]{6}$/i.test(rule.color_hex) ? rule.color_hex : '#0A0A0E';
  if (rule.mode === 'normal') {
    return { background: 'rgb(28 28 32 / 0.88)', backdropFilter: 'blur(20px)' };
  }
  if (rule.mode === 'clear') return { background: rgba(hex, rule.alpha / 255) };
  if (rule.mode === 'opaque') {
    const alpha = Math.max(180, rule.alpha) / 255;
    if (gradientMode === 'fade') {
      return { background: `linear-gradient(to top, ${rgba(hex, alpha)}, ${rgba(hex, 0)})` };
    }
    if (gradientMode === 'across' && gradientHex) {
      return {
        background: `linear-gradient(to right, ${rgba(hex, alpha)}, ${rgba(gradientHex, alpha)})`,
      };
    }
    return { background: rgba(hex, alpha) };
  }
  return {
    background: rgba(hex, rule.alpha / 255),
    backdropFilter: rule.mode === 'blur' ? 'blur(14px)' : 'blur(24px) saturate(160%)',
  };
}

export type TaskbarShapeId = 'edge' | 'bar' | 'capsule' | 'dock' | 'round_dock' | 'shelf';

export interface TaskbarShape {
  id: TaskbarShapeId;
  label: string;
  config: Pick<
    TranslucentTbConfig,
    'rounded_enabled' | 'rounded_mode' | 'corner_radius' | 'margin_x' | 'margin_top' | 'margin_bottom'
  >;
}

const shape = (
  id: TaskbarShapeId,
  label: string,
  rounded_mode: 'full' | 'dock',
  corner_radius: number,
  margin_x: number,
  margin_top: number,
  margin_bottom: number,
): TaskbarShape => ({
  id,
  label,
  config: { rounded_enabled: true, rounded_mode, corner_radius, margin_x, margin_top, margin_bottom },
});

export const TASKBAR_SHAPES: TaskbarShape[] = [
  { id: 'edge', label: 'Edge to edge', config: { rounded_enabled: false } },
  shape('bar', 'Floating bar', 'full', 12, 8, 2, 4),
  shape('capsule', 'Capsule', 'full', 24, 24, 2, 6),
  shape('dock', 'Dock', 'dock', 12, 10, 2, 5),
  shape('round_dock', 'Round dock', 'dock', 24, 16, 2, 6),
  shape('shelf', 'Shelf', 'dock', 6, 14, 4, 0),
];

export function currentShape(ntb: TranslucentTbConfig): TaskbarShapeId | null {
  if (!ntb.rounded_enabled) return 'edge';
  const match = TASKBAR_SHAPES.find(
    (s) =>
      s.id !== 'edge' &&
      (Object.keys(s.config) as (keyof TaskbarShape['config'])[]).every(
        (k) => s.config[k] === ntb[k],
      ),
  );
  return match?.id ?? null;
}

export type OutlineId = 'none' | 'hairline' | 'ring' | 'duo';

export function currentOutline(ntb: TranslucentTbConfig): OutlineId {
  if (!(ntb.show_pill_border ?? true)) return 'none';
  if (ntb.pill_border2_hex) return 'duo';
  return (ntb.pill_border_px ?? 1) > 1 ? 'ring' : 'hairline';
}

/** Turns the color around the wheel, for the far end of a two-color outline. */
export function shiftHue(hex: string, degrees: number): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (d < 0.02) return '#7CC4FF';
  const l = (max + min) / 2;
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  const hue = (h * 60 + degrees + 720) % 360;
  const a = s * Math.min(l, 1 - l);
  const channel = (n: number) => {
    const k = (n + hue / 30) % 12;
    const c = l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(c * 255).toString(16).padStart(2, '0');
  };
  return `#${channel(0)}${channel(8)}${channel(4)}`.toUpperCase();
}

export function outlinePatch(id: OutlineId, hex: string): Partial<TranslucentTbConfig> {
  if (id === 'none') return { show_pill_border: false };
  if (id === 'hairline') {
    return {
      show_pill_border: true,
      pill_border_hex: '#FFFFFF',
      pill_border_alpha: 38,
      pill_border2_hex: '',
      pill_border_px: 1,
    };
  }
  return {
    show_pill_border: true,
    pill_border_hex: hex,
    pill_border_alpha: 235,
    pill_border2_hex: id === 'duo' ? shiftHue(hex, 70) : '',
    pill_border_px: 2,
  };
}

/** The outline as a mask-friendly background, or null when there is none. */
export function outlineFill(ntb: TranslucentTbConfig, wallpaper?: string): string | null {
  if (currentOutline(ntb) === 'none') return null;
  const alpha = (ntb.pill_border_alpha ?? 38) / 255;
  const first = ntb.sync_pack_tint && wallpaper ? wallpaper : (ntb.pill_border_hex ?? '#FFFFFF');
  return ntb.pill_border2_hex
    ? `linear-gradient(to right, ${rgba(first, alpha)}, ${rgba(ntb.pill_border2_hex, alpha)})`
    : rgba(first, alpha);
}
