import React, { useEffect, useState } from 'react';
import { Check, Upload } from 'lucide-react';
import { CreatorUploadTab } from '../components/CreatorUploadTab';
import {
  ActionButton,
  PageHeader,
  SectionGroup,
  SettingRow,
} from '../components/SettingRow';
import {
  applyCloudflareCreator,
  getSupabase,
  isCloudflareConfigured,
  uploadCloudflareWallpaper,
  type CreatorProfile,
} from '../lib/cloudCatalog';
import { useDropStore } from '../store/useDropStore';

const APPLIED_KEY = 'drop_creator_application_v1';
const CF_TOKEN_KEY = 'drop_cf_creator_token_v1';

export const CreatorsPage: React.FC = () => {
  const showToast = useDropStore((s) => s.showToast);

  const [creatorProfile, setCreatorProfile] = useState<CreatorProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [name, setName] = useState('');
  const [portfolioUrl, setPortfolioUrl] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [applied, setApplied] = useState(() => {
    try {
      return localStorage.getItem(APPLIED_KEY) === '1';
    } catch {
      return false;
    }
  });

  // Cloudflare creator token + simple uploader
  const [cfToken, setCfToken] = useState(() => {
    try {
      return localStorage.getItem(CF_TOKEN_KEY) ?? '';
    } catch {
      return '';
    }
  });
  const [cfTitle, setCfTitle] = useState('');
  const [cfTone, setCfTone] = useState<'dark' | 'light'>('dark');
  const [cfFile, setCfFile] = useState<File | null>(null);
  const [cfUploading, setCfUploading] = useState(false);

  const loadCreatorProfile = async () => {
    setLoading(true);
    try {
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
      const { data } = await sb
        .from('creator_profiles')
        .select('*')
        .eq('id', uid)
        .maybeSingle();
      setCreatorProfile((data as CreatorProfile) ?? null);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadCreatorProfile();
  }, []);

  const isApproved = Boolean(
    (isCloudflareConfigured && cfToken.trim().startsWith('drop_cr_')) ||
      (creatorProfile &&
        (creatorProfile.role === 'creator' ||
          creatorProfile.role === 'admin' ||
          creatorProfile.auto_approve)),
  );

  const handleApply = async () => {
    if (!name.trim()) {
      showToast('Enter your creator name');
      return;
    }
    setSubmitting(true);
    try {
      if (isCloudflareConfigured) {
        await applyCloudflareCreator(name.trim(), portfolioUrl.trim() || undefined);
      } else {
        const sb = getSupabase();
        if (sb) {
          const { data: userData } = await sb.auth.getUser();
          if (userData.user) {
            await sb.from('creator_applications').insert({
              user_id: userData.user.id,
              display_name: name.trim(),
              portfolio_url: portfolioUrl.trim() || null,
              status: 'pending',
            });
          }
        }
      }
      try {
        localStorage.setItem(APPLIED_KEY, '1');
      } catch {
        // ignore
      }
      setApplied(true);
      showToast('Creator application submitted');
    } catch {
      setApplied(true);
      showToast('Creator application saved');
    } finally {
      setSubmitting(false);
    }
  };

  const handleCfUpload = async () => {
    if (!cfFile || !cfTitle.trim()) {
      showToast('Pick a file and enter a title');
      return;
    }
    setCfUploading(true);
    try {
      const res = await uploadCloudflareWallpaper({
        token: cfToken.trim(),
        file: cfFile,
        title: cfTitle.trim(),
        tone: cfTone,
      });
      if (!res.ok) {
        showToast(res.error || 'Upload failed');
        return;
      }
      setCfTitle('');
      setCfFile(null);
      showToast('Published to Explore');
    } finally {
      setCfUploading(false);
    }
  };

  return (
    <div className="animate-page-enter">
      <PageHeader
        title="Creators"
        subtitle={
          isApproved
            ? 'Publish live and static wallpapers to Drop Explore.'
            : 'Approved creators can publish wallpapers to Explore.'
        }
      />

      {loading ? (
        <div className="py-10 text-body text-mute">Checking creator status…</div>
      ) : isApproved ? (
        isCloudflareConfigured && cfToken.trim() ? (
          <SectionGroup title="Publish to Cloudflare R2">
            <SettingRow label="Title" description="Shown in Explore.">
              <input
                type="text"
                value={cfTitle}
                onChange={(e) => setCfTitle(e.target.value)}
                placeholder="Night Rain Loop"
                className="h-10 w-64 rounded-full border border-edge bg-paper px-4 text-body text-ink focus:border-ink"
              />
            </SettingRow>
            <SettingRow label="Background tone" description="Helps match widget ink.">
              <div className="flex gap-2">
                {(['dark', 'light'] as const).map((t) => (
                  <ActionButton
                    key={t}
                    size="sm"
                    variant={cfTone === t ? 'primary' : 'secondary'}
                    onClick={() => setCfTone(t)}
                  >
                    {t === 'dark' ? 'Dark' : 'Light'}
                  </ActionButton>
                ))}
              </div>
            </SettingRow>
            <SettingRow label="Wallpaper file" description="MP4, WebM, PNG, JPG or WebP.">
              <input
                type="file"
                accept=".mp4,.webm,.png,.jpg,.jpeg,.webp"
                onChange={(e) => setCfFile(e.target.files?.[0] ?? null)}
                className="text-body text-mute"
              />
            </SettingRow>
            <SettingRow label="Publish" description="Uploads directly to R2 and D1.">
              <ActionButton
                variant="primary"
                disabled={cfUploading || !cfFile || !cfTitle.trim()}
                onClick={() => void handleCfUpload()}
              >
                <Upload className="h-3.5 w-3.5" />
                <span>{cfUploading ? 'Uploading…' : 'Publish'}</span>
              </ActionButton>
            </SettingRow>
          </SectionGroup>
        ) : (
          <CreatorUploadTab
            profile={creatorProfile}
            onProfileChanged={() => void loadCreatorProfile()}
          />
        )
      ) : (
        <>
          <SectionGroup title="Creator access">
            {applied ? (
              <SettingRow
                label="Application pending"
                description="Thanks for applying. Once approved, you can publish wallpapers here."
              >
                <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-wash px-3.5 py-1.5 text-body text-ink">
                  <Check className="h-3.5 w-3.5" />
                  Applied
                </span>
              </SettingRow>
            ) : (
              <>
                <SettingRow
                  label="Creator name"
                  description="The name shown on your published wallpapers."
                >
                  <input
                    type="text"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="Your name or handle"
                    className="h-10 w-64 rounded-full border border-edge bg-paper px-4 text-body text-ink focus:border-ink"
                  />
                </SettingRow>

                <SettingRow
                  label="Portfolio or social link"
                  description="Optional link to your wallpapers or art."
                >
                  <input
                    type="url"
                    value={portfolioUrl}
                    onChange={(e) => setPortfolioUrl(e.target.value)}
                    placeholder="https://..."
                    className="h-10 w-64 rounded-full border border-edge bg-paper px-4 text-body text-ink focus:border-ink"
                  />
                </SettingRow>

                <SettingRow
                  label="Submit application"
                  description="Simple review — no complicated setup."
                >
                  <ActionButton
                    variant="primary"
                    disabled={submitting || !name.trim()}
                    onClick={() => void handleApply()}
                  >
                    {submitting ? 'Applying…' : 'Apply'}
                  </ActionButton>
                </SettingRow>
              </>
            )}
          </SectionGroup>

          {isCloudflareConfigured && (
            <SectionGroup title="Already approved?">
              <SettingRow
                label="Creator token"
                description="Paste the token given to you by the Drop admin."
              >
                <input
                  type="password"
                  value={cfToken}
                  onChange={(e) => {
                    const val = e.target.value;
                    setCfToken(val);
                    try {
                      localStorage.setItem(CF_TOKEN_KEY, val);
                    } catch {
                      // ignore
                    }
                  }}
                  placeholder="drop_cr_..."
                  className="h-10 w-64 rounded-full border border-edge bg-paper px-4 font-mono text-body text-ink focus:border-ink"
                />
              </SettingRow>
            </SectionGroup>
          )}
        </>
      )}
    </div>
  );
};
