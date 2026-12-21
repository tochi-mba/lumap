---
id: save-as-keeps-existing-scans
title: Save As over an existing show does not write over its scans
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/scan/home.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. scan::home::bring_home copies each scan into <newroot>/<id> with copy_folder, which replaces whatever <id> folder is there. Save As onto an existing show file, or into a folder whose <stem>.scan belongs to another show (a.toml, a.lumap and a.lumap.toml all map to a.scan), replaces that show's scans. When <newroot>/<id> exists, copy into a fresh <id>.take-... (folders::take) and name that. Test: two shows, Save As from one onto the other's name; the overwritten file's scan folder keeps its files. Consider a warning before Save As replaces a show whose scan folder holds scans.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
