import React, { useEffect, useMemo, useState } from 'react';
import { Layers, Search, SlidersHorizontal, Sparkles, X } from 'lucide-react';
import { SEARCHABLE_SETTINGS } from '../lib/settingsIndex';
import { useDropStore } from '../store/useDropStore';

export const CommandPalette: React.FC = () => {
  const open = useDropStore((s) => s.searchOpen);
  const setOpen = useDropStore((s) => s.setSearchOpen);
  const packs = useDropStore((s) => s.packs);
  const cloudWidgets = useDropStore((s) => s.cloudWidgets);
  const setInspectorPack = useDropStore((s) => s.setInspectorPack);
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

  const matchingPacks = useMemo(() => {
    if (!q) return packs.slice(0, 4);
    return packs
      .filter(
        (p) =>
          p.title.toLowerCase().includes(q) ||
          p.subtitle.toLowerCase().includes(q) ||
          p.tags.some((t) => t.toLowerCase().includes(q)),
      )
      .slice(0, 5);
  }, [packs, q]);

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
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/60 pt-20 backdrop-blur-[2px]"
      onClick={() => setOpen(false)}
    >
      <div
        className="animate-modal-pop w-full max-w-xl overflow-hidden rounded-2xl border border-white/[0.08] bg-[#111115]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-white/[0.07] px-4 py-3">
          <Search className="h-4 w-4 text-[#686870]" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to setting, wallpaper, or widget…"
            className="flex-1 bg-transparent text-[13.5px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
          />
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="rounded-md p-1 text-[#686870] hover:text-[#F4F4F5]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-96 overflow-y-auto p-3 space-y-4">
          {matchingSettings.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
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
                    className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[#1A1A1F]"
                  >
                    <div className="flex items-center gap-2.5">
                      <SlidersHorizontal className="h-3.5 w-3.5 text-[#8E8E96]" />
                      <span className="text-[13px] font-medium text-[#F4F4F5]">
                        {item.label}
                      </span>
                    </div>
                    <span className="text-[11px] text-[#686870]">{item.section}</span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingPacks.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
                Wallpapers
              </div>
              <div className="space-y-0.5">
                {matchingPacks.map((pack) => (
                  <button
                    key={pack.id}
                    type="button"
                    onClick={() => {
                      setActiveTab('wallpapers');
                      setInspectorPack(pack);
                      setOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[#1A1A1F]"
                  >
                    <div className="flex items-center gap-2.5">
                      <Sparkles className="h-3.5 w-3.5 text-[#8E8E96]" />
                      <span className="text-[13px] font-medium text-[#F4F4F5]">
                        {pack.title}
                      </span>
                      <span className="font-mono text-[10px] uppercase text-[#686870]">
                        {pack.skin}
                      </span>
                    </div>
                    <span className="font-mono text-[11px] text-[#686870]">
                      {pack.pc_resolution}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingWidgets.length > 0 && (
            <div>
              <div className="px-2 pb-1.5 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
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
                    className="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left transition hover:bg-[#1A1A1F]"
                  >
                    <div className="flex items-center gap-2.5">
                      <Layers className="h-3.5 w-3.5 text-[#8E8E96]" />
                      <span className="text-[13px] font-medium text-[#F4F4F5]">
                        {w.name}
                      </span>
                    </div>
                    <span className="text-[11px] text-[#686870]">{w.category}</span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {matchingSettings.length === 0 &&
            matchingPacks.length === 0 &&
            matchingWidgets.length === 0 && (
              <div className="py-8 text-center text-[13px] text-[#686870]">
                No matches for "{query}"
              </div>
            )}
        </div>
      </div>
    </div>
  );
};
