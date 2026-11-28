export const languageCodes = [
  'en', 'ar', 'bn', 'de', 'es', 'fa', 'fr', 'gu', 'hi', 'id', 'it', 'ja',
  'ko', 'mr', 'ms', 'nl', 'pa', 'pl', 'pt', 'ru', 'sw', 'ta', 'te', 'th',
  'tr', 'uk', 'ur', 'vi', 'zh-CN', 'zh-TW',
] as const;

export type Language = (typeof languageCodes)[number];

export function normalizeLanguage(value?: string): Language {
  return languageCodes.find((code) => code === value) ?? 'en';
}

export function languageDirection(code: Language) {
  return code === 'ar' || code === 'fa' || code === 'ur' ? 'rtl' : 'ltr';
}

const englishNames = new Intl.DisplayNames(['en'], { type: 'language' });
export const languages = languageCodes.map((code) => ({
  code,
  label: new Intl.DisplayNames([code], { type: 'language' }).of(code) ?? code,
  english: englishNames.of(code) ?? code,
}));

export function wallTimeFormatter(locale: Language, clock: 'hour12' | 'hour24') {
  const formatter = new Intl.DateTimeFormat(locale, {
    timeZone: 'UTC',
    hour: clock === 'hour24' ? '2-digit' : 'numeric',
    minute: '2-digit',
    hourCycle: clock === 'hour24' ? 'h23' : 'h12',
  });
  return (time: string): string => /^(?:[01]\d|2[0-3]):[0-5]\d$/.test(time)
    ? formatter.format(new Date('2000-01-01T' + time + ':00Z'))
    : time;
}
