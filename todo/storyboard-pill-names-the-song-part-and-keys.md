---
id: storyboard-pill-names-the-song-part-and-keys
title: A moment's timing pill says 'At 0:42 - Big', and the cards answer the keyboard
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/storyboard.rs]
depends: []
added: 2026-12-20
---
Left from show-simple-storyboard-and-song-timeline. Three things were wanted; the third (the
Practice wall follows a drag along the song strip) is now its own to-do,
practice-wall-follows-the-strip-drag.

1. **The pill: written, not built or run** (docs/plans/untested/storyboard-pill-names-the-song-part-and-keys.md).
   On a made show with a song it says "At 0:42 - Big", or "At 0:42" when the song has no parts;
   the hover has the time to a tenth. lumap's own part names are used (Start, Quiet, Steady,
   Rising, Big, Break, End): it does not know a "Chorus drop".

2. **The cards and the keyboard: left, because it changes what keys do** (a live key is built,
   tested and reviewed, never written first). This to-do said "Up, Down and Enter on a focused
   card work but have no test". Read from the code on 2026-12-22, they do not:
   `handle_keyboard_nav` in crates/lumap-app/src/editor/panels/steps/storyboard.rs can never get
   past its first checks.
   - It returns at once when `egui_wants_keyboard_input()` is true, and in egui 0.37 that is true
     whenever anything has the focus, a card too. `text_edit_focused()` is the check it wants.
   - It then compares the focus with `Id::unique(("sb-card-sel", i))`, but the card's name is a
     button inside `push_id(("sb-card-sel", i), ..)`, whose own id is another one. Keep the
     button's `Response::id` and use that for both the check and `request_focus`.
   - egui also moves the focus by itself on an arrow key, to the nearest control in that
     direction. The focused card has to keep the up and down arrows, as `keep_arrows` in
     beat_strip.rs does for left and right.
   What Enter does has to be settled first: the code means it to play the moment (a GO), this
   to-do asks for it to open the card. On a focused button Enter is a click, which selects the
   card. Whichever it is, a wrong GO in front of people is worse than a missing shortcut.

Done looks like: a kittest focuses the first card, presses Down, Down, Up, Enter, and checks which
card is selected and what Enter did. Space stays GO everywhere; docs/reference/shortcuts.md says
so. Focus is visible on the card by an outline, not by colour alone. docs/perform/cues.md says
today that Up, Down and Enter work: make it true, or take it out.

## Docs & ADRs to update

- docs/perform/cues.md (the keys), docs/reference/shortcuts.md, CHANGELOG.md.

Note (2026-12-22, w4/storyboard-pill-names-the-song-part-and-keys): Written 2026-12-22, not built or run: see docs/plans/untested/storyboard-pill-names-the-song-part-and-keys.md
