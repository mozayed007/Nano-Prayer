# NanoPrayer v0.1.21 prerelease

[Published December 12, 2026](https://github.com/mozayed007/Nano-Prayer/releases/tag/v0.1.21) · [Windows build](https://github.com/mozayed007/Nano-Prayer/actions/runs/48969314550) · [Checksums](https://github.com/mozayed007/Nano-Prayer/releases/download/v0.1.21/SHA256SUMS.txt)

## Draft release notes

NanoPrayer for Windows x64 now shows the changing sky above your selected city. On **Today**, the sun moves across the skyline and the moon follows its own position, phase, and tilt. The illustration updates each minute while visible and works offline.

### Explore the day

Choose **Explore sky** and drag the slider or use the arrow keys. Jump to dawn, sunrise, solar noon, sunset, dusk, or night when those events occur. Choose **Back to live** or press **Esc** to return to the countdown.

The preview follows the city's local date, including daylight saving changes. The timetable and reminders stay on live time. Solar events can differ from prayer times because the timetable uses your calculation method and offsets.

### Reminders and fixes

- Select a prayer in the timetable to edit its reminders. **Playback level** shows how global and prayer volume combine.
- Scheduled alerts take priority over sound previews. Stopping a preview leaves an active alert playing.
- The countdown rounds up to the next full minute and shows less than a minute in the final stretch. Before Fajr, the upcoming Isha row no longer appears as the current prayer.
- Removing a saved city above the selected city preserves the selection. Disabling a reminder with an invalid pending offset keeps its previous valid delay.

### Downloads

Choose the Windows x64 setup executable for a per-user installation or the portable executable to run directly. This prerelease is unsigned. Compare the SHA-256 of your download with the matching entry in `SHA256SUMS.txt`. Quit NanoPrayer from the tray before switching builds.

## Release checklist

The [tag workflow](../.github/workflows/release.yml) copies only the **Draft release notes** section into the GitHub draft. Keep the verification record below this heading.

### Local verification

- **Verified:** The frozen Bun install, production frontend build, TypeScript check, 7 sky tests, and 71 Rust tests passed. The sky fixtures cover Cairo local midnight, both New York clock changes, and Tromsø's midnight sun.
- **Verified:** An isolated Windows development build rendered eight Cairo scenes and six distinct shortcut previews. The controls fit six window sizes from 800 × 600 to 1440 × 900. Keyboard navigation, Escape, focus restoration, and Arabic right-to-left layout passed.
- **Verified:** In that isolated build, saved levels and offsets survived restart. A scheduled Asr alert interrupted a silent Fajr preview. Preview controls left the alert running. The live settings and prayer log stayed unchanged.
- **Verified:** The local unsigned x64 installer and portable executable report version `0.1.21` and match their entries in the local `SHA256SUMS.txt`. The NSIS archive passed its integrity test. Its extracted application differs from the portable executable only in the three-byte Tauri bundle marker (`NSS` versus `UNK`).
- **Not run:** Installation, upgrade from v0.1.20, standalone portable launch in a clean account, physical speaker checks, the four-hour resource soak, and game frame-time captures on this package.

### GitHub package verification

**Verified:** The [release workflow](https://github.com/mozayed007/Nano-Prayer/actions/runs/48969314550) built commit `19d9ec885aa5c60aaf6eadaf4220e77c5b2f1e85`. All five downloaded files matched GitHub's SHA-256 digests. Both executable hashes matched the public checksum file. The installer passed its integrity test. The extracted app and portable executable were x64 and differed only in the Tauri bundle marker. The ZIP and tar.gz each contained all 189 files from the tagged commit, with Windows line endings in 125 files.

### Publication procedure

1. Follow the [Windows test guide](TESTING-AND-PROFILING.md) for the remaining package, audio, and performance checks. Record results against the exact executable hashes.
2. Review the candidate diff and confirm the version in the Rust workspace, desktop crate, Tauri configuration, and JavaScript package. Check that the sky components, license, tests, and documentation images are included.
3. After release approval, use tag `v0.1.21` on the reviewed commit. The tag workflow creates a draft prerelease. Leave it in draft until the release assets pass verification.
4. Check the workflow run and its source commit. Download the installer, portable executable, checksum file, ZIP, and tar.gz from the draft. Compare all five digests against GitHub, both executable hashes against the downloaded checksum file, and both source archives against the tagged commit.
5. Check the installed application version and [compare the installer payload with the portable executable](TESTING-AND-PROFILING.md#verify-the-windows-package). Record the run URL and public release link in the release history after publication.
