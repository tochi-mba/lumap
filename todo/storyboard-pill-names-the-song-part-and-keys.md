---
id: storyboard-pill-names-the-song-part-and-keys
title: A moment's timing pill says 'At 0:42 - Chorus drop', and the cards answer the keyboard
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/storyboard.rs]
depends: []
added: 2026-12-20
---
Left from show-simple-storyboard-and-song-timeline. On a show made on a song the timing pill says only 'Until next song part' and the time is in the hover: name the start time and the song part (start_times and the beat map's phrases have both). Up, Down and Enter on a focused card work but have no test, and Space on a focused card does nothing of its own (Space is GO). The Practice wall follows a drag along the song strip only on release; Editor::scrub_preview_at exists but pauses the cues. Done when the pill names time and part in a test, and a kittest walks the cards by keyboard.

## Docs & ADRs to update

- docs/perform/cues.md or docs/perform/music.md where a person would notice; docs/terms.json for new names; CHANGELOG.md.
