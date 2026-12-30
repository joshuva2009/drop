import type {
  WidgetCatalogItem,
  WidgetInstanceInfo,
  WidgetV2Size,
  WidgetsV2Snapshot,
} from '../types/drop';
import { WIDGET_LAYOUTS } from './widgetLayouts';
import { WIDGET_DIMS } from './widgetLooks';

/** Stands in for the engine when Studio runs in a browser, so widgets can still be tried out. */

const DESK: [number, number] = [1920, 1032];

const dims = (size: WidgetV2Size): [number, number] =>
  size === 'custom' ? [280, 124] : WIDGET_DIMS[size];

function freeSpot(taken: WidgetInstanceInfo[], w: number, h: number): [number, number] {
  for (let x = DESK[0] - 24 - w; x >= 24; x -= 60) {
    for (let y = 56; y + h <= DESK[1] - 24; y += 60) {
      const clash = taken.some(
        (t) =>
          x < t.x + t.width + 16 && t.x < x + w + 16 && y < t.y + t.height + 16 && t.y < y + h + 16,
      );
      if (!clash) return [x, y];
    }
  }
  return [24, 56];
}

const instance = (
  part: Pick<WidgetInstanceInfo, 'instance_id' | 'kind' | 'size' | 'x' | 'y' | 'width' | 'height'> &
    Partial<WidgetInstanceInfo>,
): WidgetInstanceInfo => ({
  monitor_id: 'primary',
  material: 'inherit',
  opacity: 1,
  accent: 'auto',
  locked: false,
  visible: true,
  z_order: 0,
  scale: 1,
  occluded: false,
  settings: {},
  ...part,
});

export function simAdd(
  snapshot: WidgetsV2Snapshot,
  item: WidgetCatalogItem,
  size: WidgetV2Size = item.default_size,
): { snapshot: WidgetsV2Snapshot; id: string } {
  const [width, height] = dims(size);
  const [x, y] = freeSpot(snapshot.instances, width, height);
  let n = 1;
  while (snapshot.instances.some((i) => i.instance_id === `${item.kind}-${n}`)) n += 1;
  const id = `${item.kind}-${n}`;
  const added = instance({
    instance_id: id,
    kind: item.kind,
    size,
    x,
    y,
    width,
    height,
    material: item.default_material,
    settings: { ...item.default_settings },
  });
  return { snapshot: { ...snapshot, instances: [...snapshot.instances, added] }, id };
}

export function simUpdate(
  snapshot: WidgetsV2Snapshot,
  id: string,
  patch: Partial<WidgetInstanceInfo>,
): WidgetsV2Snapshot {
  return {
    ...snapshot,
    instances: snapshot.instances.map((i) => {
      if (i.instance_id !== id) return i;
      const next = { ...i, ...patch, settings: { ...i.settings, ...patch.settings } };
      const [w, h] = dims(next.size);
      return {
        ...next,
        width: Math.round(w * next.scale),
        height: Math.round(h * next.scale),
      };
    }),
  };
}

export function simLayout(snapshot: WidgetsV2Snapshot, presetId: string): WidgetsV2Snapshot {
  const layout = WIDGET_LAYOUTS.find((l) => l.id === presetId);
  return { ...snapshot, instances: (layout?.build(...DESK) ?? []).map((i) => instance(i)) };
}
