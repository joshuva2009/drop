import React from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';
import { PackArtwork } from './PackArtwork';

export const SURFACE_STYLES: Record<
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
  pearl: { bg: '#E8EAED', border: 'rgba(0,0,0,0.12)', text: '#15181C', muted: '#555A62' },
  sand: { bg: '#E6DCCB', border: 'rgba(0,0,0,0.12)', text: '#1D1710', muted: '#5E5344' },
  sage: { bg: '#D3DCCF', border: 'rgba(0,0,0,0.12)', text: '#141A13', muted: '#4C574A' },
  blush: { bg: '#F1DEDB', border: 'rgba(0,0,0,0.12)', text: '#1F1313', muted: '#6B5150' },
  slate: { bg: '#1E252E', border: 'rgba(255,255,255,0.14)', text: '#F3F6FA', muted: '#9DA9B8' },
  ocean: { bg: '#08212A', border: 'rgba(255,255,255,0.14)', text: '#EEFAFC', muted: '#8DB4BF' },
  espresso: { bg: '#211712', border: 'rgba(255,255,255,0.14)', text: '#FBF4EE', muted: '#BFA897' },
  wine: { bg: '#2C0F18', border: 'rgba(255,255,255,0.14)', text: '#FFF3F5', muted: '#D0A3AE' },
  plum: { bg: '#1E152B', border: 'rgba(255,255,255,0.14)', text: '#F8F4FF', muted: '#B5A5CC' },
  olive: { bg: '#1D2013', border: 'rgba(255,255,255,0.14)', text: '#F8F9EF', muted: '#B3B899' },
  sync: { bg: '#0D0D10', border: 'rgba(255,255,255,0.16)', text: '#F4F4F5', muted: '#8E8E96' },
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
    <div className="studio-dot-grid relative mb-12 flex h-[240px] items-center justify-center gap-3.5 overflow-hidden px-5">
      <div className="absolute top-3 left-4 text-caption text-mute">
        {activeWidgetIds.length} active · {studioSkin} ({studioSkin === 'mono' ? monoSurface : palette.name})
      </div>

      {shown.length === 0 ? (
        <div className="text-body text-mute">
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

/** The wallpaper on the desktop right now, as a still picture. */
export const DesktopPicture: React.FC<{ className?: string }> = ({ className = '' }) => {
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const activeWallpaperPath = useDropStore((s) => s.activeWallpaperPath);
  const importedMedia = useDropStore((s) => s.importedMedia);
  const mediaThumbnails = useDropStore((s) => s.mediaThumbnails);

  const own = importedMedia.find((m) => m.path === activeWallpaperPath);
  const file = own && (own.media_type === 'video' ? mediaThumbnails[own.path] : own.path);
  return file && isTauriRuntime() ? (
    <img src={convertFileSrc(file)} alt="" className={`object-cover ${className}`} />
  ) : (
    <PackArtwork slug={activePackSlug} className={className} />
  );
};
