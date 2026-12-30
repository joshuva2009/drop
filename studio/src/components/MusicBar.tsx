import React, { useEffect, useRef, useState } from 'react';
import type { IslandScrubberStyle } from '../types/drop';

const H = 24;
const MID = H / 2;

/** A steadily moving angle, still while inactive or when motion is reduced. */
export function usePhase(active: boolean): number {
  const [phase, setPhase] = useState(0);
  const last = useRef<number | null>(null);

  useEffect(() => {
    if (!active) return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    let frame = 0;
    last.current = null;
    const tick = (now: number) => {
      const dt = last.current === null ? 0 : Math.min(0.05, (now - last.current) / 1000);
      last.current = now;
      setPhase((p) => (p + dt * 5.6) % (Math.PI * 16));
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [active]);
  return phase;
}

/** Mirrors draw_music_bar in core-rs/src/island_tabs.rs. */
export const MusicBar: React.FC<{
  style: IslandScrubberStyle;
  width: number;
  progress: number;
  moving?: boolean;
  fill: string;
  empty: string;
}> = ({ style, width, progress, moving = false, fill, empty }) => {
  const phase = usePhase(moving && style !== 'bar');
  const head = width * progress;
  let marks: React.ReactNode;

  if (style === 'waveform') {
    marks = Array.from({ length: Math.floor(width / 5) }, (_, i) => {
      const left = i * 5 + 1.25;
      const played = left + 1.25 <= head;
      const shape = Math.abs(Math.sin(i * 1.7) * 0.6 + Math.sin(i * 0.63 + 1) * 0.4);
      const h = (4 + 12 * shape) * (played ? 0.82 + 0.18 * Math.sin(phase + i * 0.9) : 1);
      return (
        <rect
          key={i}
          x={left}
          y={MID - h / 2}
          width={2.5}
          height={h}
          rx={1.25}
          fill={played ? fill : empty}
        />
      );
    });
  } else if (style === 'dots') {
    marks = Array.from({ length: Math.floor(width / 8) }, (_, i) => {
      const at = (i + 0.5) * 8;
      const near = Math.exp(-(((at - head) / 11) ** 2));
      return (
        <circle
          key={i}
          cx={at}
          cy={MID}
          r={1.6 + near * (2 + 0.6 * Math.sin(phase))}
          fill={at <= head ? fill : empty}
        />
      );
    });
  } else if (style === 'wave') {
    const steps = Math.max(1, Math.ceil(head / 1.5));
    const points = Array.from({ length: steps + 1 }, (_, i) => {
      const at = (head * i) / steps;
      const ease = Math.max(0, Math.min(1, at / 12, (head - at) / 12));
      const y = MID + Math.sin((at / 22) * Math.PI * 2 - phase) * 4 * ease;
      return `${at.toFixed(2)},${y.toFixed(2)}`;
    }).join(' ');
    marks = (
      <>
        {head + 8 < width && (
          <rect
            x={head + 8}
            y={MID - 1.25}
            width={width - head - 8}
            height={2.5}
            rx={1.25}
            fill={empty}
          />
        )}
        <polyline
          points={points}
          fill="none"
          stroke={fill}
          strokeWidth={2.5}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <circle cx={head} cy={MID} r={4.5} fill={fill} />
      </>
    );
  } else {
    marks = (
      <>
        <rect y={MID - 2.5} width={width} height={5} rx={2.5} fill={empty} />
        <rect y={MID - 2.5} width={head} height={5} rx={2.5} fill={fill} />
      </>
    );
  }

  return (
    <svg width={width} height={H} viewBox={`0 0 ${width} ${H}`} className="block" aria-hidden>
      {marks}
    </svg>
  );
};
