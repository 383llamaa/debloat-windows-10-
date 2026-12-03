# WinTune (Windows 10 debloater and optimizer, Rust + egui)

Build (on Windows 10/11 with Rust stable and the MSVC toolchain):

    cargo build --release

The executable is `target\release\wintune.exe`. Run it as administrator for system-wide
changes (services, HKLM policies, provisioned apps, restore points). The app can restart
itself elevated from Settings.

Data folder: `%LOCALAPPDATA%\WinTune` (LOGS.TXT, settings.json, backups\*.json).

Notes
- Every registry, service and power-plan change is journaled before it is applied and can be restored.
- App removals are logged but cannot be undone by this tool (reinstall from the Microsoft Store).
- Windows Update, Defender, networking, audio and GPU/driver services are locked and cannot be changed.

Apps tab: search and install apps through winget (Windows Package Manager). Requires
"App Installer" from the Microsoft Store (preinstalled on up-to-date Windows 10/11).
