---
id: takes-scan-off-the-ui-thread
title: Listing the takes never reads the recordings disk on the UI thread
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/record/cut.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. takes::scan (lumap-sources/src/recorder/takes.rs about 120: read_dir, is_file, a beat-map and sync read per film) runs on the UI thread from editor/record/cut.rs:38 scan_takes (Rescan, after a delete, when a cut finishes) and from panels/steps/record_cut.rs:136 DeleteTake::of_file (a fresh scan plus takes::size, a metadata per file, on the menu click). A slow or hung recordings disk freezes the editor. Scan on a thread owned by LumapApp (one at a time, a later ask replaces a pending one) and call CutPanel::set_takes when it returns; build DeleteTake from the scanned Take with sizes computed in that scan (take_menu in panels/steps/music_menus.rs about 303 passes the Take); offer no delete until a scan has listed the take. Tests: the delete click does no scan (stand-in scanner seam); the list fills after the scan thread returns.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
