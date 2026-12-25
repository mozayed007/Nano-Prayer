# NanoPrayer Rust desktop plan

Use the Rust scheduler as the source for prayer times, Qiyam, custom alarms, and alert delivery. The [release history](RELEASE-HISTORY.md) links the versioned package notes. The [Windows testing guide](TESTING-AND-PROFILING.md) defines the required game captures.

## Windows background behavior

The main renderer pauses Today updates when hidden, minimizes compositor work through WebView2 visibility controls, and refreshes on restore. The scheduler runs independently of the renderer. The scheduler sends prayer reminders to the existing UI and can display a native popup on the primary display without creating a second WebView or stealing focus. In v0.1.22, on-time standalone alerts stay visible for the full Adhan playback duration (with a 60-second fallback if playback fails) and re-assert `HWND_TOPMOST` without taking focus, even when the main window is focused. The audio worker opens an output stream when playback starts and releases it after Stop or completion. [Window lifecycle](../src-tauri/src/gpu_idle.rs) · [Native scheduler](../src-tauri/src/scheduler.rs) · [Audio worker](../src-tauri/src/audio.rs)

**Verified on an earlier build.** The WebView and audio comparison measured local UI readiness and output stream lifetime. The end-to-end source smoke exercised minimize, restore, tray, and alert delivery without a second WebView. [Design and performance review](DESIGN-AND-PERFORMANCE.md)

**Not run here.** The exact candidate needs a process-tree soak and game frame-time captures with NanoPrayer exited, visible, minimized, and in the tray. Report exclusive fullscreen, borderless fullscreen, and regular windowed separately. If the hidden renderer still costs sustained GPU or memory, trace it before choosing between further suspension and creating the WebView only when opened.

## Today, alerts, and Native Blood Edition in v0.1.22

- The [live sky and preview](DESIGN-AND-PERFORMANCE.md#live-sky-and-preview) use the selected coordinates and local date. The preview clock stays in the frontend. Rust supplies the timetable, current and next row eligibility, and remaining seconds. Today rounds the countdown up to minutes and shows a sub-minute label in the last minute.
- [Today](../src/routes/+page.svelte) links a timetable row to `/settings/?prayer=<key>`. The [reminder editor](../src/routes/settings/+page.svelte) shows one prayer at a time and the product of the global and prayer volumes.
- The [audio worker](../src-tauri/src/audio.rs) distinguishes previews from scheduled playback. A scheduled alert can replace a preview. Preview controls cannot pause, replace, or stop an active alert. Preview callers can wait for completion and receive decoder errors.
- On-time standalone prayer alerts remain visible for the full Adhan duration (60-second fallback on playback failure) and re-assert `HWND_TOPMOST` on the primary display without stealing focus.
- Alongside the Rust/Tauri app, v0.1.22 introduces the standalone **Native Blood Edition** (`blood/`), built in Blood 0.0.19 on Direct3D 12 with embedded PE assets and independent persistence (`%APPDATA%\NanoPrayer\settings.conf`). See [`blood/README.md`](../blood/README.md) and [v0.1.22 prerelease notes](PRERELEASE-0.1.22.md).

## Prayer schedule, location, and Qiyam

- Read civil dates and local time from the active location's IANA timezone. Use UTC for countdowns and delivery. Settings → Location can select a saved city or, with consent, use Windows geolocation. Settings → Calculation applies manual minute offsets and the chosen calculation method and Asr madhab. [Timezone helpers](../core/src/time_zone.rs) · [Windows location code](../src-tauri/src/native_location.rs) · [Windows location permission](https://learn.microsoft.com/en-us/uwp/api/windows.devices.geolocation.geolocator.requestaccessasync)
- Use the actual next day's Fajr for the overnight countdown and Qiyam end. Compute the default Qiyam start using the last third of the interval from sunset to Fajr. The user can adjust the start. Enable Qiyam notifications explicitly. [Prayer calculator](../core/src/prayer.rs) · [Sahih al-Bukhari 1145](https://sunnah.com/bukhari:1145) · [Sahih Muslim 749b](https://sunnah.com/muslim:749b)
- Return an unavailable result when the prayer engine cannot calculate a schedule at the requested location and date. The original failures included Oslo on June 1, 2026, Tromsø on June 21, and Boston on September 28 with Egyptian or Kuwait settings. Test ordinary reference schedules and all prior failure cases on the exact build. [Regression fixtures](TESTING-AND-PROFILING.md#known-regression-fixtures)
- Keep the established CLI and MCP response shapes for Qibla direction and prayer automation. [AX interfaces](AX.md)

Before and After Prayer have independent saved offsets. The scheduler tracks delivered deadlines. Previews and scheduled prayer sounds apply master volume to the selected prayer volume. [Reminder verification](TESTING-AND-PROFILING.md#desktop-end-to-end)

## Calendar and Agenda

- Render the Gregorian month as a grid with a Hijri date on each day, using the same local Hijri adjustment as Today and Agenda. Load monthly labels and markers in one native request and calculate prayer details only for the active day. Keep the month grid available when prayer times for an individual date are unavailable. [Calendar backend](../src-tauri/src/calendar.rs) · [Calendar page](../src/routes/schedule/+page.svelte)
- Store Agenda events and alarms separately from settings. The Windows Agenda file is `%APPDATA%\com.nanopray.reminder\agenda.json`. A save replaces the previous file after the temporary file is written. Recent alarm occurrences are recorded before dispatch to prevent duplicates across restart. The bounded two-minute catch-up prevents old alarms from playing in a backlog after resume. [Agenda persistence and scheduler](../src-tauri/src/agenda.rs)
- Resolve a repeated local time to the first occurrence. Shift a skipped local time to the first valid minute that day. Suhoor uses the adjusted Fajr instant for the selected prayer date. Global mute and quiet hours apply to Agenda alarms.
- **Verified on Windows.** Four focused Agenda tests cover typed dates, recurrence, DST gaps and repeats, the adjusted Fajr offset, and durable deduplication. Installed UI, native toast and sound, and simultaneous running instances need separate checks.

## Follow-up work

- Add focused locale review for advanced Settings, Calendar, Agenda, and native notification messages. Verify long labels, keyboard focus, and RTL layouts at the minimum window size and increased text scale.
- Add versioned Agenda export and import if users need transfer between PCs. Retain local sound file references and provide a picker to replace missing files.
- Record candidate-scoped Windows source and packaging tests. Resolve simultaneous-instance behavior before claiming cross-process Agenda deduplication.
