import React from 'react';
import { useDropStore } from '../store/useDropStore';

export const PageHeader: React.FC<{
  title: string;
  subtitle?: string;
  right?: React.ReactNode;
}> = ({ title, subtitle, right }) => (
  <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
    <div>
      <h1 className="text-[20px] font-semibold tracking-[-0.02em] text-[#F4F4F5]">
        {title}
      </h1>
      {subtitle && (
        <p className="mt-1 text-[13px] text-[#8E8E96]">{subtitle}</p>
      )}
    </div>
    {right && <div className="flex items-center gap-2">{right}</div>}
  </header>
);

export const SectionGroup: React.FC<{
  title: string;
  right?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}> = ({ title, right, children, className = '' }) => (
  <section className={`mb-7 ${className}`}>
    <div className="mb-2 flex items-center justify-between px-0.5">
      <h2 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
        {title}
      </h2>
      {right}
    </div>
    <div className="divide-y divide-white/[0.07] border-t border-b border-white/[0.07]">
      {children}
    </div>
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
      className={`py-3.5 transition-colors duration-300 ${
        highlighted ? 'rounded-lg bg-white/[0.04] px-2.5 -mx-2.5' : ''
      } ${
        stacked
          ? 'space-y-3'
          : 'flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between'
      }`}
    >
      <div className={stacked ? '' : 'min-w-0 pr-4'}>
        <div className="text-[13.5px] font-medium text-[#F4F4F5]">{label}</div>
        {description && (
          <div className="mt-0.5 text-[12.5px] leading-relaxed text-[#8E8E96]">
            {description}
          </div>
        )}
      </div>
      <div className={stacked ? 'w-full' : 'flex shrink-0 flex-wrap items-center gap-2'}>
        {children}
      </div>
    </div>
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
    <div className="inline-flex items-center rounded-full border border-white/[0.06] bg-[#16161A] p-1">
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            disabled={opt.disabled}
            onClick={() => onChange(opt.value)}
            className={`rounded-full transition-all duration-150 ${
              size === 'sm' ? 'px-2.5 py-1 text-[11.5px]' : 'px-3.5 py-1 text-[12px]'
            } ${
              active
                ? 'bg-white font-semibold text-[#09090B]'
                : 'font-medium text-[#8E8E96] hover:text-[#F4F4F5]'
            } disabled:opacity-35`}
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
    className={`relative inline-flex h-[22px] w-[38px] shrink-0 items-center rounded-full transition-colors duration-150 focus:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:opacity-40 ${
      checked ? 'bg-white' : 'bg-[#26262C]'
    }`}
  >
    <span
      className={`inline-block h-[16px] w-[16px] transform rounded-full transition-transform duration-150 ${
        checked
          ? 'translate-x-[19px] bg-[#09090B]'
          : 'translate-x-[3px] bg-[#8E8E96]'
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
  return (
    <div className="flex items-center gap-3">
      <div className={`relative flex h-5 items-center ${widthClass}`}>
        <div className="h-[3px] w-full overflow-hidden rounded-full bg-[#2A2A30]">
          <div
            className="h-full rounded-full bg-white"
            style={{ width: `${pct}%` }}
          />
        </div>
        <div
          className="pointer-events-none absolute top-1/2 h-4 w-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white ring-2 ring-black/40"
          style={{ left: `${pct}%` }}
        />
        <input
          type="range"
          aria-label={ariaLabel}
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        />
      </div>
      <span className="tabular-nums w-12 text-right font-mono text-[12px] text-[#8E8E96]">
        {formatValue ? formatValue(value) : String(value)}
      </span>
    </div>
  );
};

export const ActionButton: React.FC<
  React.ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'sm' | 'md';
  }
> = ({ variant = 'secondary', size = 'md', className = '', children, ...rest }) => {
  const base =
    'inline-flex items-center justify-center gap-1.5 rounded-full font-medium transition disabled:opacity-40 whitespace-nowrap';
  const sizing = size === 'sm' ? 'px-3 py-1 text-[12px]' : 'px-3.5 py-1.5 text-[12.5px]';
  const look =
    variant === 'primary'
      ? 'bg-white text-[#09090B] font-semibold hover:bg-zinc-200'
      : variant === 'danger'
        ? 'border border-red-500/30 bg-red-500/[0.08] text-red-300 hover:bg-red-500/[0.15]'
        : variant === 'ghost'
          ? 'text-[#8E8E96] hover:bg-white/[0.05] hover:text-[#F4F4F5]'
          : 'border border-white/[0.08] bg-[#16161A] text-[#F4F4F5] hover:border-white/20 hover:bg-[#1E1E24]';
  return (
    <button type="button" className={`${base} ${sizing} ${look} ${className}`} {...rest}>
      {children}
    </button>
  );
};
