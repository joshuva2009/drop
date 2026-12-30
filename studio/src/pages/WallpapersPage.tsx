import React, { useEffect, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { ListPlus, Plus, Trash2 } from 'lucide-react';
import { CreatorAdminTab } from '../components/CreatorAdminTab';
import { ExploreWallpapersTab } from '../components/ExploreWallpapersTab';
import { WallpaperGallery } from '../components/WallpaperGallery';
import {
  ActionButton,
  CleanToggle,
  SectionGroup,
  SegmentedPill,
  SettingRow,
} from '../components/SettingRow';
import { getSupabase, type CreatorProfile } from '../lib/cloudCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

type BrowserTab = 'explore' | 'local' | 'playlist' | 'admin';

// Shown on hover, and whenever something inside the tile has keyboard focus.
const TILE_ACTIONS =
  'absolute right-3 bottom-3 flex items-center gap-2 opacity-0 transition-opacity duration-150 group-focus-within:opacity-100 group-hover:opacity-100';
const TILE_ICON =
  'flex h-10 w-10 items-center justify-center rounded-full bg-paper text-ink transition-colors hover:bg-line disabled:opacity-50';
const TILE_USE =
  'h-10 rounded-full bg-ink px-4 text-body font-medium text-paper transition-colors hover:bg-ink/85 disabled:opacity-60';

export const WallpapersPage: React.FC = () => {
  const activeWallpaperPath = useDropStore((s) => s.activeWallpaperPath);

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

  const monitors = useDropStore((s) => s.monitors);
  const monitorMode = useDropStore((s) => s.monitorMode);
  const setMonitorMode = useDropStore((s) => s.setMonitorMode);
  const selectedMonitorId = useDropStore((s) => s.selectedMonitorId);
  const setSelectedMonitorId = useDropStore((s) => s.setSelectedMonitorId);
  const playbackRate = useDropStore((s) => s.playbackRate);
  const setPlaybackRate = useDropStore((s) => s.setPlaybackRate);
  const fpsCap = useDropStore((s) => s.fpsCap);
  const scalingMode = useDropStore((s) => s.scalingMode);
  const mutedDefault = useDropStore((s) => s.mutedDefault);
  const updatePlaybackSettings = useDropStore((s) => s.updatePlaybackSettings);

  const [tab, setTab] = useState<BrowserTab>('explore');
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

  const showLocal = tab === 'local';

  return (
    <div className="animate-page-enter">
      <WallpaperGallery />

      <div className="mx-auto max-w-[1328px] pb-16">
        <div className="mb-5 flex flex-wrap items-center justify-between gap-4">
          <h2 className="font-display text-[34px] leading-tight">Explore Wallpapers</h2>
          {monitors.length > 1 && (
            <select
              value={selectedMonitorId ?? ''}
              onChange={(e) => setSelectedMonitorId(e.target.value || null)}
              className="h-10 rounded-full border border-edge bg-paper px-4 text-body"
              aria-label="Which display to change"
            >
              <option value="">All displays</option>
              {monitors.map((m, i) => (
                <option key={m.id} value={m.id}>
                  Display {i + 1}, {m.width} × {m.height}
                </option>
              ))}
            </select>
          )}
        </div>

      {/* Browser Bar */}
      <div className="mb-7 flex flex-wrap items-center justify-between gap-3 border-y border-line py-3">
        <SegmentedPill
          value={tab}
          onChange={setTab}
          options={[
            { value: 'explore', label: 'Explore' },
            { value: 'local', label: `Mine (${importedMedia.length})` },
            { value: 'playlist', label: `Playlist (${playlist.items.length})` },
            ...(creatorProfile?.role === 'admin'
              ? [{ value: 'admin' as const, label: 'Admin' }]
              : []),
          ]}
        />

        <ActionButton
          size="sm"
          variant="secondary"
          onClick={() => void importMediaFromDialog()}
        >
          <Plus className="h-3.5 w-3.5" />
          <span>Import file</span>
        </ActionButton>
      </div>

      {/* Cloud Explore / Friends Admin */}
      {tab === 'explore' && (
        <div className="mb-14">
          <ExploreWallpapersTab />
        </div>
      )}
      {tab === 'admin' && creatorProfile?.role === 'admin' && (
        <div className="mb-14">
          <CreatorAdminTab />
        </div>
      )}

      {/* Playlist View */}
      {tab === 'playlist' && (
        <div className="mb-8 rounded-[2px] border border-line bg-wash p-4">
          <div className="mb-3 flex items-center justify-between">
            <div>
              <div className="text-body font-medium text-ink">
                Playlist
              </div>
              <div className="text-body text-mute">
                Keeps going when this window is closed.
              </div>
            </div>
            <div className="flex items-center gap-2">
              <ActionButton size="sm" onClick={() => void nextWallpaper()}>
                Play next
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
            <div className="rounded-[2px] border border-dashed border-line py-8 text-center text-body text-mute">
              Nothing here yet. Add one of your own wallpapers to start a playlist.
            </div>
          ) : (
            <div className="divide-y divide-line">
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
                      <span className="tabular-nums text-caption text-mute">
                        {String(idx + 1).padStart(2, '0')}
                      </span>
                      <span
                        className={`truncate text-body ${
                          isCurrent ? 'font-medium text-ink' : 'text-mute hover:text-ink'
                        }`}
                      >
                        {name}
                      </span>
                      {isCurrent && (
                        <span className="rounded-full bg-ink/[0.07] px-2 py-0.5 text-caption font-medium text-ink">
                          Active
                        </span>
                      )}
                    </button>
                    <button
                      type="button"
                      onClick={() => void removeFromPlaylist(itemPath)}
                      className="rounded-[2px] p-1 text-mute hover:text-danger"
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
        <div className="mb-14">

          {importedMedia.length === 0 ? (
            <button
              type="button"
              onClick={() => void importMediaFromDialog()}
              className="block w-full mb-2 cursor-pointer rounded-[2px] border border-dashed border-line bg-wash px-6 py-7 text-center transition hover:border-ink"
            >
              <div className="text-body font-medium text-ink">
                Drag a video or picture into this window
              </div>
              <div className="mt-1 text-body text-mute">
                MP4, WebM, PNG, JPG or WebP. Pictures use no graphics power at all.
              </div>
            </button>
          ) : (
            <div className="grid grid-cols-2 gap-x-7 gap-y-9 lg:grid-cols-3">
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
                    className="group"
                  >
                    <div
                      className={`relative aspect-video overflow-hidden bg-wash ${
                        isActive ? 'ring-2 ring-ink ring-offset-4 ring-offset-paper' : ''
                      }`}
                    >
                      {thumbUrl ? (
                        <img src={thumbUrl} alt="" className="h-full w-full object-cover" />
                      ) : (
                        <div className="flex h-full w-full items-center justify-center text-body text-mute">
                          {isImage ? 'Picture' : 'Video'}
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

                      <div className={TILE_ACTIONS}>
                        <button
                          type="button"
                          onClick={() => void addToPlaylist(item.path)}
                          disabled={inQueue}
                          className={TILE_ICON}
                          aria-label={inQueue ? 'Already in playlist' : 'Add to playlist'}
                          title={inQueue ? 'Already in playlist' : 'Add to playlist'}
                        >
                          <ListPlus className="h-4 w-4" />
                        </button>
                        <button
                          type="button"
                          onClick={() => void applyLocalMediaWallpaper(item.path, item.filename)}
                          className={TILE_USE}
                        >
                          {isActive ? 'Use again' : 'Use this'}
                        </button>
                      </div>
                    </div>

                    <div className="mt-3 flex items-baseline justify-between gap-3">
                      <span className="truncate text-title font-medium">{item.filename}</span>
                      <span className="shrink-0 text-body text-mute tabular-nums">
                        {isActive ? 'In use' : `${item.size_mb.toFixed(1)} MB`}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Flat Wallpaper Engine Settings */}
      <SectionGroup title="Playback">
        <SettingRow
          id="row-monitor-mode"
          label="Multiple displays"
          description="Show the same wallpaper everywhere, or stretch one across."
        >
          <SegmentedPill
            size="sm"
            value={monitorMode}
            onChange={(m) => void setMonitorMode(m)}
            options={[
              { value: 'per_monitor', label: 'Different on each' },
              { value: 'clone', label: 'Same on all' },
              { value: 'span', label: 'Stretch' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-playback-speed"
          label="Speed"
          description="Slow a wallpaper down for a calmer desktop."
        >
          <SegmentedPill
            size="sm"
            value={String(playbackRate)}
            onChange={(v) => void setPlaybackRate(Number(v))}
            options={[
              { value: '0.5', label: '0.5×' },
              { value: '0.75', label: '0.75×' },
              { value: '1', label: '1×' },
              { value: '1.25', label: '1.25×' },
              { value: '1.5', label: '1.5×' },
            ]}
          />
        </SettingRow>

        <SettingRow
          id="row-fps-scaling"
          label="Frame rate and fit"
          description="30 uses less power. Fill crops the edges, Fit shows everything."
        >
          <div className="flex flex-wrap items-center gap-2">
            <SegmentedPill
              size="sm"
              value={String(fpsCap)}
              onChange={(v) =>
                void updatePlaybackSettings({ fpsCap: Number(v) as 30 | 60 })
              }
              options={[
                { value: '30', label: '30 fps' },
                { value: '60', label: '60 fps' },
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

        <SettingRow label="Sound" description="Play the wallpaper’s own audio.">
          <CleanToggle
            checked={!mutedDefault}
            onChange={(on) => void updatePlaybackSettings({ muted: !on })}
            label="Wallpaper sound"
          />
        </SettingRow>

        <SettingRow
          id="row-playlist-rotation"
          label="Change on a timer"
          description="Moves through your playlist by itself."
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
                { value: '15', label: '15 min' },
                { value: '30', label: '30 min' },
                { value: '60', label: '1 hour' },
              ]}
            />
            <ActionButton
              size="sm"
              variant={playlist.shuffle ? 'primary' : 'secondary'}
              onClick={() => void updatePlaylist({ shuffle: !playlist.shuffle })}
            >
              {playlist.shuffle ? 'Shuffled' : 'Shuffle'}
            </ActionButton>
          </div>
        </SettingRow>
      </SectionGroup>
      </div>
    </div>
  );
};
