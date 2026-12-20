---
id: phone-shows-last-night-note
title: The phone shows what came back from last night, and takes Noted
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/wire.rs]
depends: []
added: 2026-12-20
---
After 'Put last night's show back on the wall' the note about a waiting or moved projector shows only beside the wall line in the app. The phone's slim state should carry the line and a Noted action. Done when a remote test reads the line and sends Noted.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
