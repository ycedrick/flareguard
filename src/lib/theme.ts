import type {
  AccentColor,
  AppSettings,
  CardStyle,
  FontFamily,
  ThemeMode,
  UiScale,
} from "../types/flareguard";

export interface AppearancePrefs {
  theme: ThemeMode;
  accent_color: AccentColor;
  ui_scale: UiScale;
  font_family: FontFamily;
  card_style: CardStyle;
}

const STORAGE_KEY = "flareguard_appearance_v1";

export const DEFAULT_APPEARANCE: AppearancePrefs = {
  theme: "system",
  accent_color: "orange",
  ui_scale: "comfortable",
  font_family: "sans",
  card_style: "soft",
};

export function resolveTheme(mode: ThemeMode): "dark" | "light" {
  if (mode === "dark" || mode === "light") return mode;
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

export function applyAppearance(prefs: Pick<AppSettings, keyof AppearancePrefs>) {
  const root = document.documentElement;
  root.dataset.theme = resolveTheme(prefs.theme);
  root.dataset.accent = prefs.accent_color;
  root.dataset.scale = prefs.ui_scale;
  root.dataset.font = prefs.font_family;
  root.dataset.surface = prefs.card_style;

  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        theme: prefs.theme,
        accent_color: prefs.accent_color,
        ui_scale: prefs.ui_scale,
        font_family: prefs.font_family,
        card_style: prefs.card_style,
      })
    );
  } catch {
    // Ignore storage errors
  }
}

export function hydrateInitialAppearance(): AppearancePrefs {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = { ...DEFAULT_APPEARANCE, ...JSON.parse(raw) } as AppearancePrefs;
      applyAppearance(parsed);
      return parsed;
    }
  } catch {
    // Ignore storage errors
  }
  applyAppearance(DEFAULT_APPEARANCE);
  return DEFAULT_APPEARANCE;
}
