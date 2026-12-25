---
id: the-finder-sees-every-face
title: The scan finds the faces it now misses: six drawn ones in ten
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/scan_bench/score.rs]
depends: []
added: 2026-12-22
---
cargo xtask scan-bench, rooms 1 to 40, on 2026-12-21: with a phone camera the finder outlines 39.1 % of 128 faces that are large, in sight and lit, 57.8 % with a perfect camera, and leaves 21 false sides a room. Sides it does find are good (middle error 0.38 camera px). So finding is the weak half, not placing. A guess to check first: grouping by colour breaks on pale paint and uneven light. First make sure the bench is fair: look at ten missed faces by eye and say why each was missed. Then fix the largest cause, and give the table before and after with the same rooms.

Where it lives (checked 2026-12-22): the finder is crates/lumap-vision/src/find/; the bench is
crates/lumap-vision/src/scan_bench/ (score.rs) run by `cargo xtask scan-bench`; what the finish
sheet offers comes through crates/lumap-session/src/scan/map_room.rs (`places`) to
crates/lumap-app/src/editor/panels/scan/mapped.rs and scan/done.rs; UI tests in
crates/lumap-app/src/editor/ui_tests/map_room_tests.rs. The new finder is on the local branch in
the notes below, not in this tree.

Done looks like: the bench table before and after on the same rooms 1 to 40, in the change; the
ten missed faces and why, in the change; the owner's tuned room still gives the door first; the
finder takes under 2 s at 1280x720 (the note says 2.2 to 3.9 s today: that is not done); the
wiring in the second note is in (`map_room.rs`, `done.rs`) and a UI test on a synthetic scan
shows the new rows under *More found* and the words for an empty result; an independent reviewer
has read find/worth.rs.

UI/UX: the person sees more of their room offered after a scan and fewer odd shapes. Nothing new
to press. The finder runs on a worker, never on the drawing thread; while it runs the finish
sheet says "Looking for things to light..." and stays usable. If it finds nothing: "lumap found
nothing to light. Turn the room light down and scan again, or draw a surface yourself." with
both buttons. If it takes over 4 s the sheet shows what it has so far. No scores on screen.
Guide: docs/rig/scan.md; CHANGELOG line with the measured numbers.

Size: the finder is one change with a reviewer; the speed and the "bricks" patch named in the
note are a second.

## Docs & ADRs to update

docs/plans/one-scan.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/finder at a0eb8577 in the repository at the clone on the owner's PC (not pushed, not in PR 65). The new surface finder: was waiting for one last build (lumap-session example surface_score, copied as surface_score5.exe) to prove its final rules, then removes the example. Script numbers on drawn rooms: 90 to 98 of 117 faces in the first six offers with 4 to 23 extras; the owner's tuned door stays. Closes with it when merged: one-line-for-each-side, corners-from-crossings, ten-surfaces-worth-having, object-tree. Independent review wanted (it changes what a scan offers).  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, lumap-todos): 2026-12-22 later: finished by its agent at refs/heads/todo/finder 24697001 (example removed; the head itself not compiled, clippy and tests never run). Drawn rooms: old 50 of 128 faces with 170 extras in 12 offers; new 102 of 128 with 34 extras in the first six, 113 in 12. Owner's tuned room: door first (corners 4 to 13 projector px off), right wall third, doorway fifth; before, an empty list. Too slow: 2.2 to 3.9 s at 1280x720 (limit 2) on a busy PC. Missed in the tuned room: left wall, lamp, arch header, the door's two panels; the kitchen scan still gives small neighbouring shapes. To wire in: map_room.rs doubt() returns Unsure from scan.found_first on; done.rs puts rows from found_first under More found and shows scan.found_nothing words when empty. Review first: find/worth.rs limits, from_camera (now inverts the map), the box-room, room_model and data_tests tests. Closes this to-do only; keep ten-surfaces-worth-having and planes-that-count-themselves; add finder speed and bricks as one patch. Pictures: Downloads/lumap visuals/scan-audit/finder-1 (the -five ones are final).

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
