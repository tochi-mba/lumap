---
id: hands-no-false-signs-in-a-full-room
title: Hands: no false signs from people sitting, talking or reaching
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/fake_hand.rs]
depends: []
added: 2026-12-22
---
From the tracking audit of 2026-12-22. Hands are read 8 of 8 up to 1.5 m, 2 of 8 at 2 m and never from 2.5 m; walkers made false fists 28 %, open hands 24 %, pinches 12 %. Work is on the local branch refs/heads/todo/hands-across-the-room (1cfce37c or newer) in the repository at the clone on the owner's PC, written, never compiled. Its simulation of 200 people still gave: sitting, open hand 14.5 %; hand at the head 22 %; talking 7 % and swipes 6 %; reaching starts the pen 38 %. Goal: each under 2 % with meant signs read 95 % or better. Bench: lumap-vision example hands_bench, features hands. Wants a reviewer who did not write it.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** lumap reads hand signs through the camera (an open hand, a fist, a pinch, a swipe) and lets them do things. In a room of people who are not signing (sitting, talking with their hands, reaching for a glass, a hand at the head) it sees signs that nobody made. Each of those must fall under 2 % while a sign somebody means is still read 95 % of the time or better.

**Where it lives:** crates/lumap-vision/src/fake_hand.rs (the made hands the tests use) and the hand reading beside it in crates/lumap-vision/src/; a sign counts after `SIGN_HOLD` 0.18 s (crates/lumap-core/src/cammap.rs line 225). `hands_bench` was not found by grep in this tree (crates/lumap-vision/examples/ has follow_bench.rs and scan_bench.rs): it is on the local branch named above.

**UI/UX:** the reading itself has no screen, but a person notices three things, and they belong to done:
- A meant sign still works from the sofa: the guide (docs/interactive/hands.md) says the distance that was measured (today 1.5 m), in metres, not "close".
- When lumap is not sure it does nothing. It never guesses.
- Try your hands (panels/steps/try_hand.rs) shows what was read as a word beside the hand ("open hand", "fist"), so a person can see why a sign did or did not count.
- Signs that can do harm (Blackout, recording) are the other to-do, hands-off-switch-while-live; do not widen what a sign may do here.

**Done looks like:** the bench of 200 made people run and its table put in the pull request (sitting, hand at the head, talking, swipes, reaching: each under 2 %; meant signs 95 % or better at 1.5 m and at 2 m); the same numbers pinned by a test that can fail; the audit's real distances measured again on the rig by a person, or said to be "not measured"; a reviewer who did not write it.

**Needs the owner:** the work is on a branch on the owner's own computer and is not in this repository. It has to be pushed before anybody else can take this.

## Docs & ADRs to update

- docs/interactive/hands.md

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
