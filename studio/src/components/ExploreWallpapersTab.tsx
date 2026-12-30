import React, { useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Plus, RefreshCw, Search } from 'lucide-react';
import {
  fetchCloudflareWallpapers,
  formatBytesCompact,
  getSupabase,
  incrementCloudflareDownload,
  isCloudflareConfigured,
  type CloudWallpaper,
} from '../lib/cloudCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { ActionButton } from './SettingRow';
import { useDropStore } from '../store/useDropStore';

type FilterMode = 'all' | 'video' | 'image' | 'dark' | 'light';
type SortMode = 'featured' | 'newest' | 'downloads';

export const ExploreWallpapersTab: React.FC = () => {
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const importMediaFromDialog = useDropStore((s) => s.importMediaFromDialog);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const showToast = useDropStore((s) => s.showToast);

  const [items, setItems] = useState<CloudWallpaper[]>([]);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState('');
  const [filterMode, setFilterMode] = useState<FilterMode>('all');
  const [sort, setSort] = useState<SortMode>('featured');
  const [progress, setProgress] = useState<Record<string, number>>({});
  const [installedSlugs, setInstalledSlugs] = useState<Record<string, string>>({});
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const loadCloudWallpapers = async () => {
    setLoading(true);
    try {
      if (isCloudflareConfigured) {
        const cf = await fetchCloudflareWallpapers();
        setItems(cf);
        return;
      }
      const sb = getSupabase();
      if (!sb) return;
      const { data, error } = await sb
        .from('wallpapers')
        .select('*')
        .eq('status', 'published')
        .order('created_at', { ascending: false })
        .limit(120);
      if (!error && Array.isArray(data)) {
        setItems(data as CloudWallpaper[]);
      }
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadCloudWallpapers();
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    void listen<{ slug: string; pct: number }>('cloud-download-progress', (ev) => {
      setProgress((prev) => ({ ...prev, [ev.payload.slug]: ev.payload.pct }));
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = items.filter((wp) => {
      if (filterMode === 'video' && wp.media_kind !== 'video') return false;
      if (filterMode === 'image' && wp.media_kind !== 'image') return false;
      if (filterMode === 'dark' && wp.tone !== 'dark') return false;
      if (filterMode === 'light' && wp.tone !== 'light') return false;
      if (q) {
        const hay = `${wp.title} ${wp.creator_name} ${wp.category} ${wp.tags.join(' ')}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
    return [...list].sort((a, b) => {
      if (sort === 'featured') {
        if (a.featured !== b.featured) return a.featured ? -1 : 1;
        return b.downloads - a.downloads;
      }
      if (sort === 'downloads') return b.downloads - a.downloads;
      return b.created_at.localeCompare(a.created_at);
    });
  }, [items, query, filterMode, sort]);

  const handleDownloadAndApply = async (wp: CloudWallpaper) => {
    if (!wp.file_url) return;
    if (!isTauriRuntime()) {
      showToast('Open Drop Studio desktop app to download and apply wallpapers');
      return;
    }
    const existing = installedSlugs[wp.slug];
    if (existing) {
      await applyLocalMediaWallpaper(existing, wp.title);
      showToast(`Applied ${wp.title}`);
      return;
    }
    try {
      setProgress((prev) => ({ ...prev, [wp.slug]: 1 }));
      const rawExt = wp.file_url.split('.').pop()?.split('?')[0]?.toLowerCase() ?? '';
      const ext = ['mp4', 'webm', 'png', 'jpg', 'jpeg', 'webp'].includes(rawExt)
        ? rawExt
        : wp.media_kind === 'video'
          ? 'mp4'
          : 'jpg';
      const localPath = await invoke<string>('download_cloud_wallpaper', {
        url: wp.file_url,
        slug: wp.slug,
        expectedSha256: wp.sha256 || null,
        ext,
      });
      setInstalledSlugs((prev) => ({ ...prev, [wp.slug]: localPath }));
      await applyLocalMediaWallpaper(localPath, wp.title);
      if (isCloudflareConfigured) {
        void incrementCloudflareDownload(wp.id);
      } else {
        const sb = getSupabase();
        if (sb) {
          void sb.rpc('increment_wallpaper_download', { wp_id: wp.id });
        }
      }
      showToast(`Downloaded & applied ${wp.title}`);
    } catch (err) {
      showToast(`Download failed: ${String(err)}`);
    } finally {
      setProgress((prev) => {
        const next = { ...prev };
        delete next[wp.slug];
        return next;
      });
    }
  };

  return (
    <div className="space-y-5">
      {/* Search + Sort */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-[220px]">
          <Search className="pointer-events-none absolute top-1/2 left-4 h-3.5 w-3.5 -translate-y-1/2 text-mute" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search creator wallpapers"
            className="w-full rounded-full border border-edge bg-paper h-10 pr-4 pl-10 text-body text-ink focus:border-ink"
          />
        </div>
        <select
          value={sort}
          onChange={(e) => setSort(e.target.value as SortMode)}
          className="rounded-full border border-edge bg-paper px-3 h-10 text-body text-ink"
        >
          <option value="featured">Featured</option>
          <option value="newest">Newest</option>
          <option value="downloads">Most downloaded</option>
        </select>
        <ActionButton
          size="sm"
          disabled={loading}
          onClick={() => void loadCloudWallpapers()}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? 'animate-spin' : ''}`} />
          <span>Refresh</span>
        </ActionButton>
      </div>

      {/* Single Clean Filter Strip */}
      <div className="flex flex-wrap items-center gap-1.5">
        {(
          [
            ['all', 'All'],
            ['video', 'Live Video'],
            ['image', 'Static'],
            ['dark', 'Dark'],
            ['light', 'Light'],
          ] as [FilterMode, string][]
        ).map(([val, label]) => (
          <button
            key={val}
            type="button"
            onClick={() => setFilterMode(val)}
            className={`rounded-full border h-9 px-3.5 text-body transition ${
              filterMode === val
                ? 'border-ink bg-ink font-medium text-paper'
                : 'border-line bg-paper text-mute hover:text-ink'
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {loading ? (
        <div className="py-12 text-center text-body text-mute">
          Loading creator wallpapers…
        </div>
      ) : filtered.length === 0 ? (
        <div className="rounded-[2px] border border-dashed border-line bg-wash px-6 py-12 text-center">
          <div className="text-title font-medium text-ink">
            {items.length === 0
              ? 'No creator wallpapers published yet'
              : 'No wallpapers match your filter'}
          </div>
          <div className="mt-1.5 text-body text-mute">
            {items.length === 0
              ? 'Approved creators can upload live MP4 and static wallpapers in Settings → Creators, or you can import your own.'
              : 'Try another filter or clear your search.'}
          </div>
          {items.length === 0 && (
            <div className="mt-5 flex flex-wrap items-center justify-center gap-2">
              <ActionButton
                size="sm"
                variant="primary"
                onClick={() => void importMediaFromDialog()}
              >
                <Plus className="h-3.5 w-3.5" />
                <span>Import file</span>
              </ActionButton>
              <ActionButton size="sm" onClick={() => setActiveTab('creators')}>
                Creator settings
              </ActionButton>
            </div>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-x-7 gap-y-9 pt-2 lg:grid-cols-3">
          {filtered.map((wp) => {
            const pct = progress[wp.slug];
            const isInstalled = Boolean(installedSlugs[wp.slug]);
            const resLabel =
              wp.width && wp.width >= 7000
                ? '8K'
                : wp.width && wp.width >= 4800
                  ? '5K'
                  : wp.width && wp.width >= 3200
                    ? '4K'
                    : wp.width && wp.width >= 2400
                      ? '1440p'
                      : '1080p';
            return (
              <div
                key={wp.id}
                onMouseEnter={() => setHoveredId(wp.id)}
                onMouseLeave={() => setHoveredId(null)}
                className="group"
              >
                <div
                  className="relative aspect-video w-full overflow-hidden"
                  style={{
                    background:
                      wp.tone === 'light'
                        ? 'linear-gradient(135deg, #ECEEE9, #D7DBD2)'
                        : 'linear-gradient(135deg, #18181D, #09090B)',
                  }}
                >
                  {wp.thumb_url ? (
                    <img
                      src={wp.thumb_url}
                      alt={wp.title}
                      className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                    />
                  ) : wp.media_kind === 'video' && (wp.preview_url || wp.file_url) ? (
                    <video
                      src={wp.preview_url || wp.file_url}
                      muted
                      loop
                      playsInline
                      autoPlay={hoveredId === wp.id}
                      preload="metadata"
                      className="h-full w-full object-cover"
                    />
                  ) : null}
                  {wp.media_kind === 'video' && (
                    <span className="absolute top-2.5 left-2.5 rounded-full bg-paper/85 px-2.5 py-0.5 text-caption font-medium text-ink backdrop-blur-sm">
                      Live
                    </span>
                  )}
                  {hoveredId === wp.id && wp.thumb_url && wp.preview_url && (
                    <video
                      src={wp.preview_url}
                      muted
                      loop
                      playsInline
                      autoPlay
                      className="absolute inset-0 h-full w-full object-cover"
                    />
                  )}
                  <div className="absolute right-3 bottom-3 flex items-center gap-2 opacity-0 transition-opacity duration-150 group-focus-within:opacity-100 group-hover:opacity-100">
                    <button
                      type="button"
                      disabled={pct !== undefined || !wp.file_url}
                      onClick={() => void handleDownloadAndApply(wp)}
                      className="h-10 rounded-full bg-ink px-4 text-body font-medium text-paper transition-colors hover:bg-ink/85 disabled:opacity-60"
                    >
                      {pct !== undefined
                        ? `${pct}%`
                        : isInstalled
                          ? 'Use again'
                          : 'Use this'}
                    </button>
                  </div>
                </div>

                <div className="mt-2.5 flex items-baseline justify-between gap-3">
                  <div className="min-w-0">
                    <div className="truncate text-title font-medium">{wp.title}</div>
                  </div>
                  <span className="shrink-0 text-body text-mute tabular-nums">
                    {pct !== undefined
                      ? `${pct}%`
                      : wp.size_bytes
                        ? `${resLabel} · ${formatBytesCompact(wp.size_bytes)}`
                        : resLabel}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
