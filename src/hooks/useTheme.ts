import { createEffect, createMemo, createSignal, onSettled } from 'solid-js';

export type ThemePreference = 'system' | 'light' | 'dark';
export type EffectiveTheme = 'light' | 'dark';

const DARK_QUERY = '(prefers-color-scheme: dark)';

function systemPrefersDark(): boolean {
  return typeof window.matchMedia === 'function' && window.matchMedia(DARK_QUERY).matches;
}

/**
 * Cycles System → the appearance opposite to the current system theme → the system theme as an
 * explicit choice → System. Starting from System always changes the visible theme on the first
 * click, whichever appearance the OS is currently using.
 */
function nextPreference(current: ThemePreference, systemDark: boolean): ThemePreference {
  if (current === 'system') return systemDark ? 'light' : 'dark';
  if (current === 'light') return systemDark ? 'dark' : 'system';
  return systemDark ? 'system' : 'light';
}

export function useTheme() {
  const [preference, setPreference] = createSignal<ThemePreference>('system');
  const [systemDark, setSystemDark] = createSignal<boolean>(systemPrefersDark());

  onSettled(() => {
    if (typeof window.matchMedia !== 'function') return;
    const media = window.matchMedia(DARK_QUERY);
    const handleChange = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    media.addEventListener('change', handleChange);
    return () => media.removeEventListener('change', handleChange);
  });

  createEffect(
    () => preference(),
    (current) => {
      const root = document.documentElement;
      if (current === 'system') root.removeAttribute('data-theme');
      else root.dataset.theme = current;
    }
  );

  const theme = createMemo<EffectiveTheme>(() => {
    const current = preference();
    return current === 'system' ? (systemDark() ? 'dark' : 'light') : current;
  });

  const cycleTheme = () => {
    const next = nextPreference(preference(), systemDark());
    setPreference(next);
  };

  return { preference, theme, cycleTheme };
}
