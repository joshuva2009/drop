import { createClient, type SupabaseClient } from '@supabase/supabase-js';

export type WallpaperCategory =
  | 'minimal'
  | 'anime'
  | 'nature'
  | 'abstract'
  | 'cyber'
  | 'monochrome'
  | 'scifi';

export type WallpaperLicense = 'cc0' | 'drop_original' | 'ai_original';

export interface CloudWallpaper {
  id: string;
  slug: string;
  title: string;
  description: string;
  creator_id: string;
  creator_name: string;
  is_official: boolean;
  media_kind: 'video' | 'image';
  category: WallpaperCategory;
  tone: 'dark' | 'light';
  tags: string[];
  width: number | null;
  height: number | null;
  fps: number | null;
  duration_sec: number | null;
  size_bytes: number | null;
  sha256: string;
  thumb_url: string;
  preview_url: string | null;
  file_url: string;
  r2_object_key: string;
  r2_thumb_key: string;
  license: WallpaperLicense;
  rights_confirmed: boolean;
  status: 'pending' | 'published' | 'rejected';
  downloads: number;
  likes: number;
  featured: boolean;
  created_at: string;
}

export interface CreatorProfile {
  id: string;
  username: string;
  display_name: string | null;
  avatar_url: string | null;
  role: 'admin' | 'creator' | 'user';
  auto_approve: boolean;
  invited_by: string | null;
  created_at: string;
}

export interface CreatorInvite {
  code: string;
  label: string | null;
  grant_auto_approve: boolean;
  max_uses: number;
  uses_count: number;
  expires_at: string | null;
  created_at: string;
}

const SUPABASE_URL = (import.meta.env.VITE_SUPABASE_URL as string | undefined)?.trim() ?? '';
const SUPABASE_ANON_KEY =
  (import.meta.env.VITE_SUPABASE_ANON_KEY as string | undefined)?.trim() ?? '';
export const CLOUDFLARE_API_URL =
  ((import.meta.env.VITE_CLOUDFLARE_API_URL as string | undefined)?.trim() ?? '').replace(/\/+$/, '');

export const isCloudflareConfigured = Boolean(CLOUDFLARE_API_URL);
export const isCloudConfigured = Boolean((SUPABASE_URL && SUPABASE_ANON_KEY) || CLOUDFLARE_API_URL);

export async function fetchCloudflareWallpapers(): Promise<CloudWallpaper[]> {
  if (!CLOUDFLARE_API_URL) return [];
  const resp = await fetch(`${CLOUDFLARE_API_URL}/api/wallpapers`);
  if (!resp.ok) return [];
  const data = (await resp.json()) as { wallpapers?: CloudWallpaper[] };
  return Array.isArray(data.wallpapers) ? data.wallpapers : [];
}

export async function incrementCloudflareDownload(idOrSlug: string): Promise<void> {
  if (!CLOUDFLARE_API_URL) return;
  await fetch(`${CLOUDFLARE_API_URL}/api/wallpapers/${encodeURIComponent(idOrSlug)}/download`, {
    method: 'POST',
  }).catch(() => {});
}

export async function applyCloudflareCreator(
  displayName: string,
  portfolioUrl?: string,
): Promise<boolean> {
  if (!CLOUDFLARE_API_URL) return false;
  const resp = await fetch(`${CLOUDFLARE_API_URL}/api/creator/apply`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      display_name: displayName,
      portfolio_url: portfolioUrl || null,
    }),
  });
  return resp.ok;
}

export async function uploadCloudflareWallpaper(params: {
  token: string;
  file: File;
  thumb?: File | null;
  title: string;
  category?: string;
  tone?: 'dark' | 'light';
  tags?: string;
}): Promise<{ ok: boolean; error?: string }> {
  if (!CLOUDFLARE_API_URL) return { ok: false, error: 'Cloudflare API URL not configured' };
  const fd = new FormData();
  fd.append('file', params.file);
  if (params.thumb) fd.append('thumb', params.thumb);
  fd.append('title', params.title);
  fd.append('category', params.category ?? 'minimal');
  fd.append('tone', params.tone ?? 'dark');
  fd.append('tags', params.tags ?? '');
  const resp = await fetch(`${CLOUDFLARE_API_URL}/api/creator/upload`, {
    method: 'POST',
    headers: { 'X-Creator-Token': params.token },
    body: fd,
  });
  if (!resp.ok) {
    const err = (await resp.json().catch(() => ({}))) as { error?: string };
    return { ok: false, error: err.error || `HTTP ${resp.status}` };
  }
  return { ok: true };
}

let clientSingleton: SupabaseClient | null = null;

export function getSupabase(): SupabaseClient | null {
  if (!isCloudConfigured) return null;
  if (!clientSingleton) {
    clientSingleton = createClient(SUPABASE_URL, SUPABASE_ANON_KEY, {
      auth: { persistSession: true, autoRefreshToken: true },
    });
  }
  return clientSingleton;
}

