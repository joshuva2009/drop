import { createClient, type SupabaseClient, type User } from '@supabase/supabase-js';
import { MOCK_CLOUD_WIDGETS, MOCK_SETUP_PACKS } from '../data/mockCatalog';
import type { CloudWidget, InstalledWidget, SetupPack, WidgetUpdateInfo } from '../types/drop';

const supabaseUrl = (import.meta.env.VITE_SUPABASE_URL as string | undefined)?.trim() ?? '';
const supabaseAnonKey = (import.meta.env.VITE_SUPABASE_ANON_KEY as string | undefined)?.trim() ?? '';

export const isSupabaseConfigured = Boolean(supabaseUrl && supabaseAnonKey);

export const supabase: SupabaseClient | null = isSupabaseConfigured
  ? createClient(supabaseUrl, supabaseAnonKey, {
      auth: {
        persistSession: true,
        autoRefreshToken: true,
      },
    })
  : null;

export async function fetchSetupPacks(): Promise<SetupPack[]> {
  if (!supabase) {
    return MOCK_SETUP_PACKS;
  }

  try {
    const { data, error } = await supabase
      .from('setup_packs')
      .select('*')
      .eq('status', 'published')
      .order('sort_order', { ascending: true });

    if (error || !data || data.length === 0) {
      return MOCK_SETUP_PACKS;
    }

    return data.map((row) => ({
      id: String(row.id),
      slug: String(row.slug),
      edition_code: String(row.edition_code ?? 'EDITION 01'),
      title: String(row.title),
      subtitle: String(row.subtitle ?? ''),
      skin: row.skin === 'play' ? 'play' : 'mono',
      tags: Array.isArray(row.tags) ? (row.tags as string[]) : [],
      pc_video_url: String(row.pc_video_url ?? 'q:\\drop\\test_loop.mp4'),
      pc_video_ultra_url: row.pc_video_ultra_url ? String(row.pc_video_ultra_url) : undefined,
      pc_video_hevc10_url: row.pc_video_hevc10_url ? String(row.pc_video_hevc10_url) : undefined,
      pc_video_av1_url: row.pc_video_av1_url ? String(row.pc_video_av1_url) : undefined,
      pc_preview_url: row.pc_preview_url ? String(row.pc_preview_url) : undefined,
      pc_poster_url: row.pc_poster_url ? String(row.pc_poster_url) : undefined,
      pc_resolution: String(row.pc_resolution ?? '1080P'),
      pc_fps: Number(row.pc_fps ?? 60),
      pc_file_size_mb: Number(row.pc_file_size_mb ?? 1.0),
      accent_hex: String(row.accent_hex ?? '#FFFFFF'),
      quotes: Array.isArray(row.quotes) ? (row.quotes as string[]) : [],
      default_widget_theme:
        (row.default_widget_theme as SetupPack['default_widget_theme']) ?? {},
      creator_label: String(row.creator_label ?? 'Official Team'),
      is_featured: Boolean(row.is_featured),
      sort_order: Number(row.sort_order ?? 0),
    }));
  } catch {
    return MOCK_SETUP_PACKS;
  }
}

export async function fetchCloudWidgets(): Promise<CloudWidget[]> {
  if (!supabase) {
    return MOCK_CLOUD_WIDGETS;
  }

  try {
    const { data, error } = await supabase
      .from('widgets')
      .select('*, widget_versions(version, bundle_url, sha256, bundle_size_kb, changelog, min_engine_version)')
      .eq('status', 'published')
      .order('install_count', { ascending: false });

    if (error || !data || data.length === 0) {
      return MOCK_CLOUD_WIDGETS;
    }

    return data.map((row) => {
      const mockMatch = MOCK_CLOUD_WIDGETS.find((m) => m.slug === row.slug);
      const versions = Array.isArray(row.widget_versions)
        ? (row.widget_versions as Array<Record<string, unknown>>)
        : [];
      const latestVer =
        versions.find((v) => v.version === row.latest_version) ?? versions[0];

      return {
        id: String(row.id),
        slug: String(row.slug),
        name: String(row.name),
        description: String(row.description ?? ''),
        skin: (row.skin as CloudWidget['skin']) ?? 'both',
        category: String(row.category ?? 'General'),
        latest_version: String(row.latest_version ?? '1.0.0'),
        min_engine_version: String(row.min_engine_version ?? '1.0.0'),
        required_providers: Array.isArray(row.required_providers)
          ? (row.required_providers as string[])
          : [],
        install_count: Number(row.install_count ?? 0),
        bundle_url: latestVer?.bundle_url ? String(latestVer.bundle_url) : undefined,
        sha256: latestVer?.sha256 ? String(latestVer.sha256) : undefined,
        bundle_size_kb: Number(latestVer?.bundle_size_kb ?? mockMatch?.bundle_size_kb ?? 24),
        changelog: latestVer?.changelog ? String(latestVer.changelog) : mockMatch?.changelog,
        manifest: mockMatch?.manifest ?? {
          id: String(row.slug),
          name: String(row.name),
          version: String(row.latest_version ?? '1.0.0'),
          min_engine_version: String(row.min_engine_version ?? '1.0.0'),
          width: 280,
          height: 110,
          skin: row.skin === 'play' ? 'play' : 'mono',
          elements: [{ type: 'rect', x: 0, y: 0, w: 280, h: 110, fill: '#0D0D0F' }],
        },
      };
    });
  } catch {
    return MOCK_CLOUD_WIDGETS;
  }
}

