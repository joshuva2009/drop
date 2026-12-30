import React, { useEffect, useMemo, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { ArrowLeft, ArrowRight } from 'lucide-react';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';
import { ActionButton } from './SettingRow';

interface GalleryItem {
  key: string;
  title: string;
  path: string;
  isImage: boolean;
}

const ARROW =
  'flex h-14 w-14 items-center justify-center rounded-full border border-ink transition-colors hover:bg-ink hover:text-paper';

/** One wallpaper at a time, with its neighbours peeking in from the window edges. */
export const WallpaperGallery: React.FC = () => {
  const importedMedia = useDropStore((s) => s.importedMedia);
  const mediaThumbnails = useDropStore((s) => s.mediaThumbnails);
  const activeWallpaperPath = useDropStore((s) => s.activeWallpaperPath);
  const coreConnected = useDropStore((s) => s.coreConnected);
  const paused = useDropStore((s) => s.paused);
  const togglePause = useDropStore((s) => s.togglePause);
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const importMediaFromDialog = useDropStore((s) => s.importMediaFromDialog);

  const items = useMemo<GalleryItem[]>(
    () =>
      importedMedia.map((m) => ({
        key: m.path,
        title: m.filename.replace(/\.[^.]+$/, ''),
        path: m.path,
        isImage: m.media_type !== 'video',
      })),
    [importedMedia],
  );

  const activeKey = activeWallpaperPath ?? items[0]?.key ?? '';
  const [currentKey, setCurrentKey] = useState(activeKey);

  useEffect(() => {
    if (activeKey) setCurrentKey(activeKey);
  }, [activeKey]);

  const index = Math.max(
    0,
    items.findIndex((i) => i.key === currentKey),
  );
  const current = items[index];
  if (!current) return null;

  const count = items.length;
  const go = (step: number) => setCurrentKey(items[(index + step + count) % count].key);

  const isActive = current.key === activeWallpaperPath;

  const status = !coreConnected
    ? 'Drop’s engine is offline'
    : isActive
      ? paused
        ? 'paused on your desktop'
        : 'on your desktop now'
      : '';

  const picture = (item: GalleryItem, live: boolean) => {
    const src = (p?: string) => (p && isTauriRuntime() ? convertFileSrc(p) : null);
    if (live && !item.isImage && src(item.path)) {
      return (
        <video
          src={src(item.path) ?? undefined}
          muted
          loop
          playsInline
          autoPlay={!paused}
          className="h-full w-full object-cover"
        />
      );
    }
    const thumb = src(item.isImage ? item.path : (mediaThumbnails[item.path ?? ''] ?? undefined));
    return thumb ? (
      <img src={thumb} alt="" draggable={false} className="h-full w-full object-cover" />
    ) : (
      <span className="flex h-full w-full items-center justify-center bg-wash text-title text-mute">
        {item.title}
      </span>
    );
  };

  return (
    <section
      aria-roledescription="carousel"
      aria-label="Wallpapers"
      onKeyDown={(e) => {
        if (e.key === 'ArrowLeft') go(-1);
        else if (e.key === 'ArrowRight') go(1);
      }}
      className="mb-16"
    >
      <div className="gallery relative -mx-14 mt-4">
        {items.map((item, i) => {
          // Shortest way round, so the last picture sits to the left of the first.
          let d = (i - index + count) % count;
          if (d > count / 2) d -= count;
          const near = Math.abs(d) === 1;
          const isCurrent = d === 0;
          return (
            <button
              key={item.key}
              type="button"
              className="gallery-item bg-wash"
              style={{ '--d': d } as React.CSSProperties}
              data-current={isCurrent}
              data-near={near}
              tabIndex={isCurrent ? 0 : -1}
              aria-hidden={!isCurrent}
              aria-label={`Show ${item.title}`}
              disabled={!isCurrent && !near}
              onClick={() => {
                if (!isCurrent) setCurrentKey(item.key);
              }}
            >
              {picture(item, isCurrent)}
            </button>
          );
        })}
      </div>

      <div className="mt-11 grid grid-cols-[1fr_minmax(0,auto)_1fr] items-center gap-6">
        <div className="flex gap-3">
          <button type="button" className={ARROW} aria-label="Previous wallpaper" onClick={() => go(-1)}>
            <ArrowLeft className="h-5 w-5" strokeWidth={1.5} />
          </button>
          <button type="button" className={ARROW} aria-label="Next wallpaper" onClick={() => go(1)}>
            <ArrowRight className="h-5 w-5" strokeWidth={1.5} />
          </button>
        </div>

        <div aria-live="polite" className="min-w-0 text-center">
          <h1 className="truncate pb-1 font-display text-hero leading-[1.05] tracking-[-0.013em]">
            {current.title}
          </h1>
          <p className="mt-1 text-title text-mute tabular-nums">
            {index + 1} of {count}
            {status && `, ${status}`}
          </p>
        </div>

        <div className="flex items-center justify-end gap-1">
          <ActionButton variant="ghost" onClick={() => void importMediaFromDialog()}>
            Add
          </ActionButton>
          {isActive && coreConnected ? (
            <ActionButton variant="primary" className="h-14 min-w-28" onClick={() => void togglePause()}>
              {paused ? 'Resume' : 'Pause'}
            </ActionButton>
          ) : (
            <ActionButton
              variant="primary"
              className="h-14 min-w-28"
              onClick={() => void applyLocalMediaWallpaper(current.path, current.title)}
            >
              Use this
            </ActionButton>
          )}
        </div>
      </div>
    </section>
  );
};
