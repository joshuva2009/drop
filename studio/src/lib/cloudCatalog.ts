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

export const isCloudConfigured = Boolean(SUPABASE_URL && SUPABASE_ANON_KEY);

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
    tags: ['minimal', 'dark', 'mond'],
    width: 3840,
    height: 2160,
    fps: null,
    duration_sec: null,
    size_bytes: 0,
    sha256: '',
    thumb_url: '',
    preview_url: null,
    file_url: '',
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
    tags: ['milk', 'light', 'editorial'],
    width: 3840,
    height: 2160,
    fps: null,
    duration_sec: null,
    size_bytes: 0,
    sha256: '',
    thumb_url: '',
    preview_url: null,
    file_url: '',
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
    media_kind: 'video',
    category: 'anime',
    tone: 'dark',
    tags: ['anime', 'rain', 'loop'],
    width: 2560,
    height: 1440,
    fps: 60,
    duration_sec: 12,
    size_bytes: 0,
    sha256: '',
    thumb_url: '',
    preview_url: null,
    file_url: '',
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
    tags: ['nature', '4k', 'calm'],
    width: 3840,
    height: 2160,
    fps: null,
    duration_sec: null,
    size_bytes: 0,
    sha256: '',
    thumb_url: '',
    preview_url: null,
    file_url: '',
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
