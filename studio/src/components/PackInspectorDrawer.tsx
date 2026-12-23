import React, { useState } from 'react';
import { Bookmark, Check, Flag, X } from 'lucide-react';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { selectPackVideoUrl } from '../lib/quality';
import { submitDmcaReport } from '../lib/supabase';
import { useDropStore } from '../store/useDropStore';
import { PackArtwork } from './PackArtwork';

export const PackInspectorDrawer: React.FC = () => {
  const pack = useDropStore((s) => s.inspectorPack);
  const setPack = useDropStore((s) => s.setInspectorPack);
  const bookmarkedSlugs = useDropStore((s) => s.bookmarkedSlugs);
  const toggleBookmark = useDropStore((s) => s.toggleBookmark);
  const applySetupPack = useDropStore((s) => s.applySetupPack);
  const applyingPackId = useDropStore((s) => s.applyingPackId);
  const downloadProgress = useDropStore((s) => s.downloadProgress);
  const videoQuality = useDropStore((s) => s.videoQuality);
  const supportedCodecs = useDropStore((s) => s.supportedCodecs);
  const monitors = useDropStore((s) => s.monitors);
  const selectedMonitorId = useDropStore((s) => s.selectedMonitorId);
  const setSelectedMonitorId = useDropStore((s) => s.setSelectedMonitorId);
  const showToast = useDropStore((s) => s.showToast);

  const [applyWallpaper, setApplyWallpaper] = useState(true);
  const [applyWidgets, setApplyWidgets] = useState(true);
  const [dmcaOpen, setDmcaOpen] = useState(false);
  const [dmcaEmail, setDmcaEmail] = useState('');
  const [dmcaReason, setDmcaReason] = useState('');
  const [dmcaEvidence, setDmcaEvidence] = useState('');
  const [dmcaSubmitting, setDmcaSubmitting] = useState(false);
  const [previewFailed, setPreviewFailed] = useState(false);

  if (!pack) return null;

  const isBookmarked = bookmarkedSlugs.includes(pack.slug);
  const isApplying = applyingPackId === pack.id;
  const selectedTier = selectPackVideoUrl(pack, videoQuality, supportedCodecs);
  const playPalette =
    PLAY_PALETTES.find((p) => p.id === pack.default_widget_theme.palette) ??
    PLAY_PALETTES[0];

  const handleDmcaSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!dmcaEmail.trim() || !dmcaReason.trim()) return;
    setDmcaSubmitting(true);
    const res = await submitDmcaReport({
      packId: pack.id,
      reporterEmail: dmcaEmail,
      reason: dmcaReason,
      evidenceUrl: dmcaEvidence,
    });
    setDmcaSubmitting(false);
    showToast(res.message);
    if (res.ok) {
      setDmcaOpen(false);
      setDmcaEmail('');
      setDmcaReason('');
      setDmcaEvidence('');
    }
  };

  return (
    <div
      className="fixed inset-0 z-40 flex justify-end bg-black/45 backdrop-blur-[2px]"
      onClick={() => setPack(null)}
    >
      <aside
        className="animate-drawer-right flex h-full w-[340px] flex-col border-l border-white/[0.08] bg-[#0D0D10] text-[#F4F4F5]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-white/8 px-5 py-4">
          <span className="font-mono text-[10px] uppercase tracking-[0.08em] text-[#A1A1AA]">
            {pack.edition_code} · {pack.creator_label.toUpperCase()}
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => toggleBookmark(pack.slug)}
              className={`flex h-7 w-7 items-center justify-center rounded-full border transition ${
                isBookmarked
                  ? 'border-white/30 bg-white/15 text-white'
                  : 'border-white/10 text-[#A1A1AA] hover:text-white'
              }`}
              aria-label="Bookmark pack"
            >
              <Bookmark className="h-3.5 w-3.5" fill={isBookmarked ? 'currentColor' : 'none'} />
            </button>
            <button
              type="button"
              onClick={() => setPack(null)}
              className="flex h-7 w-7 items-center justify-center rounded-full border border-white/10 text-[#A1A1AA] transition hover:text-white"
              aria-label="Close inspector"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* Scrollable Content */}
        <div className="flex-1 overflow-y-auto px-5 py-5 space-y-5">
          <div className="relative aspect-video w-full overflow-hidden rounded-xl border border-white/10">
            <PackArtwork slug={pack.slug} className="h-full w-full" />
            {pack.pc_preview_url && !previewFailed && (
              <video
                src={pack.pc_preview_url}
                autoPlay
                loop
                muted
                playsInline
                onError={() => setPreviewFailed(true)}
                className="absolute inset-0 h-full w-full object-cover"
              />
            )}
          </div>

          <div>
            <div className="flex items-baseline justify-between gap-2">
              <h2 className="text-[20px] font-medium tracking-[-0.02em] text-white">
                {pack.title}
              </h2>
              <span className="font-mono text-[10px] uppercase tracking-[0.08em] text-[#A1A1AA]">
                {pack.skin}
              </span>
            </div>
            <p className="mt-1.5 text-[13px] leading-relaxed text-[#A1A1AA]">
              {pack.subtitle}
            </p>
            <div className="mt-3 font-mono text-[10px] uppercase tracking-[0.08em] text-[#6E6E77]">
              {selectedTier.tierLabel} · {pack.pc_fps} FPS · {pack.pc_file_size_mb.toFixed(1)} MB
            </div>
          </div>

          {/* Included Widget Theme Preview */}
          <div className="rounded-xl border border-white/8 bg-[#0A0A0C] p-3.5">
            <div className="mb-2.5 font-mono text-[10px] uppercase tracking-[0.08em] text-[#6E6E77]">
              INCLUDED WIDGET THEME
            </div>
            {pack.skin === 'mono' ? (
              <div
                className={`rounded-lg border p-3 ${
                  pack.default_widget_theme.surface === 'paper'
                    ? 'border-black/10 bg-[#F3F2EC] text-[#0A0A0C]'
                    : 'border-white/10 bg-[#0D0D0F] text-white'
                }`}
              >
                <div className="text-[24px] font-light tracking-[-0.03em] tabular-nums leading-none">
                  09:41
                </div>
                <div className="mt-2 font-serif text-[13px] italic opacity-75">
                  “{pack.quotes[0] ?? 'Clarity through reduction.'}”
                </div>
              </div>
            ) : (
              <div
                className="flex items-center justify-between rounded-full px-4 py-3"
                style={{ backgroundColor: playPalette.ink, color: playPalette.paper }}
              >
                <div>
                  <div className="text-[22px] font-semibold tracking-[-0.03em] tabular-nums leading-none">
                    09:41
                  </div>
                  <div className="mt-1 font-mono text-[10px] opacity-70">
                    D-14 · MILESTONE
                  </div>
                </div>
                <div
                  className="h-7 w-7 rounded-full"
                  style={{ backgroundColor: playPalette.accent }}
                />
              </div>
            )}
          </div>

          {/* Apply Toggles */}
          <div className="space-y-2.5 rounded-xl border border-white/8 bg-[#18181B]/60 p-3.5">
            <button
              type="button"
              onClick={() => setApplyWallpaper(!applyWallpaper)}
              className="flex w-full items-center justify-between text-left text-[13px] text-white"
            >
              <span>Apply Live Wallpaper</span>
              <span
                className={`flex h-4 w-4 items-center justify-center rounded border ${
                  applyWallpaper
                    ? 'border-white bg-white text-[#0A0A0C]'
                    : 'border-white/25 bg-transparent'
                }`}
              >
                {applyWallpaper && <Check className="h-3 w-3" />}
              </span>
            </button>

            <div className="h-px bg-white/8" />

            <button
              type="button"
              onClick={() => setApplyWidgets(!applyWidgets)}
              className="flex w-full items-center justify-between text-left text-[13px] text-white"
            >
              <span>Apply Widget Theme &amp; Quotes</span>
              <span
                className={`flex h-4 w-4 items-center justify-center rounded border ${
                  applyWidgets
                    ? 'border-white bg-white text-[#0A0A0C]'
                    : 'border-white/25 bg-transparent'
                }`}
              >
                {applyWidgets && <Check className="h-3 w-3" />}
              </span>
            </button>
          </div>
        </div>

        {/* Footer CTA */}
        <div className="border-t border-white/8 px-5 py-4 space-y-3">
          {monitors.length > 1 && (
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono text-[10px] uppercase tracking-[0.08em] text-[#6E6E77]">
                TARGET
              </span>
              <div className="flex flex-wrap gap-1">
                <button
                  type="button"
                  onClick={() => setSelectedMonitorId(null)}
                  className={`rounded-full px-2.5 py-0.5 font-mono text-[10px] transition ${
                    selectedMonitorId === null
                      ? 'bg-white text-[#0A0A0C]'
                      : 'border border-white/10 text-[#A1A1AA] hover:text-white'
                  }`}
                >
                  All
                </button>
                {monitors.map((m, idx) => (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setSelectedMonitorId(m.id)}
                    className={`rounded-full px-2.5 py-0.5 font-mono text-[10px] transition ${
                      selectedMonitorId === m.id
                        ? 'bg-white text-[#0A0A0C]'
                        : 'border border-white/10 text-[#A1A1AA] hover:text-white'
                    }`}
                  >
                    Monitor {idx + 1}
                  </button>
                ))}
              </div>
            </div>
          )}

          {isApplying && (
            <div className="space-y-1.5">
              <div className="flex justify-between font-mono text-[10px] uppercase tracking-[0.08em] text-[#A1A1AA]">
                <span>SYNCING SETUP</span>
                <span>{downloadProgress}%</span>
              </div>
              <div className="h-1 w-full overflow-hidden rounded-full bg-white/10">
                <div
                  className="h-full bg-white transition-all duration-200"
                  style={{ width: `${downloadProgress}%` }}
                />
              </div>
            </div>
          )}

          <button
            type="button"
            disabled={isApplying || (!applyWallpaper && !applyWidgets)}
            onClick={() =>
              void applySetupPack(pack, { applyWallpaper, applyWidgets })
            }
            className="w-full rounded-full bg-white py-2.5 text-[13px] font-semibold text-[#0A0A0C] transition hover:bg-zinc-200 disabled:opacity-45"
          >
            {isApplying ? `Applying… ${downloadProgress}%` : 'Apply Setup'}
          </button>

          <button
            type="button"
            onClick={() => setDmcaOpen(true)}
            className="flex w-full items-center justify-center gap-1.5 text-[11px] text-[#6E6E77] transition hover:text-[#A1A1AA]"
          >
            <Flag className="h-3 w-3" />
            <span>Report Copyright / DMCA</span>
          </button>
        </div>
      </aside>

      {/* DMCA Modal */}
      {dmcaOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
          onClick={() => setDmcaOpen(false)}
        >
          <form
            onSubmit={(e) => void handleDmcaSubmit(e)}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md rounded-2xl border border-white/12 bg-[#111114] p-5 space-y-4"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-[15px] font-medium text-white">
                Report Copyright / DMCA
              </h3>
              <button
                type="button"
                onClick={() => setDmcaOpen(false)}
                className="text-[#6E6E77] hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <p className="text-[12px] text-[#A1A1AA]">
              Pack: <span className="text-white">{pack.title}</span> ({pack.edition_code})
            </p>
            <input
              type="email"
              required
              value={dmcaEmail}
              onChange={(e) => setDmcaEmail(e.target.value)}
              placeholder="Your contact email"
              className="w-full rounded-xl border border-white/10 bg-[#18181B] px-3 py-2 text-[13px] text-white placeholder-[#6E6E77] focus:border-white/30 focus:outline-none"
            />
            <textarea
              required
              rows={3}
              value={dmcaReason}
              onChange={(e) => setDmcaReason(e.target.value)}
              placeholder="Describe the copyright claim or ownership details..."
              className="w-full rounded-xl border border-white/10 bg-[#18181B] px-3 py-2 text-[13px] text-white placeholder-[#6E6E77] focus:border-white/30 focus:outline-none"
            />
            <input
              type="url"
              value={dmcaEvidence}
              onChange={(e) => setDmcaEvidence(e.target.value)}
              placeholder="Reference URL (optional)"
              className="w-full rounded-xl border border-white/10 bg-[#18181B] px-3 py-2 text-[13px] text-white placeholder-[#6E6E77] focus:border-white/30 focus:outline-none"
            />
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setDmcaOpen(false)}
                className="rounded-full border border-white/10 px-4 py-1.5 text-[12px] text-[#A1A1AA] hover:text-white"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={dmcaSubmitting}
                className="rounded-full bg-white px-4 py-1.5 text-[12px] font-semibold text-[#0A0A0C] hover:bg-zinc-200"
              >
                {dmcaSubmitting ? 'Submitting…' : 'Submit Report'}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
