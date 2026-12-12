import type { Language } from "./locales";
import type { PrayerKey } from "./messages";

export interface HijriDate {
  year: number;
  month: number;
  day: number;
  month_name: string;
  formatted: string;
  formatted_arabic: string;
}

export interface CalendarDay {
  date: string;
  hijri: HijriDate;
  moon_phase: string;
  observances: string[];
  agenda_count?: number;
}

export interface CalendarMonth {
  today: string;
  days: CalendarDay[];
}

export interface PrayerDay {
  date: string;
  prayers: Record<PrayerKey, string> | null;
  qiyam: { start: string; end: string } | null;
}

export interface AgendaItem {
  id?: string;
  title: string;
  kind: "event" | "alarm";
  calendar: "gregorian" | "hijri";
  year: number;
  month: number;
  day: number;
  time: string | null;
  recurrence: "once" | "daily" | "weekly" | "yearly";
  enabled: boolean;
  play_sound: boolean;
  sound_path: string | null;
  fajr_offset_minutes: number | null;
}

export function toCivilDate(iso: string) {
  return new Date(iso + "T00:00:00Z");
}

export function toISO(date: Date) {
  return date.toISOString().slice(0, 10);
}

export function dateQuery(value: string | null) {
  if (!value || !/^[0-9]{4}-[0-9]{2}-[0-9]{2}$/.test(value)) return null;
  const date = toCivilDate(value);
  return Number.isFinite(date.getTime()) && toISO(date) === value ? value : null;
}

export const firstCalendarDate = "1900-01-01";
export const lastCalendarDate = "2100-12-31";

export function localISO() {
  const now = new Date();
  return toISO(new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate())));
}

export function startOfMonth(date: Date) {
  return new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth(), 1));
}

export function addDays(date: Date, days: number) {
  const next = new Date(date);
  next.setUTCDate(date.getUTCDate() + days);
  return next;
}

export function addMonths(date: Date, months: number) {
  const next = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + months, 1));
  const last = new Date(Date.UTC(next.getUTCFullYear(), next.getUTCMonth() + 1, 0));
  next.setUTCDate(Math.min(date.getUTCDate(), last.getUTCDate()));
  return next;
}

export function firstWeekday(language: Language) {
  type WeekInfo = { firstDay: number };
  const locale = new Intl.Locale(language).maximize() as Intl.Locale & {
    getWeekInfo?: () => WeekInfo;
    weekInfo?: WeekInfo;
  };
  return (locale.getWeekInfo?.().firstDay ?? locale.weekInfo?.firstDay ?? 1) % 7;
}

const hijriMonthSamples = Array.from({ length: 12 }, (_, month) =>
  addDays(toCivilDate("2024-07-20"), month * 30));

export function hijriMonthNames(language: Language) {
  const format = new Intl.DateTimeFormat(language, {
    calendar: "islamic-civil", month: "long", timeZone: "UTC",
  });
  return hijriMonthSamples.map((date) => format.format(date));
}

export function civilMonthNames(language: Language) {
  const format = new Intl.DateTimeFormat(language, {
    calendar: "gregory", month: "long", timeZone: "UTC",
  });
  return Array.from({ length: 12 }, (_, month) => format.format(Date.UTC(2024, month, 15)));
}

const en = {
  calendar: "Calendar", agenda: "Agenda", gregorian: "Gregorian", hijri: "Hijri",
  events: "Events", newEvent: "New event", newAlarm: "New alarm", add: "Add", title: "Title",
  event: "Event", alarm: "Alarm", recurrence: "Repeat", once: "Once", daily: "Daily",
  weekly: "Weekly", yearly: "Yearly", time: "Time", month: "Month", year: "Year",
  edit: "Edit", editEvent: "Edit event", editAlarm: "Edit alarm", delete: "Delete", cancel: "Cancel",
  confirmDelete: "Delete this item?", empty: "Your saved events and alarms will appear here.",
  noEvents: "No events or alarms for this day.", loading: "Loading…", saved: "Saved",
  qiyam: "Qiyam", qiyamEnd: "Until Fajr", moonPhase: "Moon phase",
  suhoor: "Suhoor", wird: "Daily Qur’an reading (Wird)", fixedTime: "At a set time",
  beforeFajr: "Before Fajr", fajrMinutes: "Minutes before Fajr", offsetLabel: "{minutes} min before Fajr",
  atFajr: "At Fajr", timing: "Timing",
  enabled: "Enabled", disabled: "Paused", playSound: "Play a sound", chooseSound: "Choose audio file",
  builtInSound: "Built-in sound", stopPreview: "Stop preview", invalidDate: "Enter a valid date.",
  locationTime: "Alarms follow the time zone of your selected prayer location.",
  exploreSky: "Explore sky", skyPreview: "Sky preview", live: "Back to live",
  dawn: "Dawn", sunrise: "Sunrise", solarNoon: "Solar noon", sunset: "Sunset", dusk: "Dusk", night: "Night",
} as const;

type TextKey = keyof typeof en;
type CalendarText = { [Key in TextKey]: string };

