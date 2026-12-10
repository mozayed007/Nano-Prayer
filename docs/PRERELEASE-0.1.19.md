# NanoPrayer v0.1.19 prerelease

For later Windows downloads and fixes, see the [release history](RELEASE-HISTORY.md).

## Draft release notes

Windows x64 prerelease with five-minute prayer repeats, a redesigned standalone alert, and a clearer location control.

### Prayer reminders

- Choose **Remind in 5 min** on the on-time alert and on its repeats. Each click schedules one repeat. The sixth repeat offers **I Prayed** and **Dismiss**.
- The first click replaces the configured After Prayer alert for that occurrence. Future prayers follow the saved settings, and the first Adhan stays on schedule.

### Windows popup

- The standalone alert uses the same layout, colors, and actions as the in-app alert. It stays on top over windowed and borderless apps without activating itself and uses a native window.
- When Windows reports exclusive fullscreen, the app uses a second display if available or sends a Windows notification. Reopening NanoPrayer from the tray restores the active in-app alert.

### Settings

- **Detect my location** has visible button styling, keyboard focus, and a disabled state while detection runs.

### Verification

- The Windows end-to-end test verified the full repeat chain, with the first repeat arriving after 301 seconds and the remaining deadlines advanced in an isolated test profile. It also checked tray recovery, saved settings, location feedback, and popup focus and placement with windowed and monitor-filling test windows.
- The frontend build, TypeScript check, and all 60 Rust tests passed. Real-game frame times and true exclusive fullscreen remain unverified.

### Downloads

- Use the Windows installer or portable executable. This unsigned prerelease uses manual installation. Check the executable hashes against `SHA256SUMS.txt`.
