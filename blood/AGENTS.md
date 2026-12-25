# NanoPrayer Blood workspace

Native Windows desktop app written in Blood 0.0.19 with the first-party `ui`
package. The Rust/Tauri app at the repository root is the feature reference and
must stay untouched unless the task explicitly asks for it.

## Build, check, and package

```powershell
$env:PATH = 'C:\Users\MoZayed\.blood\0.0.19-local;C:\Program Files\LLVM\bin;' + $env:PATH
$env:BLOOD_STD_STORE = 'C:\Users\MoZayed\.blood\0.0.19-local\std-store'
Set-Location F:\projects\NanoPrayer\blood
blood test
blood check app/main.blood --all-errors
blood build nanoprayer.app.main --dev -o dist\nanoprayer.exe
```

For release builds and packaging:
- `pwsh -NoProfile -File .\scripts\build.ps1` produces a standalone all-in-one `dist\nanoprayer.exe` (Windows GUI subsystem, embedded icon, `VS_VERSIONINFO`, and all 5 `RT_RCDATA` assets `101..105`; no external `dist\assets\` folder).
- `pwsh -NoProfile -File .\scripts\package-release.ps1 -Version 0.1.22` runs `blood test`, `blood check app/main.blood --all-errors`, and `build.ps1`, then builds and verifies both `..\release-assets\v0.1.22\NanoPrayer_v0.1.22_blood_portable.exe` and `..\release-assets\v0.1.22\NanoPrayer_v0.1.22_blood_setup.exe` (via `scripts\installer.nsi`).

## UI verification with cua-driver

Use the installed `cua-driver` MCP integration and skill for every UI change.
Do not use ad-hoc PowerShell mouse/screenshot scripts.

1. Start `dist\nanoprayer.exe`.
2. `tools["cua-driver"].apps({})` -> copy the `nanoprayer.exe` PID.
3. `tools["cua-driver"].apps({ select: PID })`.
4. `tools["cua-driver"].computer({})` -> read the numbered rows, text, and
   screenshot. Pass the returned `view` number on the next call.
5. Act on controls by row (`{ click: { row: 9 } }`) or named points. After a
   batch, verify the new tree/screenshot; never repeat a one-time click blindly.
6. Use the accessibility tree text as the first assertion source and the
   attached screenshot for layout/visual checks.

All secondary/subagent UI work must follow this loop and report what the
cua-driver tree and screenshot showed.
