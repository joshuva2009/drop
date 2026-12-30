import React from 'react';
import { ACCENTS } from '../lib/islandFinishes';

/** A choice shown as a small picture with its name underneath. */
export const PictureOption: React.FC<{
  label: string;
  active: boolean;
  onClick: () => void;
  /** Paints the picture itself; leave out to use children on a plain ground. */
  background?: string;
  height?: number;
  title?: string;
  children?: React.ReactNode;
}> = ({ label, active, onClick, background, height = 60, title, children }) => (
  <button
    type="button"
    aria-pressed={active}
    title={title}
    onClick={onClick}
    className={`min-w-0 text-left text-body transition-colors ${
      active ? 'font-medium text-ink' : 'text-mute hover:text-ink'
    }`}
  >
    <span
      className={`relative mb-2.5 flex items-center justify-center overflow-hidden rounded-[2px] ${
        background ? '' : 'bg-wash'
      } ${
        active
          ? 'ring-2 ring-ink ring-offset-[3px] ring-offset-paper'
          : background
            ? 'ring-1 ring-ink/15 ring-inset'
            : ''
      }`}
      style={{ height, background }}
    >
      {children}
    </span>
    {label}
  </button>
);

/** Accent dots: an automatic one, the named colors, then a free pick. */
export const AccentPicker: React.FC<{
  value: string;
  auto?: { value: string; name: string; color: string };
  onChange: (value: string) => void;
}> = ({ value, auto, onChange }) => {
  const current = value.toUpperCase();
  const isAuto = auto !== undefined && current === auto.value.toUpperCase();
  const custom = !isAuto && !ACCENTS.some((a) => a.hex === current) ? value : null;
  const dots = [
    ...(auto ? [{ id: auto.value, name: auto.name, color: auto.color }] : []),
    ...ACCENTS.map((a) => ({ id: a.hex, name: a.name, color: a.hex })),
  ];

  return (
    <div className="-ml-1.5 grid w-fit grid-cols-9 gap-x-2 gap-y-1">
      {dots.map(({ id, name, color }) => {
        const active = current === id.toUpperCase();
        return (
          <button
            key={id}
            type="button"
            aria-pressed={active}
            aria-label={name}
            title={name}
            onClick={() => onChange(id)}
            className="flex h-9 w-9 items-center justify-center rounded-full"
          >
            <span
              className={`h-6 w-6 rounded-full ${
                active
                  ? 'ring-2 ring-ink ring-offset-2 ring-offset-paper'
                  : 'ring-1 ring-ink/20 ring-inset'
              }`}
              style={{ background: color }}
            />
          </button>
        );
      })}
      <label
        title="Pick your own"
        className="relative flex h-9 w-9 cursor-pointer items-center justify-center rounded-full focus-within:outline-2 focus-within:outline-ink"
      >
        <span
          className={`h-6 w-6 rounded-full ${
            custom ? 'ring-2 ring-ink ring-offset-2 ring-offset-paper' : ''
          }`}
          style={{
            background:
              custom ??
              'conic-gradient(#ef4444, #f59e0b, #d2f345, #10b981, #22d3ee, #3b82f6, #a78bfa, #f472b6, #ef4444)',
          }}
        />
        <input
          type="color"
          aria-label="Pick your own accent"
          value={(custom ?? '#E3C16F').toLowerCase()}
          onChange={(e) => onChange(e.target.value.toUpperCase())}
          className="absolute inset-0 cursor-pointer opacity-0"
        />
      </label>
    </div>
  );
};
