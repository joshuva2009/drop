import React from 'react';
import { Pause, Play } from 'lucide-react';
import { SETTINGS_NAV } from '../lib/settingsIndex';
import { useDropStore } from '../store/useDropStore';

/** Settings pages share one list on the left, with the engine's status under it. */
export const SettingsLayout: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const activeTab = useDropStore((s) => s.activeTab);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const coreConnected = useDropStore((s) => s.coreConnected);
  const engineState = useDropStore((s) => s.engineState);
  const paused = useDropStore((s) => s.paused);
  const privateMb = useDropStore((s) => s.privateMb);
  const togglePause = useDropStore((s) => s.togglePause);

  const status = !coreConnected
    ? 'Engine offline'
    : paused || engineState === 'paused_cold'
      ? 'Paused'
      : 'Running';

  return (
    <div className="mx-auto grid max-w-[1120px] grid-cols-[176px_minmax(0,1fr)] gap-x-14 pt-6 pb-16 xl:gap-x-20">
      <aside className="sticky top-6 self-start">
        <nav aria-label="Settings" className="flex flex-col">
          {SETTINGS_NAV.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => setActiveTab(item.id)}
                className={`h-11 border-l-[1.5px] pl-4 text-left text-title transition-colors ${
                  active
                    ? 'border-ink font-medium text-ink'
                    : 'border-line text-mute hover:text-ink'
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </nav>

        <div className="mt-9 flex items-center justify-between gap-2 pl-4">
          <div>
            <div className="text-body font-medium">{status}</div>
            {coreConnected && (
              <div className="text-body text-mute tabular-nums">{Math.round(privateMb)} MB</div>
            )}
          </div>
          {coreConnected && (
            <button
              type="button"
              onClick={() => void togglePause()}
              className="flex h-10 w-10 items-center justify-center rounded-full border border-edge transition-colors hover:border-ink"
              aria-label={paused ? 'Resume wallpaper' : 'Pause wallpaper'}
            >
              {paused ? (
                <Play className="h-3.5 w-3.5 translate-x-px" fill="currentColor" />
              ) : (
                <Pause className="h-3.5 w-3.5" fill="currentColor" />
              )}
            </button>
          )}
        </div>
      </aside>

      <div className="min-w-0">{children}</div>
    </div>
  );
};
