import type {
  IslandStyle,
  IslandTheme,
  MonoSurface,
  PlayShape,
  WidgetSkin,
} from '../types/drop';

export interface ShareWidgetEntry {
  id: string;
  x: number;
  y: number;
  scale: number;
  opacity: number;
}

export interface DropShareV1 {
  v: 1;
  skin: WidgetSkin;
  surface: MonoSurface;
  palette: string;
  shape: PlayShape;
  clock24h: boolean;
  widgets: ShareWidgetEntry[];
  island: {
    style: IslandStyle;
    theme: IslandTheme;
  };
  taskbar: {
    layout: 'floating' | 'edge';
    position: 'bottom' | 'left' | 'right';
    widgets: string[];
  };
}

const SHARE_PREFIX = 'DROP-V1:';
const VALID_SKINS: ReadonlySet<string> = new Set(['mono', 'play']);
const VALID_SURFACES: ReadonlySet<string> = new Set(['obsidian', 'smoke', 'paper']);
const VALID_SHAPES: ReadonlySet<string> = new Set(['pill', 'scallop', 'soft']);
const VALID_ISLAND_STYLES: ReadonlySet<string> = new Set(['notch', 'pill', 'line']);
const VALID_ISLAND_THEMES: ReadonlySet<string> = new Set([
  'obsidian',
  'graphite',
  'glass',
  'paper',
  'play',
  'sync',
]);
const VALID_TASKBAR_LAYOUTS: ReadonlySet<string> = new Set(['floating', 'edge']);
const VALID_TASKBAR_POSITIONS: ReadonlySet<string> = new Set(['bottom', 'left', 'right']);
const VALID_TASKBAR_WIDGETS: ReadonlySet<string> = new Set([
  'clock',
  'vitals',
  'media',
  'battery',
  'weather',
]);

function toBase64Url(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(b64u: string): string {
  const norm = b64u.replace(/-/g, '+').replace(/_/g, '/');
  const pad = norm.length % 4 === 0 ? '' : '='.repeat(4 - (norm.length % 4));
  const binary = atob(norm + pad);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
}

export function encodeShareCode(payload: DropShareV1): string {
  const compact: DropShareV1 = {
    v: 1,
    skin: payload.skin,
    surface: payload.surface,
    palette: payload.palette.trim() || 'acid-lime',
    shape: payload.shape,
    clock24h: Boolean(payload.clock24h),
    widgets: payload.widgets.map((w) => ({
      id: w.id.trim(),
      x: Math.round(w.x),
      y: Math.round(w.y),
      scale: Number(Math.min(1.5, Math.max(0.75, w.scale)).toFixed(2)),
      opacity: Number(Math.min(1, Math.max(0.1, w.opacity)).toFixed(2)),
    })),
    island: {
      style: payload.island.style,
      theme: payload.island.theme,
    },
    taskbar: {
      layout: payload.taskbar.layout,
      position: payload.taskbar.position,
      widgets: payload.taskbar.widgets
        .filter((w) => VALID_TASKBAR_WIDGETS.has(w))
        .slice(0, 3),
    },
  };
  return `${SHARE_PREFIX}${toBase64Url(JSON.stringify(compact))}`;
}

export function decodeShareCode(raw: string): DropShareV1 {
  const trimmed = raw.trim();
  if (!trimmed.startsWith(SHARE_PREFIX)) {
    throw new Error('Share code must start with DROP-V1:');
  }
  const encoded = trimmed.slice(SHARE_PREFIX.length).trim();
  if (!encoded || !/^[A-Za-z0-9\-_]+$/.test(encoded)) {
    throw new Error('Malformed DROP-V1 payload');
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(fromBase64Url(encoded));
  } catch {
    throw new Error('Corrupted or unreadable DROP-V1 share code');
  }

  if (!parsed || typeof parsed !== 'object') {
    throw new Error('Invalid share code structure');
  }

  const obj = parsed as Record<string, unknown>;
  if (obj.v !== 1) {
    throw new Error('Unsupported share code version');
  }
  if (typeof obj.skin !== 'string' || !VALID_SKINS.has(obj.skin)) {
    throw new Error('Invalid widget skin in share code');
  }
  if (typeof obj.surface !== 'string' || !VALID_SURFACES.has(obj.surface)) {
    throw new Error('Invalid Mono surface in share code');
  }
  if (typeof obj.shape !== 'string' || !VALID_SHAPES.has(obj.shape)) {
    throw new Error('Invalid Play shape in share code');
  }
  if (typeof obj.palette !== 'string' || !obj.palette.trim()) {
    throw new Error('Invalid Play palette in share code');
  }
  if (!Array.isArray(obj.widgets)) {
    throw new Error('Share code is missing widgets array');
  }

  const widgets: ShareWidgetEntry[] = obj.widgets.map((item) => {
    if (!item || typeof item !== 'object') {
      throw new Error('Invalid widget entry in share code');
    }
    const w = item as Record<string, unknown>;
    if (
      typeof w.id !== 'string' ||
      !/^[a-z0-9\-_]+$/i.test(w.id.trim()) ||
      typeof w.x !== 'number' ||
      typeof w.y !== 'number' ||
      typeof w.scale !== 'number' ||
      typeof w.opacity !== 'number' ||
      !Number.isFinite(w.x) ||
      !Number.isFinite(w.y) ||
      !Number.isFinite(w.scale) ||
      !Number.isFinite(w.opacity)
    ) {
      throw new Error('Invalid widget coordinates or scale in share code');
    }
    return {
      id: w.id.trim(),
      x: Math.round(w.x),
      y: Math.round(w.y),
      scale: Number(Math.min(1.5, Math.max(0.75, w.scale)).toFixed(2)),
      opacity: Number(Math.min(1, Math.max(0.1, w.opacity)).toFixed(2)),
    };
  });

  const islandRaw = (obj.island ?? {}) as Record<string, unknown>;
  if (
    typeof islandRaw.style !== 'string' ||
    !VALID_ISLAND_STYLES.has(islandRaw.style) ||
    typeof islandRaw.theme !== 'string' ||
    !VALID_ISLAND_THEMES.has(islandRaw.theme)
  ) {
    throw new Error('Invalid Island configuration in share code');
  }

  const taskbarRaw = (obj.taskbar ?? {}) as Record<string, unknown>;
  if (
    typeof taskbarRaw.layout !== 'string' ||
    !VALID_TASKBAR_LAYOUTS.has(taskbarRaw.layout) ||
    typeof taskbarRaw.position !== 'string' ||
    !VALID_TASKBAR_POSITIONS.has(taskbarRaw.position) ||
    !Array.isArray(taskbarRaw.widgets)
  ) {
    throw new Error('Invalid Taskbar configuration in share code');
  }

  const taskbarWidgets = taskbarRaw.widgets
    .filter((w): w is string => typeof w === 'string' && VALID_TASKBAR_WIDGETS.has(w))
    .slice(0, 3);

  return {
    v: 1,
    skin: obj.skin as WidgetSkin,
    surface: obj.surface as MonoSurface,
    palette: obj.palette.trim(),
    shape: obj.shape as PlayShape,
    clock24h: typeof obj.clock24h === 'boolean' ? obj.clock24h : true,
    widgets,
    island: {
      style: islandRaw.style as IslandStyle,
      theme: islandRaw.theme as IslandTheme,
    },
    taskbar: {
      layout: taskbarRaw.layout as 'floating' | 'edge',
      position: taskbarRaw.position as 'bottom' | 'left' | 'right',
      widgets: taskbarWidgets,
    },
  };
}
