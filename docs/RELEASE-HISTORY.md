# NanoPrayer patch notes

The public release links below identify historical downloads.

## v0.1.22 prerelease

- **New: Native Blood Edition for Windows x64** ships alongside the Rust/Tauri desktop app as both a per-user NSIS installer (`NanoPrayer_v0.1.22_blood_setup.exe`) and an all-in-one standalone portable executable (`NanoPrayer_v0.1.22_blood_portable.exe`) with icons, banner, and Adhan/alarm audio embedded directly in PE resources (zero external `assets/` folder). Built end to end in Blood 0.0.19 on Direct3D 12 with zero third-party runtime dependencies, unified left-rail Settings (`Auto-saved` + `Save`), connected RTL Arabic Hijri text, seamless bottom-anchored live sky, and 100 unit tests.
- **Rust/Tauri Edition**: on-time standalone prayer alerts now remain visible for the full Adhan playback duration (with a 60-second fallback if playback fails), re-assert `HWND_TOPMOST` without stealing focus, and display reliably on the primary monitor even when the main window is focused.
- Both editions use independent config files (`%APPDATA%\nano-pray-reminder\config\config.toml` for Rust/Tauri, `%APPDATA%\NanoPrayer\settings.conf` for Native Blood).

Published December 25, 2026 from commit `7f32922`. All seven GitHub asset digests matched the verified files, all four Windows x64 executables report version `0.1.22` and match `SHA256SUMS.txt`, and the source archives contain all `244` files from the tagged commit.

[Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.22) · [Windows build](https://github.com/mozayed007/Nano-Prayer/actions/runs/51811495811) · [Release notes and checks](PRERELEASE-0.1.22.md) · [Native Blood Edition](../blood/README.md)

## v0.1.21 prerelease

- **Today** follows the active city's sky. Preview the local day with the slider or jump to a solar event while the timetable stays live.
- Open reminder settings from a timetable row. Check the combined playback level and preview the sound. Scheduled alerts take priority.
- The countdown rounds up to the displayed minute. Before Fajr, the timetable no longer marks the coming evening's Isha as current. Removing an earlier saved city keeps the selected city active.

Published December 12, 2026 from commit `19d9ec8`. All five GitHub asset digests matched the downloaded files. The installer and portable app report version `0.1.21`. Both source archives identify the tagged commit.

[Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.21) · [Windows build](https://github.com/mozayed007/Nano-Prayer/actions/runs/48969314550) · [Release notes and checks](PRERELEASE-0.1.21.md) · [Sky preview](../README.md#explore-the-sky)

## v0.1.20 prerelease

- Previews and scheduled prayer sounds apply the same master and prayer volume. Daytime prayers with a saved reference to the bundled Fajr recording use the standard Adhan.
- Before and After Prayer use their saved switches and delays. Changing the volume or sound keeps an already delivered reminder from replaying at the same deadline.
- Settings saves preserve unrelated preference changes made while the form was open. Qiyam has its own entry in Reminders. [Release notes](PRERELEASE-0.1.20.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.20)

## v0.1.19 prerelease

- Added **Remind in 5 min** to the on-time prayer alert and its repeats. It replaces After Prayer for the current occurrence and allows six repeats.
- Updated the native Windows popup to match the in-app alert and stay on top without taking input focus. The main window restores the current alert when reopened from the tray.
- Gave **Detect my location** visible button styling and keyboard focus. [Release notes](PRERELEASE-0.1.19.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.19)

## v0.1.8 prerelease

- Restored the standalone Windows prayer alert with **I Prayed** and **Dismiss**. It does not take keyboard focus, and a monitor-filling foreground window suppresses it.
- The pop-up uses native Windows controls and closes after one minute. Fullscreen reminders use a Windows notification and retain their configured sound.
- Switched frontend installs, Tauri build hooks, and CI to Bun. [Release notes](PRERELEASE-0.1.8.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.8)

## v0.1.7 prerelease

- Reworked Today, Calendar, and Agenda. Added Qiyam, moon phase, location detection, dual-calendar events, and configurable reading and Suhoor alarms.
- Added searchable language selection, right-to-left layouts for Arabic, Persian, and Urdu, and customizable accent and gradient colors.
- Moved desktop alerts to native Windows notifications, paused the hidden UI clock, and released the audio stream between reminders. [Release notes](PRERELEASE-0.1.7.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.7)

## v0.1.6 prerelease

- Added city time zones with daylight saving rules, location-specific Hijri adjustment, quiet hours, and start-minimized behavior.
- Added adaptive reminder polling and Windows testing and profiling tools.
- The August 14, 2026 asset refresh made Performance the default visual mode and hid the WebView2 compositor when the window closed to the tray. This was a rebuild of the same version. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.6)

## v0.1.5 prerelease

- Paused selected UI work in the background and simplified WebView alert composition.
- Added support for reduced motion and transparency preferences.
- Published setup and portable binaries alongside source archives. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.5) · [Tagged source changes](https://github.com/mozayed007/Nano-Prayer/compare/v0.1.4...v0.1.5)

## v0.1.4 prerelease

- Added separate alarm sounds and previews for reminders before and after a prayer, alongside the on-time adhan.
- Made alert dismissal and completion consistent across windows and rechecked reminders after settings changes.
- Added period-based prayer statistics and calculated completion against prayers due in each period. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.4)

## v0.1.3 prerelease

- Improved alert dismissal and stopped adhan immediately when the user marked the prayer complete.
- Kept alert pop-ups from requesting focus and restored sunrise reminders in older profiles.
- Re-evaluated reminder rules after settings edits. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.3)

## v0.1.2 prerelease

- Corrected repeated reminders and aligned adhan and alert dismissal.
- Added persistent prayer completion logging and statistics. The alert window became lazy-loaded.
- Repaired Windows autostart after moving the portable file and added automated Windows packaging. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.2)

## v0.1.1

- Added a standalone prayer alert and tray minimize behavior to the desktop build.
- Improved window scaling and alert event permissions. [Tagged source](https://github.com/mozayed007/Nano-Prayer/tree/v0.1.1) · [Historical changelog](../CHANGELOG.md#011---2026-02-23)

## v0.1.0

- First public Windows version with prayer times, timetable, statistics, settings, and Qibla.
- Added configurable prayer reminders, adhan previews, and tray behavior. Fixed clipping on smaller windows. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.0) · [Historical changelog](../CHANGELOG.md#010---2026-02-20)