const translations: Partial<Record<Language, Partial<CalendarText>>> = {
  ar: {
    calendar: "التقويم", agenda: "الأجندة", gregorian: "ميلادي", hijri: "هجري",
    events: "المناسبات", newEvent: "مناسبة جديدة", newAlarm: "منبه جديد", add: "إضافة", title: "العنوان",
    event: "مناسبة", alarm: "منبه", recurrence: "التكرار", once: "مرة واحدة", daily: "يوميًا",
    weekly: "أسبوعيًا", yearly: "سنويًا", time: "الوقت", month: "الشهر", year: "السنة",
    edit: "تعديل", editEvent: "تعديل المناسبة", editAlarm: "تعديل المنبه", delete: "حذف", cancel: "إلغاء",
    confirmDelete: "هل تريد حذف هذا العنصر؟", empty: "ستظهر مناسباتك ومنبهاتك المحفوظة هنا.",
    noEvents: "لا توجد مناسبات أو منبهات لهذا اليوم.", loading: "جارٍ التحميل…", saved: "تم الحفظ",
    qiyam: "قيام الليل", qiyamEnd: "حتى الفجر", moonPhase: "طور القمر",
    suhoor: "السحور", wird: "ورد القرآن اليومي", fixedTime: "في وقت محدد",
    beforeFajr: "قبل الفجر", fajrMinutes: "الدقائق قبل الفجر", offsetLabel: "قبل الفجر بـ {minutes} د",
    atFajr: "عند الفجر", timing: "التوقيت",
    enabled: "مفعّل", disabled: "متوقف", playSound: "تشغيل صوت", chooseSound: "اختر ملفًا صوتيًا",
    builtInSound: "الصوت المدمج", stopPreview: "إيقاف المعاينة", invalidDate: "أدخل تاريخًا صالحًا.",
    locationTime: "تتبع المنبهات المنطقة الزمنية لموقع الصلاة المحدد.",
    exploreSky: "استكشف السماء", skyPreview: "معاينة السماء", live: "العودة للآن",
    dawn: "الفجر المدني", sunrise: "الشروق", solarNoon: "الزوال", sunset: "الغروب", dusk: "الشفق", night: "الليل",
  },
};

// Keep labels that appear in navigation and date controls available across locales.
const headings: Partial<Record<Language, string>> = {
  bn: "ক্যালেন্ডার|সূচি|গ্রেগরিয়ান|হিজরি", de: "Kalender|Agenda|Gregorianisch|Hidschri",
  es: "Calendario|Agenda|Gregoriano|Hiyri", fa: "تقویم|برنامه|میلادی|هجری",
  fr: "Calendrier|Agenda|Grégorien|Hégirien", gu: "કૅલેન્ડર|કાર્યસૂચિ|ગ્રેગોરિયન|હિજરી",
  hi: "कैलेंडर|कार्यसूची|ग्रेगोरियन|हिजरी", id: "Kalender|Agenda|Masehi|Hijriah",
  it: "Calendario|Agenda|Gregoriano|Egira", ja: "カレンダー|予定|グレゴリオ暦|ヒジュラ暦",
  ko: "달력|일정|양력|이슬람력", mr: "दिनदर्शिका|कार्यसूची|ग्रेगोरियन|हिजरी",
  ms: "Kalendar|Agenda|Masihi|Hijrah",
  nl: "Kalender|Agenda|Gregoriaans|Hijri", pa: "ਕੈਲੰਡਰ|ਕਾਰਜ-ਸੂਚੀ|ਗ੍ਰੇਗੋਰੀਅਨ|ਹਿਜਰੀ",
  pl: "Kalendarz|Plan|Gregoriański|Hidżry", pt: "Calendário|Agenda|Gregoriano|Hijri",
  ru: "Календарь|Расписание|Григорианский|Хиджра", sw: "Kalenda|Ratiba|Gregori|Hijri",
  ta: "நாட்காட்டி|நிகழ்ச்சி நிரல்|கிரிகோரியன்|ஹிஜ்ரி", te: "క్యాలెండర్|కార్యసూచీ|గ్రెగోరియన్|హిజ్రీ",
  th: "ปฏิทิน|กำหนดการ|เกรกอเรียน|ฮิจเราะห์", tr: "Takvim|Ajanda|Miladi|Hicri",
  uk: "Календар|План|Григоріанський|Гіджра", ur: "کیلنڈر|ایجنڈا|عیسوی|ہجری",
  vi: "Lịch|Lịch hẹn|Dương lịch|Hồi lịch", "zh-CN": "日历|日程|公历|伊斯兰历",
  "zh-TW": "日曆|行程|公曆|伊斯蘭曆",
};

export function calendarText(language: Language): CalendarText {
  const headingsForLanguage = headings[language]?.split("|");
  if (!headingsForLanguage) return { ...en, ...translations[language] };
  const [calendar, agenda, gregorian, hijri] = headingsForLanguage;
  return { ...en, calendar, agenda, gregorian, hijri, ...translations[language] };
}

export function fajrOffsetLabel(text: CalendarText, number: Intl.NumberFormat, offset: number) {
  return offset === 0 ? text.atFajr : text.offsetLabel.replace("{minutes}", number.format(Math.abs(offset)));
}

const arabicDayLabels: Record<string, string> = {
  "New moon": "المحاق", "Waxing crescent": "الهلال المتزايد", "First quarter": "التربيع الأول",
  "Waxing gibbous": "الأحدب المتزايد", "Full moon": "البدر", "Waning gibbous": "الأحدب المتناقص",
  "Last quarter": "التربيع الأخير", "Waning crescent": "الهلال المتناقص",
  "Islamic New Year": "رأس السنة الهجرية", "Ashura": "عاشوراء", "Ramadan begins": "بداية رمضان",
  "Eid al-Fitr": "عيد الفطر", "Day of Arafah": "يوم عرفة", "Eid al-Adha": "عيد الأضحى",
};

export function calendarDayLabel(language: Language, label: string) {
  return language === "ar" ? arabicDayLabels[label] ?? label : label;
}
