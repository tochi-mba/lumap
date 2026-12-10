---
id: ui-scan-preview-diagnostics
title: Upgrade Scan preview and Done sheet with focus, unreached, trouble boxes, features, and closer visuals
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/stage.rs, crates/lumap-app/src/editor/panels/scan/mod.rs, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: []
added: 2026-12-10
---
Add overlay toggle chips directly on the Scan Done preview (Relief, Focus blur, Unreached shadows, Troubles, Room features) so scan quality is immediately visible where scanning finishes. Draw trouble.area boxes directly on the preview instead of printing raw (x, y) pixel coords, display focus summary stats, show total found-surface count when exceeding MOST (12), and fix raw {edge:?} debug formatting. Add a 1-line color legend under ON THE WALL in live stage.rs, show the target box on the wall photo during close-up checks, and expose Use measured blends in Setup Edge Blending alongside Suggest blends. Done when users can visually inspect all scan quality diagnostics inside the scan sheet without needing lab routes.
