import React, { useMemo, useRef } from 'react';
import {
  Activity,
  Bot,
  Gamepad2,
  Image as ImageIcon,
  Keyboard,
  LayoutGrid,
  Mic,
  Palette,
  PanelBottom,
  Pause,
  Play,
  Radio,
  Search,
  Settings,
  Sparkles,
  Wrench,
  X,
} from 'lucide-react';
import { NAV_ITEMS, SEARCHABLE_SETTINGS } from '../lib/settingsIndex';
import { useDropStore } from '../store/useDropStore';
import type { NavTab } from '../types/drop';

const NAV_ICONS: Record<NavTab, React.FC<{ className?: string }>> = {
  wallpapers: ImageIcon,
  appearance: Palette,
  island: Sparkles,
  taskbar: PanelBottom,
  widgets: LayoutGrid,
  calls: Mic,
  streaming: Radio,
  gaming: Gamepad2,
  agents: Bot,
  tools: Wrench,
  keys: Keyboard,
  general: Settings,
};

export const Sidebar: React.FC = () => {
  const activeTab = useDropStore((s) => s.activeTab);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const sidebarQuery = useDropStore((s) => s.sidebarQuery);
  const setSidebarQuery = useDropStore((s) => s.setSidebarQuery);
  const jumpToSetting = useDropStore((s) => s.jumpToSetting);
  const packs = useDropStore((s) => s.packs);
  const cloudWidgets = useDropStore((s) => s.cloudWidgets);
  const setInspectorPack = useDropStore((s) => s.setInspectorPack);

  const coreConnected = useDropStore((s) => s.coreConnected);
  const engineState = useDropStore((s) => s.engineState);
  const paused = useDropStore((s) => s.paused);
  const privateMb = useDropStore((s) => s.privateMb);
  const videoWidth = useDropStore((s) => s.videoWidth);
  const videoHeight = useDropStore((s) => s.videoHeight);
  const mediaKind = useDropStore((s) => s.mediaKind);
  const togglePause = useDropStore((s) => s.togglePause);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const q = sidebarQuery.trim().toLowerCase();

  const searchResults = useMemo(() => {
    if (!q) return null;
    const matchedSettings = SEARCHABLE_SETTINGS.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q) ||
        item.section.toLowerCase().includes(q),
    ).slice(0, 7);

    const matchedPacks = packs
      .filter(
        (p) =>
          p.title.toLowerCase().includes(q) ||
          p.tags.some((t) => t.toLowerCase().includes(q)),
      )
      .slice(0, 4);

    const matchedWidgets = cloudWidgets
      .filter(
        (w) =>
          w.name.toLowerCase().includes(q) ||
          w.slug.toLowerCase().includes(q) ||
          w.description.toLowerCase().includes(q),
      )
      .slice(0, 5);

    return { matchedSettings, matchedPacks, matchedWidgets };
  }, [q, packs, cloudWidgets]);

  const statusDotClass = !coreConnected
    ? 'bg-zinc-600'
    : engineState === 'paused_cold'
      ? 'bg-zinc-400'
      : paused
        ? 'bg-amber-400'
        : 'bg-emerald-400';

  const statusLabel = !coreConnected
    ? 'Engine offline'
    : engineState === 'paused_cold'
      ? 'Cold pause'
      : paused
        ? 'Paused · 0% GPU'
        : 'Active';

  const resBadge =
    !coreConnected
      ? 'Offline'
      : mediaKind === 'image'
        ? 'Image'
        : videoHeight >= 2160
          ? '4K'
          : videoHeight >= 1440
            ? '1440P'
            : videoWidth > 0
              ? '1080P'
              : 'Idle';

  const ramText = coreConnected ? `${Math.round(privateMb)} MB` : '0 MB';

  return (
    <aside className="flex h-full w-[228px] shrink-0 flex-col border-r border-white/[0.07] bg-[#0D0D10]">
      {/* Search settings pill */}
      <div className="px-3 pt-3 pb-2">
        <div className="relative flex items-center rounded-full border border-white/[0.08] bg-[#141418] px-3 py-1.5 focus-within:border-white/25">
          <Search className="h-3.5 w-3.5 shrink-0 text-[#686870]" />
          <input
            ref={inputRef}
            type="text"
            value={sidebarQuery}
            onChange={(e) => setSidebarQuery(e.target.value)}
            placeholder="Search settings"
            className="ml-2 w-full bg-transparent text-[12.5px] text-[#F4F4F5] placeholder-[#686870] focus:outline-none"
          />
          {sidebarQuery ? (
            <button
              type="button"
              onClick={() => setSidebarQuery('')}
              className="ml-1 text-[#686870] hover:text-[#F4F4F5]"
              aria-label="Clear search"
            >
              <X className="h-3 w-3" />
            </button>
          ) : (
            <kbd className="ml-1 shrink-0 font-mono text-[10px] text-[#686870]">
              ^K
            </kbd>
          )}
        </div>
      </div>

      {/* Scrollable Navigation or Live Search Results */}
      <nav className="flex-1 overflow-y-auto px-2.5 py-1.5">
        {searchResults ? (
          <div className="space-y-3 py-1">
            {searchResults.matchedSettings.length === 0 &&
            searchResults.matchedPacks.length === 0 &&
            searchResults.matchedWidgets.length === 0 ? (
              <div className="px-2 py-4 text-[12px] text-[#686870]">
                No matches for "{sidebarQuery}"
              </div>
            ) : (
              <>
                {searchResults.matchedSettings.length > 0 && (
                  <div>
                    <div className="px-2 pb-1 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
                      Settings
                    </div>
                    <div className="space-y-0.5">
                      {searchResults.matchedSettings.map((item) => (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => {
                            jumpToSetting(item.tab, item.id);
                            setSidebarQuery('');
                          }}
                          className="flex w-full flex-col rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#1A1A1F]"
                        >
                          <span className="truncate text-[12.5px] font-medium text-[#F4F4F5]">
                            {item.label}
                          </span>
                          <span className="text-[11px] text-[#686870]">
                            {item.section}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {searchResults.matchedPacks.length > 0 && (
                  <div>
                    <div className="px-2 pb-1 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
                      Wallpapers
                    </div>
                    <div className="space-y-0.5">
                      {searchResults.matchedPacks.map((pack) => (
                        <button
                          key={pack.id}
                          type="button"
                          onClick={() => {
                            setActiveTab('wallpapers');
                            setInspectorPack(pack);
                            setSidebarQuery('');
                          }}
                          className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#1A1A1F]"
                        >
                          <span className="truncate text-[12.5px] font-medium text-[#F4F4F5]">
                            {pack.title}
                          </span>
                          <span className="font-mono text-[10px] text-[#686870]">
                            {pack.pc_resolution}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {searchResults.matchedWidgets.length > 0 && (
                  <div>
                    <div className="px-2 pb-1 text-[10px] font-medium uppercase tracking-[0.08em] text-[#686870]">
                      Widgets
                    </div>
                    <div className="space-y-0.5">
                      {searchResults.matchedWidgets.map((w) => (
                        <button
                          key={w.id}
                          type="button"
                          onClick={() => {
                            jumpToSetting('widgets', 'row-widget-grid');
                            setSidebarQuery('');
                          }}
                          className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#1A1A1F]"
                        >
                          <span className="truncate text-[12.5px] font-medium text-[#F4F4F5]">
                            {w.name}
                          </span>
                          <span className="text-[10px] text-[#686870]">
                            {w.category}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}
              </>
            )}
          </div>
        ) : (
          <div className="space-y-0.5">
            {NAV_ITEMS.map((item) => {
              const Icon = NAV_ICONS[item.id];
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActiveTab(item.id)}
                  className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-[13.5px] font-medium transition-colors duration-150 ${
                    active
                      ? 'bg-[#1A1A1F] text-[#F4F4F5]'
                      : 'text-[#8E8E96] hover:bg-white/[0.03] hover:text-[#F4F4F5]'
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    <Icon
                      className={`h-4 w-4 shrink-0 ${
                        active ? 'text-[#F4F4F5]' : 'text-[#8E8E96]'
                      }`}
                    />
                    <span>{item.label}</span>
                  </span>
                  {active && (
                    <span className="h-[5px] w-[5px] rounded-full bg-[#3B82F6]" />
                  )}
                </button>
              );
            })}
          </div>
        )}
      </nav>

      {/* Pinned Engine Status Footer */}
      <div className="border-t border-white/[0.07] p-2.5">
        <div className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-[#111115] px-3 py-2">
          <button
            type="button"
            onClick={() => setActiveTab('general')}
            className="min-w-0 text-left"
            title="View GPU & memory telemetry"
          >
            <div className="flex items-center gap-1.5">
              <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${statusDotClass}`} />
              <span className="truncate text-[11.5px] font-medium text-[#F4F4F5]">
                {statusLabel}
              </span>
            </div>
            <div className="tabular-nums mt-0.5 flex items-center gap-1 font-mono text-[10.5px] text-[#8E8E96]">
              <Activity className="h-2.5 w-2.5 text-[#686870]" />
              <span>
                {resBadge} · {ramText}
              </span>
            </div>
          </button>

          <button
            type="button"
            disabled={!coreConnected}
            onClick={() => void togglePause()}
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full border border-white/[0.08] bg-[#1A1A1F] text-[#F4F4F5] transition hover:border-white/25 hover:bg-white hover:text-[#09090B] disabled:opacity-35"
            aria-label={paused ? 'Resume live wallpaper' : 'Pause live wallpaper'}
            title={paused ? 'Resume live wallpaper' : 'Pause live wallpaper'}
          >
            {paused ? (
              <Play className="h-3 w-3 translate-x-[0.5px]" fill="currentColor" />
            ) : (
              <Pause className="h-3 w-3" fill="currentColor" />
            )}
          </button>
        </div>
      </div>
    </aside>
  );
};
