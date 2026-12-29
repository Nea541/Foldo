# Kite v0.6.111

This release expands Kite's semantic file icons and repairs the GPUI file workflow for previewing, editing in Documents, showing file properties, and inspecting disk properties.

## Expanded semantic file icons

- Add dedicated icon families and colors for configuration files, fonts, databases, design documents, 3D assets, disk images, and certificates.
- Expand file-extension coverage for RAW photos, additional audio/video containers, archive formats, web and systems languages, e-books, Office families, mind maps, executables/libraries, text and subtitle files.
- Route JSON, TOML, YAML, INI, plist, and related configuration formats through the configuration icon instead of a generic code document.
- Keep the same semantic icon mapping in list view, column view, preview cards, and the new properties window.

## File preview, Documents, and properties

- Restore the file context-menu actions for **Open in Preview** and **Open in Documents**.
- Open Kite Preview directly for the selected file instead of routing through a no-op tab request.
- Open the selected file in the standalone Documents workspace and keep that window focused after launch.
- Keep Mindmap and Documents windows in front after opening instead of pulling focus back to the file browser.
- Add a cross-platform GPUI Properties window for files, folders, and disks.
- Show file name, location, kind, path, size, read-only state, and standard timestamps.
- Scan directory contents asynchronously for file count, folder count, unreadable entries, and aggregate size.
- Present disk capacity with an Apple HIG-style usage bar, total/used/available values, volume kind, and read-only status.
- Reuse the existing Properties window when inspecting another item so repeated inspections stay compact and predictable.

## Treemap directory properties

- Bring the macOS SwiftUI nested Treemap properties experience into the GPUI Properties window for folders and disks.
- Render nested squarified rectangles sized by byte usage using the same semantic category colors as Kite's file icons.
- Add a type-column layout mode that groups direct children by resource category.
- Support selecting tiles, double-clicking folders to focus and enlarge their contents, using the breadcrumb to jump back, and keyboard-/pointer-friendly Back and Reset controls.
- Show selected-item byte size, share of the focused scope, file count, modification time, category, disposition, child count, and reclaimable/renewable estimates.
- Keep the real volume capacity card authoritative while labeling disk-level Treemap scans clearly as an inspected sample when the 50,000-entry scan cap is reached.
- Avoid blocking disk-level scans on protected media folders and mount points; opening those folders directly still scans them normally.
- Recompute directory metrics asynchronously and refresh through the Properties window's Rescan action.

## Sidebar context-menu repair

- Forward context-menu actions launched from the hoisted navigation sidebar to the active file view.
- Fix sidebar actions previously being swallowed because the sidebar was rendered outside the inner file-view action subtree.
- Restore disk and sidebar menu actions including Open, Reveal in Finder, and Properties.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --features gpui-preview --bin kite-explorer -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --lib` passed: 655 passed, 11 ignored.
- Context-menu model tests passed: 33 passed.
- `python3 .github/scripts/check-privacy.py` passed.
- `python3 .github/scripts/check-ui-boundary.py` passed normal boundary validation.
- Local GPUI QA verified selected-file preview, Open in Preview, Open in Documents, file Properties, disk Properties, nested Treemap layout, tile selection, focus zoom, back navigation, and type-column mode.
- macOS release verification and Windows release CI build the artifacts from this release commit.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with updated shared Rust Core and version metadata.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Known limitations

- The repository's pre-existing release-readiness business-debt gates remain blocked by 7 capability contract rows and 113 UI business fingerprints; v0.6.111 does not add or change those tracked exceptions.
- Disk-level Treemap scans are capped at 50,000 entries for responsiveness and are explicitly labeled as sampled when truncated; the volume usage card always reports the authoritative filesystem capacity.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- The local GPUI binary test harness still hits the known rustc/GPUI macro SIGBUS limit on macOS; production macOS/Windows binaries, library tests, Clippy, and Windows CI cover the shipped artifacts.

## Install

- Windows: use `Kite-v0.6.111-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.111-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
