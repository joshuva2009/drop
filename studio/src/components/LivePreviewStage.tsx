import React, { useEffect, useRef, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import {
  Bell,
  Bot,
  Clipboard,
  Globe,
  Grid2x2,
  Headphones,
  LayoutGrid,
  Mic,
  Music,
  Pause,
  Play,
  Plus,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';
import { PackArtwork } from './PackArtwork';

// Note: lucide-react uses Inbox / Folder instead of FileTray in some versions; keep strictly valid Lucide icons.
const ISLAND_VECTOR_ICONS = [
  { id: 'music', Icon: Music, label: 'Music' },
  { id: 'web', Icon: Globe, label: 'Web' },
  { id: 'alerts', Icon: Bell, label: 'Alerts' },
  { id: 'agents', Icon: Bot, label: 'Agents' },
  { id: 'shelf', Icon: LayoutGrid, label: 'Shelf' },
  { id: 'clip', Icon: Clipboard, label: 'Clipboard' },
  { id: 'bento', Icon: Grid2x2, label: 'Bento' },
  { id: 'control', Icon: SlidersHorizontal, label: 'Control' },
  { id: 'mic', Icon: Mic, label: 'Calls' },
  { id: 'audio', Icon: Headphones, label: 'Audio' },
];

const SURFACE_STYLES: Record<
  string,
  { bg: string; border: string; text: string; muted: string; specular?: boolean }
> = {
  obsidian: { bg: '#08080A', border: 'rgba(255,255,255,0.12)', text: '#F4F4F5', muted: '#8E8E96' },
  graphite: { bg: '#1B1B20', border: 'rgba(255,255,255,0.14)', text: '#F4F4F5', muted: '#A1A1AA' },
  liquid_glass: {
    bg: 'rgba(28, 30, 36, 0.72)',
    border: 'rgba(255,255,255,0.22)',
    text: '#F4F4F5',
    muted: '#B4B4BC',
    specular: true,
  },
  acrylic: {
    bg: 'rgba(20, 20, 24, 0.78)',
    border: 'rgba(255,255,255,0.19)',
    text: '#F4F4F5',
    muted: '#C4C4CC',
    specular: true,
  },
  aero: {
    bg: 'linear-gradient(180deg, rgba(191,219,254,0.22) 0%, rgba(18,28,41,0.62) 48%, rgba(14,22,34,0.72) 100%)',
    border: 'rgba(191,219,254,0.38)',
    text: '#F8FAFC',
    muted: '#CFE0F5',
    specular: true,
  },
  clear: {
    bg: 'rgba(14, 14, 18, 0.28)',
    border: 'rgba(255,255,255,0.34)',
    text: '#FFFFFF',
    muted: '#E4E4E7',
    specular: true,
  },
  clear_glass: {
    bg: 'rgba(16, 16, 20, 0.44)',
    border: 'rgba(255,255,255,0.24)',
    text: '#FFFFFF',
    muted: '#D1D1D6',
    specular: true,
  },
  textured_glass: {
    bg: 'rgba(18, 18, 22, 0.80)',
    border: 'rgba(255,255,255,0.16)',
    text: '#F4F4F5',
    muted: '#B4B4BE',
    specular: true,
  },
  midnight: { bg: '#0B1220', border: 'rgba(96,165,250,0.24)', text: '#F8FAFC', muted: '#94A3B8' },
  titanium: { bg: '#242427', border: 'rgba(255,255,255,0.20)', text: '#FAFAFA', muted: '#A1A1AA' },
  forest: { bg: '#0B1914', border: 'rgba(52,211,153,0.22)', text: '#ECFDF5', muted: '#86EFAC' },
  sunset: { bg: '#231215', border: 'rgba(251,146,60,0.24)', text: '#FFF7ED', muted: '#FDBA74' },
  glass: {
    bg: 'rgba(24, 24, 29, 0.72)',
    border: 'rgba(255,255,255,0.18)',
    text: '#F4F4F5',
    muted: '#A1A1AA',
    specular: true,
  },
  rose: { bg: '#2B1822', border: 'rgba(244,114,182,0.26)', text: '#FDF2F8', muted: '#E9B7CE' },
  peach: { bg: '#2B1F18', border: 'rgba(251,146,60,0.26)', text: '#FFF7ED', muted: '#E6C2AC' },
  sakura: { bg: '#2E1E28', border: 'rgba(249,168,212,0.26)', text: '#FDF2F8', muted: '#DFB6CE' },
  paper: { bg: '#F3F2EC', border: 'rgba(0,0,0,0.12)', text: '#111115', muted: '#52525B' },
  play: { bg: '#151518', border: 'rgba(210,243,69,0.28)', text: '#F3F2EC', muted: '#A1A1AA' },
  sync: { bg: '#0D0D10', border: 'rgba(255,255,255,0.16)', text: '#F4F4F5', muted: '#8E8E96' },
};

export const IslandPreviewStage: React.FC = () => {
  const island = useDropStore((s) => s.island);
  const updateIslandConfig = useDropStore((s) => s.updateIslandConfig);
  const toggleIslandExpand = useDropStore((s) => s.toggleIslandExpand);
  const [expanded, setExpanded] = useState(true);
  const [activeIcon, setActiveIcon] = useState('music');
  const [playingDemo, setPlayingDemo] = useState(true);

  const surface = SURFACE_STYLES[island.theme] ?? SURFACE_STYLES.obsidian;
  const isPaper = island.theme === 'paper';
  const accent =
    isPaper && (!island.accent_hex || island.accent_hex.toUpperCase() === '#FFFFFF')
      ? '#0A0A0C'
      : island.accent_hex || '#FFFFFF';
  const scrubber = island.scrubber_style || 'waveform';
  const shape = island.style || 'notch';
  const offsetShift = Math.max(-64, Math.min(64, Math.round((island.offset_x ?? 0) * 0.14)));

  return (
    <div className="relative mb-7 flex h-[196px] flex-col items-center overflow-hidden rounded-2xl border border-white/[0.08] bg-[#111115]">
      {/* Subtle wallpaper horizon gradient inside bezel preview */}
      <div
        className="pointer-events-none absolute inset-0 opacity-70"
        style={{
          backgroundImage:
            'radial-gradient(80% 90% at 50% 100%, rgba(255,255,255,0.06) 0%, rgba(17,17,21,0) 70%)',
        }}
      />

      {/* Top Bezel Anchor */}
      <div
        onClick={() => setExpanded((v) => !v)}
        className={`relative z-10 cursor-pointer transition-all duration-200 ${
          shape === 'notch' ? 'mt-0' : 'mt-3'
        }`}
        style={{ transform: `translateX(${offsetShift}px)` }}
        title="Click to toggle Resting / Open preview"
      >
        {shape === 'line' && !expanded ? (
          <div
            className="h-[6px] w-[96px] rounded-full transition-all"
            style={{
              backgroundColor: accent,
              opacity: 0.9,
            }}
          />
        ) : !expanded ? (
          <div
            className={`flex h-[32px] w-[176px] items-center justify-between px-3.5 transition-all ${
              shape === 'notch' ? 'rounded-b-[16px] border-t-0' : 'rounded-full'
            }`}
            style={{
              background: surface.bg,
              border: `1px solid ${surface.border}`,
              borderTopWidth: shape === 'notch' ? 0 : 1,
              color: surface.text,
              backdropFilter: surface.specular ? 'blur(16px)' : undefined,
            }}
          >
            <span className="flex items-center gap-2">
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: accent }}
              />
              <span className="text-[11px] font-medium truncate max-w-[92px]">
                Midnight Study
              </span>
            </span>
            <span className="flex items-end gap-[2px]">
              {[6, 11, 8, 12].map((h, idx) => (
                <span
                  key={idx}
                  className="w-[2px] rounded-full"
                  style={{ height: `${h}px`, backgroundColor: accent }}
                />
              ))}
            </span>
          </div>
        ) : (
          <div
            onClick={(e) => e.stopPropagation()}
            className={`w-[436px] px-4 pt-3 pb-2.5 transition-all ${
              shape === 'notch' ? 'rounded-b-[20px] border-t-0' : 'rounded-[20px]'
            } ${surface.specular ? 'shadow-[inset_0_1px_0_rgba(255,255,255,0.22)]' : ''}`}
            style={{
              background: surface.bg,
              border: `1px solid ${surface.border}`,
              borderTopWidth: shape === 'notch' ? 0 : 1,
              color: surface.text,
              backdropFilter: surface.specular ? 'blur(18px)' : undefined,
            }}
          >
            {/* Album Art + Track + Waveform Scrubber */}
            <div className="flex items-center gap-3.5">
              <div
                className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-white/10"
                style={{
                  background: `linear-gradient(135deg, ${accent}33 0%, rgba(255,255,255,0.06) 100%)`,
                }}
              >
                <Music className="h-5 w-5" style={{ color: accent }} />
              </div>

              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="truncate text-[13px] font-semibold">
                      Solitude (Ambient Mix)
                    </div>
                    <div
                      className="truncate text-[11px]"
                      style={{ color: surface.muted }}
                    >
                      Drop Audio · SMTC Live
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => setPlayingDemo((p) => !p)}
                      className="rounded-full p-1 opacity-75 hover:opacity-100"
                      aria-label="Previous"
                    >
                      <SkipBack className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setPlayingDemo((p) => !p)}
                      className="flex h-7 w-7 items-center justify-center rounded-full"
                      style={{
                        backgroundColor: accent,
                        color: isPaper ? '#FFFFFF' : '#09090B',
                      }}
                      aria-label="Play or Pause"
                    >
                      {playingDemo ? (
                        <Pause className="h-3.5 w-3.5" fill="currentColor" />
                      ) : (
                        <Play className="h-3.5 w-3.5 translate-x-[0.5px]" fill="currentColor" />
                      )}
                    </button>
                    <button
                      type="button"
                      onClick={() => setPlayingDemo((p) => !p)}
                      className="rounded-full p-1 opacity-75 hover:opacity-100"
                      aria-label="Next"
                    >
                      <SkipForward className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {/* Scrubber Style Live Reflection */}
                <div className="mt-2.5 flex items-center gap-2.5">
                  <span
                    className="tabular-nums font-mono text-[10px]"
                    style={{ color: surface.muted }}
                  >
                    1:24
                  </span>
                  <div className="flex-1">
                    {scrubber === 'waveform' ? (
                      <div className="flex h-3.5 items-center gap-[2px]">
                        {[
                          4, 9, 12, 7, 13, 10, 6, 12, 14, 9, 11, 7, 5, 10, 13, 8, 6, 9,
                          5, 7, 4, 6, 4, 5,
                        ].map((h, i) => (
                          <span
                            key={i}
                            className="flex-1 rounded-full transition-all"
                            style={{
                              height: `${playingDemo ? h : Math.max(3, h - 3)}px`,
                              backgroundColor: i < 11 ? accent : 'rgba(128,128,136,0.35)',
                            }}
                          />
                        ))}
                      </div>
                    ) : scrubber === 'dots' ? (
                      <div className="flex items-center justify-between gap-1">
                        {Array.from({ length: 18 }).map((_, i) => (
                          <span
                            key={i}
                            className="h-1.5 w-1.5 rounded-full"
                            style={{
                              backgroundColor: i < 8 ? accent : 'rgba(128,128,136,0.35)',
                            }}
                          />
                        ))}
                      </div>
                    ) : (
                      <div className="h-[3px] w-full overflow-hidden rounded-full bg-white/15">
                        <div
                          className="h-full w-[45%] rounded-full"
                          style={{ backgroundColor: accent }}
                        />
                      </div>
                    )}
                  </div>
                  <span
                    className="tabular-nums font-mono text-[10px]"
                    style={{ color: surface.muted }}
                  >
                    3:18
                  </span>
                </div>
              </div>
            </div>

            {/* Quiet Monochrome Bottom Navigation Bar (Matches Real Direct2D Layout) */}
            <div
              className="mt-2.5 flex items-center justify-between border-t pt-2"
              style={{ borderColor: isPaper ? 'rgba(0,0,0,0.08)' : 'rgba(255,255,255,0.08)' }}
            >
              <div className="flex items-center gap-1">
                {ISLAND_VECTOR_ICONS.map(({ id, Icon, label }) => {
                  const isAct = activeIcon === id;
                  return (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setActiveIcon(id)}
                      title={label}
                      className="flex h-6 w-7 items-center justify-center rounded-full transition"
                      style={{
                        backgroundColor: isAct
                          ? isPaper
                            ? 'rgba(0,0,0,0.10)'
                            : 'rgba(255,255,255,0.14)'
                          : 'transparent',
                        color: isAct ? surface.text : surface.muted,
                        opacity: isAct ? 1 : 0.72,
                      }}
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </button>
                  );
                })}
              </div>
              <button
                type="button"
                onClick={() => setExpanded(false)}
                className="text-[10px] font-medium opacity-60 hover:opacity-100"
                style={{ color: surface.muted }}
              >
                Collapse
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Bottom Stage Controls */}
      <div className="mt-auto flex w-full items-center justify-between px-4 pb-3">
        <div className="flex items-center gap-1.5">
          <div className="inline-flex items-center rounded-full border border-white/[0.06] bg-[#16161A] p-0.5">
            {(['notch', 'pill'] as const).map((s) => (
              <button
                key={s}
                type="button"
                onClick={() => void updateIslandConfig({ style: s })}
                className={`rounded-full px-2.5 py-0.5 text-[11px] transition ${
                  shape === s
                    ? 'bg-white font-semibold text-[#09090B]'
                    : 'text-[#8E8E96] hover:text-[#F4F4F5]'
                }`}
              >
                {s === 'notch' ? 'Notch' : 'Pill'}
              </button>
            ))}
          </div>
          <div className="inline-flex items-center rounded-full border border-white/[0.06] bg-[#16161A] p-0.5">
            {[
              { id: 'rest', label: 'Resting', open: false },
              { id: 'open', label: 'Open', open: true },
            ].map((m) => (
              <button
                key={m.id}
                type="button"
                onClick={() => setExpanded(m.open)}
                className={`rounded-full px-2.5 py-0.5 text-[11px] transition ${
                  expanded === m.open
                    ? 'bg-white font-semibold text-[#09090B]'
                    : 'text-[#8E8E96] hover:text-[#F4F4F5]'
                }`}
              >
                {m.label}
              </button>
            ))}
          </div>
        </div>

        <button
          type="button"
          onClick={() => void toggleIslandExpand()}
          className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1 text-[11px] font-medium text-[#8E8E96] transition hover:border-white/20 hover:text-[#F4F4F5]"
        >
          Toggle Live Island
        </button>
      </div>
    </div>
  );
};

