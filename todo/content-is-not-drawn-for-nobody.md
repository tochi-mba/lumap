---
id: content-is-not-drawn-for-nobody
title: Pictures for a projector whose window is closed are not drawn
status: open
priority: 3
area: render
files: [crates/lumap-session/src/state/editor_ops.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 (about line 103): content is still drawn for a projector nobody can see. Measure first what it costs.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked): in `crates/lumap-session/src/state/editor_ops.rs` about line 103
the set of sources to poll is built from every surface that is `visible` with `opacity >
0`, whatever projector it is on and whether that projector has a window. Projector windows
are `crates/lumap-app/src/editor/outputs.rs`. Other things also look at a surface's
picture and must still get it: the editor's canvas, thumbnails (`thumbs.rs`), Wall Sim,
recording, the phone remote's preview, the lab and the companion's view.

What is wanted, in plain words: a film or an effect on a projector that is unplugged or
whose window is closed still costs time every frame. Stop drawing it when truly nothing
shows it.

Done looks like:
- First a measurement, written into this file: frame time with a heavy source (a 1080p
  film and a room effect) on a projector with no window, against the same show without
  that surface, from the status line's cost readout. If the cost is under 0.5 ms, close
  the task with that number and change nothing.
- Otherwise: a test with two projectors, one without a window and not on the canvas: its
  sources are not polled. Open the window, select it on the canvas, open Wall Sim, start
  a recording, or ask from the lab: each makes it drawn again in the next frame.
- A film nothing shows keeps its clock (it already "rests and comes back where its clock
  is"): a test that it resumes at the right second, not at the start.
- Cues that fade such a surface in still work: the first shown frame is fresh, not a
  stale picture.

UI/UX: nothing to press. The risk is what a person would see if this is wrong: a black or
frozen frame for a moment when a projector window opens, when they click another
projector on the canvas, or at GO. So: the first frame after anything starts to show a
source must be a new one (test it), and thumbnails in the Library and Layers list must not
go blank. In a show with every window open nothing changes at all.

Docs: none; CHANGELOG under Changed only if the measured gain is worth a line.

Size: one change.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
