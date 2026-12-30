import React from 'react';
import type { WidgetFinish } from '../lib/widgetLooks';
import { useWidgetLook } from './WidgetDesktop';

/** A corner of the wallpaper with a tiny card on it. */
export const FinishSample: React.FC<{ material: WidgetFinish['id'] | 'inherit' }> = ({
  material,
}) => {
  const look = useWidgetLook()(material);
  return (
    <>
      <span
        className="absolute inset-0"
        style={{ background: 'linear-gradient(120deg, #7d93ab, #c9b6a4 55%, #8a9a86)' }}
      />
      <span
        className="relative flex h-[48px] w-[74%] flex-col justify-center gap-1.5 rounded-[9px] px-2.5"
        style={{
          background: look.card ?? undefined,
          border: material === 'frameless' ? undefined : `1px solid ${look.edge}`,
        }}
      >
        <span className="text-[15px] leading-none font-semibold" style={{ color: look.fg }}>
          9:41
        </span>
        <span className="h-[3px] w-3/4 rounded-full" style={{ background: look.muted }} />
      </span>
    </>
  );
};
