# NanoPrayer v0.1.22 prerelease

[Published December 25, 2026](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.22) · [Windows build](https://github.com/mozayed007/Nano-Prayer/actions/runs/51811495811) · [Checksums](https://github.com/mozayed007/Nano-Prayer/releases/download/v0.1.22/SHA256SUMS.txt)

## Draft release notes

NanoPrayer v0.1.22 introduces the **Native Blood Edition for Windows x64** alongside the Rust/Tauri desktop app, plus standalone alert reliability improvements for the Rust/Tauri edition.

### New: Native Blood Edition for Windows x64

NanoPrayer is now also available as a standalone native Windows app written end to end in [Blood](https://blood-lang.org/) 0.0.19 on Direct3D 12, with no JavaScript, no WebView2, and no third-party runtime dependencies. Icons, banner art, and bundled Adhan/alarm audio are embedded directly in the executable's Windows PE resources (zero external `assets/` folder): images decode in memory via WIC, and bundled audio extracts once on demand to `%LOCALAPPDATA%\NanoPrayer\assets\`.

- **Full v0.1.22 feature and UI parity**: Today dashboard with full-bleed bottom-anchored illustrated sky and custom sky-gradient timeline slider, Calendar with Gregorian/Hijri month grid and observances, Agenda with recurring events/alarms and presets, Statistics with period breakdowns and streaks, Reminders with per-prayer audio and quiet hours, About with GitHub update checks, and 30-language localization.
- **Unified Settings shell**: single-container left-rail navigation with a persistent `Auto-saved` status pill and explicit `Save` header across all 6 tabs.
- **Native craft**: connected right-to-left Arabic Hijri text shaping, vector moon-phase and Qiyam crescent icons, luminance-safe Light/Dark/System palettes, and native Windows tray, MCI audio, and autostart integration.
- **Verified**: backed by 100 native Blood unit tests and packaged as both a per-user NSIS installer (`NanoPrayer_v0.1.22_blood_setup.exe`) and an all-in-one standalone portable executable (`NanoPrayer_v0.1.22_blood_portable.exe`).

### Rust/Tauri Edition updates in v0.1.22

- On-time standalone prayer alerts now stay visible for the full Adhan playback duration (with a 60-second fallback if playback fails).
- Standalone alerts re-assert `HWND_TOPMOST` without stealing keyboard focus and show reliably on the primary display even when the main window is focused.

### Downloads

All Windows x64 builds in this prerelease are unsigned. Compare the SHA-256 of your download with the matching entry in `SHA256SUMS.txt` before launching, and quit NanoPrayer from the tray before switching builds.

| Asset | Edition | Format |
| --- | --- | --- |
| `NanoPrayReminder_v0.1.22_setup.exe` | Rust/Tauri | Per-user NSIS installer |
| `NanoPrayReminder_v0.1.22_portable.exe` | Rust/Tauri | Standalone portable executable |
| `NanoPrayer_v0.1.22_blood_setup.exe` | Native Blood | Per-user NSIS installer |
| `NanoPrayer_v0.1.22_blood_portable.exe` | Native Blood | All-in-one standalone portable executable (embedded assets) |
| `SHA256SUMS.txt` | Both | SHA-256 verification checksums |

The two editions store settings independently and can be tested side by side without overwriting each other:
- **Rust/Tauri Edition**: `%APPDATA%\nano-pray-reminder\config\config.toml`
- **Native Blood Edition**: `%APPDATA%\NanoPrayer\settings.conf`

## Release checklist

The [tag workflow](../.github/workflows/release.yml) copies only the **Draft release notes** section into the GitHub draft. Keep the verification record below this heading.

### Local verification

- **Verified:** `bun run check:all` passed end to end: production frontend build (`svelte-kit sync && vite build`), TypeScript check (`tsc --noEmit`, 0 errors), 7/7 sky tests (`bun test tests/sky.test.mjs`), and 73/73 Rust workspace tests (`cargo test --workspace --locked`, 0 failed: 48 `nano_pray_core` + 25 `nano_pray_reminder`), plus `cargo check --workspace --locked` (exit 0).
- **Verified:** Local unsigned Windows x64 Rust/Tauri release artifacts staged in `release-assets/v0.1.22/` and recorded in `SHA256SUMS.txt`:
  - `NanoPrayReminder_v0.1.22_setup.exe`: PE `ProductName=NanoPrayReminder`, `ProductVersion=0.1.22`, `FileVersion=0.1.22`, `26,864,856` bytes, SHA-256 `7258FAA8BE9EE714BB921578607C85397FA7F006012A2D7C5D1EAD42E4C83D08`.
  - `NanoPrayReminder_v0.1.22_portable.exe`: PE `ProductName=NanoPrayReminder`, `ProductVersion=0.1.22`, `FileVersion=0.1.22`, `21,316,608` bytes, SHA-256 `2ADC7FA61CA3838AAF5C41FF94C5735687ADFEFC58E83412FD06A2803A68C5DF`.
- **Verified:** Native Blood 0.0.19 suite passed 100/100 unit tests (`blood test`), `blood check app/main.blood --all-errors` (`ok: check`), and `blood/scripts/package-release.ps1 -Version 0.1.22` (exit 0; `blood/dist/assets` absent; 5/5 embedded `RT_RCDATA` resources `101..105` matched exact `blood/assets/*` byte lengths). Local unsigned Windows x64 Native Blood release artifacts staged in `release-assets/v0.1.22/` and recorded in `SHA256SUMS.txt`:
  - `NanoPrayer_v0.1.22_blood_setup.exe`: PE `ProductName=NanoPrayer`, `ProductVersion=0.1.22`, `FileVersion=0.1.22`, `Subsystem=2`, `12,980,004` bytes, SHA-256 `23E073E97AD6C73D8FDCCB84ABC3AED625E460F182C6F3BBF911B8A5F3A372B1`.
  - `NanoPrayer_v0.1.22_blood_portable.exe`: PE32+ x64 (`Machine=0x8664`, `Magic=0x020B`), `ProductName=NanoPrayer`, `ProductVersion=0.1.22`, `FileVersion=0.1.22`, `Subsystem=2` (Windows GUI), `5/5 RT_RCDATA` matched, `14,704,128` bytes, SHA-256 `01019FBD07667B44B87F72A79BAD658C2F1DD766BA9F51A5440179012DC0DBE6`.
- **Verified:** Solo standalone `NanoPrayer_v0.1.22_blood_portable.exe` E2E run in an isolated empty directory (zero external `assets/` folder, isolated `APPDATA` and `LOCALAPPDATA`) passed across Today Dark, Today Light, Today Sky Preview (`1200x830`), and `980x660` minimum window size with zero clipping; embedded icons and About banner decoded purely in memory via WIC (`0` `.png` temp files written to `LOCALAPPDATA`); previewing Fajr on-time Adhan materialized `%LOCALAPPDATA%\NanoPrayer\assets\adhan_fajr.mp3` (`6,231,243` bytes, SHA-256 `E8186F85DDEA508B60ADBA922E87FB999136DB7687474B48CADA38D4D8F598AD`, exact match to `blood/assets/adhan_fajr.mp3`) with active MCI playback and clean stop.
- **Verified:** NSIS setup wizard smoke check (`NanoPrayer_v0.1.22_blood_setup.exe`) rendered `NanoPrayer (Native Blood Edition) 0.1.22 Setup` with the embedded NanoPrayer icon and exited cleanly via `Cancel -> Yes` with zero Start Menu or registry modifications.
- **Not run:** Installation on a clean Windows account, upgrade from v0.1.21, physical speaker playback checks, four-hour resource soak, and game frame-time captures on this package.

### GitHub package verification

**Verified:** The [release workflow](https://github.com/mozayed007/Nano-Prayer/actions/runs/51811495811) built commit `7f329227324031883ec1401a7981256324395a33`. All seven published release assets matched GitHub's SHA-256 digests, and all four Windows x64 executable hashes matched the public [`SHA256SUMS.txt`](https://github.com/mozayed007/Nano-Prayer/releases/download/v0.1.22/SHA256SUMS.txt) (`8E760899CFFA249D60C2B24B23A2ADA938F6E94E2D5CDF6F19701A4CAB87668C`):
- `NanoPrayReminder_v0.1.22_setup.exe`: `26,856,962` bytes, PE `0.1.22`, SHA-256 `241AA0214B41A43D5F571AA3E1DF165FA0D610C711AC22E769160BB538DF3B49`.
- `NanoPrayReminder_v0.1.22_portable.exe`: `21,217,792` bytes, PE `0.1.22`, SHA-256 `63501BA5003B91D94D1A963B257F74DEDCC9F52318431753B203E7D63BB639B7`.
- `NanoPrayer_v0.1.22_blood_setup.exe`: `12,980,004` bytes, PE `0.1.22`, SHA-256 `23E073E97AD6C73D8FDCCB84ABC3AED625E460F182C6F3BBF911B8A5F3A372B1`.
- `NanoPrayer_v0.1.22_blood_portable.exe`: `14,704,128` bytes, PE `0.1.22`, SHA-256 `01019FBD07667B44B87F72A79BAD658C2F1DD766BA9F51A5440179012DC0DBE6`.
- `Source-code-v0.1.22.zip` (`28,634,666` bytes, SHA-256 `F0B257BD74D440E3BCB6D07BB955E017D95ABE2767A4AB59FCBCA727D71C543E`) and `Source-code-v0.1.22.tar.gz` (`28,556,299` bytes, SHA-256 `67390E600964E7C3513F418157E3F5C9F2326A832FF2AC9711314DB78F12DD63`) each contained all `244` tracked files from the tagged commit.

### Publication procedure

1. Review the candidate diff and confirm version `0.1.22` across `package.json`, `Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `blood/package.blood`, and `blood/app/about_view.blood`.
2. Commit the reviewed changes, create tag `v0.1.22`, and push to trigger `.github/workflows/release.yml`, which creates a draft prerelease containing the Rust/Tauri setup executable, portable executable, and source archives.
3. Switch the GitHub CLI account to `mozayed007` (`gh auth switch -h github.com -u mozayed007`) before uploading or editing release assets.
4. Download the draft's CI-generated `SHA256SUMS.txt` (matching the CI-built Rust setup and portable executables), append the `NanoPrayer_v0.1.22_blood_setup.exe` and `NanoPrayer_v0.1.22_blood_portable.exe` SHA-256 entries to it, and upload `NanoPrayer_v0.1.22_blood_setup.exe`, `NanoPrayer_v0.1.22_blood_portable.exe`, and the merged `SHA256SUMS.txt` via `gh release upload v0.1.22 ... --clobber`.
5. Download all release assets from the draft, verify every SHA-256 digest against GitHub and `SHA256SUMS.txt`, publish the prerelease, and record the workflow run URL and public release link in `docs/RELEASE-HISTORY.md`.
