# NanoPrayer

![NanoPrayReminder Banner](static/banner.png)
> **Credits:** Banner and App Icon Design by [AhmedV19](https://x.com/A7medV19)

[![GitHub release (latest)](https://img.shields.io/github/v/release/mozayed007/Nano-Prayer?include_prereleases&label=Latest&color=blue)](https://github.com/mozayed007/Nano-Prayer/releases)
[![GitHub downloads](https://img.shields.io/github/downloads/mozayed007/Nano-Prayer/total?label=Downloads&color=brightgreen)](https://github.com/mozayed007/Nano-Prayer/releases)
[![GitHub stars](https://img.shields.io/github/stars/mozayed007/Nano-Prayer?style=flat&color=yellow)](https://github.com/mozayed007/Nano-Prayer/stargazers)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows-blue.svg)](https://www.microsoft.com/windows)
[![Built with Tauri](https://img.shields.io/badge/Built%20with-Tauri%20v2-purple.svg)](https://tauri.app)
[![Built with Rust](https://img.shields.io/badge/Backend-Rust-orange.svg)](https://www.rust-lang.org)
[![Native Blood Edition](https://img.shields.io/badge/Native%20Edition-Blood%200.0.19-indigo.svg)](blood/README.md)
[![Status: Pre-release](https://img.shields.io/badge/Status-Pre--release-orange.svg)](https://github.com/mozayed007/Nano-Prayer/releases)

NanoPrayer shows local prayer times, the next prayer countdown, and a dual Hijri and Gregorian calendar on Windows. Reminders keep running when the window is in the tray.

[Download v0.1.22 for Windows](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.22) · [What's new in v0.1.22](docs/PRERELEASE-0.1.22.md) · [Release history](docs/RELEASE-HISTORY.md)

## Two Windows Editions: Rust/Tauri & Native Blood

Starting in **v0.1.22**, NanoPrayer ships in two independent Windows x64 editions: the flagship **Rust/Tauri Edition** and the **Native Blood Edition** (pure [Blood](https://blood-lang.org/) 0.0.19 on Direct3D 12).

![NanoPrayer Native Blood Edition Today view in dark mode](docs/images/blood-today-dark.png)

| Aspect | Rust/Tauri Edition | Native Blood Edition |
| --- | --- | --- |
| Stack | Rust workspace + Tauri 2 + Svelte 5 + WebView2 | Pure Blood 0.0.19 + first-party Direct3D 12 UI + small Win32 C shim |
| Binary / runtime footprint | Setup installer or single portable exe (uses Windows WebView2) | Per-user NSIS installer or all-in-one standalone portable exe (embedded assets, no JS/WebView2) |
| Settings path | `%APPDATA%\nano-pray-reminder\config\config.toml` | `%APPDATA%\NanoPrayer\settings.conf` |
| Automation | Includes JSON CLI (`nano-pray-cli`) and MCP server (`nano-pray-mcp`) | Pure native desktop app (no CLI/MCP) |
| Notable differences | Windows Geolocation API, Windows toast notifications, full RTL layout mirroring | IP geolocation (`ipwho.is`), native tray balloons, RTL Arabic text shaping in LTR shell |

See [`blood/README.md`](blood/README.md) for Native Blood Edition architecture, verification details, and build instructions.

## Explore the sky

The sky on **Today** changes with the sun and moon at your selected location. The illustration updates each minute while visible. A crescent can appear in daylight, and the moon can be below the horizon at night.

![Today in Cairo with the sunset preview open beside the live prayer timetable](docs/images/sky-preview.png)

1. Choose **Today → Explore sky**. Drag the slider or use the arrow keys to move one minute at a time.
2. Jump to **Dawn**, **Sunrise**, **Solar noon**, **Sunset**, **Dusk**, or **Night**. Only events that occur on that local date appear.
3. Choose **Back to live** or press **Esc** to return to the countdown.

The preview changes only the illustrated sky and its clock. The timetable and alarms stay on live time. Solar events can differ from your prayer times because the prayer calculation method and manual adjustments apply to the timetable.

[See Cairo from dawn to night](docs/images/cairo-sky.png) · [Arabic preview](docs/images/sky-preview-ar.png) · [How the sky works](docs/DESIGN-AND-PERFORMANCE.md#live-sky-and-preview)

---

## Features

- **Today** shows the next prayer, daily timetable, Hijri date, estimated moon phase, and the Qiyam window. Qiyam defaults to the last third of the night and ends at Fajr. Adjust its start in Settings → Calculation. Its reminders start disabled.
- **Calendar** shows Gregorian and Hijri dates on one month grid, with Islamic observances, Agenda markers, and prayer times for the selected day. Adjust the calculated Hijri date for local moon sighting when needed.
- **Agenda** supports events and recurring alarms anchored to either calendar. Use the Suhoor preset for a reminder before Fajr or the daily reading preset for a Quran reading routine (wird). Choose silent, bundled, or custom WAV/MP3 audio.
- **Location** supports city search and a one-click Windows location lookup. The active location's timezone applies daylight saving automatically. Calculation method, Asr madhab, and manual offsets are configurable.
- **Appearance** includes light, dark, and system themes, accent presets, a custom accent, and an optional two-color gradient. The searchable language picker offers 30 choices. Arabic, Persian, and Urdu mirror the layout. Some detailed screens and native notifications remain in English.
- **Reminders** continue when NanoPrayer is minimized or in the tray. Windows prayer reminders open a small native pop-up on the primary display without taking focus, even when the main window is focused. On-time alerts stay visible for the full Adhan playback duration (with a 60-second fallback if playback fails) and re-assert `HWND_TOPMOST` without stealing focus. About links to available releases. Prayer completion history appears in Statistics.
- **Prayer audio** uses master volume multiplied by prayer volume for previews and scheduled playback. At 50% master and 40% prayer volume, playback uses 20%. Fajr has its own bundled Adhan. Before and After Prayer use the reminder alarm.
- **Before and After Prayer** have separate switches, offsets, and sound options. Set the offset in minutes and choose **Save**. **Remind in 5 min** on an on-time alert replaces After Prayer for that occurrence only.
- **Automation** uses the JSON CLI and MCP server. See the [AX guide](docs/AX.md) for the supported tools.

### Edit a reminder

Select a prayer in the **Today** timetable to open its reminder settings. Adjust the sound, volume, and before or after offsets, then choose **Save**. **Playback level** shows the combined volume. A scheduled alert takes priority over a sound preview, and stopping the preview leaves the alert playing.

---

## 💻 Tech Stack

| Technology                                    | Purpose                                |
| --------------------------------------------- | -------------------------------------- |
| Rust workspace (`core` + `src-tauri` + AX binaries) | Backend logic, native shell, CLI, and MCP |
| Tauri 2                                       | Desktop application framework          |
| Svelte 5 + SvelteKit + Vite                   | Frontend UI                            |
| Bun | Frontend tools and desktop build hooks |
| [SunCalc](https://github.com/mourner/suncalc) | Offline sun and moon calculations for the illustration ([license](static/suncalc-license.txt)) |

---

## 📁 Project Structure

```text
NanoPrayer/
├── blood/                 # Native Blood 0.0.19 Windows D3D12 edition
├── core/                  # Rust domain logic (prayer, config, qibla, stats)
├── cli/                   # JSON CLI for agents and automation
├── mcp/                   # MCP server for agent hosts
├── agents/                # Agent skills and profiles
├── docs/                  # Release history, QA, and integration guides
├── src-tauri/             # Tauri backend (commands, scheduler, tray, audio)
├── src/                   # SvelteKit frontend routes + components
├── static/                # Web assets and third-party notices
├── tests/                 # Sky and local date regression tests
├── scripts/               # Build and environment scripts
├── .github/workflows/     # CI/CD release pipeline
├── CHANGELOG.md           # Release notes by version
└── README.md
```

---

## 🚀 Installation

### Windows x64 downloads

From [GitHub Releases](https://github.com/mozayed007/Nano-Prayer/releases), choose your edition:

- **Rust/Tauri Edition**: download `NanoPrayReminder_v0.1.22_setup.exe` for a per-user installation or `NanoPrayReminder_v0.1.22_portable.exe` to run directly. Both share `%APPDATA%\nano-pray-reminder\config\config.toml`.
- **Native Blood Edition**: download `NanoPrayer_v0.1.22_blood_setup.exe` for a per-user installation or `NanoPrayer_v0.1.22_blood_portable.exe` to run directly (all icons, banner, and Adhan/alarm audio are embedded in the exe; images decode in memory via WIC and bundled audio extracts once on demand to `%LOCALAPPDATA%\NanoPrayer\assets\`). Stores settings independently at `%APPDATA%\NanoPrayer\settings.conf`.

Quit any running NanoPrayer instance from the tray before switching builds.

For an unsigned prerelease, download `SHA256SUMS.txt` from the same release. In the download folder, run this PowerShell command and enter the downloaded filename. Compare the result with the matching entry before launching the app.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Downloaded executable")
```

### Building the Native Blood Edition

Requires the local Blood 0.0.19 toolchain (`blood.exe` and `std-store`) and NSIS 3 (`makensis.exe`) for the installer:

```powershell
# Build standalone release executable with embedded PE resources under blood/dist/
pwsh -NoProfile -File .\blood\scripts\build.ps1

# Test, check, build, and package NanoPrayer_v0.1.22_blood_portable.exe + NanoPrayer_v0.1.22_blood_setup.exe
pwsh -NoProfile -File .\blood\scripts\package-release.ps1 -Version 0.1.22
```

### Building from source

- **Rust MSVC toolchain** with `cargo` in `PATH`
- **Bun** for the desktop build hooks
- **Windows WebView2 runtime** (for Tauri on Windows)

### Development

```bash
# Install JS dependencies
bun install --frozen-lockfile

# Run desktop app in dev mode
bun run tauri:dev
```

Tauri’s development and build hooks use Bun.

### Build

```bash
# Production frontend, TypeScript, sky tests and Rust workspace tests
bun run check:all

# Windows x64 prerelease without updater signatures
bun run tauri:build --ci --no-sign -- --locked
```

Installers are generated under:

- `target/release/bundle/nsis/`

Portable executable:

- `target/release/nano-pray-reminder.exe`

### Build Size Management

Release/debug artifacts can grow quickly. Use:

```bash
# Prune release + debug heavy build artifacts
bun run prune:target

# Or build and prune in one command
bun run tauri:build:compact

```

Manual options:

```powershell
# Keep debug artifacts, prune release only
pwsh -NoProfile -File ./scripts/prune-target.ps1 -KeepDebug

# Preview cleanup without deleting files
pwsh -NoProfile -File ./scripts/prune-target.ps1 -DryRun
```

### Agent Experience (AX)

NanoPrayer can be used by agents without driving the desktop UI.

```bash
# JSON CLI
cargo run -p nano-pray-cli -- next
cargo run -p nano-pray-cli -- times --lat 30.0444 --lng 31.2357

# MCP server
cargo run -p nano-pray-mcp
```

See [`docs/AX.md`](docs/AX.md) and the profiles in [`agents/`](agents/).

### Complete Clean Build

If your `target` directory has accumulated gigabytes of old compilation artifacts (or you are running into bizarre build errors), you can perform a complete clean build. This will delete all compiled Rust binaries and cached dependencies.

```bash
# 1. Stop any running dev servers (Ctrl+C)
# 2. Clear the entire target directory
cargo clean
# 3. Rebuild from scratch
bun run tauri:dev
```

> **Note:** The first build after a `cargo clean` will take significantly longer because it has to fetch and compile all ~600 Rust dependencies from scratch.

---

## 📖 Documentation

- 📋 Historical changelog: [`CHANGELOG.md`](CHANGELOG.md)
- ⚙️ Desktop app config: [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json)
- 🚀 Release automation: [`.github/workflows/release.yml`](.github/workflows/release.yml)
- Windows UI, package, and gaming checks: [Testing and profiling](docs/TESTING-AND-PROFILING.md)
- Visual design and measured WebView results: [Design and performance review](docs/DESIGN-AND-PERFORMANCE.md)
- [v0.1.22 prerelease notes and verification](docs/PRERELEASE-0.1.22.md)
- [v0.1.21 prerelease notes and verification](docs/PRERELEASE-0.1.21.md)
- [v0.1.20 reminder and playback fixes](docs/PRERELEASE-0.1.20.md)
- Patch notes for previous releases: [Release history](docs/RELEASE-HISTORY.md)
- Timing, calendar, and desktop follow-up: [Rust desktop plan](docs/RUST-DESKTOP-PLAN.md)

---

## 🗺️ Product Roadmap

This roadmap is a planning guide and can evolve based on user feedback and release priorities.

### MVP Next 30 Days

- Improve core UI/UX polish across all desktop pages (layout consistency, spacing, navigation flow, accessibility)
- Finalize responsive behavior for compact windows and split-screen usage
- Add first expanded theme pack (beyond light/dark/system) with safer contrast defaults
- Add initial font customization options (readability-first + modern display option)
- Add desktop taskbar widget / mini next-prayer countdown surface
- Harden reminders and background behavior (tray/minimize lifecycle, notification reliability)
- Prepare release-quality installer cadence and regression checklist

### Quarterly Goals (Next 3 Months)

- Deliver full personalization suite: theme presets, custom accents, font families, and density modes
- Expand desktop shell features: richer tray quick actions, quick mute/snooze, and one-click prayer shortcuts
- Improve analytics and daily workflow UX (faster log interactions, clearer progress views)
- Build automated UI regression + backend integration test coverage for critical flows
- Define and ship mobile architecture baseline (shared models, API boundaries, state sync strategy)

### Long-Term Vision (6-18 Months)

- Launch mobile companion apps (Android/iOS) with shared reminder and schedule experience
- Add optional cross-device sync for settings, locations, and user preferences
- Ship IoT support path (smart displays/speakers/home automation endpoints)
- Provide local network integrations (webhooks/lightweight local API) for smart-home routines
- Evolve NanoPrayer into a multi-surface prayer platform (desktop, mobile, and ambient devices)

### Ongoing Engineering Track

- Continue binary size and startup-time optimization
- Strengthen updater/release channels and rollback safety
- Maintain quality bar with accessibility and performance audits on each release cycle

---

## 🤝 Contributing

We welcome contributions from the community! Here's how you can help:

### How to Contribute

1. **Fork** the repository
2. **Create a feature branch**: `git checkout -b feature/amazing-feature`
3. **Make your changes** and commit them: `git commit -m 'Add amazing feature'`
4. **Push to the branch**: `git push origin feature/amazing-feature`
5. **Open a Pull Request**

### Guidelines

- 📝 Follow the existing code style and conventions
- ✅ Test your changes thoroughly before submitting
- 📖 Update documentation if adding new features
- 🔍 Keep PRs focused and reasonably sized

### Code of Conduct

Be respectful and inclusive. We expect all contributors to:

- Use welcoming and inclusive language
- Be respectful of differing viewpoints and experiences
- Accept constructive criticism gracefully
- Focus on what is best for the community
- Show empathy towards other community members

### Reporting Issues

Found a bug or have a feature request? Please open an issue with:

- A clear, descriptive title
- Steps to reproduce (for bugs)
- Expected vs. actual behavior
- Your environment (OS, app version, etc.)

---

## 📄 License

This project is licensed under the **MIT License**.

---

<p align="center">
  Made with ❤️ for the Muslim community
</p>