export async function checkWidgetUpdatesRpc(
  installed: InstalledWidget[],
  catalog: CloudWidget[],
): Promise<WidgetUpdateInfo[]> {
  if (installed.length === 0) {
    return [];
  }

  if (supabase) {
    try {
      const installedMap = Object.fromEntries(installed.map((w) => [w.id, w.version]));
      const { data, error } = await supabase.rpc('check_widget_updates', {
        installed: installedMap,
        engine_version: '1.0.0',
      });
      if (!error && Array.isArray(data)) {
        return data as WidgetUpdateInfo[];
      }
    } catch {
      // Fall through to local catalog version diff
    }
  }

  const updates: WidgetUpdateInfo[] = [];
  for (const local of installed) {
    const remote = catalog.find((c) => c.slug === local.id);
    if (remote && compareSemver(remote.latest_version, local.version) > 0) {
      updates.push({
        slug: remote.slug,
        latest_version: remote.latest_version,
        bundle_url: remote.bundle_url ?? '',
        sha256: remote.sha256 ?? '',
        bundle_size_kb: remote.bundle_size_kb,
        changelog: remote.changelog ?? 'Updated widget manifest.',
      });
    }
  }
  return updates;
}

export async function incrementWidgetInstallRpc(slug: string): Promise<void> {
  if (!supabase) return;
  try {
    await supabase.rpc('increment_install_count', { p_widget_slug: slug });
  } catch {
    // Non-fatal telemetry
  }
}

export async function submitDmcaReport(input: {
  packId: string;
  reporterEmail: string;
  reason: string;
  evidenceUrl?: string;
}): Promise<{ ok: boolean; message: string }> {
  if (!supabase) {
    return {
      ok: true,
      message: 'Report queued locally (offline mode — configure Supabase to submit remotely).',
    };
  }
  try {
    const { error } = await supabase.from('dmca_reports').insert({
      pack_id: input.packId,
      reporter_email: input.reporterEmail.trim(),
      reason: input.reason.trim(),
      evidence_url: input.evidenceUrl?.trim() || null,
    });
    if (error) {
      return { ok: false, message: error.message };
    }
    return { ok: true, message: 'Copyright report submitted to the Drop moderation queue.' };
  } catch (err) {
    return {
      ok: false,
      message: err instanceof Error ? err.message : 'Failed to submit report',
    };
  }
}

export async function getCurrentUser(): Promise<User | null> {
  if (!supabase) return null;
  try {
    const { data } = await supabase.auth.getUser();
    return data.user ?? null;
  } catch {
    return null;
  }
}

export async function signInWithEmail(email: string, password: string): Promise<{ user: User | null; error: string | null }> {
  if (!supabase) {
    return { user: null, error: 'Supabase is not configured in .env.' };
  }
  const { data, error } = await supabase.auth.signInWithPassword({ email, password });
  return { user: data.user ?? null, error: error?.message ?? null };
}

export async function signUpWithEmail(email: string, password: string): Promise<{ user: User | null; error: string | null }> {
  if (!supabase) {
    return { user: null, error: 'Supabase is not configured in .env.' };
  }
  const { data, error } = await supabase.auth.signUp({ email, password });
  return { user: data.user ?? null, error: error?.message ?? null };
}

export async function signOutSupabase(): Promise<void> {
  if (!supabase) return;
  await supabase.auth.signOut();
}

function compareSemver(a: string, b: string): number {
  const pa = a.split('.').map((n) => parseInt(n, 10) || 0);
  const pb = b.split('.').map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < 3; i += 1) {
    const va = pa[i] ?? 0;
    const vb = pb[i] ?? 0;
    if (va > vb) return 1;
    if (va < vb) return -1;
  }
  return 0;
}
