# NanoPrayer v0.1.8 prerelease

For later Windows downloads and fixes, see the [release history](RELEASE-HISTORY.md).

This Windows x64 patch restores the standalone prayer alert and updates the build tooling. [GitHub release](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.8)

## Draft release notes

### Standalone prayer alert

- The small prayer pop-up is back, with **I Prayed** and **Dismiss**. It works while NanoPrayer is minimized or in the tray.
- The pop-up uses native Windows controls. It opens without taking keyboard focus and does not create another WebView. It closes after one minute. The in-app alert remains available if you miss it.
- When Windows reports exclusive Direct3D fullscreen or the foreground window fills a monitor, NanoPrayer hands the notification to Windows. The configured prayer sound still follows your reminder settings.

### Build tooling

- Bun now handles frontend dependency installation and the Tauri build hooks. CI installs dependencies from the frozen Bun lockfile.

### Validation

- Windows tests used an isolated profile to verify focus in a normal window, suppression with a monitor-filling borderless window, both pop-up buttons, and the expiry handler.
- In-game FPS and exclusive fullscreen behavior still need testing in real games. The binaries are unsigned, and a v0.1.7 installer upgrade has not been tested.

### Windows x64 downloads

Quit the old instance from the tray before running the setup file or replacing the portable executable. Use `SHA256SUMS.txt` to verify either download. Source archives are available in ZIP and TAR.GZ formats.

[Previous patch notes](https://github.com/mozayed007/Nano-Prayer/blob/v0.1.8/docs/RELEASE-HISTORY.md)
