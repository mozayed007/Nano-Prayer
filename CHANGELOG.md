# Changelog

All notable changes to this project are documented in this file.

## [0.1.20] prerelease

- Previews and scheduled prayer sounds apply the same master and prayer volume. Daytime prayers with a saved reference to the bundled Fajr recording use the standard Adhan.
- Before and After Prayer use their saved switches and delays. Changing the volume or sound keeps an already delivered reminder from replaying at the same deadline.
- Settings saves preserve unrelated preference changes made while the form was open. Qiyam has its own entry in Reminders. [Release notes](docs/PRERELEASE-0.1.20.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.20)

## [0.1.19] prerelease

- Added **Remind in 5 min** to the on-time prayer alert and its repeats. It replaces After Prayer for the current occurrence and allows six repeats.
- Updated the native Windows popup to match the in-app alert and stay on top without taking input focus. The main window restores the current alert when reopened from the tray.
- Gave **Detect my location** visible button styling and keyboard focus. [Release notes](docs/PRERELEASE-0.1.19.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.19)

## [0.1.8] prerelease

- Restored the standalone Windows prayer alert with **I Prayed** and **Dismiss**. It does not take keyboard focus, and a monitor-filling foreground window suppresses it.
- The pop-up uses native Windows controls and closes after one minute. Fullscreen reminders use a Windows notification and retain their configured sound.
- Switched frontend installs, Tauri build hooks, and CI to Bun. [Release notes](docs/PRERELEASE-0.1.8.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.8)

## [0.1.7] prerelease

