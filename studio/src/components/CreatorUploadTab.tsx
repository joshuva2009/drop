import React, { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { KeyRound, Trash2, Upload } from 'lucide-react';
import {
  formatBytesCompact,
  getSupabase,
  isCloudConfigured,
  slugifyTitle,
  type CloudWallpaper,
  type CreatorProfile,
  type WallpaperCategory,
  type WallpaperLicense,
} from '../lib/cloudCatalog';
import { isTauriRuntime } from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

interface Props {
  profile: CreatorProfile | null;
  onProfileChanged: () => void;
}

async function generateThumbAndMeta(file: File): Promise<{
  thumbBlob: Blob;
  width: number;
  height: number;
  durationSec: number | null;
  tone: 'dark' | 'light';
}> {
  const isVideo = file.type.startsWith('video/');
  const url = URL.createObjectURL(file);
  try {
    const canvas = document.createElement('canvas');
    canvas.width = 640;
    canvas.height = 360;
    const ctx = canvas.getContext('2d')!;
    let width = 1920;
    let height = 1080;
    let durationSec: number | null = null;

    if (isVideo) {
      const video = document.createElement('video');
      video.muted = true;
      video.src = url;
      await new Promise<void>((resolve, reject) => {
        video.onloadeddata = () => resolve();
        video.onerror = () => reject(new Error('Failed loading video metadata'));
      });
      width = video.videoWidth || 1920;
      height = video.videoHeight || 1080;
      durationSec = Number.isFinite(video.duration) ? Math.round(video.duration * 10) / 10 : null;
      video.currentTime = Math.min(1.0, (video.duration || 1.0) * 0.2);
      await new Promise<void>((resolve) => {
        video.onseeked = () => resolve();
        setTimeout(resolve, 600);
      });
      ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
    } else {
      const img = new Image();
      img.src = url;
      await new Promise<void>((resolve, reject) => {
        img.onload = () => resolve();
        img.onerror = () => reject(new Error('Failed decoding image'));
      });
      width = img.naturalWidth || 1920;
      height = img.naturalHeight || 1080;
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    }

    const px = ctx.getImageData(0, 0, 64, 36).data;
    let lumSum = 0;
    for (let i = 0; i < px.length; i += 4) {
      lumSum += 0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2];
    }
    const avgLum = lumSum / ((px.length / 4) * 255);
    const tone: 'dark' | 'light' = avgLum > 0.58 ? 'light' : 'dark';

    const thumbBlob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob(
        (b) => (b ? resolve(b) : reject(new Error('Thumbnail encode failed'))),
        'image/webp',
        0.84,
      );
    });
    return { thumbBlob, width, height, durationSec, tone };
  } finally {
    URL.revokeObjectURL(url);
  }
}

