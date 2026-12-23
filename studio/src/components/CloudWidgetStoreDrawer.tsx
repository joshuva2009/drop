import React, { useState } from 'react';
import { Check, Download, RefreshCw, Trash2, X } from 'lucide-react';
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

  if (!open) return null;

  const handleCheckUpdates = async () => {
    setChecking(true);
    await checkOtaUpdates();
    setChecking(false);
  };

  return (
    <div
      className="fixed inset-0 z-40 flex justify-end bg-black/50 backdrop-blur-[2px]"
      onClick={() => setOpen(false)}
    >
      <aside
        className="animate-drawer-right flex h-full w-[400px] flex-col border-l border-white/[0.08] bg-[#0D0D10] text-[#F4F4F5]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-white/8 px-5 py-4">
          <div>
            <div className="text-[14px] font-medium text-white">
              Cloud Widget Store
            </div>
            <div className="font-mono text-[10px] uppercase tracking-[0.08em] text-[#6E6E77]">
              SANDBOXED JSON · SHA-256 VERIFIED
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void handleCheckUpdates()}
              className="flex items-center gap-1.5 rounded-full border border-white/10 bg-[#18181B] px-3 py-1.5 font-mono text-[10px] uppercase tracking-[0.08em] text-[#A1A1AA] transition hover:border-white/25 hover:text-white"
            >
              <RefreshCw className={`h-3 w-3 ${checking ? 'animate-spin' : ''}`} />
              <span>OTA Check</span>
            </button>
            <button
              type="button"
              onClick={() => setOpen(false)}
              className="flex h-7 w-7 items-center justify-center rounded-full border border-white/10 text-[#A1A1AA] hover:text-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-3">
          {cloudWidgets.map((widget) => {
            const installed = installedWidgets.find((i) => i.id === widget.slug);
            const update = widgetUpdates.find((u) => u.slug === widget.slug);
            const isBusy = busySlug === widget.slug;

            return (
              <div
                key={widget.id}
                className="rounded-xl border border-white/8 bg-[#0A0A0C] p-4 space-y-3"
              >
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-[14px] font-medium text-white">
                        {widget.name}
                      </span>
                      <span className="rounded-full border border-white/10 px-2 py-0.5 font-mono text-[9px] uppercase tracking-[0.08em] text-[#A1A1AA]">
                        {widget.skin}
                      </span>
                    </div>
                    <p className="mt-1 text-[12px] leading-relaxed text-[#A1A1AA]">
                      {widget.description}
                    </p>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-1">
                  <div className="font-mono text-[10px] uppercase tracking-[0.08em] text-[#6E6E77]">
                    v{installed?.version ?? widget.latest_version} · {widget.bundle_size_kb} KB ·{' '}
                    {widget.required_providers.map((p) => `${p}.*`).join(', ')}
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
                        className="rounded-full bg-[#D2F345] px-3 py-1 font-mono text-[10px] font-semibold uppercase tracking-[0.06em] text-[#0A0A0C]"
                      >
                        Update v{update.latest_version}
                      </button>
                    )}

                    {installed ? (
                      <>
                        <span className="flex items-center gap-1 rounded-full border border-white/10 px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.08em] text-[#A1A1AA]">
                          <Check className="h-3 w-3 text-emerald-400" />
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
                          className="flex h-7 w-7 items-center justify-center rounded-full border border-white/10 text-[#6E6E77] transition hover:border-red-500/40 hover:text-red-400"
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
                        className="flex items-center gap-1.5 rounded-full bg-white px-3 py-1 text-[12px] font-semibold text-[#0A0A0C] transition hover:bg-zinc-200"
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
