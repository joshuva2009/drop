import type {
  IslandTheme,
  WidgetCardEdge,
  WidgetCardShape,
  WidgetV2Material,
  WidgetV2Size,
  WidgetsV2Snapshot,
} from '../types/drop';
import { FINISHES, FINISH_GROUPS, readable } from './islandFinishes';
import { solidHex } from './taskbarLooks';

export interface WidgetFinish {
  id: WidgetV2Material;
  label: string;
}

const solids = (group: string): WidgetFinish[] =>
  (FINISH_GROUPS.find((g) => g.title === group)?.finishes ?? [])
    .filter((f) => solidHex(f.id))
    .map((f) => ({ id: f.id, label: f.label }));

export const WIDGET_FINISH_GROUPS: { title: string; finishes: WidgetFinish[] }[] = [
  {
    title: 'Glass and bare',
    finishes: [
      { id: 'liquid_glass', label: 'Liquid glass' },
      { id: 'clear_glass', label: 'Clear glass' },
      { id: 'textured_glass', label: 'Textured' },
      { id: 'outline', label: 'Line only' },
      { id: 'frameless', label: 'No card' },
    ],
  },
  { title: 'Dark', finishes: solids('Dark') },
  { title: 'Warm', finishes: solids('Warm') },
  { title: 'Light', finishes: solids('Light') },
];

export const WIDGET_FINISHES = WIDGET_FINISH_GROUPS.flatMap((g) => g.finishes);
export const FEATURED_WIDGET_FINISHES: WidgetV2Material[] = ['liquid_glass', 'sand', 'outline'];

/** Everything a widget face needs to draw itself. */
export interface WidgetLook {
  card: string | null;
  edge: string;
  light: boolean;
  bare: boolean;
  fg: string;
  muted: string;
  faint: string;
  /** Text on top of a filled fg shape. */
  inverse: string;
  accent: string;
}

/** What "Match the island" comes out as. Same rules as WidgetMaterial::parse in the engine. */
function normalize(material: string): string {
  if (material === 'acrylic' || material === 'glass') return 'liquid_glass';
  if (material === 'clear' || material === 'aero') return 'clear_glass';
  return ['liquid_glass', 'clear_glass', 'textured_glass', 'frameless', 'outline'].includes(
    material,
  ) || solidHex(material)
    ? material
    : 'obsidian';
}

export function resolveMaterial(
  own: WidgetV2Material,
  snapshot: Pick<WidgetsV2Snapshot, 'sync_material_with_island' | 'global_material'>,
  islandTheme: IslandTheme,
): string {
  if (own !== 'inherit') return normalize(own);
  return normalize(snapshot.sync_material_with_island ? islandTheme : snapshot.global_material);
}

const GRAIN =
  "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='96' height='96'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/%3E%3CfeColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .16 0'/%3E%3C/filter%3E%3Crect width='96' height='96' filter='url(%23n)'/%3E%3C/svg%3E\")";

const CARDS: Record<string, string | null> = {
  liquid_glass:
    'linear-gradient(135deg, rgb(255 255 255 / 0.08), transparent 48%, rgb(180 210 255 / 0.04)), linear-gradient(135deg, rgb(24 24 29 / 0.64), rgb(16 17 22 / 0.69) 55%, rgb(12 13 18 / 0.74))',
  clear_glass:
    'linear-gradient(rgb(255 255 255 / 0.11) 0 0), linear-gradient(rgb(10 10 14 / 0.36) 0 0)',
  textured_glass: `${GRAIN}, linear-gradient(rgb(20 20 24 / 0.7) 0 0)`,
  obsidian: 'linear-gradient(180deg, rgb(16 16 20 / 0.94), rgb(9 9 12 / 0.95))',
  frameless: null,
  outline: null,
};

