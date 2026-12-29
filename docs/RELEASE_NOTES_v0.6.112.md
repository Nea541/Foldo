# Kite v0.6.112

## Windows setup and updates

- Run `Kite-Setup.exe` to install Kite for your Windows account without administrator access. Press Win+S and search for **Kite** to open it. Windows may take a moment to index the shortcut.
- Starting with this version, **Check for Updates** prefers the setup wizard. Kite verifies the download, asks you to save your work and exits before opening the wizard. Background downloads wait for your confirmation.
- The installer registers Kite in Windows Settings under Apps. Uninstalling removes the installed shortcut and App Paths entry while preserving a registration that has switched to a portable copy.

## Upgrading from an earlier version

Earlier Windows builds still use the ZIP updater. To get the Start menu entry immediately, run `Kite-Setup.exe` once. It installs to `%LOCALAPPDATA%\Programs\Kite` and leaves your portable copy in place. Launch the installed copy from the Start menu for future updates.

## Install

- Windows: [Kite-Setup.exe](https://github.com/Nea541/Kite/releases/download/v0.6.112/Kite-Setup.exe) for Windows 10 or 11 x64. Portable options are `Kite-v0.6.112-windows-x64.zip` and `Kite.exe`.
- macOS: [Kite-v0.6.112-macOS-arm64.zip](https://github.com/Nea541/Kite/releases/download/v0.6.112/Kite-v0.6.112-macOS-arm64.zip) for Apple Silicon. The app is ad-hoc signed. The macOS upgrade flow is unchanged.
- Verify downloads with `SHA256SUMS.txt`.

## Release checks

This manual release carries forward the existing capability and UI migration exceptions recorded in v0.6.111. The automated stable release readiness checks remain blocked.

macOS parity: not required