- Reworked Today, Calendar, and Agenda. Added Qiyam, moon phase, location detection, dual-calendar events, and configurable reading and Suhoor alarms.
- Added searchable language selection, right-to-left layouts for Arabic, Persian, and Urdu, and customizable accent and gradient colors.
- Moved desktop alerts to native Windows notifications, paused the hidden UI clock, and released the audio stream between reminders. [Release notes](docs/PRERELEASE-0.1.7.md#draft-release-notes) · [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.7)

## [0.1.6] prerelease

- Added city time zones with daylight saving rules, location-specific Hijri adjustment, quiet hours, and start-minimized behavior.
- Added adaptive reminder polling and Windows testing and profiling tools.
- The August 14, 2026 asset refresh made Performance the default visual mode and hid the WebView2 compositor when the window closed to the tray. This was a rebuild of the same version. [Public release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.6)

## [0.1.5] - 2026-04-02

### Performance Improvements

- **Major FPS optimization** - Reduced GPU/CPU load when app is minimized to system tray
- **Backdrop blur optimization** - Reduced blur radius from 24px to 10px (60% GPU reduction)
- **Window transparency removed** - Alert windows no longer use expensive GPU compositing
- **Visibility-aware updates** - UI updates pause when window is hidden, resume when visible
- **Qibla animation optimization** - Compass animation pauses when page not visible
- **Date calculation optimization** - Pre-computed date values in schedule page (30+ fewer Date objects per render)
- **Event broadcasting optimization** - Non-critical events skip when window hidden
- **Main window loading optimization** - Window shows only when ready, preventing white flash
- **PrayerAlert component optimization** - Better timer management and cleanup

### Added

- **Electron version** - New alternative build using Electron framework
- **Dual framework support** - Both Tauri and Electron versions available
- **Accessibility improvements** - `prefers-reduced-motion` and `prefers-reduced-transparency` support
- **WebView2 optimization** - Alert windows use opaque backgrounds for better performance

### Updater

- **Professional update system** - Dual-channel update support (stable + pre-release) with intelligent auto-detection
- **In-app updates** - Check, download, and install updates directly within the app
- **Channel selection** - Users can choose between Stable, Pre-release, or Auto mode in Settings
- **Update notifications** - Automatic update checks on startup with system notifications
- **Download progress** - Real-time progress tracking with size and percentage
- **GitHub API fallback** - Works even when Tauri updater endpoint is unavailable
- **Portable vs Installed detection** - Shows appropriate update instructions for each install type

### Fixed

- **Navigation routing bug** - Fixed issue where all tabs showed Praytime content due to incorrect SPA fallback configuration

### Technical

- 100% feature parity between Tauri and Electron versions
- Shared frontend code (Svelte) across both frameworks
- Visibility detection API for background operation
- Improved state management for reactive updates
- Fixed SvelteKit static adapter fallback configuration (changed from `index.html` to `200.html`)

## [0.1.4] - 2026-03-13

### Fixed

- **Popout alert window icon mismatch** - The independent alert window now uses the same native app icon as the main window.
- **Alert recovery after late-open/reload** - The alert popout now hydrates the currently active alert on load, so an in-flight alert is still shown if the window opens after emission.
- **Dismiss/completion state consistency** - Active alert state is now cleared centrally when dismissing alerts or marking a prayer as completed, keeping both alert UIs in sync.
- **Reminder sound settings visibility** - The custom reminder sound file section is now always visible in reminder settings instead of only appearing after specific toggles are enabled.
- **Reminder/adhan settings separation** - Clearing an adhan custom file no longer resets before/after reminder sound options.
- **Edited reminder tests not re-evaluating immediately** - Saving reminder changes now wakes the scheduler right away, so before/after reminder tests near the current countdown are rechecked without waiting for the next minute tick.
- **Statistics period perspective** - Prayer analytics now separate daily, weekly, monthly, yearly, and all-time views instead of labeling lifetime percentages as a daily breakdown.
- **Statistics denominator accuracy** - Completion rates are now measured against prayers that were actually due in the selected period, rather than only against whichever entries happened to be logged.

### Added

- **Dedicated before/after reminder sound support** - Reminder settings now support a separate custom beep/alarm file from the on-time adhan audio.
- **Reminder sound preview** - Settings now let you preview the before/after reminder sound, including the embedded classic alarm fallback.

### Updated

- **Before/after reminder audio behavior** - Before/after alerts now intentionally play a reminder beep/alarm instead of reusing adhan audio logic.
- **Alert route/layout handling** - Shared layout logic now treats all `/alert` routes consistently, improving the standalone alert window flow.
- **Settings reminders layout** - The reminders tab now uses a wider, more responsive desktop layout instead of compressing controls into narrow horizontal rows.
- **Analytics dashboard** - The stats page now includes selectable period cards, trend timelines, and per-prayer breakdowns for the chosen period.

---

## [0.1.3] - 2026-03-10

### Fixed

- **Alert dismiss reliability** — Dismiss now consistently closes the external alert popout and guards against duplicate dismiss actions.
- **Alert window controls** — Added an explicit `✕` close control on active alert popouts for faster dismissal.
- **Unhandled promise noise in alert flow** — Hardened alert listener/hide paths to avoid unhandled rejection cascades during dismiss cycles.
- **Adhan not stopping on prayer completion** — Marking **I Prayed** now stops active audio immediately before emitting UI updates.
- **Reminder retrigger after edits** — Scheduler now resets same-prayer on-time fired state when reminder configuration changes, so edited reminders can trigger again.
- **Before/after sound behavior** — Before/after reminder audio now only plays when a custom sound is configured, preventing unintended default adhan playback.

### Updated

- **Fullscreen/focus behavior** — Alert popout is shown without stealing focus, improving non-intrusive behavior while users remain in their current app.
- **Reminder customization UX** — Settings now disable before/after sound toggles unless a custom audio file is selected, and automatically clear those toggles when custom audio is removed.
- **Sunrise reminder availability** — Sunrise reminder defaults are restored for new configs and backfilled for existing configs missing that prayer key.

---

## [0.1.2] - 2026-02-28

### Fixed

- **Infinite reminder loop** — Completely rewrote the scheduler state machine. Now uses `HashSet`-based phase tracking (`fired_reminders`, `fired_prayers`) instead of a single `last_reminder` slot. State resets at midnight so next-day reminders always work correctly.
- **Autostart not working (portable & installed)** — On every app launch, the current exe path is now re-registered with the Windows Registry via `tauri-plugin-autostart`. Moving the portable `.exe` to a new folder no longer leaves a broken/stale registry entry.
- **Alert window ACL error** — Fixed `Command plugin:event|listen not allowed by ACL` by correctly applying `core:event:allow-listen` and `core:event:allow-unlisten` permissions in `capabilities/default.json` for both `main` and `alert` Windows.

### Added

- GitHub Actions CI/CD release workflow (`.github/workflows/release.yml`) — automatically builds Windows NSIS installer + portable `.exe` and publishes them as a pre-release when a `v*` tag is pushed.
- `@tauri-apps/plugin-autostart` frontend integration — the "Start on System Startup" toggle in Settings now directly calls `enable()`/`disable()` on the OS.
- Unified alert lifecycle across both UIs — alert window and in-app toast now share the same dismiss event flow (`dismiss_alert`), so one dismiss stops audio and clears both.
- Prayer completion logging from alerts — both UIs now include an **I Prayed** action that records completion to persistent prayer logs and feeds Statistics.

### Updated

- Reminder edit behavior for same prayer/day — changing before/after reminder settings now resets that prayer’s fired before/after state so new edited reminder timing can trigger correctly.
- On-time alert behavior for focused/fullscreen apps — alert window shows without forcing focus, reducing app-switch interruptions while still surfacing reminders.
- Statistics backend wiring — implemented `get_statistics` and persistent prayer log load/save, so the Statistics page now reflects real tracked data.
- Reminder controls for before/after windows — added dedicated toggles (`before_enabled`, `after_enabled`) and enforced zero-minute behavior as disabled for before/after reminders.
- System tray next-prayer tooltip formatting — now displays clear `Xh Ym till Prayer` text instead of only raw total minutes.
- WebView2 idle memory optimization — alert window is no longer created at startup and is now lazily created only when an alert is fired.

---

## [0.1.1] - 2026-02-23

### Fixed

- ACL Error with Alerts: Resolved the `Command plugin:event|listen not allowed by ACL` error that occurred in the external alert/notification window.
- Event Listener Reliability: Added a retry mechanism and explicit webview-scoped permissions to ensure stable event listening in secondary windows.

### Features

- UI layout scaling fixes.
- Custom Prayer Alert window.
- Minimize-to-tray functionality.

---

## [0.1.0] - 2026-02-20

### Added

- Initial public desktop release built with Tauri + Rust + Svelte.
- Main application sections: Praytime, Schedule, Stats, Settings, and Qibla.
- Per-prayer reminders with configurable notification and sound behavior.
- Audio controls in Settings for Adhan preview, pause/resume, and stop.
- "Close/minimize to system tray" behavior option in Settings.

### Changed

- Refined desktop responsiveness and dynamic layout behavior for wide and narrow windows.
- Improved prayer-time card scaling so content remains readable at different sizes.

### Fixed

- Daily Times overflow/scroll behavior in narrower desktop widths.
- Oversized active item rendering and row clipping issues in Daily Times.
- Missing/non-working Adhan preview controls in reminder settings.

### Docs

- Expanded roadmap with MVP (next 30 days), quarterly goals, and long-term vision.
