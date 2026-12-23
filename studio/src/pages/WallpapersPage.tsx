import React, { useEffect, useMemo, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { Bookmark, Check, Info, ListPlus, Plus, Trash2 } from 'lucide-react';
import { CreatorAdminTab } from '../components/CreatorAdminTab';
import { CreatorUploadTab } from '../components/CreatorUploadTab';
import { ExploreWallpapersTab } from '../components/ExploreWallpapersTab';
import { PackArtwork } from '../components/PackArtwork';
import { WallpaperHeroStage } from '../components/LivePreviewStage';
import {
  ActionButton,
  PageHeader,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { getSupabase, type CreatorProfile } from '../lib/cloudCatalog';
import { selectPackVideoUrl } from '../lib/quality';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';
import type { FilterCategory, SetupPack } from '../types/drop';

type BrowserTab = 'all' | 'library' | 'local' | 'playlist' | 'explore' | 'upload' | 'admin';

const CATEGORY_PILLS: FilterCategory[] = ['All', 'Mono', 'Play', 'Focus', 'Study'];

const PackTile: React.FC<{
  pack: SetupPack;
  isActive: boolean;
  isApplying: boolean;
  isBookmarked: boolean;
  tierLabel: string;
  onApply: () => void;
  onInspect: () => void;
  onBookmark: () => void;
}> = ({
  pack,
  isActive,
  isApplying,
  isBookmarked,
  tierLabel,
  onApply,
  onInspect,
  onBookmark,
}) => {
  const [hovered, setHovered] = useState(false);

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="group flex flex-col"
    >
      <div
        onClick={onInspect}
        className={`relative aspect-video w-full cursor-pointer overflow-hidden rounded-xl border bg-[#111115] transition-all duration-200 ${
          isActive
            ? 'border-white/40'
            : 'border-white/[0.08] hover:border-white/20'
        }`}
      >
        <PackArtwork
          slug={pack.slug}
          animated
          className="h-full w-full transition-transform duration-300 group-hover:scale-[1.015]"
        />

        {hovered && pack.pc_preview_url && (
          <video
            src={pack.pc_preview_url}
            muted
            loop
            playsInline
            autoPlay
            className="absolute inset-0 h-full w-full object-cover"
          />
        )}

        <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/75 via-transparent to-black/25" />

        {/* Top badges */}
        <div className="absolute top-2.5 left-2.5 flex items-center gap-1.5">
          {isActive && (
            <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[#09090B]">
              <Check className="h-3 w-3 stroke-[2.5]" />
            </span>
          )}
          <span className="rounded-full border border-white/10 bg-[#09090B]/70 px-2 py-0.5 font-mono text-[9.5px] uppercase tracking-[0.06em] text-[#F4F4F5] backdrop-blur-md">
            {pack.skin}
          </span>
        </div>

        <div className="absolute top-2.5 right-2.5 flex items-center gap-1 opacity-0 transition group-hover:opacity-100">
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onBookmark();
            }}
            className="flex h-6 w-6 items-center justify-center rounded-full border border-white/15 bg-[#09090B]/80 text-[#F4F4F5] hover:border-white/35"
            aria-label="Bookmark pack"
          >
            <Bookmark
              className="h-3 w-3"
              fill={isBookmarked ? 'currentColor' : 'none'}
            />
          </button>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onInspect();
            }}
            className="flex h-6 w-6 items-center justify-center rounded-full border border-white/15 bg-[#09090B]/80 text-[#F4F4F5] hover:border-white/35"
            aria-label="Inspect pack"
          >
            <Info className="h-3 w-3" />
          </button>
        </div>

        {/* Apply Pill */}
        <div className="absolute right-2.5 bottom-2.5">
          <button
            type="button"
            disabled={isApplying}
            onClick={(e) => {
              e.stopPropagation();
              onApply();
            }}
            className="rounded-full bg-white px-3 py-1 text-[11px] font-semibold text-[#09090B] opacity-0 transition group-hover:opacity-100 hover:bg-zinc-200 disabled:opacity-60"
          >
            {isApplying ? 'Applying…' : isActive ? 'Re-Apply' : 'Apply'}
          </button>
        </div>
      </div>

      {/* Caption below thumbnail */}
      <div className="mt-2 flex items-center justify-between px-0.5">
        <span className="truncate text-[13px] font-medium text-[#F4F4F5]">
          {pack.title}
        </span>
        <span className="tabular-nums shrink-0 font-mono text-[10.5px] text-[#686870]">
          {tierLabel}
        </span>
      </div>
    </div>
  );
};

