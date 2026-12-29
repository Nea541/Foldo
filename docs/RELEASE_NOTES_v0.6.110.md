# Kite v0.6.110

This release rolls up the GPUI visual polish, folder-switch stability fixes, redesigned file-operation progress window, and release-build acceleration work completed after v0.6.109.

## Larger, clearer icons

- Increase sidebar location, disk, portable-device, and favorite icons from 16px to 20px with a slightly taller 34px hit row.
- Increase list and column file icons from 20px to 24px, and enlarge folder-preview and column-header artwork proportionally.
- Add semantic artwork and colors for PDF, Office documents, spreadsheets, presentations, Markdown, mind maps, and executable/installer files.
- Route configuration formats such as JSON, TOML, YAML, INI, and XML through the code icon instead of generic documents.
- Redraw existing file/category SVGs with stronger fill opacity and balanced stroke weights so they remain distinct at small sizes.

## Window movement and folder switching

- Make the blank top region of the main sidebar title bar draggable on macOS and Windows while keeping the sidebar collapse control clickable.
- Apply the same drag region to the settings sidebar top bar.
- Prevent the list table from swapping to a loading skeleton when navigating from a populated folder, eliminating the flash and repaint tear between directories.
- Preserve loaded column prefixes and materialize the destination column immediately from the directory snapshot, removing the empty-column round-trip flash in column view.
- Add explicit `start_window_move()` handling for macOS plus native `WindowControlArea::Drag` hit-testing for Windows.

## File operation progress window

- Rebuild the copy/move/delete progress window with Kite's unified custom title bar and Apple HIG grouped surfaces.
- Present operation icon, status, subtitle, and percentage as a clear header hierarchy.
- Use a compact 6px progress bar, grouped progress metrics, separate source/target path cards with Tooltips, and a restrained error/cancel surface.
- Use the system accent-blue primary action and keep cancel as a secondary outline action.
- Resolve application primary button tokens during theme setup so GPUI primary buttons consistently use the Kite accent color.
- Improve delete wording to “要删除的项目” and omit an empty destination card for delete operations.

## Faster release builds

- Cache pinned Kensaku CLI/daemon artifacts in `vendor/kensaku` with a SHA-256 build manifest; cache hits skip the roughly 14-minute Kensaku daemon rebuild.
- Split `windows.yml` into parallel `tests`, `acceptance`, and conditional release `package` jobs.
- Split the tag `release.yml` Windows work into parallel full-test and package jobs.
- Keep thin LTO while increasing release `codegen-units` from 4 to 16 for more parallel release compilation.
- Trigger Windows CI for `assets/**` and `scripts/kensaku/**` changes.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --features gpui-preview --bin kite-explorer -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --offline --lib` passed: 654 passed, 11 ignored.
- `python3 .github/scripts/check-privacy.py` passed.
- `python3 .github/scripts/check-ui-boundary.py` passed normal UI boundary validation.
- Local GPUI Preview verified the larger sidebar/file icons, new semantic file types, folder navigation, and the redesigned copy progress window.
- macOS `apps/macos/verify.sh` arm64 release verification passed.
- Windows CI produces the release package from the same release commit.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with updated shared Rust Core and version metadata.
- macOS parity: not required — this iteration targets the GPUI workbench and release pipeline; the SwiftUI app keeps its native controls and shares the Core data model.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Known limitations

- The repository's pre-existing release-readiness business-debt gates remain blocked by 7 capability contract rows and 113 UI business fingerprints; v0.6.110 does not add or change those tracked exceptions.
- The first Windows release build after a Kensaku script change still needs one cold sidecar compile; subsequent runs reuse the cached verified sidecar.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- The local GPUI binary test harness still hits the known rustc/GPUI macro SIGBUS limit on macOS; production macOS/Windows binaries, library tests, Clippy, and Windows CI cover the shipped artifacts.

## Install

- Windows: use `Kite-v0.6.110-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.110-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
