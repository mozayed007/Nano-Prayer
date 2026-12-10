# NanoPrayer v0.1.20 prerelease

## Draft release notes

This Windows x64 prerelease fixes how NanoPrayer saves prayer reminders and chooses their playback volume and recording.

- **Volume.** Scheduled prayer sounds and Settings previews now multiply the master and prayer sliders. For example, 50% master and 40% prayer volume gives 20% playback. Either slider at zero silences that prayer. Agenda alarms use the master slider.
- **Before and After Prayer.** Each enabled stage fires at its saved minute offset, with a short allowance for the scheduler to wake. Changing a sound or volume keeps a delivered stage from replaying at the same deadline. Older zero-minute stages stay off until enabled. Qiyam is available in Settings under Reminders.
- **Fajr recording.** Fajr uses the bundled Fajr Adhan. Other prayers use the standard Adhan when an older profile points them to the bundled Fajr file. Custom recordings remain available. Before and After Prayer use the selected reminder alarm.
- **Saved settings.** Saving reminder edits preserves unrelated preferences changed while Settings was open. Disabling a stage preserves its positive offset for later.

### Verification

The production frontend build, TypeScript check, and all 68 Rust tests passed. Six Windows desktop checks passed in an isolated profile. They covered the legacy Asr recording, saved volume and reminder settings after restart, concurrent edits from the sidebar and CLI, and all three scheduled Asr alerts at adjusted prayer times. A settings save did not replay a delivered alert. Physical speaker loudness was not measured.

### Downloads

Choose the Windows x64 installer or portable executable. Install this unsigned prerelease manually. Compare the downloaded executable's SHA-256 with its entry in `SHA256SUMS.txt`.