async function hashFileSha256(file: File): Promise<string> {
  const anyFile = file as File & { path?: string };
  if (isTauriRuntime() && anyFile.path) {
    return invoke<string>('compute_file_sha256', { path: anyFile.path });
  }
  const buf = await file.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', buf);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

export const CreatorUploadTab: React.FC<Props> = ({ profile, onProfileChanged }) => {
  const showToast = useDropStore((s) => s.showToast);

  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [inviteCode, setInviteCode] = useState('');
  const [busy, setBusy] = useState(false);

  const [file, setFile] = useState<File | null>(null);
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [category, setCategory] = useState<WallpaperCategory>('minimal');
  const [tone, setTone] = useState<'dark' | 'light'>('dark');
  const [tags, setTags] = useState('');
  const [license, setLicense] = useState<WallpaperLicense>('drop_original');
  const [rightsConfirmed, setRightsConfirmed] = useState(false);
  const [uploadStage, setUploadStage] = useState<string | null>(null);
  const [myUploads, setMyUploads] = useState<CloudWallpaper[]>([]);

  const loadMyUploads = async () => {
    const sb = getSupabase();
    if (!sb || !profile) return;
    const { data } = await sb
      .from('wallpapers')
      .select('*')
      .eq('creator_id', profile.id)
      .order('created_at', { ascending: false });
    if (Array.isArray(data)) setMyUploads(data as CloudWallpaper[]);
  };

  useEffect(() => {
    void loadMyUploads();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profile?.id]);

  if (!isCloudConfigured) {
    return (
      <div className="rounded-xl border border-white/[0.08] bg-[#111115] p-6 text-[13px] text-[#8E8E96]">
        Configure <code className="font-mono text-white">VITE_SUPABASE_URL</code> and{' '}
        <code className="font-mono text-white">VITE_SUPABASE_ANON_KEY</code> in{' '}
        <code className="font-mono text-white">studio/.env</code> to enable creator sign-in, friend invite codes, and R2 wallpaper uploads.
        See <code className="font-mono text-white">supabase/README_SETUP.md</code>.
      </div>
    );
  }

  const handleAuth = async (mode: 'signin' | 'signup') => {
    const sb = getSupabase();
    if (!sb || !email.trim() || !password) return;
    setBusy(true);
    try {
      const res =
        mode === 'signin'
          ? await sb.auth.signInWithPassword({ email: email.trim(), password })
          : await sb.auth.signUp({ email: email.trim(), password });
      if (res.error) throw res.error;
      showToast(mode === 'signin' ? 'Signed in' : 'Account created — check email if verification is enabled');
      onProfileChanged();
    } catch (e) {
      showToast(`Auth error: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRedeemInvite = async () => {
    const sb = getSupabase();
    if (!sb || !inviteCode.trim()) return;
    setBusy(true);
    try {
      const { data, error } = await sb.rpc('redeem_creator_invite', {
        invite_code: inviteCode.trim(),
      });
      if (error) throw error;
      const res = data as { ok?: boolean; error?: string };
      if (!res?.ok) throw new Error(res?.error || 'Invalid invite code');
      showToast('Invite accepted! Creator Upload Studio unlocked.');
      setInviteCode('');
      onProfileChanged();
    } catch (e) {
      showToast(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleUpload = async () => {
    const sb = getSupabase();
    if (!sb || !profile || !file || !title.trim() || !rightsConfirmed) return;
    setBusy(true);
    try {
      setUploadStage('Preparing thumbnail & metadata…');
      const { thumbBlob, width, height, durationSec, tone: detectedTone } =
        await generateThumbAndMeta(file);
      setTone(detectedTone);
      setUploadStage('Computing SHA-256 digest…');
      const sha256 = await hashFileSha256(file);
      const ext = file.name.split('.').pop()?.toLowerCase() || (file.type.startsWith('video/') ? 'mp4' : 'png');
      const slug = slugifyTitle(title);

      setUploadStage('Requesting signed R2 upload URLs…');
      const { data: signData, error: signErr } = await sb.functions.invoke('r2-presign', {
        body: {
          action: 'put',
          slug,
          ext,
          size_bytes: file.size,
          thumb_bytes: thumbBlob.size,
        },
      });
      if (signErr || !signData?.ok) throw new Error(signErr?.message || signData?.error || 'Failed to presign R2 URL');

      setUploadStage('Uploading wallpaper to Cloudflare R2…');
      const putFile = await fetch(signData.file_upload_url, { method: 'PUT', body: file });
      if (!putFile.ok) throw new Error(`R2 media upload failed (HTTP ${putFile.status})`);
      const putThumb = await fetch(signData.thumb_upload_url, { method: 'PUT', body: thumbBlob });
      if (!putThumb.ok) throw new Error(`R2 thumbnail upload failed (HTTP ${putThumb.status})`);

      setUploadStage('Publishing to Explore catalog…');
      const status = signData.auto_approve ? 'published' : 'pending';
      const { error: insErr } = await sb.from('wallpapers').insert({
        slug,
        title: title.trim(),
        description: description.trim(),
        creator_id: profile.id,
        creator_name: profile.username,
        is_official: profile.role === 'admin',
        media_kind: file.type.startsWith('video/') ? 'video' : 'image',
        category,
        tone: detectedTone,
        tags: tags.split(',').map((t) => t.trim().toLowerCase()).filter(Boolean),
        width,
        height,
        duration_sec: durationSec,
        size_bytes: file.size,
        sha256,
        thumb_url: signData.thumb_url,
        file_url: signData.file_url,
        r2_object_key: signData.file_key,
        r2_thumb_key: signData.thumb_key,
        license,
        rights_confirmed: true,
        status,
      });
      if (insErr) throw insErr;

      showToast(status === 'published' ? 'Published to Explore!' : 'Submitted for admin approval');
      setFile(null);
      setTitle('');
      setDescription('');
      setTags('');
      setRightsConfirmed(false);
      await loadMyUploads();
    } catch (e) {
      showToast(`Upload failed: ${String(e)}`);
    } finally {
      setUploadStage(null);
      setBusy(false);
    }
  };

  const handleDelete = async (wp: CloudWallpaper) => {
    const sb = getSupabase();
    if (!sb) return;
    try {
      await sb.functions.invoke('r2-presign', {
        body: { action: 'delete', keys: [wp.r2_object_key, wp.r2_thumb_key] },
      });
      await sb.from('wallpapers').delete().eq('id', wp.id);
      showToast(`Deleted ${wp.title}`);
      await loadMyUploads();
    } catch (e) {
      showToast(`Delete failed: ${String(e)}`);
    }
  };

  if (!profile) {
    return (
      <div className="mx-auto max-w-[440px] space-y-4 rounded-2xl border border-white/[0.08] bg-[#111115] p-6">
        <div>
          <h3 className="text-[15px] font-semibold text-[#F4F4F5]">Creator Sign In</h3>
          <p className="mt-1 text-[12px] text-[#8E8E96]">
            Sign in to upload official Drop wallpapers or redeem a friend invite code.
          </p>
        </div>
        <input
          type="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          placeholder="you@domain.com"
          className="w-full rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
        />
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          placeholder="Password"
          className="w-full rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
        />
        <div className="flex gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleAuth('signin')}
            className="flex-1 rounded-lg bg-white py-2 text-[12.5px] font-semibold text-[#09090B]"
          >
            Sign In
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleAuth('signup')}
            className="flex-1 rounded-lg border border-white/[0.12] bg-[#1A1A1F] py-2 text-[12.5px] text-[#F4F4F5]"
          >
            Create Account
          </button>
        </div>
      </div>
    );
  }

  if (profile.role === 'user') {
    return (
      <div className="mx-auto max-w-[460px] space-y-4 rounded-2xl border border-white/[0.08] bg-[#111115] p-6">
        <div className="flex items-center gap-2 text-[#F4F4F5]">
          <KeyRound className="h-4 w-4" />
          <h3 className="text-[15px] font-semibold">Have a Friend Invite Code?</h3>
        </div>
        <p className="text-[12px] text-[#8E8E96]">
          Uploads are invite-only to keep Drop wallpapers clean and copyright-safe. Enter your invite code to unlock Creator Upload Studio.
        </p>
        <div className="flex gap-2">
          <input
            type="text"
            value={inviteCode}
            onChange={(e) => setInviteCode(e.target.value.toUpperCase())}
            placeholder="DROP-XXXX-XXXX"
            className="flex-1 rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 font-mono text-[12.5px] uppercase text-[#F4F4F5] focus:border-white/25 focus:outline-none"
          />
          <button
            type="button"
            disabled={busy || !inviteCode.trim()}
            onClick={() => void handleRedeemInvite()}
            className="rounded-lg bg-white px-4 py-2 text-[12.5px] font-semibold text-[#09090B] disabled:opacity-50"
          >
            Unlock
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="space-y-4 rounded-2xl border border-white/[0.08] bg-[#111115] p-5">
        <div className="flex items-center justify-between">
          <h3 className="text-[14px] font-semibold text-[#F4F4F5]">Upload Non-Copyright Wallpaper</h3>
          <span className="font-mono text-[11px] text-[#8E8E96]">
            @{profile.username} · {profile.role}
          </span>
        </div>

        <label className="flex cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-white/[0.15] bg-[#141418] p-6 text-center transition hover:border-white/30">
          <Upload className="h-5 w-5 text-[#8E8E96]" />
          <span className="text-[12.5px] text-[#D4D4D8]">
            {file ? `${file.name} (${formatBytesCompact(file.size)})` : 'Choose .mp4, .webm, .png, .jpg, or .webp'}
          </span>
          <input
            type="file"
            accept=".mp4,.webm,.png,.jpg,.jpeg,.webp"
            className="hidden"
            onChange={(e) => {
              const f = e.target.files?.[0] ?? null;
              setFile(f);
              if (f && !title) setTitle(f.name.replace(/\.[^.]+$/, '').replace(/[_-]+/g, ' '));
            }}
          />
        </label>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Title"
            className="rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
          />
          <input
            type="text"
            value={tags}
            onChange={(e) => setTags(e.target.value)}
            placeholder="Tags (comma-separated)"
            className="rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
          />
          <select
            value={category}
            onChange={(e) => setCategory(e.target.value as WallpaperCategory)}
            className="rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:outline-none"
          >
            {['minimal', 'anime', 'nature', 'abstract', 'cyber', 'monochrome', 'scifi'].map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>
          <select
            value={license}
            onChange={(e) => setLicense(e.target.value as WallpaperLicense)}
            className="rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:outline-none"
          >
            <option value="drop_original">Drop Original Free License</option>
            <option value="cc0">CC0 Public Domain</option>
            <option value="ai_original">AI-Generated Original</option>
          </select>
        </div>

        <input
          type="text"
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="Short description (optional)"
          className="w-full rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
        />

        <div className="flex items-center gap-3 text-[12px] text-[#8E8E96]">
          <span>Detected Tone:</span>
          <button
            type="button"
            onClick={() => setTone('dark')}
            className={`rounded-full border px-2.5 py-0.5 ${tone === 'dark' ? 'border-white bg-white font-semibold text-[#09090B]' : 'border-white/10'}`}
          >
            Dark
          </button>
          <button
            type="button"
            onClick={() => setTone('light')}
            className={`rounded-full border px-2.5 py-0.5 ${tone === 'light' ? 'border-white bg-white font-semibold text-[#09090B]' : 'border-white/10'}`}
          >
            Light
          </button>
        </div>

        <label className="flex items-start gap-2.5 text-[12px] text-[#D4D4D8]">
          <input
            type="checkbox"
            checked={rightsConfirmed}
            onChange={(e) => setRightsConfirmed(e.target.checked)}
            className="mt-0.5"
          />
          <span>
            I confirm this wallpaper is my original/non-copyright work and safe to distribute freely in Drop.
          </span>
        </label>

        {uploadStage && (
          <div className="font-mono text-[11.5px] text-emerald-300">{uploadStage}</div>
        )}

        <button
          type="button"
          disabled={busy || !file || !title.trim() || !rightsConfirmed}
          onClick={() => void handleUpload()}
          className="rounded-lg bg-white px-4 py-2 text-[12.5px] font-semibold text-[#09090B] disabled:opacity-50"
        >
          {busy ? 'Uploading…' : 'Upload to Explore'}
        </button>
      </div>

      {myUploads.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-[12px] font-medium uppercase tracking-[0.08em] text-[#686870]">
            My Uploads ({myUploads.length})
          </h4>
          {myUploads.map((wp) => (
            <div
              key={wp.id}
              className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-[#111115] px-4 py-2.5"
            >
              <div>
                <div className="text-[13px] font-medium text-[#F4F4F5]">{wp.title}</div>
                <div className="font-mono text-[10.5px] text-[#8E8E96]">
                  {wp.status.toUpperCase()} · {wp.downloads} downloads · {wp.category}
                </div>
              </div>
              <button
                type="button"
                onClick={() => void handleDelete(wp)}
                className="rounded-md p-1.5 text-[#686870] hover:bg-red-500/10 hover:text-red-300"
                aria-label="Delete upload"
              >
                <Trash2 className="h-4 w-4" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
