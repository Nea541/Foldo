# Kite v0.6.107

This release refines the GPUI file browser: the list view drops its dedicated version-control column in favour of icon badges, file and folder icons are unified across every view, list-view folder selection now drives a full inspector preview with folder contents, and columns mode uses tighter margins with a stretched active column.

## List view columns

- Remove the dedicated **版本控制** column from the GPUI list view.
- List view now has four columns: **名称**, **修改日期**, **类型**, and **大小**.
- Rebalance default column widths so the 名称 column and at least 修改日期/类型 remain readable when the workspace shares space with the staging shelf and inspector.
- Preserve version-control visibility by showing the same status badge on the file/folder icon that the column view uses.
- Keep Git/SVN detail in the inspector properties and copyable preview info.

## Unified file and folder icons

- Use the same `FileIconKind` artwork and colours for list rows, column rows, column headers, preview surfaces, folder-content rows, staging shelf rows, file tabs, and sidebar favourites.
- Align list-view icon size and placement (20 px icon in a 22 px box) with the column view.
- Reuse the same folder icon for empty states and column headers so folder artwork no longer changes between views.
- Keep file-category colours (image, audio, video, archive, code, text, generic) consistent between the two browser modes.

## Folder preview in list view

- Fix list selection being cleared immediately after every `set_selected_row` call: `TableEvent::RightClickedRow(None)` only clears the table's right-click highlight and no longer wipes the selection or the inspector preview.
- Selecting a folder in list view now opens the inspector instead of the empty "选择一个项目" state.
- Load folder children asynchronously through the shared directory view so the UI thread never blocks while reading a directory.
- Render a scrollable **文件夹内容** list: folders first, then files, sorted by name; up to ten rows are visible at once and larger folders scroll inside the list.
- Double-clicking a child folder inside the preview navigates into it; double-clicking a file opens it through the normal file-open path.
- Show loading, empty-folder, and error states inside the preview surface.
- Show folder properties in the inspector: 名称, 类型, 内容 (item count), 修改日期, 位置, and version-control state.
- Omit the meaningless 大小 line when copying preview information for a directory.

## Columns mode spacing

- Add a dedicated compact content inset for columns mode (`2 px` instead of `6 px`) in both the main workspace and split panes.
- Reduce the gap between column cards from `5 px` to `2 px`.
- Tighten column card corner radius from `14 px` to `10 px` for less wasted corner space while keeping distinct cards.
- Let the active (rightmost) column grow to fill remaining horizontal space instead of capping it and leaving an empty right-hand gutter; a single-column layout now fills the strip width as well.
- Keep horizontal scrolling intact when the column sum exceeds the viewport, so the active column remains right-aligned and visible.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --offline --lib -- -D warnings` passed.
- `cargo clippy --locked --offline --features gpui-preview --bin kite-explorer -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --offline --lib` passed: 654 tests, 0 failed, 11 ignored.
- `python3 .github/scripts/check-ui-boundary.py` passed.
- Local GPUI QA run verified the four-column list layout with no 版本控制 column, unified list/column icons, folder selection showing the inspector folder-contents list and properties, empty and 12-item folder previews, preview list scrolling, double-click navigation from preview, file preview, and the tightened columns-mode layout with a stretched active column.
- macOS release app built for arm64; `Info.plist` reports 0.6.107 and `codesign --verify --deep --strict` passed.
- Windows release package is produced by the repository Windows CI release workflow.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with the updated shared Rust Core and version metadata.
- macOS parity: not required — these UI changes target the GPUI workbench; the macOS SwiftUI app already uses native file icons and does not have a dedicated version-control column.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Known limitations

- The formal release-readiness business-debt gate remains blocked by the repository's tracked capability rows; the UI capability-boundary gate passes.
- The local macOS GPUI test binary still hits the known rustc/Gpui macro limit; production macOS/Windows binaries, Core tests, and Windows CI cover the shipped artifacts.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- Cold directory opening and sorting remain storage-bound; the 1000x improvements documented in v0.6.104 apply to warm cached revisits and coalesced hot requests.

## Install

- Windows: use `Kite-v0.6.107-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.107-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
