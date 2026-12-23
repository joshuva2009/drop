import React, { useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Check, Download, Search, Sparkles, Verified } from 'lucide-react';
import {
  DEMO_EXPLORE_WALLPAPERS,
  formatBytesCompact,
  getSupabase,
  isCloudConfigured,
  type CloudWallpaper,
  type WallpaperCategory,
} from '../lib/cloudCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

const CATEGORIES: ('all' | WallpaperCategory)[] = [
  'all',
  'minimal',
  'anime',
  'monochrome',
  'abstract',
  'nature',
  'cyber',
  'scifi',
];

type SourceFilter = 'all' | 'official' | 'community' | 'video' | 'image' | 'dark' | 'light';
type SortMode = 'featured' | 'newest' | 'downloads';

const DEMO_GRADIENTS: Record<string, string> = {
  'obsidian-katana': 'radial-gradient(80% 90% at 65% 30%, rgba(167,139,250,0.22), #09090D 75%)',
  'milk-paper': 'linear-gradient(135deg, #F8F8F5 0%, #E7E7E2 60%, #D9D9D3 100%)',
  'tokyo-rain': 'linear-gradient(160deg, #101627 0%, #090B14 55%, #1E293B 100%)',
  'alpine-fog': 'linear-gradient(180deg, #272B35 0%, #111319 65%, #090A0D 100%)',
};

