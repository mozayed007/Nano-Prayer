import type { PanelGradient } from './types';

export const accentPresets = [
  { label: 'Indigo', color: '#7891df' },
  { label: 'Teal', color: '#31a9ad' },
  { label: 'Amber', color: '#d9943d' },
  { label: 'Rose', color: '#d97b92' },
] as const;

export const defaultAccent = accentPresets[0].color;

export const defaultGradient: PanelGradient = {
  enabled: false,
  start_color: '#7891df',
  end_color: '#a674c9',
};

export function themeColor(value: string | undefined, fallback: string): string {
  return value && /^#[\da-f]{6}$/i.test(value) ? value.toLowerCase() : fallback;
}
