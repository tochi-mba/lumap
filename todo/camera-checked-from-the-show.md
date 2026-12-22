---
id: camera-checked-from-the-show
title: During a show lumap knows from the show itself that the camera still sees the wall
status: open
priority: 3
area: vision
files: [crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/follow.rs]
depends: [projector-moved-seen-without-white]
added: 2026-12-15
---
The last part of the camera check. The store of what was shown when belongs to
what-the-camera-should-see; projector-moved-seen-without-white uses the same store for another
question, so do the two one after the other.

During a show.

Nobody gets a patchwork during a show, and never without a click outside a scan. In this order:

1. **Keep the last answer** if nothing has changed.
2. **Read it from the show.** lumap knows what it is sending. Ten times a second, keep the average
   brightness of the same 6 x 4 squares of the outgoing picture, and of 32 x 18 spots of the
   camera. Over 20 to 60 s, compare them at the known delay, the same arithmetic with the show as
   the rhythm. With a scan, use the picture the camera *should* see, which the shadow effects
   already work out (`room/shadows.rs:expectation`). Two tasks need the same few seconds of "what
   was projected when": `catch-a-still-shadow` and `projector-moved-seen-without-white`. Build
   that memory once. It can confirm quietly. It may only cast doubt after 60 s of a picture that
   really changed, and then only as a small mark with the words "May have moved" in the pill's neutral tone (no amber: Signal and live are the only colours, D8), never a message over the show.
3. **Wait.** A still or dark show says nothing, so the pill stays **Not checked** and the check is
   offered when the show ends.

**Done when.** With a made-up camera 1.5 s late and a moving look, the answer is confirmed within
60 s; a camera turned to the sofa casts doubt after 60 s and never before; a still or dark show
says nothing at all; no message ever appears on the wall.

**Size:** medium. **Value:** 3. **Sure:** 3.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `expectation` is in
`crates/lumap-session/src/room/shadows.rs` (about line 112);
`crates/lumap-session/src/follow.rs`; the camera check a person starts is
`crates/lumap-session/src/sighting.rs` with `crates/lumap-vision/src/sighting/`; the guide
is `docs/rig/camera-check.md`. `catch-a-still-shadow` and `what-the-camera-should-see` are no longer on the list (done or
renamed); `projector-moved-seen-without-white` is on it and wants the same store of "what
was projected when": build the store once, in whichever is taken first, and say so in the
other. `camera-expectation-off-frame-loop` moves the expected picture off the frame loop:
do not add a new drawing on the frame loop here.

Done looks like, added: the four cases in "Done when" are tests with the fake camera driven
through the session's own frame step, not a hand-built comparison. A UI test in
`ui_tests/camera_tests.rs` sees the pill's words for each state and that no notice, card or
dot is ever drawn into a projector's picture (render the output and compare with the show
alone).

UI/UX:
- Where: the camera pill in the top bar and the camera's row on the **Camera** card. Three
  readings in words: "Sees the wall" (confirmed), "Not checked" (still or dark show),
  "May have moved" (doubt).
- "A small amber dot" must not be colour alone and amber is not in the palette (signal is
  the only accent, live is for show mode and danger): use the pill's neutral tone with the
  words "May have moved" and a small mark with a name a screen reader hears.
- Doubt never interrupts: no sound, no pop-up, nothing on the wall. After the show ends,
  one line offers the real check: "The camera may have moved during the show. *Check it
  now*".
- An expert sees the agreement number and the delay used in the pill's hover.
- Blackout and a dark show count as "says nothing", never as doubt.
- It costs under 0.2 ms a frame (24 and 576 averages, ten times a second): measure with
  the status line's cost readout and write it down.
- Docs: `docs/rig/camera-check.md` (a paragraph "During a show"), not
  `docs/get-started/window.md`; CHANGELOG.

Size: medium, one change once the store exists.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D8 decided: no amber dot; the doubt is a named mark and words in the pill's neutral tone (danger-looks-like-danger-and-one-live-colour owns the colour rule). Audit U11: projector-moved-seen-without-white builds the same 'what was projected when' memory; build it once, see there.
