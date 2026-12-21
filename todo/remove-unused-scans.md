---
id: remove-unused-scans
title: Remove unused scans: a command that clears scan folders nothing names
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/takes.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. Save removes only scans this window made that no saved file or autosave ever named. Left on disk in <show>.scan/: scans a saved file once named, scans still undoable when a session ended, a scan taken before a crash, folders another window made. Add Remove unused scans (Tools menu and lumap scans --clean): list the <id> and <id>.take-... folders that neither the show, its undo and redo history, its autosave nor any other .lumap.toml mapping to the same .scan folder (a.toml, a.lumap, file-manager copies) names; show sizes; ask; move them to a deleted/ folder kept 30 days as room spots are. Refuse while the show names a missing folder. Optional: lumap-core History::redo_command_at so Save can read redo steps.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