export const DEMO_EXPLORE_WALLPAPERS: CloudWallpaper[] = [
  {
    id: 'demo-obsidian-katana',
    slug: 'obsidian-katana',
    title: 'Obsidian Horizon',
    description: 'Minimal dark gradient engineered for Mond Stencil light ink clocks.',
    creator_id: 'official',
    creator_name: 'drop',
    is_official: true,
    media_kind: 'image',
    category: 'monochrome',
    tone: 'dark',
    tags: ['minimal', 'dark', '8k', 'mond'],
    width: 7680,
    height: 4320,
    fps: null,
    duration_sec: null,
    size_bytes: 6400000,
    sha256: '',
    thumb_url: 'https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?auto=format&fit=crop&w=960&q=85&fm=jpg',
    preview_url: null,
    file_url: 'https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?auto=format&fit=crop&w=7680&q=95&fm=jpg',
    r2_object_key: '',
    r2_thumb_key: '',
    license: 'drop_original',
    rights_confirmed: true,
    status: 'published',
    downloads: 1240,
    likes: 318,
    featured: true,
    created_at: '2026-12-20T00:00:00Z',
  },
  {
    id: 'demo-milk-paper',
    slug: 'milk-paper',
    title: 'Paper Editorial',
    description: 'Pure soft-white minimal canvas paired for Skin Milk dark ink widgets.',
    creator_id: 'official',
    creator_name: 'drop',
    is_official: true,
    media_kind: 'image',
    category: 'minimal',
    tone: 'light',
    tags: ['milk', 'light', '8k', 'editorial'],
    width: 7680,
    height: 4320,
    fps: null,
    duration_sec: null,
    size_bytes: 5800000,
    sha256: '',
    thumb_url: 'https://images.unsplash.com/photo-1507525428034-b723cf961d3e?auto=format&fit=crop&w=960&q=85&fm=jpg',
    preview_url: null,
    file_url: 'https://images.unsplash.com/photo-1507525428034-b723cf961d3e?auto=format&fit=crop&w=7680&q=95&fm=jpg',
    r2_object_key: '',
    r2_thumb_key: '',
    license: 'drop_original',
    rights_confirmed: true,
    status: 'published',
    downloads: 980,
    likes: 264,
    featured: true,
    created_at: '2026-12-19T00:00:00Z',
  },
  {
    id: 'demo-tokyo-rain',
    slug: 'tokyo-rain',
    title: 'Midnight Shinjuku',
    description: 'Atmospheric anime rain loop tuned for low-luminance night desks.',
    creator_id: 'friend-1',
    creator_name: 'kaito',
    is_official: false,
    media_kind: 'image',
    category: 'anime',
    tone: 'dark',
    tags: ['night', '8k', 'stars'],
    width: 7680,
    height: 4320,
    fps: null,
    duration_sec: null,
    size_bytes: 7200000,
    sha256: '',
    thumb_url: 'https://images.unsplash.com/photo-1519681393784-d120267933ba?auto=format&fit=crop&w=960&q=85&fm=jpg',
    preview_url: null,
    file_url: 'https://images.unsplash.com/photo-1519681393784-d120267933ba?auto=format&fit=crop&w=7680&q=95&fm=jpg',
    r2_object_key: '',
    r2_thumb_key: '',
    license: 'ai_original',
    rights_confirmed: true,
    status: 'published',
    downloads: 612,
    likes: 149,
    featured: false,
    created_at: '2026-12-18T00:00:00Z',
  },
  {
    id: 'demo-alpine-fog',
    slug: 'alpine-fog',
    title: 'Alpine Mist',
    description: 'Muted monochrome mountain range in crisp 4K CC0 resolution.',
    creator_id: 'official',
    creator_name: 'drop',
    is_official: true,
    media_kind: 'image',
    category: 'nature',
    tone: 'dark',
    tags: ['nature', '8k', 'calm'],
    width: 7680,
    height: 4320,
    fps: null,
    duration_sec: null,
    size_bytes: 6900000,
    sha256: '',
    thumb_url: 'https://images.unsplash.com/photo-1506744038136-46273834b3fb?auto=format&fit=crop&w=960&q=85&fm=jpg',
    preview_url: null,
    file_url: 'https://images.unsplash.com/photo-1506744038136-46273834b3fb?auto=format&fit=crop&w=7680&q=95&fm=jpg',
    r2_object_key: '',
    r2_thumb_key: '',
    license: 'cc0',
    rights_confirmed: true,
    status: 'published',
    downloads: 745,
    likes: 201,
    featured: true,
    created_at: '2026-12-17T00:00:00Z',
  },
];

export function generateInviteCode(): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  const part = (n: number) =>
    Array.from({ length: n }, () => chars[Math.floor(Math.random() * chars.length)]).join('');
  return `DROP-${part(4)}-${part(4)}`;
}

export function slugifyTitle(title: string): string {
  const base = title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 42);
  const rand = Math.random().toString(36).slice(2, 6);
  return `${base || 'wallpaper'}-${rand}`;
}

export function formatBytesCompact(bytes: number | null): string {
  if (!bytes || bytes <= 0) return '—';
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.round(bytes / 1024)} KB`;
}
