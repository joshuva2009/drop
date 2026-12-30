import React, { useState } from 'react';
import { ArrowRight, Check, Layers, Sparkles, X } from 'lucide-react';
import { useDropStore } from '../store/useDropStore';
import { ActionButton, CleanToggle } from './SettingRow';

const STORAGE_KEY = 'drop_onboarding_seen_v1';

export const OnboardingModal: React.FC<{
  forceOpen?: boolean;
  onClose?: () => void;
}> = ({ forceOpen = false, onClose }) => {
  const [open, setOpen] = useState(() => {
    if (forceOpen) return true;
    try {
      return localStorage.getItem(STORAGE_KEY) !== '1';
    } catch {
      return false;
    }
  });
  const [step, setStep] = useState(0);

  const importMediaFromDialog = useDropStore((s) => s.importMediaFromDialog);
  const applyWidgetPresetV2 = useDropStore((s) => s.applyWidgetPresetV2);
  const island = useDropStore((s) => s.island);
  const updateIslandConfig = useDropStore((s) => s.updateIslandConfig);
  const nativeTbEnabled = useDropStore((s) => Boolean(s.taskbarConfig.native_tb?.enabled));
  const updateNativeTbConfig = useDropStore((s) => s.updateNativeTbConfig);
  const launchAtStartup = useDropStore((s) => s.launchAtStartup);
  const setLaunchAtStartup = useDropStore((s) => s.setLaunchAtStartup);
  const showToast = useDropStore((s) => s.showToast);

  if (!open && !forceOpen) return null;

  const dismiss = () => {
    try {
      localStorage.setItem(STORAGE_KEY, '1');
    } catch {
      // ignore storage errors
    }
    setOpen(false);
    onClose?.();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-scrim p-6">
      <div className="w-full max-w-[540px] rounded-[6px] border border-line bg-paper p-7 text-ink shadow-2xl">
        <div className="flex items-start justify-between gap-4">
          <div>
            <div className="text-caption uppercase tracking-[0.12em] text-mute">
              Welcome to Drop · Step {step + 1} of 3
            </div>
            <h2 className="mt-1 font-display text-section">
              {step === 0
                ? 'Choose your setup style'
                : step === 1
                  ? 'Personalize your desktop'
                  : 'Ready for daily use'}
            </h2>
          </div>
          <button
            type="button"
            aria-label="Skip welcome tour"
            onClick={dismiss}
            className="flex h-8 w-8 items-center justify-center rounded-full border border-line text-mute hover:text-ink"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="mt-5">
          {step === 0 && (
            <div className="grid grid-cols-2 gap-3">
              <button
                type="button"
                onClick={() => {
                  void importMediaFromDialog();
                  dismiss();
                }}
                className="rounded-[4px] border border-line bg-wash px-3.5 py-3 text-left transition hover:border-ink"
              >
                <div className="text-body font-medium text-ink">Import your own wallpaper</div>
                <div className="mt-0.5 text-caption text-mute">
                  MP4, WebM, PNG, JPG or WebP
                </div>
              </button>
              <button
                type="button"
                onClick={() => {
                  void applyWidgetPresetV2('gaming_hud');
                  showToast('Applied Gaming HUD widgets');
                }}
                className="rounded-[4px] border border-line bg-wash px-3.5 py-3 text-left transition hover:border-ink"
              >
                <div className="text-body font-medium text-ink">Gaming HUD Widgets</div>
                <div className="mt-0.5 text-caption text-mute">
                  FPS HUD · System Rings · Game Dock
                </div>
              </button>
              <button
                type="button"
                onClick={() => {
                  void applyWidgetPresetV2('gaming_setup');
                  showToast('Applied VisBubble Setup widgets');
                }}
                className="rounded-[4px] border border-line bg-wash px-3.5 py-3 text-left transition hover:border-ink"
              >
                <div className="text-body font-medium text-ink">VisBubble Audio Setup</div>
                <div className="mt-0.5 text-caption text-mute">
                  Circular Spectrum · Anime Glow
                </div>
              </button>
              <button
                type="button"
                onClick={dismiss}
                className="rounded-[4px] border border-line bg-wash px-3.5 py-3 text-left transition hover:border-ink"
              >
                <div className="text-body font-medium text-ink">Browse 4K / 8K Explore</div>
                <div className="mt-0.5 text-caption text-mute">
                  Free live &amp; static wallpapers
                </div>
              </button>
            </div>
          )}

          {step === 1 && (
            <div className="divide-y divide-line rounded-[4px] border border-line px-4">
              <div className="flex items-center justify-between py-3.5">
                <div>
                  <div className="text-body font-medium">Dynamic Island</div>
                  <div className="text-caption text-mute">
                    Music, Wi-Fi/Bluetooth controls &amp; auto-hides over other apps.
                  </div>
                </div>
                <CleanToggle
                  checked={island.enabled}
                  onChange={(enabled) => void updateIslandConfig({ enabled })}
                />
              </div>
              <div className="flex items-center justify-between py-3.5">
                <div>
                  <div className="text-body font-medium">Clear / Rounded Taskbar</div>
                  <div className="text-caption text-mute">
                    Native Windows 11 translucent taskbar styling.
                  </div>
                </div>
                <CleanToggle
                  checked={nativeTbEnabled}
                  onChange={(enabled) => void updateNativeTbConfig({ enabled })}
                />
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3 rounded-[4px] border border-line p-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-body font-medium">Start Drop Engine with Windows</div>
                  <div className="text-caption text-mute">
                    Keeps your wallpaper, widgets, and taskbar active at sign-in (0 MB Studio RAM).
                  </div>
                </div>
                <CleanToggle
                  checked={launchAtStartup}
                  onChange={(v) => void setLaunchAtStartup(v)}
                />
              </div>
              <div className="flex flex-wrap gap-2 pt-1 text-caption text-mute">
                <span className="inline-flex items-center gap-1 rounded-full border border-line px-2.5 py-0.5">
                  <Sparkles className="h-3 w-3" /> Ctrl+Alt+I · Toggle Island
                </span>
                <span className="inline-flex items-center gap-1 rounded-full border border-line px-2.5 py-0.5">
                  <Layers className="h-3 w-3" /> Ctrl+Alt+W · Peek Widgets
                </span>
              </div>
            </div>
          )}
        </div>

        <div className="mt-6 flex items-center justify-between">
          <button
            type="button"
            onClick={dismiss}
            className="text-body text-mute hover:text-ink"
          >
            Skip tour
          </button>
          <div className="flex items-center gap-2">
            {step > 0 && (
              <ActionButton size="sm" onClick={() => setStep((s) => s - 1)}>
                Back
              </ActionButton>
            )}
            {step < 2 ? (
              <ActionButton size="sm" variant="primary" onClick={() => setStep((s) => s + 1)}>
                <span>Next</span>
                <ArrowRight className="h-3.5 w-3.5" />
              </ActionButton>
            ) : (
              <ActionButton size="sm" variant="primary" onClick={dismiss}>
                <Check className="h-3.5 w-3.5" />
                <span>Start Using Drop</span>
              </ActionButton>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
