# NanoPrayer design and performance review

## Live sky and preview

In the [v0.1.22 prerelease](PRERELEASE-0.1.22.md) (introduced in [v0.1.21](PRERELEASE-0.1.21.md)), **Today** keeps the current and next prayer visible in the timetable while the other panel switches between the live countdown and **Explore sky**. Each prayer row links to its reminder editor. The sky uses its own colors so dawn and dusk remain distinct in light and dark themes.

![Eight views of the Cairo skyline on December 23, 2026, from dawn to night](images/cairo-sky.png)

- **Position and light.** [sky.ts](../src/lib/sky.ts) uses SunCalc locally. Sun altitude and time relative to solar noon set the colors. The moon uses its own altitude, direction, illuminated fraction, and tilt. [PrayerSky.svelte](../src/lib/components/PrayerSky.svelte) projects both bodies into an illustrated skyline. The sizes and distances are artistic. The illustration cannot predict a local crescent sighting.
- **Live time.** [Today](../src/routes/+page.svelte) refreshes at the minute boundary while visible. Hiding the view pauses its timer. Restoring the view refreshes it. The Rust scheduler continues independently.
- **Preview time.** [SkyPreview.svelte](../src/lib/components/SkyPreview.svelte) tracks elapsed minutes within the city's local date. The slider skips missing wall times and shows the UTC offset on longer days. Its color track is sampled when the preview opens. A local date change returns the panel to live time.
- **Keyboard and language.** The slider receives focus on entry and announces the selected time. Escape returns focus to **Explore sky**. [Arabic at 800 × 600](images/sky-preview-ar.png) shows the right-to-left controls and the timetable side by side.