export const ExploreWallpapersTab: React.FC = () => {
  const applyLocalMediaWallpaper = useDropStore((s) => s.applyLocalMediaWallpaper);
  const showToast = useDropStore((s) => s.showToast);

  const [items, setItems] = useState<CloudWallpaper[]>(DEMO_EXPLORE_WALLPAPERS);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState('');
  const [source, setSource] = useState<SourceFilter>('all');
  const [category, setCategory] = useState<'all' | WallpaperCategory>('all');
  const [sort, setSort] = useState<SortMode>('featured');
  const [progress, setProgress] = useState<Record<string, number>>({});
  const [installedSlugs, setInstalledSlugs] = useState<Record<string, string>>({});
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  useEffect(() => {
    const sb = getSupabase();
    if (!sb) return;
    setLoading(true);
    void (async () => {
      try {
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
    })();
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
      if (category !== 'all' && wp.category !== category) return false;
      if (source === 'official' && !wp.is_official) return false;
      if (source === 'community' && wp.is_official) return false;
      if (source === 'video' && wp.media_kind !== 'video') return false;
      if (source === 'image' && wp.media_kind !== 'image') return false;
      if (source === 'dark' && wp.tone !== 'dark') return false;
      if (source === 'light' && wp.tone !== 'light') return false;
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
  }, [items, query, source, category, sort]);

  const handleDownloadAndApply = async (wp: CloudWallpaper) => {
    if (!wp.file_url) {
      showToast('Demo preview — connect Supabase + R2 in studio/.env to download live wallpapers');
      return;
    }
    if (!isTauriRuntime()) {
      showToast('Open Drop Studio desktop app to download and apply wallpapers');
      return;
    }
    const existing = installedSlugs[wp.slug];
    if (existing) {
      await applyLocalMediaWallpaper(existing);
      showToast(`Applied ${wp.title}`);
      return;
    }
    try {
      setProgress((prev) => ({ ...prev, [wp.slug]: 1 }));
      const ext = wp.file_url.split('.').pop()?.split('?')[0] ?? (wp.media_kind === 'video' ? 'mp4' : 'jpg');
      const localPath = await invoke<string>('download_cloud_wallpaper', {
        url: wp.file_url,
        slug: wp.slug,
        expectedSha256: wp.sha256 || null,
        ext,
      });
      setInstalledSlugs((prev) => ({ ...prev, [wp.slug]: localPath }));
      await applyLocalMediaWallpaper(localPath);
      const sb = getSupabase();
      if (sb) {
        void sb.rpc('increment_wallpaper_download', { wp_id: wp.id });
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
    <div className="space-y-4">
      {!isCloudConfigured && (
        <div className="flex items-center justify-between rounded-xl border border-white/[0.10] bg-[#111115] px-4 py-3 text-[12.5px]">
          <div className="flex items-center gap-2.5 text-[#D4D4D8]">
            <Sparkles className="h-4 w-4 text-white/70" />
            <span>
              Connect Supabase + R2 in <code className="font-mono text-[11px] text-white">studio/.env</code> to go live — showing local Explore preview cards.
            </span>
          </div>
          <span className="rounded-full border border-white/[0.08] bg-[#18181D] px-2.5 py-0.5 font-mono text-[10px] uppercase text-[#8E8E96]">
            Demo Mode
          </span>
        </div>
      )}

      {/* Search + Sort */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-[200px]">
          <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-[#686870]" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search wallpapers, creators, or tags…"
            className="w-full rounded-full border border-white/[0.08] bg-[#141418] py-1.5 pr-3 pl-9 text-[12.5px] text-[#F4F4F5] placeholder-[#686870] focus:border-white/25 focus:outline-none"
          />
        </div>
        <select
          value={sort}
          onChange={(e) => setSort(e.target.value as SortMode)}
          className="rounded-full border border-white/[0.08] bg-[#16161A] px-3 py-1.5 text-[12px] text-[#F4F4F5] focus:outline-none"
        >
          <option value="featured">Featured</option>
          <option value="newest">Newest</option>
          <option value="downloads">Most Downloaded</option>
        </select>
      </div>

      {/* Filter Pills */}
      <div className="flex flex-wrap items-center gap-1.5">
        {(
          [
            ['all', 'All'],
            ['official', 'Drop Originals'],
            ['community', 'Friends & Community'],
            ['video', 'Animated'],
            ['image', 'Static'],
            ['dark', 'Dark'],
            ['light', 'Light'],
          ] as [SourceFilter, string][]
        ).map(([val, label]) => (
          <button
            key={val}
            type="button"
            onClick={() => setSource(val)}
            className={`rounded-full border px-2.5 py-1 text-[11.5px] transition ${
              source === val
                ? 'border-white bg-white font-semibold text-[#09090B]'
                : 'border-white/[0.08] bg-[#141418] text-[#8E8E96] hover:text-[#F4F4F5]'
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {/* Category Chips */}
      <div className="flex flex-wrap items-center gap-1.5">
        {CATEGORIES.map((cat) => (
          <button
            key={cat}
            type="button"
            onClick={() => setCategory(cat)}
            className={`rounded-md border px-2 py-0.5 font-mono text-[10.5px] uppercase transition ${
              category === cat
                ? 'border-white/30 bg-white/[0.12] text-[#F4F4F5]'
                : 'border-white/[0.06] bg-transparent text-[#686870] hover:text-[#D4D4D8]'
            }`}
          >
            {cat}
          </button>
        ))}
      </div>

      {loading ? (
        <div className="py-12 text-center font-mono text-[12px] text-[#686870]">
          Loading cloud catalog…
        </div>
      ) : filtered.length === 0 ? (
        <div className="rounded-xl border border-white/[0.07] bg-[#111115] py-12 text-center text-[12.5px] text-[#8E8E96]">
          No wallpapers match your filters.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filtered.map((wp) => {
            const pct = progress[wp.slug];
            const isInstalled = Boolean(installedSlugs[wp.slug]);
            const resLabel =
              wp.width && wp.width >= 3200
                ? '4K'
                : wp.width && wp.width >= 2400
                  ? '1440p'
                  : '1080p';
            return (
              <div
                key={wp.id}
                onMouseEnter={() => setHoveredId(wp.id)}
                onMouseLeave={() => setHoveredId(null)}
                className="group flex flex-col overflow-hidden rounded-xl border border-white/[0.08] bg-[#111115] transition hover:border-white/25"
              >
                <div
                  className="relative aspect-video w-full overflow-hidden"
                  style={{
                    background:
                      DEMO_GRADIENTS[wp.slug] ??
                      (wp.tone === 'light'
                        ? 'linear-gradient(135deg, #ECEEE9, #D7DBD2)'
                        : 'linear-gradient(135deg, #18181D, #09090B)'),
                  }}
                >
                  {wp.thumb_url && (
                    <img
                      src={wp.thumb_url}
                      alt={wp.title}
                      className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                    />
                  )}
                  {hoveredId === wp.id && wp.preview_url && (
                    <video
                      src={wp.preview_url}
                      muted
                      loop
                      playsInline
                      autoPlay
                      className="absolute inset-0 h-full w-full object-cover"
                    />
                  )}
                  <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/70 via-transparent to-black/20" />
                  <div className="absolute top-2 left-2 flex items-center gap-1.5">
                    <span className="rounded-full border border-white/15 bg-[#09090B]/75 px-2 py-0.5 font-mono text-[9.5px] uppercase text-[#F4F4F5] backdrop-blur-md">
                      {resLabel} · {wp.media_kind === 'video' ? 'MP4' : 'IMG'}
                    </span>
                    <span className="rounded-full border border-white/10 bg-[#09090B]/70 px-2 py-0.5 font-mono text-[9.5px] uppercase text-[#A1A1AA] backdrop-blur-md">
                      {wp.license.replace('_', ' ')}
                    </span>
                  </div>
                </div>

                <div className="flex flex-1 flex-col justify-between gap-2 p-3">
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate text-[13px] font-medium text-[#F4F4F5]">
                        {wp.title}
                      </span>
                      <span className="shrink-0 font-mono text-[10px] text-[#686870]">
                        {wp.downloads} dl
                      </span>
                    </div>
                    <div className="mt-0.5 flex items-center gap-1.5 text-[11.5px] text-[#8E8E96]">
                      {wp.is_official ? (
                        <span className="inline-flex items-center gap-1 text-[#D4D4D8]">
                          <Verified className="h-3 w-3 text-emerald-400" />
                          Drop Original
                        </span>
                      ) : (
                        <span>by @{wp.creator_name}</span>
                      )}
                      {wp.size_bytes ? (
                        <span className="font-mono text-[10px] text-[#686870]">
                          · {formatBytesCompact(wp.size_bytes)}
                        </span>
                      ) : null}
                    </div>
                  </div>

                  <button
                    type="button"
                    disabled={pct !== undefined}
                    onClick={() => void handleDownloadAndApply(wp)}
                    className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-white px-3 py-1.5 text-[12px] font-semibold text-[#09090B] transition hover:bg-white/90 disabled:opacity-60"
                  >
                    {pct !== undefined ? (
                      <span>Downloading {pct}%</span>
                    ) : isInstalled ? (
                      <>
                        <Check className="h-3.5 w-3.5" />
                        <span>Installed · Apply</span>
                      </>
                    ) : (
                      <>
                        <Download className="h-3.5 w-3.5" />
                        <span>{wp.file_url ? 'Download & Apply' : 'Preview Only'}</span>
                      </>
                    )}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
