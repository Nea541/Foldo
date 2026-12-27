# Kite v0.6.106

This release brings the GPUI workbench in line with the macOS SwiftUI layout: staging and the inspector are now dedicated columns, new tabs open a recent/history palette, split panes can stack vertically, and the toolbar adapts cleanly when the workspace shares its width with those columns.

## Dedicated workspace columns (GPUI)

- Promote the staging shelf and inspector out of the file workspace into window-level columns: sidebar, staging, file workspace, and inspector now sit side by side as peers.
- Keep the staging shelf at 204 px with an `Inbox` tray icon that matches the macOS SwiftUI extension workspace, including an item count, add-current-selection, remove, clear, copy, and move controls.
- Build staging rows from the directory entries already loaded by the file browser, avoiding a blocking metadata syscall on the UI thread.
- Deduplicate staged paths (including duplicates inside one batch), retain staging items across tab switches and hide/show cycles, and refresh the focused pane after copy or move operations.
- Show the inspector as a 360 px column that follows the focused split pane, and fall back to an overlay when the window is too narrow to keep the file workspace usable.
- Keep staging and inspector visibility synchronized across every tab and both panes of a vertical split.

## Adaptive toolbar and search

- Add responsive toolbar density tiers for the GPUI workspace so the shared toolbar never clips when the sidebar, staging shelf, and inspector are all open.
- Fold favorite and vertical-split controls into the More menu when space is tight, and expose favorite, inspector visibility, vertical split, and staging visibility in the More menu at every width.
- Collapse the toolbar search field to a compact search button in narrow workspaces; activating it opens a focused full-width search row in list view or the column search overlay in column view.
- Make `Esc` dismiss the active search and the compact search row in one press instead of only clearing the input text.
- Keep the navigation, Git, Documents, Agent, Open, and More controls reachable at every width; compact icon buttons shrink to 26 px in the minimal tier.

## New-tab palette and recent history (GPUI)

- Make the New Tab button open a palette seeded with recent paths, recent commands, and search-history mappings.
- Rank exact mappings ahead of fuzzy path matches, support relative paths, `file://` URLs, and `~`, and allow keyboard navigation with arrows, `Enter`, `Shift+Enter` (open in the vertical split), and `Esc`.
- Persist recent paths, recent commands, and search mappings in `ui_preferences` under the `palette` history, with bounded, normalized, deduplicated lists.
- Record palette paths and commands when opened so the next palette visit surfaces the most relevant entries first.

## Top and bottom split panes (GPUI)

- Add a vertical split layout with independent top and bottom file panes, each with its own path bar, column browser, selection, and watcher state.
- Share one toolbar between the panes and follow whichever pane currently owns keyboard focus, with an active accent border on the focused pane.
- Mirror the SwiftUI workbench flow where `Shift+Enter` in the new-tab palette opens the chosen folder directly in the second pane.

## macOS SwiftUI shortcuts and focus routing

- Route `Tab` on a focused browser selection to the inspector (preview pane) and `Shift+Tab` to the staging workspace; when no browser item owns focus, `Tab` keeps its standard accessibility traversal.
- Track the focused browser entry path so the shortcut yields to toolbar search and path-bar editing, and clear it on global mouse down.
- Add smoke coverage for the new `KiteMainWindowTabShortcut` routing and keep file-session tab shortcuts intact.

## Layout polish and reliability

- Tighten the GPUI workspace metrics for higher space utilization: content gap 10 → 5, panel radius 18 → 14, and workspace padding 12 → 6.
- Fix a macOS deadlock in the directory snapshot cache where the FSEvents watcher thread called `unwatch` while still holding the watcher lock; watcher reconciliation now runs entirely outside the cache lock.
- Add pure helper tests for workspace column docking, toolbar density tiers, staging deduplication/insertion, and staged-path removal after a move.
- Keep the active column scrolled into view whenever the window is resized or the sidebar, staging, or inspector column width changes, so the newest column never drifts off-screen.
- Anchor the overlaid inspector below the toolbar and path bar and above the status bar when the window is too narrow to dock it, instead of covering the main workspace controls.
- Update the Windows drag-upload E2E to locate the rightmost active column header via UI Automation instead of a fixed window fraction, keeping the drag origin stable regardless of staging or inspector columns.

## Compatibility

- Windows: full GPUI release package, standalone `Kite.exe` update bootstrap, and version-pinned release archive.
- macOS: rebuilt arm64 SwiftUI/AppKit app with the updated shared Rust Core and version metadata.
- Existing stable update URLs and SHA-256 artifact verification rules remain compatible.

## Verification

- `cargo fmt --all -- --check` passed.
- `cargo clippy --locked --offline --lib -- -D warnings` passed.
- `cargo clippy --locked --offline --features gpui-preview --bin kite-explorer -- -D warnings` passed.
- `cargo xwin clippy --locked --offline --target x86_64-pc-windows-msvc --features windows-ui --bin kite-explorer -- -D warnings` passed.
- `cargo test --locked --offline --lib` passed: 654 tests, 0 failed, 11 ignored.
- `python3 .github/scripts/check-ui-boundary.py` passed.
- Local GPUI QA run verified the four-column layout, staging add/hide/restore, compact toolbar, column search, search mode, and one-press `Esc` exit.
- macOS release app built for arm64; `Info.plist` reports 0.6.106 and `codesign --verify --deep --strict` passed.
- Windows release package is produced by the repository Windows CI release workflow.

## Known limitations

- The formal release-readiness business-debt gate remains blocked by the repository's tracked capability rows; the UI capability-boundary gate passes.
- The local macOS GPUI test binary still hits the known rustc/Gpui macro limit; production macOS/Windows binaries, Core tests, and Windows CI cover the shipped artifacts.
- The macOS archive is ad-hoc signed; Gatekeeper acceptance still requires verification on target hardware.
- Cold directory opening and sorting remain storage-bound; the 1000x improvements documented in v0.6.104 apply to warm cached revisits and coalesced hot requests.

## Install

- Windows: use `Kite-v0.6.106-windows-x64.zip` or the standalone `Kite.exe`.
- macOS: use `Kite-v0.6.106-macOS-arm64.zip` on Apple Silicon.
- Verify downloads with `SHA256SUMS.txt`.
