import React, { useState } from 'react';
import { Bookmark, Check, Flag, X } from 'lucide-react';
import { PLAY_PALETTES } from '../data/mockCatalog';
import { selectPackVideoUrl } from '../lib/quality';
import { submitDmcaReport } from '../lib/supabase';
import { useEscape } from '../lib/useEscape';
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

  useEscape(pack !== null, () => (dmcaOpen ? setDmcaOpen(false) : setPack(null)));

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
      className="fixed inset-0 z-40 flex justify-end bg-scrim"
      onClick={() => setPack(null)}
    >
      <aside
        className="animate-drawer-right flex h-full w-[400px] flex-col border-l border-line bg-paper text-ink"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-line px-7 py-5">
          <span className="text-caption text-mute">
            By {pack.creator_label}
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => toggleBookmark(pack.slug)}
              className={`flex h-9 w-9 items-center justify-center rounded-full border transition ${
                isBookmarked
                  ? 'border-ink bg-ink/[0.07] text-ink'
                  : 'border-line text-mute hover:text-ink'
              }`}
              aria-label="Bookmark pack"
            >
              <Bookmark className="h-3.5 w-3.5" fill={isBookmarked ? 'currentColor' : 'none'} />
            </button>
            <button
              type="button"
              onClick={() => setPack(null)}
              className="flex h-9 w-9 items-center justify-center rounded-full border border-line text-mute transition hover:text-ink"
              aria-label="Close inspector"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* Scrollable Content */}
        <div className="flex-1 overflow-y-auto px-5 py-5 space-y-5">
          <div className="relative aspect-video w-full overflow-hidden rounded-[2px] border border-line">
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
              <h2 className="font-display text-[34px] leading-tight text-ink">
                {pack.title}
              </h2>
            </div>
            <p className="mt-1.5 text-body leading-relaxed text-mute">
              {pack.subtitle}
            </p>
            <div className="mt-3 text-caption text-mute">
              {selectedTier.tierLabel}, {pack.pc_fps} fps, {pack.pc_file_size_mb.toFixed(1)} MB
            </div>
          </div>

          {/* Included Widget Theme Preview */}
          <div>
            <div className="mb-2.5 text-body font-medium">
              Comes with this widget style
            </div>
            {pack.skin === 'mono' ? (
              <div
                className={`rounded-[2px] border p-3 ${
                  pack.default_widget_theme.surface === 'paper'
                    ? 'border-black/10 bg-[#F3F2EC] text-[#0A0A0C]'
                    : 'border-white/10 bg-[#0D0D0F] text-white'
                }`}
              >
                <div className="text-section font-light tracking-[-0.03em] tabular-nums leading-none">
                  09:41
                </div>
                <div className="mt-2 font-serif text-body italic opacity-75">
                  “{pack.quotes[0] ?? 'Clarity through reduction.'}”
                </div>
              </div>
            ) : (
              <div
                className="flex items-center justify-between rounded-full px-4 py-3"
                style={{ backgroundColor: playPalette.ink, color: playPalette.paper }}
              >
                <div>
                  <div className="text-section font-medium tracking-[-0.03em] tabular-nums leading-none">
                    09:41
                  </div>
                  <div className="mt-1 text-caption opacity-70">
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
          <div className="divide-y divide-line border-y border-line">
            <button
              type="button"
              onClick={() => setApplyWallpaper(!applyWallpaper)}
              className="flex w-full items-center justify-between py-3.5 text-left text-body text-ink"
            >
              <span>Wallpaper</span>
              <span
                className={`flex h-5 w-5 items-center justify-center rounded-[2px] border ${
                  applyWallpaper
                    ? 'border-ink bg-ink text-paper'
                    : 'border-edge bg-transparent'
                }`}
              >
                {applyWallpaper && <Check className="h-3 w-3" />}
              </span>
            </button>

            <button
              type="button"
              onClick={() => setApplyWidgets(!applyWidgets)}
              className="flex w-full items-center justify-between py-3.5 text-left text-body text-ink"
            >
              <span>Widget style and quotes</span>
              <span
                className={`flex h-5 w-5 items-center justify-center rounded-[2px] border ${
                  applyWidgets
                    ? 'border-ink bg-ink text-paper'
                    : 'border-edge bg-transparent'
                }`}
              >
                {applyWidgets && <Check className="h-3 w-3" />}
              </span>
            </button>
          </div>
        </div>

        {/* Footer CTA */}
        <div className="border-t border-line px-7 py-5 space-y-3">
          {monitors.length > 1 && (
            <div className="flex items-center justify-between gap-2">
              <span className="text-caption text-mute">
                Display
              </span>
              <div className="flex flex-wrap gap-1">
                <button
                  type="button"
                  onClick={() => setSelectedMonitorId(null)}
                  className={`rounded-full h-9 px-3.5 text-body transition ${
                    selectedMonitorId === null
                      ? 'bg-ink text-paper'
                      : 'border border-line text-mute hover:text-ink'
                  }`}
                >
                  All
                </button>
                {monitors.map((m, idx) => (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setSelectedMonitorId(m.id)}
                    className={`rounded-full h-9 px-3.5 text-body transition ${
                      selectedMonitorId === m.id
                        ? 'bg-ink text-paper'
                        : 'border border-line text-mute hover:text-ink'
                    }`}
                  >
                    {idx + 1}
                  </button>
                ))}
              </div>
            </div>
          )}

          {isApplying && (
            <div className="space-y-1.5">
              <div className="flex justify-between text-caption text-mute">
                <span>Getting it ready</span>
                <span>{downloadProgress}%</span>
              </div>
              <div className="h-1 w-full overflow-hidden rounded-full bg-ink/[0.07]">
                <div
                  className="h-full bg-ink transition-all duration-200"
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
            className="h-12 w-full rounded-full bg-ink text-body font-medium text-paper transition hover:bg-ink/85 disabled:opacity-45"
          >
            {isApplying ? `Setting… ${downloadProgress}%` : 'Use this'}
          </button>

          <button
            type="button"
            onClick={() => setDmcaOpen(true)}
            className="flex w-full items-center justify-center gap-1.5 text-caption text-mute transition hover:text-ink"
          >
            <Flag className="h-3 w-3" />
            <span>Report a copyright problem</span>
          </button>
        </div>
      </aside>

      {/* DMCA Modal */}
      {dmcaOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-scrim p-4"
          onClick={() => setDmcaOpen(false)}
        >
          <form
            onSubmit={(e) => void handleDmcaSubmit(e)}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md rounded-[2px] border border-line bg-paper p-5 space-y-4"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-title font-medium text-ink">
                Report a copyright problem
              </h3>
              <button
                type="button"
                onClick={() => setDmcaOpen(false)}
                className="text-mute hover:text-ink"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <p className="text-body text-mute">
              Pack: <span className="text-ink">{pack.title}</span> ({pack.edition_code})
            </p>
            <input
              type="email"
              required
              value={dmcaEmail}
              onChange={(e) => setDmcaEmail(e.target.value)}
              placeholder="Your contact email"
              className="w-full rounded-[2px] border border-edge bg-paper px-3 py-2 text-body text-ink focus:border-ink"
            />
            <textarea
              required
              rows={3}
              value={dmcaReason}
              onChange={(e) => setDmcaReason(e.target.value)}
              placeholder="Describe the copyright claim or ownership details..."
              className="w-full rounded-[2px] border border-edge bg-paper px-3 py-2 text-body text-ink focus:border-ink"
            />
            <input
              type="url"
              value={dmcaEvidence}
              onChange={(e) => setDmcaEvidence(e.target.value)}
              placeholder="Reference URL (optional)"
              className="w-full rounded-[2px] border border-edge bg-paper px-3 py-2 text-body text-ink focus:border-ink"
            />
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setDmcaOpen(false)}
                className="rounded-full border border-line px-4 py-1.5 text-body text-mute hover:text-ink"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={dmcaSubmitting}
                className="rounded-full bg-ink px-4 py-1.5 text-body font-medium text-paper hover:bg-ink/85"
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
