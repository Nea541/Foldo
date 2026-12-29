# Kite v0.6.109

This release rolls up the GPUI settings-window visual refinement and the redesigned sidebar settings entry, bringing the Windows GPUI workbench closer to Kite's native macOS visual language and Apple HIG grouping.

## GPUI settings window

- Add dedicated neutral settings materials for light and dark mode: soft grouped sidebar, white content surface, and subtle `#F5F5F7` cards with restrained borders.
- Adopt the same custom `TitleBar` treatment as the main window so the settings window no longer shows a disconnected black native title bar or warm glass gradient.
- Replace the oversized colored header icon tile with a quiet, left-aligned 20px semibold page title.
- Tighten grouped-card density: 13px row titles, 11px descriptions, 12px corner radii, measured inset dividers, and calmer control spacing.
- Pin About to the bottom of the settings sidebar and reduce the version label to low-emphasis metadata.
- Keep full light and dark appearance support through Settings → Appearance.

## Sidebar settings and tools

- Replace the flat “设置 + sun icon” footer with a full-width profile/settings entry: avatar, “当前用户 / 个人设置”, gear affordance, hover/active states, and Tooltip.
- Remove the competing appearance toggle from the main sidebar footer; appearance remains centralized in Settings → Appearance.
- Keep update availability as a separate compact action with download icon and progress when an update is in progress.
- Sync the main window’s appearance preference after settings changes so subsequent preference saves cannot restore a stale theme.
- Improve tool-policy rows by labeling the two switches (“固定” and “隐藏”), replacing raw arrow glyphs with icon buttons, and adding disabled states plus move Tooltips.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --features gpui-preview --bin kite-explorer -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --offline --lib` passed: 654 passed, 11 ignored.
- `python3 .github/scripts/check-ui-boundary.py` passed normal UI boundary validation.
- Local GPUI Preview QA verified the updated File Handling settings and sidebar footer in both light and dark modes.
- macOS arm64 Release build and `codesign --verify --deep --strict` passed.
- Windows release package is produced by the Windows CI release workflow from the same commit.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with updated shared Rust Core and version metadata.
- macOS parity: not required — this iteration targets the GPUI workbench; the SwiftUI app keeps its native controls and the settings data model remains shared through Core.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Known limitations

- The repository's pre-existing release-readiness business-debt gates remain blocked by 7 capability contract rows and 113 UI business fingerprints; v0.6.109 does not add or change those tracked exceptions.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- The GPUI local test binary may still hit the known rustc/GPUI macro limit; production macOS/Windows binaries, Core tests, and Windows CI cover the shipped artifacts.

## Install

- Windows: use `Kite-v0.6.109-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.109-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
