---
id: a-setlist-swap-keeps-the-films-music
title: A film made across a change of show keeps the music of the show it started in
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/record/app.rs, crates/lumap-app/src/editor/ui_tests/record_tests.rs]
depends: []
added: 2026-12-22
---
Split from recorder-leftovers-are-its-own (fault 3 of the review of 2026-12-20).

A film loses its show's music when the setlist swaps shows. Where: crates/lumap-app/src/editor/record/app.rs, where poll_with is handed the music: it asks the open editor's jukebox and clock, which after a swap are the next show's. Not followed further than that: check what a swap does to the jukebox first.

A film made across a change of show keeps the music of the show it started in.

UI/UX: no new controls. Nothing changes on the wall.

Done looks like: a test that films, plays music, swaps the show from the setlist and ends the film: what is laid under it is the first show's songs, where they were heard.

## Docs & ADRs to update

- CHANGELOG.md, one line under fixes; docs/perform/recording.md if a sentence there is now wrong.
