# Kite v0.6.113

## File icons in Windows Explorer views

- Kite now shows the original Windows icons for apps, shortcuts, icon files and custom folders. Other file types use the icon of their associated app when available.
- When Windows has no specific icon, Kite uses one of 23 full-color designs. Folded pages, small document badges and layered blue folders follow the proportions of Kite's SwiftUI file browser. Icons keep their colors when a row is selected.
- The file list, columns, favorites, search results, staging shelf, document tree, preview placeholders and Properties window use the same icon rules.
- Icon lookups run in the background. Kite reuses results across rows and avoids per-file icon requests on network shares and portable devices.

## Install

- Windows: [Kite-Setup.exe](https://github.com/Nea541/Kite/releases/download/v0.6.113/Kite-Setup.exe) for Windows 10 or 11 x64. If you already use v0.6.112, choose **Check for Updates** to open the setup wizard after download and verification. Portable downloads are `Kite-v0.6.113-windows-x64.zip` and `Kite.exe`.
- macOS: [Kite-v0.6.113-macOS-arm64.zip](https://github.com/Nea541/Kite/releases/download/v0.6.113/Kite-v0.6.113-macOS-arm64.zip) for Apple Silicon. The ad-hoc signed SwiftUI app continues to use native macOS file icons.
- Verify the downloaded files with `SHA256SUMS.txt`.

## Release checks

This manual release carries forward the 7 capability contract entries and 113 UI migration fingerprints recorded for v0.6.112. They still block automatic stable publication. Verification covers native Windows icon extraction, all 23 fallback designs, updater behavior, Windows installation and removal, and the macOS arm64 package.

macOS parity: not required