export function widgetLook(material: string, accent: string, wallpaper = '#FFFFFF'): WidgetLook {
  const finish = FINISHES.find((f) => f.id === material);
  const light = Boolean(finish?.light);
  const hex = solidHex(material);
  const base = /^#[0-9a-f]{6}$/i.test(accent) ? accent : wallpaper;
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(base.slice(i, i + 2), 16));
  const gray = Math.max(r, g, b) - Math.min(r, g, b) < 36;
  const bare = material === 'frameless' || material === 'outline';
  return {
    card:
      material in CARDS
        ? CARDS[material]
        : `linear-gradient(180deg, color-mix(in srgb, ${hex} 94%, white), ${hex})`,
    edge:
      material === 'outline'
        ? 'rgb(255 255 255 / 0.62)'
        : light
          ? 'rgb(0 0 0 / 0.11)'
          : 'rgb(255 255 255 / 0.17)',
    light,
    bare,
    fg: light ? '#17181B' : '#F4F4F5',
    muted: light ? 'rgb(23 24 27 / 0.62)' : bare ? 'rgb(255 255 255 / 0.78)' : '#A0A0A8',
    faint: light ? 'rgb(23 24 27 / 0.12)' : 'rgb(255 255 255 / 0.15)',
    inverse: light ? '#FFFFFF' : '#0A0A0C',
    // Gray accents simply follow the text on light cards, as `tone` does in the engine.
    accent: light && gray ? '#17181B' : readable(base, light),
  };
}

export const CARD_SHAPES: { id: WidgetCardShape; label: string }[] = [
  { id: 'sharp', label: 'Sharp' },
  { id: 'soft', label: 'Soft' },
  { id: 'round', label: 'Round' },
  { id: 'extra', label: 'Extra round' },
];

export const CARD_EDGES: { id: WidgetCardEdge; label: string }[] = [
  { id: 'fine', label: 'Hairline' },
  { id: 'none', label: 'None' },
  { id: 'accent', label: 'Accent' },
  { id: 'double', label: 'Double' },
];

/** Same numbers as card_radius in core-rs/src/widgets/types.rs. */
export function cardRadius(shape: WidgetCardShape | undefined, size: WidgetV2Size): number {
  if (shape === 'sharp') return 4;
  if (shape === 'soft') return 14;
  if (shape === 'extra') return 48;
  return size === 'large' || size === 'hero' ? 28 : 24;
}

export const WIDGET_DIMS: Record<Exclude<WidgetV2Size, 'custom'>, [number, number]> = {
  small: [164, 164],
  medium: [344, 164],
  large: [344, 344],
  wide: [524, 136],
  hero: [480, 210],
};

export const CLOCK_STYLES = [
  { id: 'mond_stencil', label: 'Stencil' },
  { id: 'milk_editorial', label: 'Editorial' },
  { id: 'anime_glow', label: 'Glow' },
  { id: 'nothing_dots', label: 'Dots' },
  { id: 'vogue_serif', label: 'Serif' },
  { id: 'tokyo_vertical', label: 'Tokyo' },
  { id: 'words', label: 'In words' },
  { id: 'stacked', label: 'Stacked' },
  { id: 'orbit', label: 'Orbit' },
  { id: 'hairline', label: 'Hairline' },
] as const;

export const VISUALIZER_STYLES = [
  { id: 'bars', label: 'Bars' },
  { id: 'wave', label: 'Wave' },
  { id: 'ribbon', label: 'Ribbon' },
  { id: 'dots', label: 'Dots' },
] as const;

const HOURS = [
  'twelve',
  'one',
  'two',
  'three',
  'four',
  'five',
  'six',
  'seven',
  'eight',
  'nine',
  'ten',
  'eleven',
];
const PAST = [
  '',
  'five past',
  'ten past',
  'quarter past',
  'twenty past',
  'twenty-five past',
  'half past',
  'twenty-five to',
  'twenty to',
  'quarter to',
  'ten to',
  'five to',
];

/** The time to the nearest five minutes, on two lines. Mirrors time_in_words in the engine. */
export function timeInWords(hour: number, minute: number): [string, string] {
  const slot = Math.floor((minute + 2) / 5);
  const next = slot > 6 ? 1 : 0;
  const name = HOURS[(hour + next) % 12];
  return slot % 12 === 0 ? [name, 'o’clock'] : [PAST[slot], name];
}
