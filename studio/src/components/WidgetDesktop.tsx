import React, { useEffect, useRef, useState } from 'react';
import { resolveMaterial, widgetLook } from '../lib/widgetLooks';
import { useDropStore } from '../store/useDropStore';
import type { WidgetInstanceInfo, WidgetV2Material } from '../types/drop';
import { DesktopPicture } from './LivePreviewStage';
import { WidgetCard } from './WidgetCard';

export type DeskWidget = Pick<
  WidgetInstanceInfo,
  'instance_id' | 'kind' | 'size' | 'x' | 'y' | 'width' | 'height' | 'material' | 'settings'
> &
  Partial<Pick<WidgetInstanceInfo, 'opacity' | 'accent' | 'visible' | 'locked'>>;

/** The current look for a widget, after "everyone" settings and its own. */
export function useWidgetLook() {
  const widgetsV2 = useDropStore((s) => s.widgetsV2);
  const theme = useDropStore((s) => s.island.theme);
  const wallpaper = useDropStore(
    (s) => s.packs.find((p) => p.slug === s.activePackSlug)?.accent_hex,
  );
  return (material: WidgetV2Material, accent = 'auto') =>
    widgetLook(
      resolveMaterial(material, widgetsV2, theme),
      accent === 'auto' ? (widgetsV2.global_accent ?? 'auto') : accent,
      wallpaper,
    );
}

/** The desktop in miniature. With `onMove` the widgets can be dragged around. */
export const WidgetDesktop: React.FC<{
  widgets: DeskWidget[];
  desk: [number, number];
  selectedId?: string | null;
  onSelect?: (id: string) => void;
  onMove?: (id: string, x: number, y: number) => void;
  names?: Record<string, string>;
  /** A plain backdrop instead of the wallpaper. */
  ground?: string;
}> = ({ widgets, desk, selectedId, onSelect, onMove, names = {}, ground }) => {
  const box = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(0);
  const [drag, setDrag] = useState<{ id: string; x: number; y: number } | null>(null);
  const grab = useRef({ px: 0, py: 0, x: 0, y: 0, moved: false });
  const shape = useDropStore((s) => s.widgetsV2.card_shape);
  const edge = useDropStore((s) => s.widgetsV2.card_edge);
  const lockAll = useDropStore((s) => s.widgetsV2.lock_all);
  const lookFor = useWidgetLook();
  const now = new Date();
  const [deskW, deskH] = desk;

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const watch = new ResizeObserver(() => setScale(el.clientWidth / deskW));
    watch.observe(el);
    return () => watch.disconnect();
  }, [deskW]);

  const clamp = (w: DeskWidget, x: number, y: number): [number, number] => [
    Math.round(Math.max(0, Math.min(deskW - w.width, x))),
    Math.round(Math.max(0, Math.min(deskH - w.height, y))),
  ];

  return (
    <div
      ref={box}
      className="relative w-full overflow-hidden bg-wash"
      style={{ aspectRatio: `${deskW} / ${deskH}` }}
    >
      {ground ? (
        <span className="absolute inset-0" style={{ background: ground }} />
      ) : (
        <DesktopPicture className="absolute inset-0 h-full w-full" />
      )}
      {scale > 0 &&
        widgets.map((w) => {
          const at = drag?.id === w.instance_id ? drag : w;
          const selected = selectedId === w.instance_id;
          const movable = Boolean(onMove) && !w.locked && !lockAll;
          const card = (
            <WidgetCard
              kind={w.kind}
              size={w.size}
              look={lookFor(w.material, w.accent)}
              shape={shape}
              edge={edge}
              settings={w.settings}
              opacity={w.opacity}
              width={w.width}
              height={w.height}
              scale={scale}
              now={now}
            />
          );
          const place: React.CSSProperties = {
            left: at.x * scale,
            top: at.y * scale,
            opacity: w.visible === false ? 0.3 : 1,
          };
          if (!onSelect) {
            return (
              <div key={w.instance_id} className="absolute" style={place}>
                {card}
              </div>
            );
          }
          return (
            <button
              key={w.instance_id}
              type="button"
              aria-pressed={selected}
              aria-label={names[w.kind] ?? w.kind}
              title={names[w.kind]}
              className={`absolute touch-none ${movable ? 'cursor-grab active:cursor-grabbing' : ''} ${
                selected
                  ? 'outline-2 outline-offset-2 outline-white'
                  : 'hover:outline-1 hover:outline-offset-2 hover:outline-white/70'
              }`}
              style={place}
              onClick={() => onSelect(w.instance_id)}
              onPointerDown={(e) => {
                if (!movable) return;
                e.currentTarget.setPointerCapture(e.pointerId);
                grab.current = { px: e.clientX, py: e.clientY, x: w.x, y: w.y, moved: false };
              }}
              onPointerMove={(e) => {
                if (!movable || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
                const g = grab.current;
                const dx = e.clientX - g.px;
                const dy = e.clientY - g.py;
                if (!g.moved && Math.hypot(dx, dy) < 4) return;
                g.moved = true;
                const [x, y] = clamp(w, g.x + dx / scale, g.y + dy / scale);
                setDrag({ id: w.instance_id, x, y });
              }}
              onPointerUp={() => {
                if (drag?.id === w.instance_id) onMove?.(w.instance_id, drag.x, drag.y);
                setDrag(null);
              }}
              onPointerCancel={() => setDrag(null)}
              onKeyDown={(e) => {
                const step: Record<string, [number, number]> = {
                  ArrowLeft: [-16, 0],
                  ArrowRight: [16, 0],
                  ArrowUp: [0, -16],
                  ArrowDown: [0, 16],
                };
                const by = step[e.key];
                if (!by || !movable) return;
                e.preventDefault();
                onMove?.(w.instance_id, ...clamp(w, w.x + by[0], w.y + by[1]));
              }}
            >
              {card}
            </button>
          );
        })}
    </div>
  );
};
