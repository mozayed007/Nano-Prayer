import { derived, writable } from 'svelte/store';
import { defaultAccent, defaultGradient, themeColor } from './appearance';
import type { AppConfig, Coordinates, VisualMode } from './types';
import { normalizeLanguage, type Language } from './locales';
import { translator } from './messages';

export const clockFormat = writable<'hour12' | 'hour24'>('hour12');
export const theme = writable<'system' | 'light' | 'dark'>('system');
export const visualMode = writable<VisualMode>('performance');
export const language = writable<Language>('en');
export const t = derived(language, translator);
export const palette = writable({ accent: defaultAccent as string, gradient: defaultGradient });
export const prayerDisplay = writable<{ coordinates: Coordinates; timezone?: string; showHijri: boolean; showArabic: boolean } | null>(null);

export function syncDesktopConfig(config: AppConfig) {
  const { appearance } = config;
  clockFormat.set(appearance.clock_format);
  theme.set(appearance.theme);
  language.set(normalizeLanguage(appearance.language));
  visualMode.set(appearance.visual_mode === 'glass' ? 'glass' : 'performance');
  palette.set({
    accent: themeColor(appearance.accent_color, defaultAccent),
    gradient: {
      enabled: appearance.panel_gradient?.enabled === true,
      start_color: themeColor(appearance.panel_gradient?.start_color, defaultGradient.start_color),
      end_color: themeColor(appearance.panel_gradient?.end_color, defaultGradient.end_color),
    },
  });
  // Match the Makkah fallback used by the desktop calculator before setup.
  const location = config.locations[config.current_location_index];
  const timezone = location ? location.timezone : 'Asia/Riyadh';
  let validTimezone: string | undefined;
  if (timezone) {
    try {
      new Intl.DateTimeFormat('en', { timeZone: timezone });
      validTimezone = timezone;
    } catch {
      // Old or manually edited profiles can contain an invalid IANA timezone.
    }
  }
  prayerDisplay.set({
    coordinates: location?.coordinates ?? { latitude: 21.4225, longitude: 39.8262 },
    timezone: validTimezone,
    showHijri: config.show_hijri,
    showArabic: appearance.show_arabic,
  });
}
