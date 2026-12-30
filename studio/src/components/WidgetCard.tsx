import React from 'react';
import { cardRadius, type WidgetLook } from '../lib/widgetLooks';
import type { WidgetCardEdge, WidgetCardShape, WidgetV2Size } from '../types/drop';
import { WidgetFace } from './WidgetFace';

/** One widget with its card. Mirrors paint_widget_surface in core-rs/src/widgets/surface.rs. */
export const WidgetCard: React.FC<{
  kind: string;
  size: WidgetV2Size;
  look: WidgetLook;
  shape?: WidgetCardShape;
  edge?: WidgetCardEdge;
  settings?: Record<string, unknown>;
  opacity?: number;
  width: number;
  height: number;
  scale: number;
  now: Date;
  moving?: boolean;
}> = ({
  kind,
  size,
  look,
  shape,
  edge = 'fine',
  settings,
  opacity = 1,
  width,
  height,
  scale,
  now,
  moving,
}) => {
  const radius = Math.min(cardRadius(shape, size), height / 2) * scale;
  const lineOnly = look.bare && look.edge.includes('0.62');
  const framed = lineOnly || (!look.bare && edge !== 'none');
  const color = edge === 'accent' ? look.accent : look.edge;
  const inset = Math.max(2, 6 * scale);
  return (
    <div className="relative" style={{ width: width * scale, height: height * scale }}>
      <span
        className="absolute inset-0"
        style={{
          borderRadius: radius,
          background: look.card ?? undefined,
          opacity,
          border: framed
            ? `${edge === 'accent' ? Math.max(1, 1.75 * scale) : Math.min(1, scale * 2)}px solid ${color}`
            : undefined,
          boxShadow: look.bare ? undefined : `0 ${4 * scale}px ${12 * scale}px rgb(0 0 0 / 0.22)`,
        }}
      />
      {framed && edge === 'double' && (
        <span
          className="absolute"
          style={{
            inset,
            borderRadius: Math.max(0, radius - inset),
            border: `${Math.min(1, scale * 2)}px solid ${color}`,
          }}
        />
      )}
      <div className="absolute inset-0">
        <WidgetFace kind={kind} look={look} settings={settings} now={now} moving={moving} />
      </div>
    </div>
  );
};
