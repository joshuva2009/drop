import React, { useState } from 'react';
import { Check, Download, RefreshCw, Trash2, X } from 'lucide-react';
import { useEscape } from '../lib/useEscape';
import { useDropStore } from '../store/useDropStore';

export const CloudWidgetStoreDrawer: React.FC = () => {
  const open = useDropStore((s) => s.cloudStoreOpen);
  const setOpen = useDropStore((s) => s.setCloudStoreOpen);
  const cloudWidgets = useDropStore((s) => s.cloudWidgets);
  const installedWidgets = useDropStore((s) => s.installedWidgets);
  const widgetUpdates = useDropStore((s) => s.widgetUpdates);
  const installCloudWidget = useDropStore((s) => s.installCloudWidget);
  const uninstallCloudWidget = useDropStore((s) => s.uninstallCloudWidget);
  const checkOtaUpdates = useDropStore((s) => s.checkOtaUpdates);
  const applyOtaUpdate = useDropStore((s) => s.applyOtaUpdate);

  const [checking, setChecking] = useState(false);
  const [busySlug, setBusySlug] = useState<string | null>(null);

  useEscape(open, () => setOpen(false));

  if (!open) return null;

  const handleCheckUpdates = async () => {
    setChecking(true);
    await checkOtaUpdates();
    setChecking(false);
  };

  return (
    <div
      className="fixed inset-0 z-40 flex justify-end bg-scrim"
      onClick={() => setOpen(false)}
    >
      <aside
        className="animate-drawer-right flex h-full w-[400px] flex-col border-l border-line bg-paper text-ink"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-line px-7 py-5">
          <div>
            <h2 className="font-display text-section">Classic widgets</h2>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void handleCheckUpdates()}
              className="flex items-center gap-1.5 rounded-full border border-line bg-paper h-9 px-3.5 text-body text-mute transition hover:border-ink hover:text-ink"
            >
              <RefreshCw className={`h-3 w-3 ${checking ? 'animate-spin' : ''}`} />
              <span>Update</span>
            </button>
            <button
              type="button"
              aria-label="Close"
              onClick={() => setOpen(false)}
              className="flex h-9 w-9 items-center justify-center rounded-full border border-line text-mute hover:text-ink"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto px-7 pb-6 divide-y divide-line">
          {cloudWidgets.map((widget) => {
            const installed = installedWidgets.find((i) => i.id === widget.slug);
            const update = widgetUpdates.find((u) => u.slug === widget.slug);
            const isBusy = busySlug === widget.slug;

            return (
              <div
                key={widget.id}
                className="py-5"
              >
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-body font-medium text-ink">
                        {widget.name}
                      </span>
                      <span className="rounded-full border border-line px-2 py-0.5 text-caption text-mute">
                        {widget.skin}
                      </span>
                    </div>
                    <p className="mt-1 text-body leading-relaxed text-mute">
                      {widget.description}
                    </p>
                  </div>
                </div>

                <div className="mt-3 flex items-center justify-between">
                  <div className="text-caption text-mute">
                    {widget.bundle_size_kb} KB
                  </div>

                  <div className="flex items-center gap-1.5">
                    {update && (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={async () => {
                          setBusySlug(widget.slug);
                          await applyOtaUpdate(update);
                          setBusySlug(null);
                        }}
                        className="h-9 rounded-full bg-ink px-3.5 text-body font-medium text-paper"
                      >
                        Update v{update.latest_version}
                      </button>
                    )}

                    {installed ? (
                      <>
                        <span className="flex items-center gap-1 rounded-full border border-line px-2.5 py-1 text-caption text-mute">
                          <Check className="h-3 w-3 text-ok" />
                          Installed
                        </span>
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={async () => {
                            setBusySlug(widget.slug);
                            await uninstallCloudWidget(widget.slug);
                            setBusySlug(null);
                          }}
                          className="flex h-9 w-9 items-center justify-center rounded-full border border-line text-mute transition hover:border-danger hover:text-danger"
                          title="Uninstall widget"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={async () => {
                          setBusySlug(widget.slug);
                          await installCloudWidget(widget, true);
                          setBusySlug(null);
                        }}
                        className="flex items-center gap-1.5 rounded-full bg-ink h-9 px-3.5 text-body font-medium text-paper transition hover:bg-ink/85"
                      >
                        <Download className="h-3 w-3" />
                        <span>{isBusy ? 'Installing…' : 'Install'}</span>
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </aside>
    </div>
  );
};
