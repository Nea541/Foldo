# Kite v0.6.108

This release includes the icon polish that landed after v0.6.107: custom toolbar glyphs for the GPUI workbench, refined file and folder icon artwork, clearer active-state iconography, and a quieter Apple HIG-style context menu.

## Toolbar icon polish

- Add a local toolbar icon set in `assets/toolbar-icons/` and `src/kite_toolbar_icons.rs` so GPUI no longer falls back to stock Lucide panel, star, tray, and split glyphs in the primary toolbar.
- Use the custom glyphs for Git, Documents, Agent, Open, favorite, inspector/sidebar, vertical split, staging tray, column details, and column rules.
- Keep the same icon geometry and optical weight on macOS and Windows GPUI builds.
- Preserve active/inactive semantics for favorite, vertical split, staging tray, and sidebar controls.

## File and folder icons

- Refine all shared file and folder SVGs: consistent rounded geometry, balanced stroke weight, cleaner inner details, and improved optical alignment at list/column sizes.
- Keep the existing `FileIconKind` category colors and reuse the same artwork across list view, column view, headers, preview surfaces, staging, file tabs, and sidebar favorites.
- Keep the existing folder preview and list/column icon unification from v0.6.107 unchanged.

## Menus and surfaces

- Reduce context-menu icons to the three high-signal actions: Open, properties, and trash. Routine clipboard, navigation, and selection commands are now text-first, matching Apple HIG menu behavior.
- Use the staging tray and left-chevron glyphs consistently in the staging shelf and sidebar reveal controls.
- Apply the same custom sidebar and split icons in the Agent panel, Git client, and Mindmap editor.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --all-targets -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --offline --lib` passed: 654 passed, 11 ignored.
- `bash apps/macos/verify.sh` passed, including Core tests, Clippy, all macOS smoke tests, and the arm64 release build.
- `python3 .github/scripts/check-privacy.py` passed with the reviewed toolbar icon assets allowlisted.
- `python3 .github/scripts/check-ui-boundary.py` passed.
- Local GPUI QA verified the custom toolbar, staging tray, and file/folder icon rendering on macOS.
- macOS release app built for arm64; `Info.plist` reports 0.6.108 and `codesign --verify --deep --strict` passed.
- Windows release package is produced by the Windows CI release workflow.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with the updated shared Rust Core and version metadata.
- macOS parity: not required — the icon polish targets the shared GPUI workbench; the macOS SwiftUI app uses native SF Symbols and shares the same Core data model.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Known limitations

- The repository's pre-existing release-readiness business-debt gates remain blocked by 7 capability contract rows and 113 UI business fingerprints; v0.6.108 does not add or change those tracked exceptions.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- The GPUI local test binary may still hit the known rustc/Gpui macro limit; production macOS/Windows binaries, Core tests, and Windows CI cover the shipped artifacts.

## Install

- Windows: use `Kite-v0.6.108-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.108-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
