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

## Docs & ADRs to update

docs/adr/0009-bumped-put-it-back.md, docs/rig/alignment.md

Note (2026-12-21, claude/lumap-todos-1f7576): 2026-12-21: fixed in PR 65 (realign/fit.rs: camera trust, a moved object read before any projector fit, still-projector rule, implausible fits refused). Not run: keep this open until CI shows 19 of 20 in both runs. Left: realign_from_white_black has no trust check.
