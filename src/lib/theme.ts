export type ThemePreference = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

const STORAGE_KEY = 'pc-optimizer-theme';

export function readThemePreference(): ThemePreference {
  if (typeof window === 'undefined') return 'system';
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw === 'light' || raw === 'dark' || raw === 'system') return raw;
  } catch {
    // Ignore storage access errors in restricted contexts
  }
  return 'system';
}

export function resolveTheme(pref: ThemePreference): ResolvedTheme {
  if (pref === 'light' || pref === 'dark') return pref;
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'light';
}

export function applyTheme(pref: ThemePreference): ResolvedTheme {
  const resolved = resolveTheme(pref);
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = resolved;
    document.documentElement.style.colorScheme = resolved;
  }
  return resolved;
}

export function saveThemePreference(pref: ThemePreference): ResolvedTheme {
  if (typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(STORAGE_KEY, pref);
    } catch {
      // Ignore storage write errors
    }
  }
  return applyTheme(pref);
}

export function nextThemePreference(current: ThemePreference): ThemePreference {
  if (current === 'system') return 'light';
  if (current === 'light') return 'dark';
  return 'system';
}

export function subscribeThemeChanges(
  onUpdate: (pref: ThemePreference, resolved: ResolvedTheme) => void,
): () => void {
  if (typeof window === 'undefined') return () => {};

  const media = window.matchMedia('(prefers-color-scheme: dark)');
  const sync = () => {
    const pref = readThemePreference();
    const resolved = applyTheme(pref);
    onUpdate(pref, resolved);
  };

  const handleStorage = (event: StorageEvent) => {
    if (event.key === STORAGE_KEY) sync();
  };

  media.addEventListener('change', sync);
  window.addEventListener('storage', handleStorage);

  return () => {
    media.removeEventListener('change', sync);
    window.removeEventListener('storage', handleStorage);
  };
}