[Sky regression tests](../tests/sky.test.mjs) · [SunCalc license](../static/suncalc-license.txt) · [Windows checks](TESTING-AND-PROFILING.md#desktop-end-to-end)

## Native Blood Edition (v0.1.22)

Starting in v0.1.22, NanoPrayer also ships a standalone **Native Blood Edition** (`blood/`) alongside the Rust/Tauri app:

- **Stack and footprint:** Written end to end in Blood 0.0.19 on Blood's first-party Direct3D 12 `ui` engine with a small Win32 C shim (`blood/app/win/native_win_c.c`) using OS DLLs only. No JavaScript, no WebView2 process tree, and no third-party runtime dependencies.
- **Embedded PE assets:** Release builds (`blood/scripts/build.ps1`) embed the icon, `VS_VERSIONINFO`, and all five shipped assets (`adhan.mp3`, `adhan_fajr.mp3`, `classic_alarm.mp3`, `banner.png`, `icon.png`) directly into Windows PE resources (`RT_RCDATA` IDs `101..105`).
- **In-memory images and on-demand audio:** Embedded PNGs decode directly from memory via Windows Imaging Component (`IWICStream` + `CreateDecoderFromStream`, zero temp files). Bundled MP3 audio extracts atomically once on demand to `%LOCALAPPDATA%\NanoPrayer\assets\` for Win32 MCI playback.
- **Independent persistence:** Stores settings at `%APPDATA%\NanoPrayer\settings.conf`, separate from Rust/Tauri's `%APPDATA%\nano-pray-reminder\config\config.toml`.

## Standalone prayer alert (v0.1.22)

On Windows, the Rust/Tauri edition displays a small native standalone prayer alert without creating a second WebView or taking keyboard focus. In v0.1.22, on-time alerts stay visible for the full Adhan playback duration (with a 60-second fallback if playback fails), re-assert `HWND_TOPMOST` without stealing focus, and show reliably on the primary display even when the main window is focused.

## Earlier design and measurements

The November 27, 2026 review below compared two earlier Windows Tauri builds with v0.1.6 package metadata. Its timings apply only to those builds. The [v0.1.7 runbook](PRERELEASE-0.1.7.md) tracks the subsequent candidate.

### Original design

Today presents the next prayer and daily timetable in one view. The countdown sits beside a small, original pierced-stone illustration inspired by octagonal and eight-point geometry in Islamic architectural screens. The decorative illustration has empty alternative text. v0.1.7 extends the same visual system to the Calendar and Agenda and places the moon phase beside the dates. [The Met on geometric decoration](https://www.metmuseum.org/essays/geometric-patterns-in-islamic-art) · [The Met's sandstone screen](https://www.metmuseum.org/de/learn/educators/curriculum-resources/art-of-the-islamic-world/unit-three/featured-works-of-art/image-15)

The visual system pairs dark ink (`#121c27`), dark slate (`#1b2937`), light stone (`#edf0f1`), and pale paper (`#fafbfb`) with the user's accent. The timetable uses ruled rows and highlights only the current and next prayers. The prayer panel keeps custom gradients, uses system fonts, and reserves space for its local 288 × 432 WebP. It adds no continuous motion. Small layouts stack the sections. Arabic, Persian, and Urdu mirror the reading order.

## Skills used

| Installed skill | Review and application |
| --- | --- |
| `frontend-design` | The Anthropic checkout contained `SKILL.md` and an Apache 2.0 license. It guided the single featured object, the hierarchy, and the reduction in repeated card chrome. [Pinned source](https://github.com/anthropics/skills/tree/e4bb5d960d87126ff3b3a8af1a104b7db67560ba/skills/frontend-design) |
| `performance` | Addy Osmani's independent Web Quality Skills checkout contained Markdown documentation and measurement references. It guided the controlled WebView baseline, the small local image budget, and the distinction between renderer evidence and game FPS. [Pinned source](https://github.com/addyosmani/web-quality-skills/tree/afa8da942115f2961fdbfa80807ea0b232ff6c00/skills/performance) |

Both installations matched the reviewed Git blobs. The selected directories contained no executable payloads. The application gains no third-party runtime dependency or telemetry from these skills.

## Local verification of the earlier build

**Verified.** Three reloads per build after one warmup, on a 1200 × 800 Windows WebView2 with its cache disabled. The disposable profile used Cairo, English, dark theme, and no custom gradient. The readiness metric records when all six prayer rows become available after navigation. Raw JSON and screenshots are under `profiling-output/design-audit/`.

| Today metric | Before | After |
| --- | ---: | ---: |
| Prayer rows ready, median (range) | 64 ms (59–68) | 68 ms (63–76) |
| DOM content loaded, median | 19 ms | 16 ms |
| Active animations after settling | 0 | 0 |
| Illustration payload | 0 B | 24,626 B |

The readiness ranges overlap in this short local sample. The artwork has a small, measured delivery cost. The test establishes neither a game-frame-time change nor a reliable improvement in navigation latency.

**Verified.** Windows reported an active audio session for the baseline process at idle. The new build had none at idle, opened a session for playback, released it on Stop, and opened and released it again when a short WAV ended. The fixture used zero volume and looked up sessions by the test process ID. This checks the output lifecycle. Audible output remains a separate release check. [Windows audio sessions](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nn-audiopolicy-iaudiosessionmanager2)

**Verified.** All 37 Rust tests and 11 Windows smoke checks passed. The desktop verification used a disposable profile and covered native minimize/restore and tray behavior, a due reminder without an extra WebView, compact and dark/light layouts, preferences, and Arabic RTL with Spanish LTR.

## Candidate Windows resource check

A 15-second spot check per state sampled the isolated v0.1.7 release-candidate build and its WebView2 descendants. The sampler excluded unrelated WebView2 processes.

| App state | Mean host CPU | Mean private memory | Mean combined working set |
| --- | ---: | ---: | ---: |
| Open | 0.0135% | 206.60 MiB | 370.58 MiB |
| Minimized | 0.0137% | 169.85 MiB | 377.56 MiB |
| Closed to tray | 0.0000% | 168.84 MiB | 379.29 MiB |

This run produced six samples per state, with five CPU intervals. The raw process-tree samples are under `profiling-output/prerelease-017/rc-native-resources/`. Combined working set can count shared pages more than once. The readings show the cost of this short idle run and do not establish a drop in working set or a change in game performance. Windows hides the WebView2 controller when minimized or in the tray and pauses the Today timer. The locked Wry version does not support its background throttling option on Windows. [Wry 0.54.2 source](https://docs.rs/wry/0.54.2/src/wry/lib.rs.html)

**Verified.** Intel PresentMon 2.6.0 recorded 444 desktop-compositor frames over five seconds. The console executable matched the official checksum and carried a valid Intel signature. The capture covered the desktop compositor only. [Intel PresentMon release](https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.0)

## Findings and remaining checks

| Priority | Evidence | Effect and next verification |
| --- | --- | --- |
| High | Earlier calculator builds could panic for Oslo, Tromsø, and Boston. The candidate uses fallible prayer calculations and a configured twilight fallback. [Prayer calculator](../core/src/prayer.rs) · [Known fixtures](TESTING-AND-PROFILING.md#known-regression-fixtures) | Re-run those dates and normal reference schedules against the exact release candidate before tagging. |
| High | Earlier after-prayer reminders matched a window immediately after prayer. The candidate evaluates the configured delay before matching an alert window. [Scheduler](../src-tauri/src/scheduler.rs) | Verify the exact UTC deadline, delays that cross midnight, and resume behavior on the packaged build. |
| High | The Windows game replay and GPU traces for all three presentation modes remain pending. [Gaming matrix](TESTING-AND-PROFILING.md#gaming-test-matrix) | Compare the same replay in fullscreen, borderless fullscreen, and windowed modes before claiming FPS gains. |
| Medium | Today previously requested a second copy of desktop settings. The scheduler also wrote an unchanged tray tooltip on each pass. [Shared configuration](../src/lib/stores.ts) · [Scheduler](../src-tauri/src/scheduler.rs) | The frontend now shares display settings. The scheduler writes a tooltip only when its label changes. Prayer times are cached by city date and rebuilt when settings change. |
| Medium | Playback previously opened the output device at launch. The Windows fixture confirmed it now opens on demand and closes after stop or completion. A paused sound keeps its output so it can resume. [Audio worker](../src-tauri/src/audio.rs) | Confirm audible output on supported devices. Since v0.1.21 the worker returns preview failures to the caller; in v0.1.22 on-time standalone alerts stay visible for the full Adhan duration with a 60-second fallback. Check a broken recording and confirm that a scheduled alert takes priority. |