function tbRgbaFromRule(
  hex: string,
  alpha255: number,
  mode: string,
  packAccent?: string,
  syncPack?: boolean,
  contrastBoost?: boolean,
): string {
  const clean = (hex || '#0A0A0E').replace('#', '');
  const full = clean.length === 6 ? clean : '0A0A0E';
  let r = parseInt(full.slice(0, 2), 16) || 10;
  let g = parseInt(full.slice(2, 4), 16) || 10;
  let b = parseInt(full.slice(4, 6), 16) || 14;

  if (syncPack && packAccent && packAccent.startsWith('#') && packAccent.length === 7) {
    const pr = parseInt(packAccent.slice(1, 3), 16);
    const pg = parseInt(packAccent.slice(3, 5), 16);
    const pb = parseInt(packAccent.slice(5, 7), 16);
    r = Math.round(r * 0.72 + pr * 0.28);
    g = Math.round(g * 0.72 + pg * 0.28);
    b = Math.round(b * 0.72 + pb * 0.28);
  }

  let a = Math.max(0, Math.min(255, alpha255)) / 255;
  if (mode === 'clear' && a === 0) {
    a = 0;
  }
  if (contrastBoost && a < 0.28) {
    r = Math.round(r * 0.4 + 12 * 0.6);
    g = Math.round(g * 0.4 + 12 * 0.6);
    b = Math.round(b * 0.4 + 16 * 0.6);
    a = 0.28;
  }
  return `rgba(${r}, ${g}, ${b}, ${a.toFixed(2)})`;
}

