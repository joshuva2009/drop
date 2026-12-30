import React, { useState } from 'react';
import {
  AppWindow,
  BatteryMedium,
  Folder,
  Globe,
  MessageCircle,
  Music,
  Volume2,
  Wifi,
} from 'lucide-react';
import {
  DEFAULT_NATIVE_TB,
  barFill,
  outlineFill,
  type TaskbarShape,
} from '../lib/taskbarLooks';
import { useDropStore } from '../store/useDropStore';
import { DesktopPicture } from './LivePreviewStage';
import { SegmentedPill } from './SettingRow';

export type TaskbarMoment =
  | 'desktop'
  | 'visible_window'
  | 'maximized_window'
  | 'start_opened'
  | 'battery_saver';

export const TASKBAR_MOMENTS: { value: TaskbarMoment; label: string }[] = [
  { value: 'desktop', label: 'Desktop' },
  { value: 'visible_window', label: 'Window open' },
  { value: 'maximized_window', label: 'Maximized' },
  { value: 'start_opened', label: 'Start menu' },
  { value: 'battery_saver', label: 'Battery saver' },
];

const APPS = [
  { Icon: Folder, bg: '#E9B949', fg: '#4A3508' },
  { Icon: Globe, bg: '#3E7BD6', fg: '#FFFFFF' },
  { Icon: Music, bg: '#2E9E6B', fg: '#FFFFFF' },
  { Icon: MessageCircle, bg: '#7C6AE0', fg: '#FFFFFF' },
  { Icon: AppWindow, bg: '#D8DADF', fg: '#33363C' },
];

/** Hollow frame, so the fill behind a two-color outline stays see-through. */
export const Outline: React.FC<{ fill: string; px: number; radius: number }> = ({
  fill,
  px,
  radius,
}) => (
  <span
    aria-hidden
    className="pointer-events-none absolute inset-0"
    style={{
      padding: px,
      borderRadius: radius,
      background: fill,
      mask: 'linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)',
    }}
  />
);

export const TaskbarPreview: React.FC<{
  moment: TaskbarMoment;
  onMoment: (moment: TaskbarMoment) => void;
}> = ({ moment, onMoment }) => {
  const ntb = useDropStore((s) => s.taskbarConfig.native_tb) ?? DEFAULT_NATIVE_TB;
  const alignment = useDropStore((s) => s.taskbarAlignment);
  const autohide = useDropStore((s) => s.taskbarAutohide);
  const packs = useDropStore((s) => s.packs);
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const [white, setWhite] = useState(false);

  const wallpaper = packs.find((p) => p.slug === activePackSlug)?.accent_hex;
  const rule = ntb[moment].enabled ? ntb[moment] : ntb.desktop;
  const floating =
    ntb.enabled &&
    Boolean(ntb.rounded_enabled) &&
    (moment !== 'maximized_window' || (ntb.round_on_maximized ?? true));
  const dock = floating && ntb.rounded_mode !== 'full';
  const radius = floating ? (ntb.corner_radius ?? 14) : 0;
  const outline = floating ? outlineFill(ntb, wallpaper) : null;

  const fill = barFill(
    ntb.enabled ? rule : { mode: 'normal', color_hex: '#1C1C20', alpha: 0 },
    ntb.gradient_mode,
    ntb.gradient_hex,
  );
  const lined = !floating && (!ntb.enabled || rule.show_line);
  const wash =
    ntb.enabled && ntb.sync_pack_tint && wallpaper && rule.mode !== 'normal'
      ? `color-mix(in srgb, ${wallpaper} 26%, transparent)`
      : undefined;

  const barBox: React.CSSProperties = {
    marginTop: floating ? ntb.margin_top : 0,
    marginBottom: floating ? ntb.margin_bottom : 0,
    height: 48 - (floating ? (ntb.margin_top ?? 0) + (ntb.margin_bottom ?? 0) : 0),
  };
  const ground = (
    <span
      aria-hidden
      className="absolute inset-0 overflow-hidden transition-[background] duration-200"
      style={{ ...fill, borderRadius: radius }}
    >
      {wash && <span className="absolute inset-0" style={{ background: wash }} />}
      {lined && <span className="absolute inset-x-0 top-0 h-px bg-white/20" />}
      {outline && <Outline fill={outline} px={ntb.pill_border_px ?? 1} radius={radius} />}
    </span>
  );

  const icons = (
    <div className="relative flex items-center gap-1.5">
      <span className="grid h-8 w-8 grid-cols-2 gap-[2px] p-[6px]">
        {[0, 1, 2, 3].map((i) => (
          <span key={i} className="rounded-[1.5px] bg-[#5CB8FF]" />
        ))}
      </span>
      {APPS.map(({ Icon, bg, fg }, i) => (
        <span
          key={bg}
          className={`relative h-8 w-8 items-center justify-center ${
            i < 3 ? 'flex' : i === 3 ? 'hidden @lg:flex' : 'hidden @xl:flex'
          }`}
        >
          <span
            className="flex h-6 w-6 items-center justify-center rounded-[6px]"
            style={{ background: bg, color: fg }}
          >
            <Icon className="h-3.5 w-3.5" strokeWidth={2} />
          </span>
          {i < 2 && moment !== 'desktop' && (
            <span className="absolute -bottom-px h-[3px] w-2.5 rounded-full bg-white/70" />
          )}
        </span>
      ))}
    </div>
  );

  const tray = (
    <div className="flex items-center gap-2 text-white [text-shadow:0_0_3px_rgb(0_0_0/0.35)]">
      <Wifi className="h-3.5 w-3.5" />
      <Volume2 className="h-3.5 w-3.5" />
      <BatteryMedium className="hidden h-4 w-4 @xl:block" />
      <span className="ml-1 text-right text-[10.5px] leading-[1.35] tabular-nums">
        12:04
        <br />
        23/12/2026
      </span>
    </div>
  );

  return (
    <div>
      <div className="@container relative h-[calc(100vh-220px)] min-h-[380px] overflow-hidden bg-wash">
        {white ? (
          <div className="absolute inset-0 bg-white" />
        ) : (
          <DesktopPicture className="absolute inset-0 h-full w-full" />
        )}

        {moment === 'visible_window' && (
          <MockWindow className="inset-x-[12%] top-[14%] bottom-[24%] rounded-[8px]" />
        )}
        {moment === 'maximized_window' && <MockWindow className="inset-0" />}
        {moment === 'start_opened' && (
          <div className="absolute bottom-[60px] left-1/2 grid w-[280px] -translate-x-1/2 grid-cols-4 gap-4 rounded-[10px] bg-[#1f2126]/90 p-6 backdrop-blur-xl">
            {Array.from({ length: 12 }, (_, i) => (
              <span
                key={i}
                className="mx-auto h-8 w-8 rounded-[7px]"
                style={{ background: APPS[i % APPS.length].bg, opacity: 0.85 }}
              />
            ))}
          </div>
        )}

        <div className="absolute inset-x-0 bottom-0 h-12">
          {!dock && (
            <div
              className="absolute inset-x-0 top-0"
              style={{
                ...barBox,
                marginLeft: floating ? ntb.margin_x : 0,
                marginRight: floating ? ntb.margin_x : 0,
              }}
            >
              {ground}
            </div>
          )}
          <div
            className={`relative flex h-12 items-center ${
              alignment === 'left' ? 'justify-start' : 'justify-center'
            }`}
            style={{ paddingLeft: alignment === 'left' ? (floating ? 28 : 8) : 0 }}
          >
            <div className="relative">
              {dock && (
                <div
                  className="absolute top-1/2 -translate-y-1/2"
                  style={{ left: -(ntb.margin_x ?? 10), right: -(ntb.margin_x ?? 10) }}
                >
                  <div className="relative" style={barBox}>
                    {ground}
                  </div>
                </div>
              )}
              {icons}
            </div>
            <div
              className="absolute top-1/2 -translate-y-1/2"
              style={{ right: floating && !dock ? (ntb.margin_x ?? 0) + 14 : 14 }}
            >
              {tray}
            </div>
          </div>
        </div>
      </div>

      <div className="mt-3 flex flex-wrap items-center justify-between gap-x-2 gap-y-2">
        <SegmentedPill<TaskbarMoment>
          size="sm"
          value={moment}
          onChange={onMoment}
          options={TASKBAR_MOMENTS.slice(0, 4)}
        />
        <button
          type="button"
          aria-pressed={white}
          onClick={() => setWhite((v) => !v)}
          className={`shrink-0 whitespace-nowrap rounded-full h-9 px-3.5 text-body transition-colors ${
            white
              ? 'bg-ink font-medium text-paper'
              : 'text-mute hover:bg-wash hover:text-ink'
          }`}
        >
          Test on white
        </button>
      </div>
      {autohide && (
        <p className="mt-1 text-body text-mute">
          On your desktop it slides away until you move the mouse down there.
        </p>
      )}
    </div>
  );
};

