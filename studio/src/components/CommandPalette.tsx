import React, { useEffect, useMemo, useState } from 'react';
import { Layers, Search, SlidersHorizontal, Sparkles, X } from 'lucide-react';
import { SEARCHABLE_SETTINGS } from '../lib/settingsIndex';
import { useDropStore } from '../store/useDropStore';

export const CommandPalette: React.FC = () => {
  const open = useDropStore((s) => s.searchOpen);
  const setOpen = useDropStore((s) => s.setSearchOpen);
  const importedMedia = useDropStore((s) => s.importedMedia);
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const cloudWidgets = useDropStore((s) => s.cloudWidgets);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const jumpToSetting = useDropStore((s) => s.jumpToSetting);
  const setCloudStoreOpen = useDropStore((s) => s.setCloudStoreOpen);

  const [query, setQuery] = useState('');

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setOpen(!open);
      } else if (e.key === 'Escape' && open) {
        setOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, setOpen]);

  const q = query.trim().toLowerCase();

  const matchingSettings = useMemo(() => {
    const list = !q
      ? SEARCHABLE_SETTINGS.slice(0, 5)
      : SEARCHABLE_SETTINGS.filter(
          (item) =>
            item.label.toLowerCase().includes(q) ||
            item.keywords.toLowerCase().includes(q) ||
            item.section.toLowerCase().includes(q),
        );
    return list.slice(0, 6);
  }, [q]);

  const matchingLocal = useMemo(() => {
    if (!q) return importedMedia.slice(0, 4);
    return importedMedia
      .filter((m) => m.filename.toLowerCase().includes(q))
      .slice(0, 5);
  }, [importedMedia, q]);

  const matchingWidgets = useMemo(() => {
    if (!q) return cloudWidgets.slice(0, 4);
    return cloudWidgets
      .filter(
        (w) =>
          w.name.toLowerCase().includes(q) ||
          w.slug.toLowerCase().includes(q) ||
          w.description.toLowerCase().includes(q),
      )
      .slice(0, 5);
  }, [cloudWidgets, q]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-scrim pt-20"
      onClick={() => setOpen(false)}
    >
      <div
        className="animate-modal-pop w-full max-w-xl overflow-hidden rounded-[2px] border border-line bg-paper"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-line px-5 py-4">
          <Search className="h-4 w-4 text-mute" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search settings, wallpapers and widgets"
            className="flex-1 bg-transparent text-title text-ink outline-none focus-visible:outline-none"
          />
          <button
            type="button"
            aria-label="Close"
            onClick={() => setOpen(false)}
            className="rounded-[2px] p-1 text-mute hover:text-ink"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-96 overflow-y-auto p-3 space-y-4">
          {matchingSettings.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-caption font-medium text-mute">
                Settings
              </div>
              <div className="space-y-0.5">
                {matchingSettings.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => {
                      jumpToSetting(item.tab, item.id);
                      setOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-[2px] px-2.5 py-2 text-left transition hover:bg-wash"
                  >
                    <div className="flex items-center gap-2.5">
                      <SlidersHorizontal className="h-3.5 w-3.5 text-mute" />
                      <span className="text-body font-medium text-ink">
                        {item.label}
                      </span>
                    </div>
                    <span className="text-caption text-mute">{item.section}</span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingLocal.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-caption font-medium text-mute">
                Your Wallpapers
              </div>
              <div className="space-y-0.5">
                {matchingLocal.map((item) => (
                  <button
                    key={item.path}
                    type="button"
                    onClick={() => {
                      setActiveTab('wallpapers');
                      void applyLocalMediaWallpaper(item.path, item.filename);
                      setOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-[2px] px-2.5 py-2 text-left transition hover:bg-wash"
                  >
                    <div className="flex items-center gap-2.5">
                      <Sparkles className="h-3.5 w-3.5 text-mute" />
                      <span className="text-body font-medium text-ink">
                        {item.filename}
                      </span>
                    </div>
                    <span className="text-caption text-mute">
                      {item.media_type}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingWidgets.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-caption font-medium text-mute">
                Widgets
              </div>
              <div className="space-y-0.5">
                {matchingWidgets.map((w) => (
                  <button
                    key={w.id}
                    type="button"
                    onClick={() => {
                      jumpToSetting('widgets', 'row-widget-grid');
                      setCloudStoreOpen(false);
                      setOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-[2px] px-2.5 py-2 text-left transition hover:bg-wash"
                  >
                    <div className="flex items-center gap-2.5">
                      <Layers className="h-3.5 w-3.5 text-mute" />
                      <span className="text-body font-medium text-ink">
                        {w.name}
                      </span>
                    </div>
                    <span className="text-caption text-mute">{w.category}</span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingSettings.length === 0 &&
            matchingLocal.length === 0 &&
            matchingWidgets.length === 0 && (
              <div className="py-8 text-center text-body text-mute">
                No matches for "{query}"
              </div>
            )}
        </div>
      </div>
    </div>
  );
};
