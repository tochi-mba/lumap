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

Where it lives (checked 2026-12-22): the pill's words come from `timing_label(editor, i, at)` in
crates/lumap-app/src/editor/panels/steps/storyboard.rs (it returns "Until next song part", "Stay
for N s" or "Wait for my click"); the same words are a choice in the pill's menu further down
that file. `Editor::scrub_preview_at` is in crates/lumap-session/src/state/cue_edits.rs. The
storyboard's UI tests are in crates/lumap-app/src/editor/ui_tests/music_tests.rs.
docs/perform/cues.md describes the pill ("Until next song part").
`show-simple-storyboard-and-song-timeline` is no longer on the list.

Three small things, in this order:
1. The pill on a made show says when and what: "At 0:42 - Chorus drop". The time is the moment's
   start; the part's name is the beat map's phrase name.
2. A kittest walks the cards with Up, Down and Enter.
3. The Practice wall follows a drag along the song strip while dragging, not only on release.

Done looks like: a UI test in music_tests.rs makes a show on a song, finds the pill by its
accessible name "At 0:42 - Chorus drop" (the exact time of the fixture), and a second test
focuses the first card, presses Down, Down, Up, Enter and checks which card is selected and
opened. A session test shows a drag of the strip moving the Practice picture without pausing the
cues. docs/perform/cues.md says the new words.

UI/UX: the pill is on each moment's card in the storyboard (Perform). Words: "At 0:42 - Chorus
drop" when both are known; "At 0:42" when the part has no name; never an empty dash. Keep "Stay
for 8 s" and "Wait for my click" as they are. The hover keeps the exact time to a tenth for the
expert. The pill's accessible name is the same sentence, so a screen reader says it. Keyboard:
Up and Down move between cards, Enter opens the focused card; Space stays GO everywhere (do not
give Space a second meaning on a card: a wrong GO in front of people is worse than a missing
shortcut) and say so in docs/reference/shortcuts.md. Focus must be visible on the card by an
outline, not by colour alone. During a live show a drag on the song strip must not move the real
wall: it moves the Practice wall only, and when the show is live the strip says "Live: the wall
follows the show" instead of scrubbing. CHANGELOG line under Changed.

Size: one change. If the drag turns out to need a new preview clock, split it off as its own
to-do and finish 1 and 2 here.

## Docs & ADRs to update

- docs/perform/cues.md or docs/perform/music.md where a person would notice; docs/terms.json for new names; CHANGELOG.md.
