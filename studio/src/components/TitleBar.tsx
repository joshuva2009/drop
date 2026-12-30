import React from 'react';
import { Minus, Moon, Search, Square, Sun, X } from 'lucide-react';
import { SETTINGS_NAV, TOP_NAV } from '../lib/settingsIndex';
import { setThemeMode, useTheme } from '../lib/theme';
import {
  closeStudioWindow,
  minimizeStudioWindow,
  toggleMaximizeStudioWindow,
} from '../lib/tauriBridge';
import { useDropStore } from '../store/useDropStore';

const WINDOW_BUTTON =
  'flex h-10 w-11 items-center justify-center text-mute transition-colors hover:bg-wash hover:text-ink';

/** The whole window header: wordmark, the six places you can go, search and window buttons. */
export const TitleBar: React.FC = () => {
  const activeTab = useDropStore((s) => s.activeTab);
  const setActiveTab = useDropStore((s) => s.setActiveTab);
  const setSearchOpen = useDropStore((s) => s.setSearchOpen);
  const { dark } = useTheme();
  const ThemeIcon = dark ? Sun : Moon;
  const themeLabel = dark ? 'Switch to light mode' : 'Switch to dark mode';
  const inSettings = SETTINGS_NAV.some((n) => n.id === activeTab);

  return (
    <header
      data-tauri-drag-region
      className="relative z-10 flex h-[76px] shrink-0 items-center justify-center bg-paper"
    >
      <span
        data-tauri-drag-region
        className="absolute left-14 font-display text-[27px] tracking-[0.03em]"
      >
        Drop
      </span>

      <nav aria-label="Main" className="flex items-center gap-1">
        {TOP_NAV.map((item) => {
          const active = item.id === 'general' ? inSettings : activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={active ? 'page' : undefined}
              onClick={() => setActiveTab(item.id)}
              className={`relative h-11 px-3 text-[16px] font-medium transition-colors after:absolute after:inset-x-3 after:bottom-1 after:h-[1.5px] after:origin-left after:bg-ink after:transition-transform after:duration-300 after:ease-glide ${
                active ? 'text-ink after:scale-x-100' : 'text-mute after:scale-x-0 hover:text-ink'
              }`}
            >
              {item.label}
            </button>
          );
        })}
      </nav>

      <div className="absolute top-0 right-0 flex items-center">
        <button
          type="button"
          onClick={() => setThemeMode(dark ? 'light' : 'dark')}
          className={WINDOW_BUTTON}
          aria-label={themeLabel}
          title={themeLabel}
        >
          <ThemeIcon className="h-4 w-4" strokeWidth={1.75} />
        </button>
        <button
          type="button"
          onClick={() => setSearchOpen(true)}
          className={WINDOW_BUTTON}
          aria-label="Search settings and wallpapers"
          title="Search (Ctrl+K)"
        >
          <Search className="h-4 w-4" strokeWidth={1.75} />
        </button>
        <button
          type="button"
          onClick={() => void minimizeStudioWindow()}
          className={WINDOW_BUTTON}
          aria-label="Minimize"
        >
          <Minus className="h-4 w-4" strokeWidth={1.5} />
        </button>
        <button
          type="button"
          onClick={() => void toggleMaximizeStudioWindow()}
          className={WINDOW_BUTTON}
          aria-label="Maximize"
        >
          <Square className="h-3 w-3" strokeWidth={1.75} />
        </button>
        <button
          type="button"
          onClick={() => void closeStudioWindow()}
          className="flex h-10 w-11 items-center justify-center text-mute transition-colors hover:bg-danger hover:text-paper"
          aria-label="Close"
        >
          <X className="h-4 w-4" strokeWidth={1.5} />
        </button>
      </div>
    </header>
  );
};
