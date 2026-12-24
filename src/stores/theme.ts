import { create } from 'zustand';
import {
  GLASS_HIGHLIGHT_DATA_ATTR,
  GLASS_HIGHLIGHT_DEFAULT,
  GLASS_OPACITY_CSS_VAR,
  GLASS_OPACITY_DEFAULT,
  normalizeGlassOpacity,
} from '../common/glass';

export type ThemeMode = 'light' | 'dark' | 'system';

interface GlassPrefs {
  glassOpacity: number;
  glassHighlight: boolean;
}

interface ThemeState extends GlassPrefs {
  mode: ThemeMode;
  resolved: 'light' | 'dark';
  setMode: (mode: ThemeMode) => void;
  setGlassOpacity: (value: number) => void;
  setGlassHighlight: (on: boolean) => void;
}

const STORAGE_KEY = 'agenthub.theme';
const GLASS_STORAGE_KEY = 'agenthub.glass.v1';

function systemPrefersDark(): boolean {
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

function resolve(mode: ThemeMode): 'light' | 'dark' {
  if (mode === 'system') return systemPrefersDark() ? 'dark' : 'light';
  return mode;
}

function loadGlass(): GlassPrefs {
  const fallback: GlassPrefs = {
    glassOpacity: GLASS_OPACITY_DEFAULT,
    glassHighlight: GLASS_HIGHLIGHT_DEFAULT,
  };
  try {
    const raw = localStorage.getItem(GLASS_STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    return {
      glassOpacity: normalizeGlassOpacity(parsed?.glassOpacity),
      glassHighlight:
        typeof parsed?.glassHighlight === 'boolean'
          ? parsed.glassHighlight
          : GLASS_HIGHLIGHT_DEFAULT,
    };
  } catch {
    return fallback;
  }
}

function saveGlass(glass: GlassPrefs): void {
  localStorage.setItem(GLASS_STORAGE_KEY, JSON.stringify(glass));
}

function applyGlass(glass: GlassPrefs): void {
  const root = document.documentElement;
  root.style.setProperty(GLASS_OPACITY_CSS_VAR, String(glass.glassOpacity));
  if (glass.glassHighlight) root.removeAttribute(GLASS_HIGHLIGHT_DATA_ATTR);
  else root.setAttribute(GLASS_HIGHLIGHT_DATA_ATTR, 'off');
}

function apply(
  mode: ThemeMode,
  glass: GlassPrefs,
): { mode: ThemeMode; resolved: 'light' | 'dark' } & GlassPrefs {
  const r = resolve(mode);
  document.body.classList.toggle('dark', r === 'dark');
  applyGlass(glass);
  return { mode, resolved: r, ...glass };
}

function initial(): { mode: ThemeMode; resolved: 'light' | 'dark' } & GlassPrefs {
  const stored = localStorage.getItem(STORAGE_KEY) as ThemeMode | null;
  return apply(stored ?? 'system', loadGlass());
}

// 跟随系统：监听一次系统配色变化
window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
  const s = useThemeStore.getState();
  if (s.mode === 'system') {
    useThemeStore.setState(apply('system', { glassOpacity: s.glassOpacity, glassHighlight: s.glassHighlight }));
  }
});

export const useThemeStore = create<ThemeState>((set) => ({
  ...initial(),
  setMode: (mode) =>
    set((s) => apply(mode, { glassOpacity: s.glassOpacity, glassHighlight: s.glassHighlight })),
  setGlassOpacity: (value) => {
    const glass: GlassPrefs = {
      glassOpacity: normalizeGlassOpacity(value),
      glassHighlight: useThemeStore.getState().glassHighlight,
    };
    saveGlass(glass);
    applyGlass(glass);
    set({ glassOpacity: glass.glassOpacity });
  },
  setGlassHighlight: (glassHighlight) => {
    const glass: GlassPrefs = {
      glassOpacity: useThemeStore.getState().glassOpacity,
      glassHighlight,
    };
    saveGlass(glass);
    applyGlass(glass);
    set({ glassHighlight });
  },
}));