const MockWindow: React.FC<{ className: string }> = ({ className }) => (
  <div className={`absolute bg-[#f7f7f8] shadow-[0_18px_50px_rgb(0_0_0/0.3)] ${className}`}>
    <div className="flex h-8 items-center gap-2 border-b border-black/10 px-3">
      <span className="h-2 w-24 rounded-full bg-black/15" />
    </div>
    <div className="space-y-3 p-6">
      {[62, 88, 80, 46].map((w) => (
        <span key={w} className="block h-2 rounded-full bg-black/10" style={{ width: `${w}%` }} />
      ))}
    </div>
  </div>
);

/** A whole taskbar in miniature, for the shape and outline choices. */
export const MiniTaskbar: React.FC<{
  shape: TaskbarShape['config'];
  outline?: { fill: string; px: number };
}> = ({ shape, outline }) => {
  const floating = Boolean(shape.rounded_enabled);
  const dock = floating && shape.rounded_mode === 'dock';
  const scale = 0.42;
  const bar: React.CSSProperties = {
    top: `calc(100% - ${floating ? 20 : 15}px)`,
    bottom: (shape.margin_bottom ?? 0) * scale * 1.6,
    left: dock ? '26%' : (shape.margin_x ?? 0) * (floating ? 0.7 : 0),
    right: dock ? '26%' : (shape.margin_x ?? 0) * (floating ? 0.7 : 0),
  };
  const radius = floating ? Math.min(9, (shape.corner_radius ?? 0) * scale) : 0;
  return (
    <>
      <span
        className="absolute"
        style={{ ...bar, borderRadius: radius, background: outline ? '#3A3D44' : 'var(--color-ink)' }}
      >
        {outline && <Outline fill={outline.fill} px={outline.px} radius={radius} />}
      </span>
      <span className="absolute flex gap-[3px]" style={{ bottom: floating ? 9 : 6 }}>
        {[0, 1, 2, 3].map((i) => (
          <span key={i} className="h-[4px] w-[4px] rounded-[1px] bg-paper" />
        ))}
      </span>
    </>
  );
};

