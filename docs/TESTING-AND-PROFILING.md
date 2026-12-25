# Windows testing and performance profiling

NanoPrayer's release gate covers the Rust workspace, the packaged Tauri app, and game frame times. Record the source revision, build hashes, and date for each run.

See the [design and performance review](DESIGN-AND-PERFORMANCE.md) for the local WebView comparison and current findings.

## Build and package

Run from the repository root in PowerShell with Bun, Rust MSVC, and WebView2 available.

```powershell
bun install --frozen-lockfile
bun run check:all
bun run tauri:build --ci --no-sign -- --locked
```

The `check:all` script builds the frontend, checks TypeScript, runs `bun run test:sky`, and tests the locked Rust workspace. The desktop command builds `target/release/nano-pray-reminder.exe` and an x64 NSIS installer in `target/release/bundle/nsis/` without updater signatures. See the [v0.1.22 checklist](PRERELEASE-0.1.22.md#release-checklist) and [release history](RELEASE-HISTORY.md).

### Verify the Windows package

1. Compare each downloaded executable with its own entry in the same release's `SHA256SUMS.txt`. A local build and a GitHub build can have different hashes.
2. Test the NSIS archive with 7-Zip and extract `nano-pray-reminder.exe` to a separate directory. Check the product version on the setup executable, extracted application, and portable executable. Check that both application binaries target x64.
3. Compare the two application binaries. With the locked Tauri build, the portable executable carries `__TAURI_BUNDLE_TYPE_VAR_UNK`. NSIS packaging changes the suffix to `NSS`. Compare the remaining bytes exactly and investigate any additional differences. Preserve the original files for checksum verification.

### Sky fixtures

Run `bun run test:sky` to check [these fixed dates](../tests/sky.test.mjs) without changing the Windows clock.

| Location and date | Expected behavior |
| --- | --- |
| Cairo, December 23, 2026 | The local day starts at 22:00 UTC on December 22. Six shortcuts appear, including sunrise and sunset with the sun visible at the horizon. |
| New York, March 8 and November 1, 2026 | The slider spans 1,380 and 1,500 minutes respectively. |
| Tromsø, June 21, 2026 | The sun remains visible at midnight. The preview omits sunrise and sunset. |

## Desktop end-to-end

Use a disposable Windows account or VM for package tests. An executable launched from another folder still uses the current Windows account's settings, prayer log, and Agenda. For source-level smoke, isolate both `confy` profiles, the Tauri application config directory, and autostart. Record each substitution with the results. Give the isolated build its own Cargo target directory, or verify the embedded fixture paths in the executable before launch. Record a checksum of the live profile before and after the test.

| Check | Expected behavior |
| --- | --- |
| Fresh portable start | Today shows the active location, next prayer, all six times, a local Hijri date, an estimated moon phase, and a Qiyam window. Verify with the PC offline. |
| Live sky and time | Verify a fresh sky after tray restore. Before Fajr, the coming evening's Isha row must stay unmarked. Compare the rounded countdown with the next prayer time and check the final minute. |
| Explore sky | Select Cairo. Use the slider, arrow keys, Home, End, and each available shortcut. Check that the preview clock moves while the timetable stays live. Press Escape and verify focus returns to Explore sky. Repeat in Arabic at 800 × 600. |
| Reminder editor | Open Asr from Today. With global volume at 50% and prayer volume at 40%, expect a 20% playback level. Save valid offsets, then disable a stage with an invalid pending offset and verify its last valid value after restart. Remove a city above the active city and check the selection. |
| Preview priority | Start a long preview before a scheduled alert. Check that the alert takes over and preview controls leave it playing. Dismiss the alert and check a new preview. Exercise natural completion, a broken file, and Agenda preview. |
| Window sizes and themes | Check 1200 × 800, the window's minimum size, and increased text/display scale. Verify light, dark, system, reduced motion, keyboard focus, readable times, and a theme-colored bottom edge. Set an accent and gradient and restart to verify persistence. |
| Language and direction | Search by a native name or English name, select using the keyboard, save, and restart. Verify Spanish or another left-to-right language and Arabic, Persian, or Urdu in right-to-left mode. Check date and time formatting, the mirrored navigation rail, month arrows, and mixed English/RTL location names. |
| Location and persistence | Exercise Windows location with permission allowed and denied. Verify a denied lookup preserves the active city. Select a city manually, save, return to Today, and restart. Include a city whose local date differs from the PC and verify its timezone, summer-time change, and clock format. |
| Calendar | Navigate quickly between months and return to Today. Verify Gregorian and Hijri labels, both leap and 29/30-day cases, observance and Agenda markers, and selection of the active city's date. The day panel shows all six prayer times or an unavailable message. |
| Agenda | Add Gregorian and Hijri events and alarms. Edit, toggle, and remove entries. Exercise one-time, daily, weekly, and yearly schedules. Check the Suhoor and daily reading presets, WAV/MP3 preview and delivery, silent mode, and persistence after restart. Test a missing custom file and document the observed fallback behavior. |
| Qiyam | Verify the last-third start and Fajr end, including across midnight and DST. Check the manual start offset. Confirm Qiyam reminders are off by default and verify timing after you enable them. |
| Notifications and audio | Trigger before, on-time, and after reminders through the native scheduler. Test notification on/off, mute, quiet hours, built-in and custom sounds, audible output, and one delivery per occurrence. Trigger an Agenda alarm with the main window hidden and after restarting during its grace window. Agenda uses a Windows notification. |
| Save and restart | Set master volume to 50%, Asr to 40%, Before Prayer to 7 minutes, and After Prayer to 3 minutes. Save, quit, and reopen. Verify both sliders, switches, and offsets. Change the theme while the form is open and verify both changes survive Save. |
| Prayer sound selection | Give Asr a legacy path to the bundled Fajr recording. Verify the standard Adhan after reload and the Fajr Adhan at Fajr. Check that a separately chosen recording survives. Compare preview and scheduled gain at 20%, then at zero on each slider. |
| Standalone prayer alert | Trigger a scheduled alert with the app in the tray and another application in front, and also with the main window focused. Verify the popup appears on the primary display, re-asserts `HWND_TOPMOST` without taking input focus on show or click, and for on-time alerts stays visible for the full Adhan playback duration (with a 60-second fallback if playback fails). Compare the native and in-app cards in light and dark themes, and check that the app still has a single WebView. |
| Prayer alert repeats | Choose Remind in 5 min on an on-time alert. Verify the configured After Prayer alert for that occurrence is replaced, the repeat arrives five minutes after each click, and the sixth repeat offers I Prayed and Dismiss. Check that both actions end the chain and that the next occurrence uses the saved settings. |
| Window lifecycle | Verify title-bar minimize and restore, close to tray, tray Show and Quit, hidden startup, and exit with close to tray disabled. The clock should pause when hidden and refresh on restore. |
| Installer and upgrade | Install as a normal user and upgrade a v0.1.21 fixture and, separately, a legacy v0.1.6 fixture. Confirm locations, sound paths, settings, completion history, and uninstall. Test the installer and portable launch independently. |
| Updates | Check About against stable and prerelease responses. Verify download links and the manual steps. Exercise a signed updater if the release advertises in-app installation. |

## Native Blood Edition verification and packaging

Run from `blood/` with the Blood 0.0.19 toolchain (`C:\Users\MoZayed\.blood\0.0.19-local`, `BLOOD_STD_STORE=C:\Users\MoZayed\.blood\0.0.19-local\std-store`) and NSIS 3 (`makensis.exe`):

```powershell
blood test
blood check app/main.blood --all-errors
pwsh -NoProfile -File .\scripts\package-release.ps1 -Version 0.1.22
```

- **Unit and type checks:** Confirm `blood test` passes 100/100 tests and `blood check app/main.blood --all-errors` prints `ok: check`.
- **Packaging outputs:** `package-release.ps1` produces `release-assets/v0.1.22/NanoPrayer_v0.1.22_blood_portable.exe` and `release-assets/v0.1.22/NanoPrayer_v0.1.22_blood_setup.exe`, verifying PE32+ x64 Windows GUI subsystem (`Subsystem = 2`), `VersionInfo` `0.1.22`, and all five embedded `RT_RCDATA` assets (`101..105`) against `blood/assets/*` byte lengths.
- **Solo portable `.exe` check:** Copy `NanoPrayer_v0.1.22_blood_portable.exe` into an empty directory with isolated `APPDATA` and `LOCALAPPDATA` (no external `assets/` folder). Verify Today Dark/Light/Sky Preview (`1200x830`) and `980x660` minimum window size render cleanly, icons and About banner decode purely in memory (`0` `.png` temp files written), and previewing an Adhan extracts the matching MP3 once into `%LOCALAPPDATA%\NanoPrayer\assets\` with clean MCI playback and stop.
- **NSIS setup wizard check:** Launch `NanoPrayer_v0.1.22_blood_setup.exe`, confirm the wizard title (`NanoPrayer (Native Blood Edition) 0.1.22 Setup`) and embedded icon, and verify clean exit or isolated install/uninstall (preserving `%APPDATA%\NanoPrayer\settings.conf`).

## Gaming test matrix

Use a repeatable local game replay or benchmark on Windows. Capture each display mode and verify the presentation path in the trace. Windows fullscreen optimizations can change that path.

| Game mode | NanoPrayer states to evaluate |
| --- | --- |
| Exclusive fullscreen | Exited, open behind the game, minimized, closed to tray, launched hidden, and delivering a due alarm |
| Borderless fullscreen | Exited, open behind the game, visible on a second display when available, minimized, closed to tray, launched hidden, and delivering a due alarm |
| Regular windowed | Exited, visible beside the game, overlapped or occluded, minimized, closed to tray, launched hidden, and delivering a due alarm |

Keep the scene, FPS cap, VSync/VRR, resolution, power settings, and GPU driver fixed. Warm up first. Record at least three alternating pairs of 90–120 second captures per state, with a game-only control. For alarms, capture short labeled runs with the same deadline, sound, and notification settings. Let Windows apply its normal notification policy.

- Export game frame times and presentation mode with [PresentMon](https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md). Report median and p95/p99 frame time, 1% lows, and dropped or long frames for each mode and state.
- Attribute CPU wakeups and GPU timing with WPR/WPA or GPUView. Capture NanoPrayer, its WebView2 children, and the desktop compositor. Sample private bytes and handles during a four-hour idle run and repeated show/hide/alarm cycles. Keep unrelated WebView2 processes out of the totals. [Microsoft GPUView](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/using-gpuview)
- Gate release on no reproducible regression outside the game-only variation, no sustained tray renders, no alarm-induced focus loss, and working reminders. Report each display mode without a capture as pending.

## Process-tree resource soak

Start the intended NanoPrayer build and identify its exact process ID. Keep the process running while sampling a specific window state.

```powershell
pwsh -NoProfile -File ./scripts/soak-resources.ps1 -RootProcessId <process-id> -DurationMin 240 -IntervalSec 30
```

The sampler includes the selected process and current descendants, including its WebView2 children. Record the path, build hash, and window state beside the CSV. CPU percent is normalized to the host's logical processors. Private bytes track committed private memory, while the working-set sum can count shared pages in multiple processes. Pair the soak with a frame-time capture for GPU and presentation evidence. `scripts/profile-tauri.ps1` can stop apps by executable name, so use it only in an isolated test account.

## Known regression fixtures

| Fixture | Expected release result |
| --- | --- |
| Los Angeles host and ISO day `2026-11-01` | Display November 1. Reading local fields from UTC midnight previously produced October 31. |
| Oslo `2026-06-01` and Tromsø `2026-06-21` | Produce valid times or return a recoverable unavailable state. An earlier calculator build panicked on these dates. |
| Boston `2026-09-28`, Egyptian or Kuwait method | Produce valid times or a recoverable error. An earlier build also failed on this mid-latitude case. |
| Prayer city differs from the PC | City dates, wall times, adjustments, quiet hours, Fajr rollover, and DST agree across the desktop and scheduler. |

See the [Rust desktop roadmap](RUST-DESKTOP-PLAN.md) for the timing and feature design.
