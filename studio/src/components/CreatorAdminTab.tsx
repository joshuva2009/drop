import React, { useEffect, useState } from 'react';
import { Check, Copy, Shield, Star, X } from 'lucide-react';
import {
  generateInviteCode,
  getSupabase,
  type CloudWallpaper,
  type CreatorInvite,
  type CreatorProfile,
} from '../lib/cloudCatalog';
import { useDropStore } from '../store/useDropStore';

export const CreatorAdminTab: React.FC = () => {
  const showToast = useDropStore((s) => s.showToast);

  const [friendLabel, setFriendLabel] = useState('');
  const [grantAuto, setGrantAuto] = useState(true);
  const [invites, setInvites] = useState<CreatorInvite[]>([]);
  const [creators, setCreators] = useState<CreatorProfile[]>([]);
  const [pending, setPending] = useState<CloudWallpaper[]>([]);

  const loadAll = async () => {
    const sb = getSupabase();
    if (!sb) return;
    const [invRes, profRes, wpRes] = await Promise.all([
      sb.from('creator_invites').select('*').order('created_at', { ascending: false }),
      sb.from('profiles').select('*').in('role', ['creator', 'admin']).order('created_at', { ascending: false }),
      sb.from('wallpapers').select('*').eq('status', 'pending').order('created_at', { ascending: false }),
    ]);
    if (Array.isArray(invRes.data)) setInvites(invRes.data as CreatorInvite[]);
    if (Array.isArray(profRes.data)) setCreators(profRes.data as CreatorProfile[]);
    if (Array.isArray(wpRes.data)) setPending(wpRes.data as CloudWallpaper[]);
  };

  useEffect(() => {
    void loadAll();
  }, []);

  const handleCreateInvite = async () => {
    const sb = getSupabase();
    if (!sb) return;
    const code = generateInviteCode();
    const { data: userData } = await sb.auth.getUser();
    const { error } = await sb.from('creator_invites').insert({
      code,
      created_by: userData.user?.id ?? null,
      label: friendLabel.trim() || 'Friend',
      grant_auto_approve: grantAuto,
      max_uses: 1,
    });
    if (error) {
      showToast(`Invite error: ${error.message}`);
      return;
    }
    await navigator.clipboard.writeText(code).catch(() => null);
    setFriendLabel('');
    showToast(`Copied invite code ${code}`);
    await loadAll();
  };

  const handleToggleAuto = async (p: CreatorProfile) => {
    const sb = getSupabase();
    if (!sb) return;
    await sb.from('profiles').update({ auto_approve: !p.auto_approve }).eq('id', p.id);
    await loadAll();
  };

  const handleRevoke = async (p: CreatorProfile) => {
    const sb = getSupabase();
    if (!sb || p.role === 'admin') return;
    await sb.from('profiles').update({ role: 'user', auto_approve: false }).eq('id', p.id);
    showToast(`Revoked creator access for @${p.username}`);
    await loadAll();
  };

  const handleModerate = async (wp: CloudWallpaper, patch: Partial<CloudWallpaper>) => {
    const sb = getSupabase();
    if (!sb) return;
    await sb.from('wallpapers').update(patch).eq('id', wp.id);
    await loadAll();
  };

  return (
    <div className="space-y-6">
      <div className="space-y-3 rounded-[2px] border border-line bg-wash p-5">
        <div className="flex items-center gap-2 text-body font-medium text-ink">
          <Shield className="h-4 w-4 text-ok" />
          <span>Invite a Friend</span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            value={friendLabel}
            onChange={(e) => setFriendLabel(e.target.value)}
            placeholder="Friend's name (e.g. Kaito)"
            className="flex-1 min-w-[200px] rounded-[2px] border border-edge bg-paper px-3 py-2 text-body text-ink focus:border-ink"
          />
          <label className="flex items-center gap-2 text-body text-mute">
            <input
              type="checkbox"
              checked={grantAuto}
              onChange={(e) => setGrantAuto(e.target.checked)}
            />
            Auto-approve uploads
          </label>
          <button
            type="button"
            onClick={() => void handleCreateInvite()}
            className="rounded-[2px] bg-ink px-4 py-2 text-body font-medium text-paper"
          >
            Generate Invite Code
          </button>
        </div>
      </div>

      {invites.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-caption font-medium text-mute">
            Active Invites ({invites.length})
          </h4>
          {invites.map((inv) => (
            <div
              key={inv.code}
              className="flex items-center justify-between rounded-[2px] border border-line bg-wash px-4 py-2"
            >
              <div>
                <div className="text-body text-ink">{inv.code}</div>
                <div className="text-caption text-mute">
                  {inv.label || 'Friend'} · {inv.uses_count}/{inv.max_uses} used · {inv.grant_auto_approve ? 'Auto-approve' : 'Review queue'}
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard.writeText(inv.code);
                  showToast(`Copied ${inv.code}`);
                }}
                className="rounded-[2px] p-1.5 text-mute hover:text-ink"
                aria-label="Copy invite code"
              >
                <Copy className="h-3.5 w-3.5" />
              </button>
            </div>
          ))}
        </div>
      )}

      {creators.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-caption font-medium text-mute">
            Friends & Creators ({creators.length})
          </h4>
          {creators.map((c) => (
            <div
              key={c.id}
              className="flex items-center justify-between rounded-[2px] border border-line bg-wash px-4 py-2"
            >
              <div>
                <div className="text-body font-medium text-ink">@{c.username}</div>
                <div className="text-caption text-mute">
                  {c.role.toUpperCase()} · {c.auto_approve ? 'Auto-Approve ON' : 'Manual Review'}
                </div>
              </div>
              {c.role !== 'admin' && (
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => void handleToggleAuto(c)}
                    className="rounded-[2px] border border-line px-2.5 py-1 text-caption text-ink hover:border-ink"
                  >
                    Toggle Auto
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleRevoke(c)}
                    className="rounded-[2px] border border-danger px-2.5 py-1 text-caption text-danger hover:bg-danger/[0.07]"
                  >
                    Revoke
                  </button>
                </div>
              )}
            </div>
          ))}
        </div>
      )}

      <div className="space-y-2">
        <h4 className="text-caption font-medium text-mute">
          Submission Queue ({pending.length})
        </h4>
        {pending.length === 0 ? (
          <div className="rounded-[2px] border border-line bg-wash px-4 py-6 text-center text-body text-mute">
            No pending friend submissions.
          </div>
        ) : (
          pending.map((wp) => (
            <div
              key={wp.id}
              className="flex items-center justify-between rounded-[2px] border border-line bg-wash px-4 py-2.5"
            >
              <div>
                <div className="text-body font-medium text-ink">{wp.title}</div>
                <div className="text-caption text-mute">
                  by @{wp.creator_name} · {wp.category} · {wp.license}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'published' })}
                  className="inline-flex items-center gap-1 rounded-[2px] bg-ok/[0.08] px-2.5 py-1 text-caption text-ok"
                >
                  <Check className="h-3 w-3" />
                  Approve
                </button>
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'published', featured: true })}
                  className="inline-flex items-center gap-1 rounded-[2px] bg-ink/[0.07] px-2.5 py-1 text-caption text-ink"
                >
                  <Star className="h-3 w-3" />
                  Feature
                </button>
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'rejected' })}
                  className="inline-flex items-center gap-1 rounded-[2px] bg-danger/[0.07] px-2.5 py-1 text-caption text-danger"
                >
                  <X className="h-3 w-3" />
                  Reject
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
