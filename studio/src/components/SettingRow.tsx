import React, { useEffect, useState } from 'react';
import { Plus } from 'lucide-react';
import { useDropStore } from '../store/useDropStore';

export const PageHeader: React.FC<{
  title: string;
  subtitle?: string;
  right?: React.ReactNode;
}> = ({ title, subtitle, right }) => (
  <header className="mb-9 flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
    <div className="min-w-0">
      <h1 className="font-display text-page leading-[1.05] tracking-[-0.01em]">{title}</h1>
      {subtitle && <p className="mt-2.5 max-w-[60ch] text-title text-mute">{subtitle}</p>}
    </div>
    {right && <div className="flex flex-wrap items-center gap-2">{right}</div>}
  </header>
);

export const SectionGroup: React.FC<{
  title: string;
  right?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}> = ({ title, right, children, className = '' }) => (
  <section className={`mb-12 ${className}`}>
    <div className="mb-2 flex min-h-9 flex-wrap items-center justify-between gap-3">
      <h2 className="font-display text-section">{title}</h2>
      {right}
    </div>
    <div className="divide-y divide-line border-t border-line">{children}</div>
  </section>
);

export const SettingRow: React.FC<{
  id?: string;
  label: string;
  description?: string;
  children: React.ReactNode;
  stacked?: boolean;
}> = ({ id, label, description, children, stacked = false }) => {
  const highlighted = useDropStore((s) => (id ? s.highlightedAnchor === id : false));
  return (
    <div
      id={id}
      className={`scroll-mt-6 py-4 transition-colors duration-300 ${
        highlighted ? '-mx-4 bg-wash px-4' : ''
      } ${stacked ? 'space-y-3.5' : 'flex flex-wrap items-center justify-between gap-x-6 gap-y-3'}`}
    >
      <div className={stacked ? '' : 'min-w-0 flex-1 basis-[220px]'}>
        <div className="text-title font-medium">{label}</div>
        {description && (
          <div className="mt-0.5 max-w-[62ch] text-body text-mute">{description}</div>
        )}
      </div>
      <div className={stacked ? 'w-full' : 'flex flex-wrap items-center gap-3'}>{children}</div>
    </div>
  );
};

/** A group of less-used rows, closed until asked for or until search jumps into it. */
export const Disclosure: React.FC<{
  title: string;
  hint: string;
  rowIds?: string[];
  children: React.ReactNode;
}> = ({ title, hint, rowIds = [], children }) => {
  const targeted = useDropStore((s) => rowIds.includes(s.highlightedAnchor ?? ''));
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (targeted) setOpen(true);
  }, [targeted]);

  return (
    <section className="border-t border-line last:border-b">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="group flex w-full items-center justify-between gap-6 py-5 text-left"
      >
        <span className="min-w-0">
          <span className="block font-display text-section">{title}</span>
          {!open && <span className="mt-0.5 block text-body text-mute">{hint}</span>}
        </span>
        <Plus
          className={`h-5 w-5 shrink-0 text-mute transition-transform duration-200 group-hover:text-ink ${
            open ? 'rotate-45' : ''
          }`}
          strokeWidth={1.5}
        />
      </button>
      {open && <div className="divide-y divide-line pb-6">{children}</div>}
    </section>
  );
};

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
}

export function SegmentedPill<T extends string>({
  value,
  options,
  onChange,
  size = 'md',
}: {
  value: T;
  options: SegmentedOption<T>[];
  onChange: (value: T) => void;
  size?: 'sm' | 'md';
}) {
  return (
    <div className="inline-flex flex-wrap items-center gap-1">
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            aria-pressed={active}
            disabled={opt.disabled}
            onClick={() => onChange(opt.value)}
            className={`rounded-full font-medium whitespace-nowrap transition-colors duration-150 ${
              size === 'sm' ? 'h-9 px-3.5 text-body' : 'h-10 px-4 text-body'
            } ${
              active ? 'bg-ink text-paper' : 'text-mute hover:bg-wash hover:text-ink'
            } disabled:opacity-40`}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

export const CleanToggle: React.FC<{
  checked: boolean;
  onChange: (next: boolean) => void;
  label?: string;
  disabled?: boolean;
}> = ({ checked, onChange, label, disabled = false }) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={label}
    disabled={disabled}
    onClick={() => onChange(!checked)}
    className={`relative h-[30px] w-[52px] shrink-0 rounded-full transition-colors duration-150 disabled:opacity-40 ${
      checked ? 'bg-ink' : 'bg-edge'
    }`}
  >
    <span
      className={`absolute top-[3px] left-[3px] h-6 w-6 rounded-full bg-paper shadow-[0_1px_4px_rgba(0,0,0,0.25)] transition-transform duration-200 ease-glide ${
        checked ? 'translate-x-[22px]' : ''
      }`}
    />
  </button>
);

export const CleanSlider: React.FC<{
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  formatValue?: (value: number) => string;
  widthClass?: string;
  ariaLabel?: string;
}> = ({
  value,
  min,
  max,
  step = 1,
  onChange,
  formatValue,
  widthClass = 'w-44',
  ariaLabel,
}) => {
  const pct = max === min ? 0 : Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));
  const text = formatValue ? formatValue(value) : String(value);
  return (
    <div className="flex items-center gap-3">
      <div
        className={`relative flex h-8 items-center rounded-full has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-ink ${widthClass}`}
      >
        <div className="h-[3px] w-full bg-line">
          <div className="h-full bg-ink" style={{ width: `${pct}%` }} />
        </div>
        <div
          className="pointer-events-none absolute top-1/2 h-[22px] w-[22px] -translate-y-1/2 rounded-full border-[1.5px] border-ink bg-paper"
          style={{ left: `calc(${pct}% - ${(pct / 100) * 22}px)` }}
        />
        <input
          type="range"
          aria-label={ariaLabel}
          aria-valuetext={text}
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        />
      </div>
      <span className="min-w-12 text-right text-body text-mute tabular-nums">{text}</span>
    </div>
  );
};

export const ActionButton: React.FC<
  React.ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'sm' | 'md';
  }
> = ({ variant = 'secondary', size = 'md', className = '', children, ...rest }) => {
  const sizing = size === 'sm' ? 'h-9 px-4 text-body' : 'h-12 px-6 text-[16px]';
  const look =
    variant === 'primary'
      ? 'bg-ink text-paper hover:bg-ink/85'
      : variant === 'danger'
        ? 'border border-danger text-danger hover:bg-danger hover:text-paper'
        : variant === 'ghost'
          ? 'text-mute hover:bg-wash hover:text-ink'
          : 'border border-edge text-ink hover:border-ink';
  return (
    <button
      type="button"
      className={`inline-flex items-center justify-center gap-2 rounded-full font-medium whitespace-nowrap transition-colors duration-150 disabled:opacity-40 ${sizing} ${look} ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
};
