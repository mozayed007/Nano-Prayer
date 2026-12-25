# NanoPrayer - native Blood port

A native Windows rebuild of NanoPrayer in [Blood](https://blood-lang.org/) 0.0.19, the systems language from Anomaly. The feature reference is the repository's Rust/Tauri app at **v0.1.22** (`package.json`, `src-tauri/tauri.conf.json`, `Cargo.toml`). This port is Blood end to end: prayer astronomy, Hijri calendar, Qibla, world-clock DST rules, sky model, reminder engine, agenda, statistics, localization, UI, persistence, and native Windows integration.

There is no JavaScript, no Rust runtime, and no third-party application library. The only package dependency is Blood's first-party `ui`/`ui.app` pinned in `package.lock` at Blood v0.0.19. Native Windows calls go through a small first-party C shim behind Blood FFI that uses OS DLLs only (`winmm`, `shell32`, `user32`, `gdi32`, `kernel32`, `advapi32`, `winhttp`, `comdlg32`).

## Build, run, and package

```powershell
pwsh -NoProfile -File blood\scripts\build.ps1
blood\dist\nanoprayer.exe
```

`build.ps1` runs `blood check --all-errors`, builds the release exe, switches the PE subsystem to Windows GUI with MSVC `editbin` when available (no console window), and embeds the NanoPrayer icon, `VS_VERSIONINFO`, and all 5 shipped assets (`adhan.mp3`, `adhan_fajr.mp3`, `classic_alarm.mp3`, `banner.png`, `icon.png`) directly into the exe's Windows PE resources so `blood\dist\nanoprayer.exe` is 100% standalone (zero external `assets\` folder). At runtime, embedded images decode in memory via WIC and bundled audio extracts once on demand to `%LOCALAPPDATA%\NanoPrayer\assets\`. Use `-Dev` for a debug build without the subsystem switch.

To run the full test, type-check, build, and Windows release packaging pipeline (portable `.exe` + per-user NSIS setup `.exe`):

```powershell
pwsh -NoProfile -File blood\scripts\package-release.ps1 -Version 0.1.22
```

`package-release.ps1` runs `blood test`, `blood check app/main.blood --all-errors`, and `blood/scripts/build.ps1`, stages `release-assets\v0.1.22\NanoPrayer_v0.1.22_blood_portable.exe`, compiles `release-assets\v0.1.22\NanoPrayer_v0.1.22_blood_setup.exe` using `blood/scripts/installer.nsi` (NSIS 3 Unicode, per-user install to `$LOCALAPPDATA\NanoPrayer Blood`), verifies PE headers, version metadata, and embedded `RT_RCDATA` sizes, and prints exact byte sizes and SHA-256 hashes for both `.exe` files.

The local Blood toolchain lives in `C:\Users\MoZayed\.blood\0.0.19-local` (compiler plus sealed standard-library store). It was bootstrapped from source with WSL/Linux stage 1 IR and the Windows MSVC/Clang 22 toolchain.

## v0.1.22 parity features

- **Today** - full-bleed bottom-anchored illustrated sky canvas (stars, sun/moon phase, ribbed ogee mosque domes, lit minarets, warm arched windows), next-prayer hero with minute countdown (`<1 min` under a minute), current/next prayer highlighting, centered Qiyam crescent card, compact Qibla compass, clickable location footer, and local clock. Explore sky preview with custom sky-gradient timeline slider, moon illumination `%`, and solar-event chips. Every prayer row and the Qiyam card open Settings > Reminders for that slot; "View month" opens Calendar.
- **Prayer engine** - pure-Blood port of the Rust calculator: 12 calculation methods, Asr madhab, high-latitude rules, per-prayer minute offsets, Dhuhr DST/date-line alignment, adjacent-day countdown correction, Qiyam windows.
- **Calendar** - responsive 2-column grid with `< Today >` controls in the month card header, transparent hairline-bordered day cells, muted outside-month day numbers, locale-aware week start and weekday/month names, Gregorian/Hijri month heading, observance and agenda dots, vector moon-phase icon, connected RTL Arabic Hijri text, selected-day prayer times and Qiyam, and selected-day agenda list with Add and click-to-edit; month bounds 1900-2100.
- **Agenda** - clean single-column panel expanding to 2 columns while editing/creating a draft: Gregorian or Hijri calendar with validated date conversion, Once/Daily/Weekly/Yearly recurrence, clickable Event/Alarm kind toggle, optional empty time for all-day Events, fixed time or `0..180` min-before-Fajr anchor (`"At Fajr"` at `0 min`), enabled/sound toggles, built-in or custom MP3/WAV sound picker with preview/stop, inline quick presets (Suhoor, Wird, Duha), inline delete and 2-step `Clear agenda` confirmations, styled text fields, Saved status, and persistence.
- **Reminders** - per-prayer settings for Fajr, Sunrise, Dhuhr, Asr, Maghrib, Isha and Qiyam: enabled, before/on-time/after phases grouped with hairline dividers, `1..60` minute steppers, sound toggles, notification toggle, per-prayer volume bar, effective-volume summary, test reminder and stop audio. Custom adhan and custom reminder sounds per slot via native file dialog, with Preview, Pause/Resume, Stop, and Reset. Global notification detail toggles (show time, countdown, sound), mute, quiet hours, and master volume.
- **Alerts and audio** - native floating prayer alert card positioned bottom-right with vector close button, `I Prayed`, `Stop & Dismiss` (on-time) or `Dismiss`, and `Remind in 5 min` (max six snoozes). 60 s display timeout for non-on-time alerts; on-time alerts stay while audio plays. 90 s reminder due window, 5-minute snooze repeat, Dismiss / I Prayed / Remind responses; Qiyam and agenda alarms deliver native tray notification balloons with audio (and agenda deliveries persist across restarts). Audio routing matches the reference: Fajr on-time plays `adhan_fajr.mp3`, other prayers play `adhan.mp3`, before/after/repeat and Qiyam phases play `classic_alarm.mp3`, each multiplied by global x per-prayer volume; a missing custom file falls back to that bundled recording, and previews/pause/stop never interrupt a scheduled alert sound.
- **Windows integration** - the real NanoPrayer icon (embedded in the exe resources, window title bars, and tray), notification-area tray icon with Open / Mute / Quit menu and live tooltip (`3h 8m till Fajr`), left double-click restore, close-to-tray, `--hidden` launch flag, start-minimized option, autostart sync with HKCU Run key, native MCI audio with pause/resume, tray balloons, and browser launching for release and credit links.
- **Statistics** - reference-aligned period semantics: due-prayer expected counts (today counts only prayers whose time has passed, plus any logged prayers), completed/expected totals, one-decimal completion rate, bold monochrome KPI cards, per-prayer completed/expected breakdown with true fill-inside-track bars, dynamic trend timeline (daily / weekly / monthly buckets), current and best full-day streaks, total logged, all-time completion, period cards for Daily / Weekly / Monthly / Yearly plus All time, and today's clickable six-prayer log. History persists across restarts.
- **Settings** - unified left-rail shell with persistent `Auto-saved` status pill and explicit `Save` button across all six tabs:
  - **Location** - active city card, network-based Detect location, saved locations list with switch/remove, searchable 40-city picker with match count hint.
  - **Calculation** - method, madhab, high-latitude rule, Hijri and Qiyam offsets, six prayer adjustments.
  - **Reminders** - full editor plus custom sound controls and audio status.
  - **Appearance** - System/Light/Dark theme cards (System follows Windows app theme live), searchable 30-language picker, clock format, Hijri/Arabic visibility, six accent presets + validated custom accent hex, gradient toggle with validated start/end hex colors, font scale, live preview, Performance/Elevation visual mode, Aladhan Hijri auto-align (manual + daily toggle with status).
  - **Audio** - global volume bar, mute, notifications and notification detail toggles, quiet hours start/end, classic sound test with Pause/Resume/Stop and status.
  - **Advanced** - start automatically, start minimized, minimize to tray, automatic update preference, notifications, status, and persistence location.
- **About and updates** - serene centered single-card showcase with rounded aspect-correct banner, version `0.1.22`, compact GitHub release update check via async WinHTTP (`api.github.com/repos/mozayed007/Nano-Prayer/releases`), and Credits & License footer with clickable `AhmedV19` link. Automatic check runs at startup when enabled.
- **Localization** - 30-language catalog generated from `src/lib/messages.ts` and `src/lib/calendar-view.ts` (219 keys: labels, desktop labels, prayer names, calendar/agenda copy, Arabic day labels, 12 Gregorian + 12 Hijri month names, 7 weekday names) plus helpers for locale week start / month / weekday / moon-phase labels. Language picker supports search and RTL badges; Arabic Hijri dates use pure-Blood contextual shaping and visual RTL ordering.
- **Persistence** - pure-Blood `key=value` file at `%APPDATA%\NanoPrayer\settings.conf` with escaped fields and validated hex persistence, independent from the Rust/Tauri config file.
- **Keyboard** - `Ctrl+1..6` switch pages; `Esc` closes the sky preview, location picker, language picker, or agenda editor.

## Tests and verification

- `blood test` - **100 Blood tests pass** on the native Windows compiler: calendar/Gregorian/Hijri, Meeus astronomy, prayer times against Rust fixtures, DST/zones, Qibla, sky, model formatting, reminder phases/quiet hours/volume, agenda recurrence/Hijri/date parsing, extended statistics semantics (due-prayer expectations, per-prayer arrays, timeline buckets, streaks, percentages), network response parsers (GitHub releases, Aladhan gToH, ipwho.is), persistence escaping/round-trip, and app-level state tests.
- `blood check app/main.blood --all-errors` - passes.
- UI verified live with [cua-driver](https://cua.ai/docs/cua-driver) against the rebuilt release exe at both `1200x830` and `980x660` across Dark and Light themes (screenshots in [`../docs/images/blood-today-dark.png`](../docs/images/blood-today-dark.png) and [`../docs/images/blood-settings-light.png`](../docs/images/blood-settings-light.png)).

## Architecture

```text
core/
  calendar.blood     Gregorian math, Julian day, tabular Hijri, suggest_offset_for_observed
  astro.blood        Meeus solar position and rise/transit/set
  prayer.blood       12 methods, raw schedule, high-latitude rules
  today.blood        calculate_today_at, adjacent-day countdown, Qiyam windows
  zone.blood         self-contained DST rules for 40 cities
  cities.blood       built-in city database and search helpers
  qibla.blood        great-circle Qibla and distance
  sky.blood          sun/moon positions, phase, sky palette model
  model.blood        PrayerSettings and display formatters
  reminders.blood    phases, 90 s due window, quiet hours, volume
  agenda.blood       Item, recurrence, Hijri conversion, alarm instants
  statistics.blood   DayLog, masks, period rates, extended detail/timeline/streaks
app/
  main.blood         ui.app.Runner loop, 1 Hz timer, routing, tray/audio/async sync
  state.blood        AppState, Msg, refresh, alerts/repeats, agenda draft, stats, updates
  native_win.blood   safe wrappers: audio, tray, balloons, HTTP, file dialog, autostart, theme, WIC images
  art.blood          decodes banner/icon assets via WIC and uploads them to the window
  win/native_win_c.c Win32 shim (MCI, Shell_NotifyIcon, WinHTTP threads, registry, dialogs, WIC)
  i18n.blood         generated 30-language catalog (219 keys) + locale helpers
  net_parse.blood    pure parsers for GitHub releases, Aladhan gToH, ipwho.is
  widgets.blood      palette, accent/gradient parsing, elevation, rosette, icons
  alert_view.blood   native reminder popup card
  today_view.blood   dashboard + sky panels
  skyview.blood      layered canvas illustration
  calendar_view.blood, agenda_view.blood, statistics_view.blood
  settings_view.blood, about_view.blood
  store.blood        %APPDATA% persistence
  state_tests.blood  app-level unit tests
scripts/
  build.ps1          check + release build + GUI subsystem + PE icon/version/asset embedding
  installer.nsi      NSIS 3 Unicode per-user Windows installer script
  package-release.ps1 test + check + build + portable .exe & NSIS setup .exe packaging & verification
  gen_i18n.py        regenerates app/i18n.blood from the TypeScript tables
assets/              bundled adhan.mp3, adhan_fajr.mp3, classic_alarm.mp3, banner.png, icon.png, icon.ico
```

## Known differences from the Rust/Tauri v0.1.22 app

- **Update install**: the port checks GitHub releases and opens the release page in the browser; it does not download or run an installer itself.
- **Location detection mechanism**: detection uses HTTPS IP geolocation (ipwho.is) instead of the Windows Geolocation service, so it requires a network connection and gives city-level coordinates. Hijri auto-alignment uses the same public Aladhan API as the reference.
- **Notifications transport**: system notifications use native tray balloon notifications (`Shell_NotifyIcon` `NIF_INFO`) rather than Windows toast XML.
- **Saved locations**: saved places are built-in city entries plus one detected custom city; arbitrary per-city calculation overrides, notes, and favorites from the config file are not exposed.
- **RTL layout mirroring**: RTL languages get translated text and native bidi shaping, but the shell layout itself is not mirrored right-to-left.
- **Historical statistics drill-down**: statistics provide period totals, per-prayer breakdown, timeline buckets, streaks, and today's editable log; browsing past individual days' logs is not a separate statistics drill-down screen.
