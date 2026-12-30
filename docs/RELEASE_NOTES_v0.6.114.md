# Foldo v0.6.114

Kite is now **Foldo**. The new blue folder icon has a curled page in the corner. The same icon appears in Windows Explorer, the taskbar, the tray, the About panel, the installer, Finder and the Dock.

## What's changed

- The Windows and macOS applications now show Foldo in window titles, menus, settings and update prompts.
- Windows Setup creates a **Foldo** Start menu entry. Press Win+S and search for Foldo after installing.
- The project has moved to [Nea541/Foldo](https://github.com/Nea541/Foldo). New clients check this repository for releases.

## Upgrade from Kite

- On Windows, close Kite and run **Foldo-Setup.exe** once to refresh the Start menu shortcut and installed name. Existing settings and the per-user installation path are preserved.
- On macOS, an in-place update can keep the name of your existing app folder. New installs use **Foldo.app**. The application identifier is unchanged.
- If an older client can't discover the release after the repository rename, download the new package below. The two archives starting with `Kite-v` are provided for compatibility with earlier updaters.

## Install

- Windows: [Foldo-Setup.exe](https://github.com/Nea541/Foldo/releases/download/v0.6.114/Foldo-Setup.exe) for Windows 10 or 11 x64. Portable options include [the full ZIP](https://github.com/Nea541/Foldo/releases/download/v0.6.114/Foldo-v0.6.114-windows-x64.zip) and [Foldo.exe](https://github.com/Nea541/Foldo/releases/download/v0.6.114/Foldo.exe).
- macOS: [Foldo-v0.6.114-macOS-arm64.zip](https://github.com/Nea541/Foldo/releases/download/v0.6.114/Foldo-v0.6.114-macOS-arm64.zip) for Apple Silicon. The app is ad-hoc signed.
- Verify downloads with [SHA256SUMS.txt](https://github.com/Nea541/Foldo/releases/download/v0.6.114/SHA256SUMS.txt).

## Release checks

This manual release retains the 7 capability entries and 113 UI migration fingerprints tracked in v0.6.113. Verification covers the new icon and display names, updater selection, Windows installation and shortcut migration, and both macOS application archives.
