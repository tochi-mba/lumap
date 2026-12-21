---
id: two-untitled-windows-share-one-draft
title: Two untitled windows share one draft file
status: open
priority: 3
area: app
files: [crates/lumap-session/src/autosave.rs]
depends: []
added: 2026-12-21
---
Two lumap windows that both hold a show never saved write the same draft file, so one's unsaved work replaces the other's. Give each editor its own draft (the autosave id is there to name it) and offer every draft found at start.

## Docs & ADRs to update

docs/reference/troubleshooting.md, the part on recovering unsaved work.
