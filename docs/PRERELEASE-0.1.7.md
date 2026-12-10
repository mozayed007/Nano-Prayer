# NanoPrayer v0.1.7 prerelease

For later Windows downloads and fixes, see the [release history](RELEASE-HISTORY.md).

v0.1.7 is a Windows x64 prerelease. The installer upgrade, audible output, and in-game frame-time checks are still pending. [v0.1.7 on GitHub](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.7)

## Draft release notes

### Added

- **Today** has a redesigned countdown, a more compact timetable, a moon phase indicator, and Qiyam with its end time at Fajr. Change the Qiyam start offset in Settings → Calculation. Qiyam reminders start disabled.
- **Calendar** shows Gregorian and Hijri dates together in a month grid. Select a date to see its prayer times, observances, moon phase, and Agenda entries.
- **Agenda** supports events and alarms anchored to either calendar. Add a one-time, daily, weekly, or yearly item. Use the Suhoor preset for a reminder before Fajr or the daily Quran reading preset (wird). Alarms can use a bundled sound, a local MP3 or WAV, or silent notifications.
- **Location** adds a one-click Windows location lookup alongside manual city selection. The active city's timezone applies summer-time changes automatically. Manual time offsets remain available.
- **Appearance** adds redesigned light and dark palettes, custom accents, optional two-color gradients, and a searchable picker with 30 languages. Arabic, Persian, and Urdu use right-to-left layout.

### Changed

- Prayer reminders use Windows notifications and the in-app reminder action. Closing to the tray keeps reminders active. Windows controls when notifications appear during fullscreen play.
- Audio opens for playback and closes when the sound ends or is stopped. Today pauses scheduled updates when hidden. Tray tooltips update when their text changes.
- Prayer calculations recover when high-latitude times are unavailable. The scheduler reuses prayer times across checks, tracks delayed reminders across midnight, and uses the active city’s date.
- The desktop compass is removed. The CLI and MCP still expose Qibla direction.

### Known limitations

- Some detailed settings, Calendar and Agenda text, and native notification messages use English. The locale list covers the core desktop UI.
- Moon phases are estimates and Hijri observances use the calculated Hijri date with the configured local correction. Some locations and dates may have unavailable prayer times.
- Automatic location depends on Windows location services. It uses a nearby city’s time zone when one is found and the Windows time zone otherwise. Check the time zone if you are near a border or travelling.
- Agenda sounds reference local files. Keep those files in place. A prayer sound can supersede an Agenda sound due at the same time. The tray process can catch up with a recent alarm within two minutes.
- Download prerelease updates manually through About or GitHub Releases. The signed updater channel is a separate test.
- The Windows files are unsigned. The v0.1.6 installer upgrade and frame-time comparisons in exclusive fullscreen, borderless fullscreen, and windowed modes remain unverified.

### Install or upgrade

Quit the previous instance from the tray. Replace the portable executable or run the x64 setup. Verify the chosen asset against `SHA256SUMS.txt`. See the [patch notes for previous releases](RELEASE-HISTORY.md).

## Verification status

| Scope | Evidence |
| --- | --- |
| Agenda core, candidate source | **Verified** on Windows with `cargo test --locked -p nano-pray-reminder --lib agenda::tests`. Four tests covered durable delivery deduplication, Gregorian and Hijri recurrence, DST gaps and repeats, and an alarm offset from adjusted Fajr. |
| Earlier Windows source build, v0.1.6 metadata | **Verified** before the full candidate features landed. Eleven real WebView2 smoke checks covered startup, prayer and saved-location display, legacy month navigation, window size and themes, accent and gradient persistence, About, minimize and restore, tray behavior, hidden startup, alert focus, and language selection. The test alarm was muted. |
| Earlier build outputs | **Verified** frontend build, TypeScript, 37 Rust tests, unsigned local x64 packaging, and a [controlled WebView and Windows audio comparison](DESIGN-AND-PERFORMANCE.md#local-verification-of-the-earlier-build). |
| v0.1.7 frontend and Rust | **Verified** production frontend build, TypeScript, and 54 Rust workspace tests. The patched calculation dependency also passed 82 isolated tests, including its doctest. |
| v0.1.7 Windows packages | **Verified** unsigned x64 NSIS and portable outputs and their SHA-256 manifests. The NSIS archive passed an integrity check. Its embedded executable matches the portable build apart from Tauri’s bundle-type marker. |
| v0.1.7 Windows end-to-end | **Verified** 18 real WebView2 checks using isolated settings, Agenda, and prayer-history files. They covered the dual calendar, Hijri events, Suhoor and Wird, Qiyam, custom themes, searchable languages and RTL, Windows location, minimize and tray behavior, alert timing and focus, and a v0.1.6 profile read. A zero-volume custom WAV opened and released its Windows audio session. The live configuration checksum stayed unchanged throughout the guarded run. |
| Packaged install and gaming | **Not run** installer execution, v0.1.6 installer upgrade, signed updating, or frame-time captures in the three game display modes. PresentMon was validated against the desktop compositor. |

The local Windows artifacts are under `profiling-output/prerelease-017/release-candidate/`. The smoke report and package integrity evidence are in `rc-smoke.json` and `rc-package-verification.json` under `profiling-output/prerelease-017/`.

## Remaining validation

1. Run the [Windows checklist](TESTING-AND-PROFILING.md) for the exact candidate. Include a v0.1.6 upgrade, clean portable start, dark and light bottom edges, custom theme persistence, RTL and LTR keyboard navigation, daily and yearly alarms, audible output, and real OS location allow and deny paths.
2. Verify the Boston, Oslo, and Tromsø regression fixtures on the candidate. Compare ordinary schedules to reference values. Verify unavailable times give a recoverable UI message. Check Fajr rollover and DST with a city in a different timezone from the PC.
3. Run exclusive fullscreen, borderless fullscreen, and regular windowed game captures. Include NanoPrayer exited, open, minimized, in the tray, and delivering an alert. Keep the raw frame traces. Gate release on no reproducible frame-time regression or focus loss and no reminder regression.
4. Verify About can open the prerelease download page. Stable `/releases/latest` excludes prereleases. Advertise signed in-app installation only after testing an artifact signature and the intended update endpoint. [GitHub latest-release semantics](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)

## Prepare the candidate

1. Record a release commit. Align the version in `package.json`, `src-tauri/tauri.conf.json`, workspace `Cargo.toml`, and `src-tauri/Cargo.toml` and refresh the lockfiles through their package managers. Keep the Windows application identifier for upgrades.
2. Build the x64 NSIS and portable assets from the release commit. Record their SHA-256 hashes and run the package checks against those artifacts.
3. Check tag `v0.1.7`, title, and prerelease flag. Attach the setup and portable executables, `SHA256SUMS.txt`, and source archives in ZIP and TAR.GZ formats. Keep the v0.1.6 assets available.
4. Re-download and verify each asset before publishing the prerelease. Keep the outstanding checks visible in the release notes. Use the repository's generation process for any changelog update.

## Rollback

Quit the running version. Back up the Rust settings, prayer log, and Agenda JSON. Reinstall the previous x64 setup or restore the previous portable binary. For a performance regression, record which app state and game display mode were affected and attach the build hash and trace.
