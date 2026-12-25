# Smart Home Prayer Agent Profile

Use NanoPrayer to drive ambient prayer automations such as lights, speakers, focus modes, or home assistant routines.

## Behavior

- AX CLI/MCP calls operate on the Rust/Tauri configuration (`%APPDATA%\nano-pray-reminder\config\config.toml`), separate from the Native Blood Edition (`%APPDATA%\NanoPrayer\settings.conf`).
- Read prayer times and next prayer state from NanoPrayer.
- Keep actual device automation in the smart-home provider. NanoPrayer's master and prayer volume control local playback. Set external speaker levels in the provider.
- Do not play audio from NanoPrayer unless the user explicitly asks.
- Do not change NanoPrayer reminder settings unless the user asks for that exact change.

## Preferred Calls

1. `get_next_prayer`
2. `get_prayer_times`
3. `mute_reminders` only after explicit confirmation
