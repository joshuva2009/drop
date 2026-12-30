import { useSyncExternalStore } from 'react';

export type ThemeMode = 'light' | 'dark' | 'system';

/** Also read by the inline script in index.html, which runs before the first paint. */
const KEY = 'drop-theme';
const systemDark = window.matchMedia('(prefers-color-scheme: dark)');
const listeners = new Set<() => void>();

function readMode(): ThemeMode {
  try {
    const saved = localStorage.getItem(KEY);
    return saved === 'dark' || saved === 'system' ? saved : 'light';
  } catch {
    return 'light';
  }
}

let mode = readMode();

const isDark = () => mode === 'dark' || (mode === 'system' && systemDark.matches);

function apply() {
  document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
  listeners.forEach((notify) => notify());
}

systemDark.addEventListener('change', apply);
apply();

export function setThemeMode(next: ThemeMode) {
  mode = next;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // Storage can be blocked; the choice then lasts until the window closes.
  }
  apply();
}

function subscribe(notify: () => void) {
  listeners.add(notify);
  return () => listeners.delete(notify);
}

/** Studio's own light or dark look. Wallpapers, widgets and the island keep their colors. */
export function useTheme(): { mode: ThemeMode; dark: boolean } {
  return {
    mode: useSyncExternalStore(subscribe, () => mode),
    dark: useSyncExternalStore(subscribe, isDark),
  };
}