export const TaskbarPreviewStage: React.FC = () => {
  const taskbarConfig = useDropStore((s) => s.taskbarConfig);
  const nativeTbState = useDropStore((s) => s.nativeTbState);
  const nativeTbBackend = useDropStore((s) => s.nativeTbBackend);
  const nativeTbContrastBoost = useDropStore((s) => s.nativeTbContrastBoost);
  const taskbarAlignment = useDropStore((s) => s.taskbarAlignment);
  const taskbarAutohide = useDropStore((s) => s.taskbarAutohide);
  const packs = useDropStore((s) => s.packs);
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const [lightBackdrop, setLightBackdrop] = useState(false);

  const ntb = taskbarConfig.native_tb;
  const enabled = Boolean(ntb?.enabled);
  const rule = ntb?.desktop ?? {
    enabled: true,
    mode: 'clear',
    color_hex: '#0A0A0E',
    alpha: 0,
    show_line: false,
  };
  const activePack = packs.find((p) => p.slug === activePackSlug);
  const syncTint = Boolean(ntb?.sync_pack_tint);
  const autoContrast = ntb?.auto_contrast ?? true;
  const simulatedContrast =
    enabled && autoContrast && lightBackdrop && rule.mode !== 'opaque';
  const showContrastBadge = nativeTbContrastBoost || simulatedContrast;

  const barBg = !enabled
    ? 'rgba(26, 26, 30, 0.92)'
    : rule.mode === 'normal'
      ? 'rgba(28, 28, 32, 0.88)'
      : tbRgbaFromRule(
          rule.color_hex,
          rule.alpha,
          rule.mode,
          activePack?.accent_hex,
          syncTint,
          simulatedContrast,
        );
  const barBlur =
    !enabled || rule.mode === 'normal' || rule.mode === 'blur'
      ? 'blur(16px)'
      : rule.mode === 'acrylic'
        ? 'blur(26px) saturate(160%)'
        : undefined;
  const showLine = !enabled ? true : rule.show_line;
  const roundedOn = Boolean(enabled && ntb?.rounded_enabled);
  const isCompactDock = roundedOn && ntb?.rounded_mode !== 'full';
  const cornerRad = roundedOn ? Math.max(4, Math.min(26, ntb?.corner_radius ?? 14)) : 0;
  const mxPreview = roundedOn && !isCompactDock ? Math.max(4, Math.min(28, ntb?.margin_x ?? 8)) : 0;
  const dockPadX = isCompactDock ? Math.max(8, Math.min(28, ntb?.margin_x ?? 10)) : 16;
  const mbPreview = roundedOn ? Math.max(4, Math.min(16, (ntb?.margin_bottom ?? 4) + 3)) : 0;
  const showPillRim = roundedOn && (ntb?.show_pill_border ?? true);
  const icons = ['Start', 'Files', 'Code', 'Web', 'Drop'];

  return (
    <div
      className="relative mb-7 flex h-[176px] flex-col justify-between overflow-hidden rounded-2xl border border-white/[0.08] transition-colors"
      style={{
        background: lightBackdrop
          ? 'linear-gradient(135deg, #ECEEF2 0%, #FFFFFF 55%, #D9DEE7 100%)'
          : 'radial-gradient(85% 95% at 50% 25%, rgba(255,255,255,0.08) 0%, #111115 72%)',
      }}
    >
      {/* Top Diagnostic Strip */}
      <div className="relative z-10 flex items-center justify-between px-4 pt-3">
        <div className="flex items-center gap-2 rounded-full border border-white/[0.10] bg-[#0B0B0E]/80 px-2.5 py-1 backdrop-blur-md">
          <span
            className={`h-1.5 w-1.5 rounded-full ${
              enabled ? 'bg-emerald-400' : 'bg-white/40'
            }`}
          />
          <span className="font-mono text-[10px] uppercase tracking-[0.06em] text-[#D4D4D8]">
            {enabled
              ? `${nativeTbBackend === 'win11_xaml_tap' ? 'Win11 XAML TAP' : 'DWM'} · ${nativeTbState}${roundedOn ? (isCompactDock ? ' · Compact Dock' : ' · Full Pill') : ''}`
              : 'Windows Taskbar · Default'}
          </span>
          {taskbarAutohide && (
            <span className="font-mono text-[9.5px] uppercase text-[#8E8E96]">
              · Auto-Hide
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          {showContrastBadge && (
            <span className="rounded-full border border-emerald-400/35 bg-[#0B0B0E]/85 px-2.5 py-0.5 font-mono text-[9.5px] uppercase text-emerald-300 backdrop-blur-md">
              Contrast Guard Active
            </span>
          )}
          <button
            type="button"
            onClick={() => setLightBackdrop((v) => !v)}
            className="rounded-full border border-white/[0.12] bg-[#0B0B0E]/80 px-2.5 py-0.5 font-mono text-[10px] text-[#D4D4D8] backdrop-blur-md transition hover:border-white/30"
          >
            {lightBackdrop ? 'Dark Backdrop' : 'White Backdrop Test'}
          </button>
        </div>
      </div>

      {/* Simulated Existing Windows 11 Taskbar at Bottom Edge */}
      {isCompactDock ? (
        <div
          className="relative z-10 flex w-full items-center justify-between px-4"
          style={{ marginBottom: `${mbPreview}px` }}
        >
          <div className="w-20" />
          <div
            className="flex h-[44px] items-center gap-2 transition-all duration-200"
            style={{
              paddingLeft: `${dockPadX}px`,
              paddingRight: `${dockPadX}px`,
              borderRadius: `${cornerRad}px`,
              background: barBg,
              backdropFilter: barBlur,
              border: showPillRim ? '1px solid rgba(255,255,255,0.22)' : '1px solid transparent',
            }}
          >
            {icons.map((label, idx) => (
              <div
                key={label}
                className="flex h-7 w-7 items-center justify-center rounded-md border border-white/[0.12] bg-white/[0.10] font-mono text-[10px] font-medium text-[#F4F4F5]"
                title={label}
              >
                {idx === 0 ? '⊞' : label[0]}
              </div>
            ))}
          </div>
          <div className="flex w-20 items-center justify-end gap-2 font-mono text-[10px] text-[#F4F4F5]/90">
            <span>WiFi</span>
            <span>12:04</span>
          </div>
        </div>
      ) : (
        <div
          className="relative z-10 flex h-[44px] items-center justify-between px-4 transition-all duration-200"
          style={{
            marginLeft: `${mxPreview}px`,
            marginRight: `${mxPreview}px`,
            marginBottom: `${mbPreview}px`,
            borderRadius: `${cornerRad}px`,
            background: barBg,
            backdropFilter: barBlur,
            border: showPillRim
              ? '1px solid rgba(255,255,255,0.18)'
              : undefined,
            borderTop: !roundedOn
              ? showLine
                ? '1px solid rgba(255,255,255,0.14)'
                : '1px solid transparent'
              : undefined,
          }}
        >
          {/* Left spacer when centered */}
          {taskbarAlignment === 'center' ? <div className="w-24" /> : null}

          <div
            className={`flex items-center gap-2 ${
              taskbarAlignment === 'left' ? 'justify-start' : 'justify-center'
            }`}
          >
            {icons.map((label, idx) => (
              <div
                key={label}
                className="flex h-7 w-7 items-center justify-center rounded-md border border-white/[0.12] bg-white/[0.10] font-mono text-[10px] font-medium text-[#F4F4F5]"
                title={label}
              >
                {idx === 0 ? '⊞' : label[0]}
              </div>
            ))}
          </div>

          {/* Simulated Windows System Tray */}
          <div className="flex w-24 items-center justify-end gap-2 font-mono text-[10px] text-[#F4F4F5]/90">
            <span>WiFi</span>
            <span>12:04</span>
          </div>
        </div>
      )}
    </div>
  );
};

export const WidgetsPreviewStage: React.FC = () => {
  const studioSkin = useDropStore((s) => s.studioSkin);
  const monoSurface = useDropStore((s) => s.monoSurface);
  const playPaletteId = useDropStore((s) => s.playPaletteId);
  const activeWidgetIds = useDropStore((s) => s.activeWidgetIds);
  const clock24h = useDropStore((s) => s.clock24h);
  const quoteText = useDropStore((s) => s.quoteText);
  const countdownLabel = useDropStore((s) => s.countdownLabel);
  const widgetScales = useDropStore((s) => s.widgetScales);

  const palette = PLAY_PALETTES.find((p) => p.id === playPaletteId) ?? PLAY_PALETTES[0];
  const cardBg =
    studioSkin === 'play'
      ? palette.ink
      : monoSurface === 'paper'
        ? '#F3F2EC'
        : monoSurface === 'smoke'
          ? 'rgba(28, 28, 34, 0.85)'
          : '#0D0D10';
  const cardFg =
    studioSkin === 'play'
      ? palette.paper
      : monoSurface === 'paper'
        ? '#09090B'
        : '#F4F4F5';
  const accent = studioSkin === 'play' ? palette.accent : '#FFFFFF';

  const now = new Date();
  const timeText = clock24h
    ? `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`
    : now.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', hour12: true });

  const shown = activeWidgetIds.slice(0, 4);

  return (
    <div className="studio-dot-grid relative mb-7 flex h-[196px] items-center justify-center gap-3.5 overflow-hidden rounded-2xl border border-white/[0.08] px-5">
      <div className="absolute top-3 left-4 font-mono text-[10.5px] uppercase tracking-[0.08em] text-[#686870]">
        {activeWidgetIds.length} active · {studioSkin} ({studioSkin === 'mono' ? monoSurface : palette.name})
      </div>

      {shown.length === 0 ? (
        <div className="text-[13px] text-[#686870]">
          Enable any widget below to preview it on desktop
        </div>
      ) : (
        shown.map((wid) => {
          const scale = widgetScales[wid] ?? 1.0;
          return (
            <div
              key={wid}
              className="flex min-w-[138px] max-w-[172px] flex-col justify-between rounded-xl border border-white/[0.1] px-3.5 py-3 transition-transform"
              style={{
                backgroundColor: cardBg,
                color: cardFg,
                transform: `scale(${Math.min(1.06, Math.max(0.85, scale))})`,
              }}
            >
              <div className="font-mono text-[9.5px] uppercase tracking-[0.08em] opacity-60">
                {wid.replace('drop-', '')}
              </div>
              {wid === 'drop-clock' || wid === 'drop-mond' || wid === 'drop-nothing' ? (
                <div className="tabular-nums mt-1.5 text-[24px] font-semibold tracking-tight">
                  {timeText}
                </div>
              ) : wid === 'drop-quote' ? (
                <div className="mt-1.5 line-clamp-2 text-[11.5px] leading-snug opacity-90">
                  "{quoteText}"
                </div>
              ) : wid === 'drop-countdown' ? (
                <div className="mt-1.5">
                  <div className="tabular-nums text-[20px] font-semibold" style={{ color: accent }}>
                    D-14
                  </div>
                  <div className="truncate text-[10px] opacity-70">{countdownLabel}</div>
                </div>
              ) : wid.includes('visualizer') ? (
                <div className="mt-2 flex h-7 items-end gap-1">
                  {[40, 75, 55, 95, 65, 85, 50, 70].map((pct, i) => (
                    <span
                      key={i}
                      className="flex-1 rounded-full"
                      style={{ height: `${pct}%`, backgroundColor: accent }}
                    />
                  ))}
                </div>
              ) : (
                <div className="tabular-nums mt-2 text-[15px] font-medium" style={{ color: accent }}>
                  Live Ready
                </div>
              )}
            </div>
          );
        })
      )}
    </div>
  );
};

export const WallpaperHeroStage: React.FC = () => {
  const packs = useDropStore((s) => s.packs);
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const activeWallpaperPath = useDropStore((s) => s.activeWallpaperPath);
  const mediaKind = useDropStore((s) => s.mediaKind);
  const videoWidth = useDropStore((s) => s.videoWidth);
  const videoHeight = useDropStore((s) => s.videoHeight);
  const fpsCap = useDropStore((s) => s.fpsCap);
  const paused = useDropStore((s) => s.paused);
  const mutedDefault = useDropStore((s) => s.mutedDefault);
  const togglePause = useDropStore((s) => s.togglePause);
  const nextWallpaper = useDropStore((s) => s.nextWallpaper);
  const updatePlaybackSettings = useDropStore((s) => s.updatePlaybackSettings);
  const importMediaFromDialog = useDropStore((s) => s.importMediaFromDialog);

  const videoRef = useRef<HTMLVideoElement | null>(null);
  const [mediaError, setMediaError] = useState(false);

  const activePack = packs.find((p) => p.slug === activePackSlug) ?? packs[0];
  const isImage =
    mediaKind === 'image' ||
    /\.(png|jpe?g|webp|bmp)$/i.test(activeWallpaperPath || '');
  const localSrc =
    activeWallpaperPath && isTauriRuntime()
      ? convertFileSrc(activeWallpaperPath)
      : '';

  useEffect(() => {
    setMediaError(false);
  }, [activeWallpaperPath]);

  useEffect(() => {
    const el = videoRef.current;
    if (!el) return;
    if (paused || document.hidden) {
      el.pause();
    } else {
      void el.play().catch(() => null);
    }
  }, [paused, localSrc]);

  const resBadge =
    isImage
      ? 'Static Image'
      : videoHeight >= 2160
        ? `4K · ${fpsCap} FPS`
        : videoHeight >= 1440
          ? `1440P · ${fpsCap} FPS`
          : videoWidth > 0
            ? `1080P · ${fpsCap} FPS`
            : `${activePack?.pc_resolution ?? '1080P'} · ${fpsCap} FPS`;

  const activeName = activeWallpaperPath
    ? activeWallpaperPath.split(/[\\/]/).pop() ?? activePack?.title ?? 'Wallpaper'
    : activePack?.title ?? 'Solitude';

  return (
    <div className="relative mb-6 h-[210px] w-full overflow-hidden rounded-2xl border border-white/[0.08] bg-[#111115]">
      {localSrc && !mediaError ? (
        isImage ? (
          <img
            src={localSrc}
            alt={activeName}
            onError={() => setMediaError(true)}
            className="absolute inset-0 h-full w-full object-cover"
          />
        ) : (
          <video
            ref={videoRef}
            src={localSrc}
            muted
            loop
            playsInline
            autoPlay={!paused}
            onError={() => setMediaError(true)}
            className="absolute inset-0 h-full w-full object-cover"
          />
        )
      ) : (
        <PackArtwork slug={activePack?.slug ?? 'solitude'} className="h-full w-full" />
      )}

      {/* Top mini Drop Island + subtle scrim */}
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#09090B]/90 via-transparent to-[#09090B]/40" />
      <div className="pointer-events-none absolute top-0 left-1/2 h-[18px] w-[108px] -translate-x-1/2 rounded-b-xl border-x border-b border-white/15 bg-[#08080A]/90" />

      {/* Top badges */}
      <div className="absolute top-3.5 left-4 flex items-center gap-2">
        <span className="tabular-nums rounded-full border border-white/10 bg-[#09090B]/75 px-2.5 py-0.5 font-mono text-[10.5px] text-[#F4F4F5] backdrop-blur-md">
          {resBadge}
        </span>
      </div>

      <div className="absolute top-3.5 right-4">
        <button
          type="button"
          onClick={() => void importMediaFromDialog()}
          className="inline-flex items-center gap-1.5 rounded-full bg-white px-3 py-1 text-[11.5px] font-semibold text-[#09090B] transition hover:bg-zinc-200"
        >
          <Plus className="h-3.5 w-3.5" />
          <span>Add Media</span>
        </button>
      </div>

      {/* Bottom status + quick controls */}
      <div className="absolute inset-x-4 bottom-3.5 flex items-end justify-between gap-4">
        <div className="min-w-0">
          <div className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#8E8E96]">
            Active Desktop
          </div>
          <div className="truncate text-[16px] font-semibold tracking-[-0.01em] text-[#F4F4F5]">
            {activeName}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            onClick={() => void togglePause()}
            className="inline-flex items-center gap-1.5 rounded-full border border-white/12 bg-[#09090B]/80 px-3 py-1.5 text-[11.5px] font-medium text-[#F4F4F5] backdrop-blur-md transition hover:border-white/25"
          >
            {paused ? <Play className="h-3 w-3" /> : <Pause className="h-3 w-3" />}
            <span>{paused ? 'Resume' : 'Pause'}</span>
          </button>

          <button
            type="button"
            onClick={() => void nextWallpaper()}
            className="inline-flex items-center gap-1 rounded-full border border-white/12 bg-[#09090B]/80 px-2.5 py-1.5 text-[11.5px] font-medium text-[#F4F4F5] backdrop-blur-md transition hover:border-white/25"
            title="Next wallpaper in playlist"
          >
            <SkipForward className="h-3 w-3" />
          </button>

          <button
            type="button"
            onClick={() => void updatePlaybackSettings({ muted: !mutedDefault })}
            className="inline-flex items-center justify-center rounded-full border border-white/12 bg-[#09090B]/80 p-1.5 text-[#F4F4F5] backdrop-blur-md transition hover:border-white/25"
            title={mutedDefault ? 'Unmute wallpaper audio' : 'Mute wallpaper audio'}
          >
            {mutedDefault ? (
              <VolumeX className="h-3.5 w-3.5 text-[#8E8E96]" />
            ) : (
              <Volume2 className="h-3.5 w-3.5" />
            )}
          </button>
        </div>
      </div>
    </div>
  );
};