export const WallpapersPage: React.FC = () => {
  const packs = useDropStore((s) => s.packs);
  const activePackSlug = useDropStore((s) => s.activePackSlug);
  const activeWallpaperPath = useDropStore((s) => s.activeWallpaperPath);
  const bookmarkedSlugs = useDropStore((s) => s.bookmarkedSlugs);
  const toggleBookmark = useDropStore((s) => s.toggleBookmark);
  const applySetupPack = useDropStore((s) => s.applySetupPack);
  const applyingPackId = useDropStore((s) => s.applyingPackId);
  const setInspectorPack = useDropStore((s) => s.setInspectorPack);

  const importedMedia = useDropStore((s) => s.importedMedia);
  const mediaThumbnails = useDropStore((s) => s.mediaThumbnails);
  const ensureMediaThumbnail = useDropStore((s) => s.ensureMediaThumbnail);
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const importMediaFromDialog = useDropStore((s) => s.importMediaFromDialog);

  const playlist = useDropStore((s) => s.playlist);
  const updatePlaylist = useDropStore((s) => s.updatePlaylist);
  const addToPlaylist = useDropStore((s) => s.addToPlaylist);
  const removeFromPlaylist = useDropStore((s) => s.removeFromPlaylist);
  const nextWallpaper = useDropStore((s) => s.nextWallpaper);

  const videoQuality = useDropStore((s) => s.videoQuality);
  const supportedCodecs = useDropStore((s) => s.supportedCodecs);
  const monitors = useDropStore((s) => s.monitors);
  const monitorMode = useDropStore((s) => s.monitorMode);
  const setMonitorMode = useDropStore((s) => s.setMonitorMode);
  const selectedMonitorId = useDropStore((s) => s.selectedMonitorId);
  const setSelectedMonitorId = useDropStore((s) => s.setSelectedMonitorId);
  const playbackRate = useDropStore((s) => s.playbackRate);
  const setPlaybackRate = useDropStore((s) => s.setPlaybackRate);
  const fpsCap = useDropStore((s) => s.fpsCap);
  const scalingMode = useDropStore((s) => s.scalingMode);
  const updatePlaybackSettings = useDropStore((s) => s.updatePlaybackSettings);

  const [tab, setTab] = useState<BrowserTab>('all');
  const [catFilter, setCatFilter] = useState<FilterCategory>('All');
  const [hoveredLocalPath, setHoveredLocalPath] = useState<string | null>(null);
  const [creatorProfile, setCreatorProfile] = useState<CreatorProfile | null>(null);

  const loadCreatorProfile = async () => {
    const sb = getSupabase();
    if (!sb) {
      setCreatorProfile(null);
      return;
    }
    const { data: userData } = await sb.auth.getUser();
    const uid = userData.user?.id;
    if (!uid) {
      setCreatorProfile(null);
      return;
    }
    const { data } = await sb.from('profiles').select('*').eq('id', uid).single();
    setCreatorProfile(data ? (data as CreatorProfile) : null);
  };

  useEffect(() => {
    void loadCreatorProfile();
  }, []);

  useEffect(() => {
    for (const item of importedMedia) {
      if (item.media_type === 'video' && mediaThumbnails[item.path] === undefined) {
        void ensureMediaThumbnail(item.path);
      }
    }
  }, [importedMedia, mediaThumbnails, ensureMediaThumbnail]);

  const filteredPacks = useMemo(() => {
    if (catFilter === 'All') return packs;
    if (catFilter === 'Mono' || catFilter === 'Play') {
      return packs.filter((p) => p.skin === catFilter.toLowerCase());
    }
    return packs.filter((p) =>
      p.tags.some((t) => t.toLowerCase() === catFilter.toLowerCase()),
    );
  }, [packs, catFilter]);

  const showLibrary = tab === 'all' || tab === 'library';
  const showLocal = tab === 'all' || tab === 'local';

  return (
    <div className="animate-page-enter mx-auto max-w-[760px] pb-16">
      <PageHeader
        title="Wallpapers"
        subtitle="Hardware-decoded loops & static artwork across every display."
        right={
          monitors.length > 1 ? (
            <select
              value={selectedMonitorId ?? ''}
              onChange={(e) => setSelectedMonitorId(e.target.value || null)}
              className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
              aria-label="Target monitor"
            >
              <option value="">All Monitors</option>
              {monitors.map((m, i) => (
                <option key={m.id} value={m.id}>
                  Monitor {i + 1} · {m.width}×{m.height}
                </option>
              ))}
            </select>
          ) : undefined
        }
      />

      <WallpaperHeroStage />

      {/* Browser Bar */}
      <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <SegmentedPill
          value={tab}
          onChange={setTab}
          options={[
            { value: 'all', label: 'All' },
            { value: 'library', label: 'Library' },
            { value: 'local', label: `Local (${importedMedia.length})` },
            { value: 'playlist', label: `Playlist (${playlist.items.length})` },
            { value: 'explore', label: 'Explore' },
            { value: 'upload', label: 'Upload' },
            ...(creatorProfile?.role === 'admin'
              ? [{ value: 'admin' as const, label: 'Friends & Admin' }]
              : []),
          ]}
        />

        {showLibrary && (
          <div className="flex flex-wrap items-center gap-1">
            {CATEGORY_PILLS.map((cat) => (
              <button
                key={cat}
                type="button"
                onClick={() => setCatFilter(cat)}
                className={`rounded-full px-2.5 py-1 text-[11.5px] transition ${
                  catFilter === cat
                    ? 'bg-[#1A1A1F] font-medium text-[#F4F4F5]'
                    : 'text-[#686870] hover:text-[#F4F4F5]'
                }`}
              >
                {cat}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Cloud Explore / Creator Upload / Friends Admin */}
      {tab === 'explore' && (
        <div className="mb-8">
          <ExploreWallpapersTab />
        </div>
      )}
      {tab === 'upload' && (
        <div className="mb-8">
          <CreatorUploadTab
            profile={creatorProfile}
            onProfileChanged={() => void loadCreatorProfile()}
          />
        </div>
      )}
      {tab === 'admin' && creatorProfile?.role === 'admin' && (
        <div className="mb-8">
          <CreatorAdminTab />
        </div>
      )}

      {/* Playlist View */}
      {tab === 'playlist' && (
        <div className="mb-8 rounded-2xl border border-white/[0.08] bg-[#111115] p-4">
          <div className="mb-3 flex items-center justify-between">
            <div>
              <div className="text-[13.5px] font-medium text-[#F4F4F5]">
                Auto-Rotate Queue
              </div>
              <div className="text-[12px] text-[#8E8E96]">
                Runs inside drop_core.exe even when Studio is closed.
              </div>
            </div>
            <div className="flex items-center gap-2">
              <ActionButton size="sm" onClick={() => void nextWallpaper()}>
                Next Now
              </ActionButton>
              <ActionButton
                size="sm"
                variant="primary"
                onClick={() => void importMediaFromDialog()}
              >
                <Plus className="h-3.5 w-3.5" />
                <span>Import</span>
              </ActionButton>
            </div>
          </div>

          {playlist.items.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/[0.08] py-8 text-center text-[12.5px] text-[#686870]">
              No wallpapers queued yet. Add any Local Import or drop `.mp4` / `.png` files here.
            </div>
          ) : (
            <div className="divide-y divide-white/[0.06]">
              {playlist.items.map((itemPath, idx) => {
                const name = itemPath.split(/[\\/]/).pop() ?? itemPath;
                const isCurrent = activeWallpaperPath === itemPath;
                return (
                  <div
                    key={itemPath}
                    className="flex items-center justify-between gap-3 py-2.5"
                  >
                    <button
                      type="button"
                      onClick={() => void applyLocalMediaWallpaper(itemPath, name)}
                      className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                    >
                      <span className="tabular-nums font-mono text-[11px] text-[#686870]">
                        {String(idx + 1).padStart(2, '0')}
                      </span>
                      <span
                        className={`truncate text-[13px] ${
                          isCurrent ? 'font-semibold text-white' : 'text-[#8E8E96] hover:text-[#F4F4F5]'
                        }`}
                      >
                        {name}
                      </span>
                      {isCurrent && (
                        <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] font-medium text-white">
                          Active
                        </span>
                      )}
                    </button>
                    <button
                      type="button"
                      onClick={() => void removeFromPlaylist(itemPath)}
                      className="rounded-md p-1 text-[#686870] hover:text-red-300"
                      aria-label="Remove from playlist"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Local Imports Grid */}
      {showLocal && (
        <div className="mb-8">
          {tab === 'all' && (
            <div className="mb-3 flex items-center justify-between">
              <h2 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
                Local Media & Drop Zone
              </h2>
              <button
                type="button"
                onClick={() => void importMediaFromDialog()}
                className="text-[12px] font-medium text-[#8E8E96] hover:text-[#F4F4F5]"
              >
                + Import MP4 / WebM / Image
              </button>
            </div>
          )}

          {importedMedia.length === 0 ? (
            <div
              onClick={() => void importMediaFromDialog()}
              className="mb-2 cursor-pointer rounded-2xl border border-dashed border-white/[0.1] bg-[#111115]/60 px-6 py-7 text-center transition hover:border-white/25"
            >
              <div className="text-[13px] font-medium text-[#F4F4F5]">
                Drop `.mp4`, `.webm`, `.png`, `.jpg`, or `.webp` anywhere to import
              </div>
              <div className="mt-1 text-[12px] text-[#686870]">
                Static images automatically unload the video decoder for 0% GPU usage.
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-2 gap-3.5 lg:grid-cols-3">
              {importedMedia.map((item) => {
                const isActive = activeWallpaperPath === item.path;
                const isImage = item.media_type !== 'video';
                const thumbPath = isImage ? item.path : mediaThumbnails[item.path];
                const thumbUrl =
                  thumbPath && isTauriRuntime() ? convertFileSrc(thumbPath) : null;
                const mediaUrl = isTauriRuntime() ? convertFileSrc(item.path) : null;
                const inQueue = playlist.items.includes(item.path);

                return (
                  <div
                    key={item.path}
                    onMouseEnter={() => setHoveredLocalPath(item.path)}
                    onMouseLeave={() => setHoveredLocalPath(null)}
                    className="group flex flex-col"
                  >
                    <div
                      onClick={() =>
                        void applyLocalMediaWallpaper(item.path, item.filename)
                      }
                      className={`relative aspect-video w-full cursor-pointer overflow-hidden rounded-xl border bg-[#111115] transition ${
                        isActive
                          ? 'border-white/40'
                          : 'border-white/[0.08] hover:border-white/20'
                      }`}
                    >
                      {thumbUrl ? (
                        <img
                          src={thumbUrl}
                          alt={item.filename}
                          className="h-full w-full object-cover"
                        />
                      ) : (
                        <div className="flex h-full w-full items-center justify-center bg-[#111115] font-mono text-[11px] uppercase text-[#686870]">
                          {item.media_type}
                        </div>
                      )}

                      {hoveredLocalPath === item.path && !isImage && mediaUrl && (
                        <video
                          src={mediaUrl}
                          muted
                          loop
                          playsInline
                          autoPlay
                          className="absolute inset-0 h-full w-full object-cover"
                        />
                      )}

                      <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/75 via-transparent to-black/20" />

                      {isActive && (
                        <span className="absolute top-2.5 left-2.5 inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[#09090B]">
                          <Check className="h-3 w-3 stroke-[2.5]" />
                        </span>
                      )}

                      <div className="absolute right-2.5 bottom-2.5 flex items-center gap-1.5 opacity-0 transition group-hover:opacity-100">
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            void addToPlaylist(item.path);
                          }}
                          disabled={inQueue}
                          className="flex h-6 items-center gap-1 rounded-full border border-white/15 bg-[#09090B]/85 px-2.5 text-[10.5px] font-medium text-[#F4F4F5] hover:border-white/35 disabled:opacity-50"
                          title={inQueue ? 'In playlist' : 'Add to playlist'}
                        >
                          <ListPlus className="h-3 w-3" />
                        </button>
                        <span className="rounded-full bg-white px-2.5 py-0.5 text-[11px] font-semibold text-[#09090B]">
                          Apply
                        </span>
                      </div>
                    </div>

                    <div className="mt-2 flex items-center justify-between px-0.5">
                      <span className="truncate text-[13px] font-medium text-[#F4F4F5]">
                        {item.filename}
                      </span>
                      <span className="tabular-nums shrink-0 font-mono text-[10.5px] text-[#686870]">
                        {item.size_mb.toFixed(1)} MB
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Curated Setup Packs Grid */}
      {showLibrary && (
        <div className="mb-8">
          {tab === 'all' && (
            <h2 className="mb-3 text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
              Setup Library
            </h2>
          )}
          <div className="grid grid-cols-2 gap-3.5 lg:grid-cols-3">
            {filteredPacks.map((pack) => {
              const tier = selectPackVideoUrl(pack, videoQuality, supportedCodecs);
              return (
                <PackTile
                  key={pack.id}
                  pack={pack}
                  isActive={activePackSlug === pack.slug}
                  isApplying={applyingPackId === pack.id}
                  isBookmarked={bookmarkedSlugs.includes(pack.slug)}
                  tierLabel={tier.tierLabel}
                  onApply={() => void applySetupPack(pack)}
                  onInspect={() => setInspectorPack(pack)}
                  onBookmark={() => toggleBookmark(pack.slug)}
                />
              );
            })}
          </div>
        </div>
      )}

      {/* Flat Wallpaper Engine Settings */}
      <SectionGroup title="Playback & Multi-Monitor">
        <SettingRow
          id="row-monitor-mode"
          label="Display Mode"
          description="Control how wallpapers behave across multiple monitors."
        >
          <SegmentedPill
            size="sm"
            value={monitorMode}
            onChange={(m) => void setMonitorMode(m)}
            options={[
              { value: 'per_monitor', label: 'Per-Monitor' },
              { value: 'clone', label: 'Clone' },
              { value: 'span', label: 'Span' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-playback-speed"
          label="Playback Speed"
          description="Smooth slow-motion or energetic loops without re-encoding."
        >
          <SegmentedPill
            size="sm"
            value={String(playbackRate)}
            onChange={(v) => void setPlaybackRate(Number(v))}
            options={[
              { value: '0.5', label: '0.5x' },
              { value: '0.75', label: '0.75x' },
              { value: '1', label: '1.0x' },
              { value: '1.25', label: '1.25x' },
              { value: '1.5', label: '1.5x' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-fps-scaling"
          label="Frame Cap & Scaling"
          description="Cap decode cadence or crop/letterbox aspect fit."
        >
          <div className="flex flex-wrap items-center gap-2">
            <SegmentedPill
              size="sm"
              value={String(fpsCap)}
              onChange={(v) =>
                void updatePlaybackSettings({ fpsCap: Number(v) as 30 | 60 })
              }
              options={[
                { value: '30', label: '30 FPS' },
                { value: '60', label: '60 FPS' },
              ]}
            />
            <SegmentedPill
              size="sm"
              value={scalingMode}
              onChange={(s) => void updatePlaybackSettings({ scaling: s })}
              options={[
                { value: 'fill', label: 'Fill' },
                { value: 'fit', label: 'Fit' },
              ]}
            />
          </div>
        </SettingRow>

        <SettingRow
          id="row-playlist-rotation"
          label="Playlist Auto-Rotate"
          description="Automatically advance through queued wallpapers on a timer."
        >
          <div className="flex flex-wrap items-center gap-2">
            <SegmentedPill
              size="sm"
              value={playlist.enabled ? String(playlist.interval_minutes) : 'off'}
              onChange={(v) =>
                v === 'off'
                  ? void updatePlaylist({ enabled: false })
                  : void updatePlaylist({ enabled: true, interval_minutes: Number(v) })
              }
              options={[
                { value: 'off', label: 'Off' },
                { value: '15', label: '15m' },
                { value: '30', label: '30m' },
                { value: '60', label: '1h' },
              ]}
            />
            <ActionButton
              size="sm"
              variant={playlist.shuffle ? 'primary' : 'secondary'}
              onClick={() => void updatePlaylist({ shuffle: !playlist.shuffle })}
            >
              Shuffle {playlist.shuffle ? 'On' : 'Off'}
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>
    </div>
  );
};
