import { useCallback, useEffect, useState } from 'react';

export type ThemePreference = 'system' | 'light' | 'dark';
export type EffectiveTheme = 'light' | 'dark';

const STORAGE_KEY = 'rpgmaker-workshop:theme';
const DARK_QUERY = '(prefers-color-scheme: dark)';

function readPreference(): ThemePreference {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === 'light' || stored === 'dark' || stored === 'system') return stored;
  } catch {
    // localStorage can be unavailable in restricted webviews; fall back to the system theme.
  }
  return 'system';
}

function persistPreference(preference: ThemePreference): void {
  try {
    if (preference === 'system') window.localStorage.removeItem(STORAGE_KEY);
    else window.localStorage.setItem(STORAGE_KEY, preference);
  } catch {
    // Persistence is best-effort; the switch still works for this session.
  }
}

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

/** Applies a previously saved explicit theme before React renders, avoiding a flash of the wrong palette. */
export function applyStoredTheme(): void {
  const preference = readPreference();
  if (preference === 'system') document.documentElement.removeAttribute('data-theme');
  else document.documentElement.dataset.theme = preference;
}

export function useTheme() {
  const [preference, setPreference] = useState<ThemePreference>(readPreference);
  const [systemDark, setSystemDark] = useState<boolean>(systemPrefersDark);

  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const media = window.matchMedia(DARK_QUERY);
    const handleChange = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    media.addEventListener('change', handleChange);
    return () => media.removeEventListener('change', handleChange);
  }, []);

  useEffect(() => {
    const root = document.documentElement;
    if (preference === 'system') root.removeAttribute('data-theme');
    else root.dataset.theme = preference;
  }, [preference]);

  const theme: EffectiveTheme = preference === 'system'
    ? (systemDark ? 'dark' : 'light')
    : preference;

  const cycleTheme = useCallback(() => {
    const next = nextPreference(preference, systemDark);
    persistPreference(next);
    setPreference(next);
  }, [preference, systemDark]);

  return { preference, theme, cycleTheme };
}
