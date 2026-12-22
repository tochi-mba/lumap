---
id: put-back-names-a-moved-cabinet
title: Put it back names a moved cabinet, and never repairs from a wrong camera move
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/realign.rs]
depends: []
added: 2026-12-21
---
CI at 5a1d8170 measured the 'what moved' rate at 9 of 20 and 6 of 20, where ADR 0009 states 19 of 20. After the fixes of 2026-12-21 (dot matcher tolerance, like-with-like camera measure, no still-camera guess when the room is hidden) the trials where a cabinet is pulled out still mostly end in 'scan again': the moved object and its new shadow change the strong edges the high-passed ECC relies on, so the camera move gets no answer. Worse, one trial (second run, trial 19) took a wrong 7 px camera move and then repaired the projector by 11.7 px: a wrong repair on the wall.

Make the camera measure cope with a large moved object (a robust acceptance score in shift::finalize_ecc is one way; the drift check and Projector Follow share that module), and refuse a repair when the camera move is not trustworthy. Do not loosen the 95 percent assertion in crates/lumap-vision/src/realign/rates_tests.rs.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/realign.rs` and
`realign/{dots,fit,warp,tests,rates_tests}.rs`; `finalize_ecc` in
`crates/lumap-vision/src/shift.rs` (252); the words a person reads in
`crates/lumap-app/src/editor/put_back.rs` ("The projector was bumped. Put the picture back?",
"Could not put {projector} back, so nothing changed. {reason}") and `editor/moved.rs`; the
decision is ADR `docs/adr/0009-bumped-put-it-back.md`.

UI/UX: a wrong repair on the wall is the worst outcome here, worse than "scan again".
- When the camera move cannot be trusted, nothing moves, and the person reads why and what to
  do: "Something big in the room has moved (a cabinet, a door), so lumap cannot tell how far
  the projector moved. Nothing was changed. Scan again." with the "Scan again" button.
- When lumap can name what moved, it says so in the room's words: "The cabinet on the left has
  moved; the projector has not. Nothing needs putting back." (name it by its surface's name,
  else by where it is).
- A repair stays one undo step and is still asked for first, as today.
- During a live show today's rule stays: "A show is running: stop it, then put the picture
  back."
- For an expert: the measured camera move and its score in the log and `/lab/projector_check`.
- Guide: `docs/rig/alignment.md`; the ADR's stated rate; CHANGELOG line under fixes.

Done looks like: `realign/rates_tests.rs` passes at 95 % without being loosened, with the
cabinet trials counted; a new test reproduces the wrong 7 px camera move (the second run's
trial 19) and asserts no repair is offered; an app test (`put_back_tests.rs`) reads the "nothing
was changed" sentence for an untrusted move.

Size: one change. It touches what can hurt (a repair on the wall): it needs a reviewer who did
not write it.

## Left after the change of 2026-12-22 (docs/plans/untested/put-back-names-a-moved-cabinet.md)

- Prove it: both rates runs at 19 of 20, and the new tests, in CI.
- Say what moved in the room's words (`sentence` in `crates/lumap-app/src/editor/put_back.rs`):
  "The cabinet on the left has moved; the projector has not. Nothing needs putting back."
- A wide cabinet (in the port over a quarter of the picture, 1.2 to 1.6 m of 2.4 m) can win three
  tiles in four, and the picture is still moved wrongly: 15 of 986 drawn rooms with cabinets of
  many sizes, by up to 10 camera pixels. One more there was a small cabinet at a correlation of
  0.93 with the measure under a camera pixel; the still dots (`still_projector` in
  `realign/fit.rs`) would refuse it if they were read at any correlation, not only under 0.75.
- For an expert: the measured camera move and its score in the log and `/lab/projector_check`.
- Projector Follow and the drift check read `shift::ecc_homography` without the vote of
  `realign/room_vote.rs`: check whether a moved cabinet misleads them too.
- A knocked camera is still sometimes measured a little wrong and the rest put on the
  projector (1 room in 72 in a port of the rates bench: 6 projector pixels at correlation 0.95).

## Docs & ADRs to update

docs/adr/0009-bumped-put-it-back.md, docs/rig/alignment.md

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: fixed in PR 65 (realign/fit.rs: camera trust, a moved object read before any projector fit, still-projector rule, implausible fits refused). Not run: keep this open until CI shows 19 of 20 in both runs. Left: realign_from_white_black has no trust check.

Note (2026-12-22, crew4-put-back-names-a-moved-cabinet): Written 2026-12-22, not built or run: see docs/plans/untested/put-back-names-a-moved-cabinet.md
