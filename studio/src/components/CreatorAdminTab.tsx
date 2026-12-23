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
      <div className="space-y-3 rounded-2xl border border-white/[0.08] bg-[#111115] p-5">
        <div className="flex items-center gap-2 text-[14px] font-semibold text-[#F4F4F5]">
          <Shield className="h-4 w-4 text-emerald-400" />
          <span>Invite a Friend</span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            value={friendLabel}
            onChange={(e) => setFriendLabel(e.target.value)}
            placeholder="Friend's name (e.g. Kaito)"
            className="flex-1 min-w-[200px] rounded-lg border border-white/[0.08] bg-[#16161A] px-3 py-2 text-[12.5px] text-[#F4F4F5] focus:border-white/25 focus:outline-none"
          />
          <label className="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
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
            className="rounded-lg bg-white px-4 py-2 text-[12.5px] font-semibold text-[#09090B]"
          >
            Generate Invite Code
          </button>
        </div>
      </div>

      {invites.length > 0 && (
        <div className="space-y-2">
          <h4 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
            Active Invites ({invites.length})
          </h4>
          {invites.map((inv) => (
            <div
              key={inv.code}
              className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-[#111115] px-4 py-2"
            >
              <div>
                <div className="font-mono text-[12.5px] text-[#F4F4F5]">{inv.code}</div>
                <div className="text-[11px] text-[#8E8E96]">
                  {inv.label || 'Friend'} · {inv.uses_count}/{inv.max_uses} used · {inv.grant_auto_approve ? 'Auto-approve' : 'Review queue'}
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard.writeText(inv.code);
                  showToast(`Copied ${inv.code}`);
                }}
                className="rounded-md p-1.5 text-[#8E8E96] hover:text-white"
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
          <h4 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
            Friends & Creators ({creators.length})
          </h4>
          {creators.map((c) => (
            <div
              key={c.id}
              className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-[#111115] px-4 py-2"
            >
              <div>
                <div className="text-[13px] font-medium text-[#F4F4F5]">@{c.username}</div>
                <div className="font-mono text-[10.5px] text-[#8E8E96]">
                  {c.role.toUpperCase()} · {c.auto_approve ? 'Auto-Approve ON' : 'Manual Review'}
                </div>
              </div>
              {c.role !== 'admin' && (
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => void handleToggleAuto(c)}
                    className="rounded-md border border-white/[0.08] px-2.5 py-1 text-[11px] text-[#D4D4D8] hover:border-white/25"
                  >
                    Toggle Auto
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleRevoke(c)}
                    className="rounded-md border border-red-500/25 px-2.5 py-1 text-[11px] text-red-300 hover:bg-red-500/10"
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
        <h4 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[#686870]">
          Submission Queue ({pending.length})
        </h4>
        {pending.length === 0 ? (
          <div className="rounded-xl border border-white/[0.07] bg-[#111115] px-4 py-6 text-center text-[12px] text-[#686870]">
            No pending friend submissions.
          </div>
        ) : (
          pending.map((wp) => (
            <div
              key={wp.id}
              className="flex items-center justify-between rounded-xl border border-white/[0.07] bg-[#111115] px-4 py-2.5"
            >
              <div>
                <div className="text-[13px] font-medium text-[#F4F4F5]">{wp.title}</div>
                <div className="font-mono text-[10.5px] text-[#8E8E96]">
                  by @{wp.creator_name} · {wp.category} · {wp.license}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'published' })}
                  className="inline-flex items-center gap-1 rounded-md bg-emerald-500/20 px-2.5 py-1 text-[11px] text-emerald-300"
                >
                  <Check className="h-3 w-3" />
                  Approve
                </button>
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'published', featured: true })}
                  className="inline-flex items-center gap-1 rounded-md bg-white/10 px-2.5 py-1 text-[11px] text-white"
                >
                  <Star className="h-3 w-3" />
                  Feature
                </button>
                <button
                  type="button"
                  onClick={() => void handleModerate(wp, { status: 'rejected' })}
                  className="inline-flex items-center gap-1 rounded-md bg-red-500/15 px-2.5 py-1 text-[11px] text-red-300"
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
