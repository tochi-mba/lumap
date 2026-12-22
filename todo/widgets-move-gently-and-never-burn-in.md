---
id: widgets-move-gently-and-never-burn-in
title: A widget fades in and out, moves only while it changes, and drifts so nothing burns in
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/source.rs, crates/lumap-sources/src/widget/still.rs]
depends: [widgets-words-read-from-the-bed]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run.

Something moves only while it changes (a digit turning over), and the whole widget drifts a few pixels over minutes (a few pixels a minute, slowly) so nothing burns in or looks dead. It starts by fading in and ends by fading out; today it cuts in. Music and people do nothing here.

How it fits the code: the still layer is kept whole (widget/still.rs), so the drift should move the finished picture, not the key: a drift in the key would draw the layer again at every step. Whole-pixel steps show as jumps at the size a widget has today, so do the drift between pixels. It must stay inside the 4 px margin that the tests hold dark. A digit that turns over needs redraw_key (widget/mod.rs) to run faster for the fraction of a second it turns, as it does while a photo fades. The end of a source is not told to it (FrameSource has no call for it): find what fades content out today before adding one.

Safety: nothing flashes; no place gets brighter more than three times a second by a tenth of full light, at any speed; a jump in the clock never replays the fade.

Done looks like: a test that counts rises over a minute with a digit turning every second; a test that the drift comes back to where it started and lights nothing in the margin; a test that the first and last frames are dark and every step between is small. A live show and blackout behave as with any content.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Changed.
