#!/usr/bin/env python3
"""Generate blood/app/i18n.blood from the Rust app's localization tables.

Reads src/lib/locales.ts, src/lib/messages.ts, and src/lib/calendar-view.ts as
explicit UTF-8 and writes blood/app/i18n.blood as UTF-8 with LF line endings.

Usage (from anywhere):
    python blood/scripts/gen_i18n.py
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOCALES_TS = ROOT / "src" / "lib" / "locales.ts"
MESSAGES_TS = ROOT / "src" / "lib" / "messages.ts"
CALENDAR_TS = ROOT / "src" / "lib" / "calendar-view.ts"
OUT = ROOT / "blood" / "app" / "i18n.blood"

RTL_CODES = {"ar", "fa", "ur"}
PRAYER_KEYS = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"]
PRAYER_EN = {
    "fajr": "Fajr",
    "sunrise": "Sunrise",
    "dhuhr": "Dhuhr",
    "asr": "Asr",
    "maghrib": "Maghrib",
    "isha": "Isha",
}

# English-only keys requested for the new Blood UI. Order is the catalog order.
EXTRA_EN: list[tuple[str, str]] = [
    ("skyPreview", "Sky preview"),
    ("live", "Live"),
    ("dawn", "Dawn"),
    ("sunrise", "Sunrise"),
    ("solarNoon", "Solar noon"),
    ("sunset", "Sunset"),
    ("dusk", "Dusk"),
    ("night", "Night"),
    ("dailyReflection", "Daily reflection"),
    ("exploreSky", "Explore sky"),
    ("backToLive", "Back to live"),
    ("prayerTimes", "Prayer times"),
    ("hijriDate", "Hijri date"),
    ("selectedDay", "Selected day"),
    ("quickPicks", "Quick picks"),
    ("adjustments", "Adjustments"),
    ("asrMadhab", "Asr madhab"),
    ("highLatitudeRule", "High-latitude rule"),
    ("hijriOffset", "Hijri offset"),
    ("clockFormat", "Clock format"),
    ("showHijri", "Show Hijri date"),
    ("showArabic", "Show Arabic"),
    ("changeCity", "Change city"),
    ("searchCities", "Search cities"),
    ("quickAdd", "Quick add"),
    ("clearAgenda", "Clear agenda"),
    ("completedToday", "Completed today"),
    ("thisWeek", "This week"),
    ("currentStreak", "Current streak"),
    ("todaysPrayers", "Today's prayers"),
    ("beforePrayer", "Before prayer"),
    ("afterPrayer", "After prayer"),
    ("onTime", "On time"),
    ("enabled", "Enabled"),
    ("notifications", "Notifications"),
    ("playSound", "Play sound"),
    ("volume", "Volume"),
    ("quietHours", "Quiet hours"),
    ("mute", "Mute"),
    ("minimizeToTray", "Minimize to tray"),
    ("startMinimized", "Start minimized"),
    ("autoStart", "Start automatically"),
    ("localSound", "Local sound"),
    ("test", "Test"),
    ("dismiss", "Dismiss"),
    ("remind5", "Remind in 5 minutes"),
    ("prayed", "Prayed"),
    ("reminderSettings", "Reminder settings"),
    ("calculationMethod", "Calculation method"),
    ("previewTheme", "Preview theme"),
    ("themePreview", "Theme preview"),
]

# Additional calendar-view and prayer-name keys (English-only unless upstream
# prayerLabels carries a translation).
CALENDAR_EN: list[tuple[str, str]] = [
    ("selected", "Selected"),
    ("mon", "Mon"),
    ("tue", "Tue"),
    ("wed", "Wed"),
    ("thu", "Thu"),
    ("fri", "Fri"),
    ("sat", "Sat"),
    ("sun", "Sun"),
    ("qiyamWindow", "Qiyam window"),
    ("qiyamEndsAtFajr", "Last third of the night · ends at Fajr"),
    ("prayerTimesUnavailable", "Prayer times unavailable for this date."),
]


# ---------------------------------------------------------------------------
# Minimal JavaScript string/object literal parsing (UTF-8 text already in memory)
# ---------------------------------------------------------------------------

def read_js_string(src: str, i: int) -> tuple[str, int]:
    """Read a single- or double-quoted JS string literal starting at src[i]."""
    quote = src[i]
    if quote not in "'\"":
        raise ValueError(f"expected string quote at {i}: {src[i:i+20]!r}")
    i += 1
    out: list[str] = []
    while True:
        ch = src[i]
        if ch == "\\":
            nxt = src[i + 1]
            simple = {
                "n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f",
                "v": "\v", "0": "\0", "\\": "\\", "'": "'", '"': '"',
            }
            if nxt in simple:
                out.append(simple[nxt])
                i += 2
            elif nxt == "u":
                if src[i + 2] == "{":
                    end = src.index("}", i + 3)
                    out.append(chr(int(src[i + 3:end], 16)))
                    i = end + 1
                else:
                    out.append(chr(int(src[i + 2:i + 6], 16)))
                    i += 6
            elif nxt == "x":
                out.append(chr(int(src[i + 2:i + 4], 16)))
                i += 4
            elif nxt == "\n":
                i += 2  # line continuation
            else:
                out.append(nxt)
                i += 2
        elif ch == quote:
            return "".join(out), i + 1
        else:
            out.append(ch)
            i += 1


def find_object_body(src: str, name: str) -> str:
    """Return the text inside the `{ ... }` of `const <name> ... = { ... }`."""
    m = re.search(r"const\s+" + re.escape(name) + r"\b[^=]*=\s*\{", src)
    if not m:
        raise ValueError(f"object {name!r} not found")
    start = m.end() - 1
    depth = 0
    quote: str | None = None
    j = start
    while j < len(src):
        ch = src[j]
        if quote is not None:
            if ch == "\\":
                j += 2
                continue
            if ch == quote:
                quote = None
        else:
            if ch in "'\"":
                quote = ch
            elif ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return src[start + 1:j]
        j += 1
    raise ValueError(f"unterminated object {name!r}")


def parse_string_object(body: str) -> dict[str, str]:
    """Parse `{ key: 'string', 'key': "string", ... }` (values are strings)."""
    out: dict[str, str] = {}
    i = 0
    n = len(body)
    while i < n:
        while i < n and (body[i].isspace() or body[i] == ","):
            i += 1
        if i >= n:
            break
        if body[i] in "'\"":
            key, i = read_js_string(body, i)
        else:
            m = re.match(r"[A-Za-z_$][\w$-]*", body[i:])
            if not m:
                raise ValueError(f"bad object key at {i}: {body[i:i+30]!r}")
            key = m.group(0)
            i += len(key)
        while i < n and body[i].isspace():
            i += 1
        if i >= n or body[i] != ":":
            raise ValueError(f"expected ':' after key {key!r}")
        i += 1
        while i < n and body[i].isspace():
            i += 1
        value, i = read_js_string(body, i)
        if key in out:
            raise ValueError(f"duplicate key {key!r}")
        out[key] = value
    return out


def parse_string_array_object(body: str) -> dict[str, list[str]]:
    """Parse `{ key: ['a', 'b'], ... }` used by prayerLabels."""
    out: dict[str, list[str]] = {}
    i = 0
    n = len(body)
    while i < n:
        while i < n and (body[i].isspace() or body[i] == ","):
            i += 1
        if i >= n:
            break
        if body[i] in "'\"":
            key, i = read_js_string(body, i)
        else:
            m = re.match(r"[A-Za-z_$][\w$-]*", body[i:])
            if not m:
                raise ValueError(f"bad array-object key at {i}")
            key = m.group(0)
            i += len(key)
        while body[i].isspace():
            i += 1
        if body[i] != ":":
            raise ValueError(f"expected ':' after {key!r}")
        i += 1
        while body[i].isspace():
            i += 1
        if body[i] != "[":
            raise ValueError(f"expected '[' for {key!r}")
        i += 1
        items: list[str] = []
        while True:
            while body[i].isspace() or body[i] == ",":
                i += 1
            if body[i] == "]":
                i += 1
                break
            item, i = read_js_string(body, i)
            items.append(item)
        out[key] = items
    return out


def parse_string_array(src: str, name: str) -> list[str]:
    """Parse `const <name> = [ 'a', 'b', ... ] as const`."""
    m = re.search(r"const\s+" + re.escape(name) + r"\s*=\s*\[(.*?)\]\s*as const", src, re.S)
    if not m:
        raise ValueError(f"array {name!r} not found")
    return re.findall(r"'([^']*)'", m.group(1))


def skip_ws_and_commas(body: str, i: int) -> int:
    n = len(body)
    while i < n and (body[i].isspace() or body[i] == ","):
        i += 1
    return i


def read_object_key(body: str, i: int) -> tuple[str, int]:
    if body[i] in "'\"":
        return read_js_string(body, i)
    m = re.match(r"[A-Za-z_$][\w$-]*", body[i:])
    if not m:
        raise ValueError(f"bad object key at {i}: {body[i:i+30]!r}")
    return m.group(0), i + len(m.group(0))


def parse_language_object_map(body: str) -> dict[str, dict[str, str]]:
    """Parse `{ ar: { key: 'string', ... }, ... }` used by calendar translations."""
    out: dict[str, dict[str, str]] = {}
    i = 0
    n = len(body)
    while True:
        i = skip_ws_and_commas(body, i)
        if i >= n:
            break
        key, i = read_object_key(body, i)
        while i < n and body[i].isspace():
            i += 1
        if i >= n or body[i] != ":":
            raise ValueError(f"expected ':' after language {key!r}")
        i += 1
        while i < n and body[i].isspace():
            i += 1
        if i >= n or body[i] != "{":
            raise ValueError(f"expected '{{' for language {key!r}")
        start = i
        depth = 0
        j = start
        while j < n:
            ch = body[j]
            if ch in "'\"":
                _, j = read_js_string(body, j)
                continue
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    j += 1
                    break
            j += 1
        if depth != 0:
            raise ValueError(f"unterminated object for language {key!r}")
        if key in out:
            raise ValueError(f"duplicate language {key!r}")
        out[key] = parse_string_object(body[start + 1:j - 1])
        i = j
    return out


def calendar_day_key(label: str) -> str:
    """Stable Blood key for a calendar moon-phase / observance label."""
    parts = re.findall(r"[A-Za-z0-9]+", label)
    if not parts:
        raise ValueError(f"cannot derive key from label {label!r}")
    rest = "".join(p[:1].upper() + p[1:].lower() for p in parts[1:])
    return "cal_day_" + parts[0].lower() + rest


# ---------------------------------------------------------------------------
# Language display names via Node's Intl.DisplayNames (same source as locales.ts)
# ---------------------------------------------------------------------------

def intl_language_names(codes: list[str]) -> list[dict[str, str]]:
    script = (
        "const codes = JSON.parse(process.argv[1]);"
        "const en = new Intl.DisplayNames(['en'], { type: 'language' });"
        "const rows = codes.map((c) => ({"
        "  code: c,"
        "  english: en.of(c) || c,"
        "  native: new Intl.DisplayNames([c], { type: 'language' }).of(c) || c,"
        "}));"
        "process.stdout.write(JSON.stringify(rows));"
    )
    try:
        proc = subprocess.run(
            ["node", "-e", script, json.dumps(codes)],
            capture_output=True,
            check=True,
        )
    except FileNotFoundError as exc:
        raise SystemExit("Node.js is required to generate Intl language display names") from exc
    return json.loads(proc.stdout.decode("utf-8"))


def intl_calendar_data(codes: list[str]) -> dict[str, dict[str, object]]:
    """Intl month/weekday names matching calendar-view.ts helpers.

    Gregorian and Hijri month names mirror civilMonthNames / hijriMonthNames;
    weekday names are short names with Monday = 0 .. Sunday = 6 (the indexing
    used by Nanoprayer's Blood calendar core), and firstWeekdayMon0 mirrors
    Intl.Locale weekInfo.firstDay converted from 1..7 to Monday = 0.
    """
    script = (
        "const codes = JSON.parse(process.argv[1]);"
        "const out = {};"
        "for (const c of codes) {"
        "  const civil = new Intl.DateTimeFormat(c, { calendar: 'gregory', month: 'long', timeZone: 'UTC' });"
        "  const hijri = new Intl.DateTimeFormat(c, { calendar: 'islamic-civil', month: 'long', timeZone: 'UTC' });"
        "  const weekday = new Intl.DateTimeFormat(c, { weekday: 'short', timeZone: 'UTC' });"
        "  const gregorian = Array.from({ length: 12 }, (_, m) => civil.format(new Date(Date.UTC(2024, m, 15))));"
        "  const hijriMonths = Array.from({ length: 12 }, (_, m) => hijri.format(new Date(Date.UTC(2024, 6, 20 + m * 30))));"
        "  const weekdays = Array.from({ length: 7 }, (_, d) => weekday.format(new Date(Date.UTC(2024, 0, 1 + d))));"
        "  const loc = new Intl.Locale(c).maximize();"
        "  const info = (loc.getWeekInfo ? loc.getWeekInfo() : loc.weekInfo) || {};"
        "  const firstDay = info.firstDay || 1;"
        "  out[c] = { gregorian, hijri: hijriMonths, weekdays, firstWeekdayMon0: (firstDay - 1) % 7 };"
        "}"
        "process.stdout.write(JSON.stringify(out));"
    )
    try:
        proc = subprocess.run(
            ["node", "-e", script, json.dumps(codes)],
            capture_output=True,
            check=True,
        )
    except FileNotFoundError as exc:
        raise SystemExit("Node.js is required to generate Intl calendar names") from exc
    return json.loads(proc.stdout.decode("utf-8"))


# ---------------------------------------------------------------------------
# Blood emission
# ---------------------------------------------------------------------------

def blood_str(s: str) -> str:
    # Braces are literal in Blood strings unless preceded by `$`; the calendar
    # offset template keeps its verbatim `{minutes}` placeholder.
    for bad in ("\\", "\n", "\r", "\t", "$"):
        if bad in s:
            raise ValueError(f"unsupported character {bad!r} in Blood literal: {s!r}")
    if '"' in s:
        raise ValueError(f"double quote in Blood literal: {s!r}")
    return f'"{s}"'


def blood_bool(v: bool) -> str:
    return "true" if v else "false"


def emit(
    lang_codes: list[str],
    names: list[dict[str, str]],
    rows: list[tuple[str, str, list[str]]],
    first_weekdays: list[int],
    day_labels: list[tuple[str, str]],
) -> str:
    n = len(lang_codes)
    assert n == 30, n
    assert [x["code"] for x in names] == lang_codes
    assert len(first_weekdays) == n

    lines: list[str] = []
    add = lines.append

    add("/// Localization catalog for the 30 NanoPrayer UI languages.")
    add("///")
    add("/// Generated by `blood/scripts/gen_i18n.py` from `src/lib/locales.ts`,")
    add("/// `src/lib/messages.ts`, and `src/lib/calendar-view.ts`. Re-run the")
    add("/// generator instead of editing by hand.")
    add("///")
    add("/// `tr(lang, key)` covers:")
    add("/// - all `labels` keys from `messages.ts` (30 languages)")
    add("/// - all `desktopLabels` keys from `messages.ts` (English fallback per key where")
    add("///   the upstream row has fewer than 7 entries)")
    add("/// - `prayerFajr` .. `prayerIsha` from `prayerLabels` (English where untranslated)")
    add("/// - English-only keys for the Blood views (sky, calendar, reminders, settings)")
    add("/// - `cal_*` fields from `calendarText` in `calendar-view.ts` (headings and")
    add("///   Arabic translations; English fallback elsewhere)")
    add("/// - `cal_day_*` moon-phase and Islamic-observance labels from `calendarDayLabel`")
    add("/// - `cal_gmonth_1..12` and `cal_hmonth_1..12` Gregorian / Hijri month names (Intl)")
    add("/// - `cal_wd_0..6` localized short weekday names, Monday = 0 .. Sunday = 6")
    add("///")
    add("/// `cal_offsetLabel` keeps the verbatim `{minutes}` placeholder; the dynamic")
    add("/// `fajrOffsetLabel` number formatting stays in the caller.")
    add("///")
    add("/// Unknown keys return the key itself. Missing or empty translations fall back")
    add("/// to the key's English text. Each row is indexed by `LANG_CODES` position.")
    add("namespace nanoprayer.app.i18n")
    add("")
    add(f"pub const LANG_CODES: [str; {n}] = [")
    # Four codes per line for readability.
    for start in range(0, n, 4):
        chunk = ", ".join(blood_str(c) for c in lang_codes[start:start + 4])
        tail = "," if start + 4 < n else ","
        add(f"    {chunk}{tail}")
    add("]")
    add("")
    # Blood 0.0.19 refuses `@derive(Copy)` on structs with `str` fields
    # (`rejected invalid_copy: field ... holds text, which never copies`),
    # so LangInfo derives Show only.
    add("@derive(Show)")
    add("pub struct LangInfo {")
    add("    pub code: str")
    add("    pub english: str")
    add("    pub native: str")
    add("    pub rtl: bool")
    add("}")
    add("")
    add("fn lang_index(code: str) -> u64 {")
    add("    match code {")
    for i, code in enumerate(lang_codes):
        add(f'        {blood_str(code)} => {i}u64,')
    add("        _ => 0u64,")
    add("    }")
    add("}")
    add("")
    add("pub fn normalize(code: str) -> str {")
    add("    match code {")
    for code in lang_codes:
        add(f'        {blood_str(code)} => {blood_str(code)},')
    add('        _ => "en",')
    add("    }")
    add("}")
    add("")
    add("pub fn is_rtl(code: str) -> bool {")
    add("    match normalize(code) {")
    for code in lang_codes:
        if code in RTL_CODES:
            add(f'        {blood_str(code)} => true,')
    add("        _ => false,")
    add("    }")
    add("}")
    add("")
    add("pub fn languages() -> Vec<LangInfo> {")
    add("    let out: Vec<LangInfo> = []")
    for info in names:
        code = info["code"]
        add(
            "    out.push(LangInfo { "
            f"code: {blood_str(code)}, english: {blood_str(info['english'])}, "
            f"native: {blood_str(info['native'])}, rtl: {blood_bool(code in RTL_CODES)}"
            " })"
        )
    add("    out")
    add("}")
    add("")
    add("/// Translate `key` into `lang`. Unknown languages use English; unknown keys")
    add("/// return `key`; missing or empty translations fall back to English.")
    add("pub fn tr(lang: str, key: str) -> str {")
    add("    let ix = lang_index(normalize(lang))")
    add("    match key {")
    for key, _category, values in rows:
        assert len(values) == n, (key, len(values))
        row = ", ".join(blood_str(v) for v in values)
        add(f'        {blood_str(key)} => [{row}][ix].clone(),')
    add("        _ => key,")
    add("    }")
    add("}")
    add("")
    add("/// First weekday for `lang` with Monday = 0 .. Sunday = 6, matching")
    add("/// `nanoprayer.calendar.weekday_mon0`.")
    add("pub fn first_weekday_mon0(lang: str) -> u64 {")
    add("    match lang_index(normalize(lang)) {")
    for i, day in enumerate(first_weekdays):
        add(f"        {i}u64 => {day}u64,")
    add("        _ => 0u64,")
    add("    }")
    add("}")
    add("")
    add("/// Localized Gregorian month name; `month` is 1..12.")
    add("pub fn civil_month_name(lang: str, month: u8) -> str {")
    add("    match month {")
    for month in range(1, 13):
        add(f'        {month}u8 => tr(lang, "cal_gmonth_{month}"),')
    add('        _ => "",')
    add("    }")
    add("}")
    add("")
    add("/// Localized Hijri month name; `month` is 1..12.")
    add("pub fn hijri_month_name(lang: str, month: u8) -> str {")
    add("    match month {")
    for month in range(1, 13):
        add(f'        {month}u8 => tr(lang, "cal_hmonth_{month}"),')
    add('        _ => "",')
    add("    }")
    add("}")
    add("")
    add("/// Localized short weekday name; `mon0` is Monday = 0 .. Sunday = 6.")
    add("pub fn weekday_name(lang: str, mon0: u64) -> str {")
    add("    match mon0 {")
    for day in range(7):
        add(f'        {day}u64 => tr(lang, "cal_wd_{day}"),')
    add('        _ => "",')
    add("    }")
    add("}")
    add("")
    add("/// Localize a moon-phase or Islamic-observance label; unknown labels pass through.")
    add("pub fn calendar_day_label(lang: str, label: str) -> str {")
    add("    match label {")
    for en_label, key in day_labels:
        add(f"        {blood_str(en_label)} => tr(lang, {blood_str(key)}),")
    add("        _ => label,")
    add("    }")
    add("}")
    add("")
    return "\n".join(lines)


def main() -> None:
    locales_src = LOCALES_TS.read_text(encoding="utf-8")
    messages_src = MESSAGES_TS.read_text(encoding="utf-8")
    calendar_src = CALENDAR_TS.read_text(encoding="utf-8")

    lang_codes = parse_string_array(locales_src, "languageCodes")
    if len(lang_codes) != 30 or len(set(lang_codes)) != 30:
        raise SystemExit(f"expected 30 unique language codes, got {lang_codes}")
    names = intl_language_names(lang_codes)

    keys = parse_string_array(messages_src, "keys")
    desktop_keys = parse_string_array(messages_src, "desktopKeys")
    labels = parse_string_object(find_object_body(messages_src, "labels"))
    desktop_labels = parse_string_object(find_object_body(messages_src, "desktopLabels"))
    prayer_labels = parse_string_array_object(find_object_body(messages_src, "prayerLabels"))

    if list(labels.keys()) != lang_codes:
        raise SystemExit("labels: language rows do not match languageCodes order")
    if list(desktop_labels.keys()) != lang_codes:
        raise SystemExit("desktopLabels: language rows do not match languageCodes order")

    labels_rows = {code: labels[code].split("|") for code in lang_codes}
    desktop_rows = {code: desktop_labels[code].split("|") for code in lang_codes}
    for code in lang_codes:
        if len(labels_rows[code]) != len(keys):
            raise SystemExit(
                f"labels[{code}] has {len(labels_rows[code])} entries, expected {len(keys)}"
            )

    rows: list[tuple[str, str, list[str]]] = []

    # 1. labels
    for idx, key in enumerate(keys):
        en = labels_rows["en"][idx]
        values = []
        for code in lang_codes:
            row = labels_rows[code]
            val = row[idx] if idx < len(row) else ""
            values.append(val if val else en)
        rows.append((key, "labels", values))

    # 2. desktopLabels (per-key English fallback when a row is short)
    for idx, key in enumerate(desktop_keys):
        en = desktop_rows["en"][idx]
        values = []
        for code in lang_codes:
            row = desktop_rows[code]
            val = row[idx] if idx < len(row) else ""
            values.append(val if val else en)
        rows.append((key, "desktopLabels", values))

    # 3. prayerLabels -> prayerFajr .. prayerIsha
    for idx, prayer in enumerate(PRAYER_KEYS):
        en = PRAYER_EN[prayer]
        key = "prayer" + prayer[0].upper() + prayer[1:]
        values = []
        for code in lang_codes:
            items = prayer_labels.get(code, [])
            val = items[idx] if idx < len(items) else ""
            values.append(val if val else en)
        rows.append((key, "prayerLabels", values))

    # 4. English-only keys: prompt list, then calendar extras.
    defined = {key for key, _, _ in rows}
    for key, en in EXTRA_EN + CALENDAR_EN:
        if key in defined:
            raise SystemExit(f"extra key {key!r} collides with a catalog key")
        defined.add(key)
        rows.append((key, "english", [en] * len(lang_codes)))

    # 5. Localized calendar/agenda copy from src/lib/calendar-view.ts.
    calendar_fields = parse_string_object(find_object_body(calendar_src, "en"))
    translations = parse_language_object_map(find_object_body(calendar_src, "translations"))
    headings = parse_string_object(find_object_body(calendar_src, "headings"))
    arabic_day_labels = parse_string_object(find_object_body(calendar_src, "arabicDayLabels"))

    heading_fields = ["calendar", "agenda", "gregorian", "hijri"]
    for code, packed in headings.items():
        if code not in lang_codes:
            raise SystemExit(f"headings: unknown language {code!r}")
        if len(packed.split("|")) != len(heading_fields):
            raise SystemExit(f"headings[{code!r}]: expected {len(heading_fields)} fields")
    for code, fields in translations.items():
        if code not in lang_codes:
            raise SystemExit(f"translations: unknown language {code!r}")
        for field in fields:
            if field not in calendar_fields:
                raise SystemExit(f"translations[{code!r}]: unknown field {field!r}")

    calendar_values: dict[str, dict[str, str]] = {}
    for code in lang_codes:
        values = dict(calendar_fields)
        if code in headings:
            for field, value in zip(heading_fields, headings[code].split("|")):
                values[field] = value
        for field, value in translations.get(code, {}).items():
            values[field] = value
        calendar_values[code] = values

    def add_key(key: str, category: str, values: list[str]) -> None:
        if key in defined:
            raise SystemExit(f"calendar key {key!r} collides with a catalog key")
        defined.add(key)
        rows.append((key, category, values))

    for field in calendar_fields:
        add_key(
            "cal_" + field,
            "calendarText",
            [calendar_values[code][field] for code in lang_codes],
        )

    # 6. Moon-phase / observance labels (Arabic table; English elsewhere).
    day_labels: list[tuple[str, str]] = []
    for label in arabic_day_labels:
        key = calendar_day_key(label)
        day_labels.append((label, key))
        values = [
            arabic_day_labels.get(label, label) if code == "ar" else label
            for code in lang_codes
        ]
        add_key(key, "calendarDay", values)

    # 7. Intl Gregorian / Hijri month names and short weekday names.
    cal_intl = intl_calendar_data(lang_codes)
    for month in range(1, 13):
        en_value = cal_intl["en"]["gregorian"][month - 1]
        values = [
            cal_intl[code]["gregorian"][month - 1] or en_value
            for code in lang_codes
        ]
        add_key(f"cal_gmonth_{month}", "calendarGregorian", values)

    for month in range(1, 13):
        en_hijri = cal_intl["en"]["hijri"][month - 1]
        values = [
            cal_intl[code]["hijri"][month - 1] or en_hijri
            for code in lang_codes
        ]
        add_key(f"cal_hmonth_{month}", "calendarHijri", values)

    en_weekday = cal_intl["en"]["weekdays"]
    for day in range(7):
        values = [
            cal_intl[code]["weekdays"][day] or en_weekday[day]
            for code in lang_codes
        ]
        add_key(f"cal_wd_{day}", "calendarWeekday", values)

    first_weekdays = [int(cal_intl[code]["firstWeekdayMon0"]) for code in lang_codes]

    text = emit(lang_codes, names, rows, first_weekdays, day_labels)
    OUT.write_text(text, encoding="utf-8", newline="\n")

    upstream = sum(1 for _, cat, _ in rows if cat in {"labels", "desktopLabels", "prayerLabels"})
    calendar = sum(1 for _, cat, _ in rows if cat.startswith("calendar"))
    english_only = sum(1 for _, cat, _ in rows if cat == "english")
    print(f"wrote {OUT.relative_to(ROOT)}")
    print(f"languages: {len(lang_codes)}")
    print(
        f"keys: {len(rows)} ({upstream} upstream localized + "
        f"{calendar} calendar-view + {english_only} English-only rows)"
    )
    print(f"bytes: {len(text.encode('utf-8'))}")


if __name__ == "__main__":
    main()
