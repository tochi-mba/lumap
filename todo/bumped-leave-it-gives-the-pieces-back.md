---
id: bumped-leave-it-gives-the-pieces-back
title: Bumped projector: 'Leave it where it is' leaves the pieces lit, not hidden
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/follow.rs, crates/lumap-session/src/follow/realign.rs, crates/lumap-app/src/editor/live_gamepad.rs, crates/lumap-app/src/editor/panels/follow_wizard.rs, crates/lumap-app/src/editor/follow_run.rs, docs/rig/alignment.md]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second readers of crew 3's changes; checked by reading the code then, nothing was run.

**What is true today.** When the position check finds a big slide, `follow.rs` (408 to 431) hides every ambient piece on that projector with an edit (`piece.visible = false`) and asks *The projector was bumped. Put the picture back?* *Put it back* and *Apply redesign* show the pieces again. *Leave it where it is* only drops the question (`editor/live_gamepad.rs` 395 to 397): the pieces stay hidden until somebody opens each one under Ambient and ticks *Piece visible*. The test `a_big_slide_stops_the_pieces_and_asks_through_the_redesign_prompt` (`follow_run.rs` 588) presses the button and never looks at the pieces.

The button and the guide say the opposite: the hover is "Dismiss this alert and leave surfaces where they are" (`follow_wizard.rs` 178), and `docs/rig/alignment.md` 90 says it "leaves everything as it is". A page `docs/ambient/position-check.md`, which describes the need to tick *Piece visible*, waits in crew 3's proving lane and is not on this branch: when it lands, it changes with this.

**A second fault in the same lines.** The list of pieces to hide takes in pieces the person had hidden already, so *Put it back* and *Apply redesign* show those too (`follow/realign.rs` 378).

**What a person meets.** They moved the projector on purpose, or do not mind, and press the button that says nothing will change. The wall goes on without its pieces, and nothing says why or how to get them back.

**Is it meant?** Read as a question of behaviour, there is a reason to hide them WHILE the question stands: the picture lands in the wrong place. There is none once the person has answered "leave it". Taken here: the answer gives back what the question took. Whoever holds the owner's ear can overturn it; then the button and the guide must say "Leave it, pieces hidden", with a way to show them all at once.

**Done looks like.** *Leave it where it is* shows again exactly the pieces the question hid, where they were, and no surface moves. Pieces hidden by the person before stay hidden, after all three answers. Hiding and answering leave Undo making sense: one Undo never brings back a wall with the pieces gone. Closing lumap, or opening another show, while the question stands does not leave the pieces hidden in the saved room or show.

**How it is proved.** Through the app with the made-up camera, as the test above does: two pieces, one hidden by hand; a big slide; press *Leave it where it is*; the first piece is visible, the second is not, and the corners have not moved. The same two pieces after *Put it back* and after *Apply redesign*. One test saves and opens again while the question stands.

**UI/UX.** The button keeps its name. The bar says what is happening while it asks: "The pieces on <projector> are hidden until you choose." The pieces come back as softly as the scene brings them, never in a flash, and under Blackout nothing lights.

**Dangerous kind: yes** (it puts light back on a wall, and writes to what is saved and to Undo). Build it, run it, and have it read by somebody who did not write it before it lands.

## Docs & ADRs to update

- `docs/rig/alignment.md`, "When the projector moves later": what each choice does to the pieces. The same paragraph says lumap checks every three minutes; the code waits ten (`WATCH_EVERY`, `follow.rs` 34): correct it.
- `docs/ambient/position-check.md`, once it is on the branch.
- `CHANGELOG.md` under Fixed, and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`.
- ADR: none expected; `docs/adr/0009-bumped-put-it-back.md` gets a line if it says what the third choice does.
