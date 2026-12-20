---
id: setlist-edits-while-running
title: Removing or moving a setlist entry while it runs does not skip a show
status: open
priority: 2
area: show
files: [crates/lumap-app/src/editor/playlist.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (core). playlist.rs 136-163, 295-345; the buttons are always enabled at panels/steps/playlist.rs 157-168. Shift the runner's index with the list or disable the buttons while it runs. Also: Undo takes back what the desk, phone or a cue changed since (session state/mod.rs 157-164 restores the whole show): keep the live values across undo and redo. Also low: an older lumap saving a newer lumap's show drops nested fields it does not know (core project/mod.rs 330): warn before saving over a file written by a newer build. couch_input.rs 82, 106-115 grows with what a phone sends.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
