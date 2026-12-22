---
id: hands-are-slow-and-the-covered-lens-are-said
title: Say when hands are read slowly, and that a covered lens is not a dark room
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/hand_sight.rs, crates/lumap-session/src/vision.rs, crates/lumap-app/src/editor/panels/hands_pill.rs]
depends: []
added: 2026-12-22
---
Part 4 of hands-off-switch-while-live.

**Hands are slow:** how fast hands are read (fps in the camera's report, vision.rs) is shown only by the lab, and HandSight has no state for it. Wanted: a state "Hands are slow: signs may come late", in Try your hands and on the Hands switch of a live show (panels/hands_pill.rs), said in words, not by colour alone. It must not flicker: it comes and goes only after a few seconds, as the other lines of HandSight do.

**A covered lens:** it is called a dark room today. Wanted: "The camera sees nothing: is the lens covered?" when the picture is black and even all over, and a dark room when it is dark with something in it.

**Done:** unit tests of HandSight for both and for the wait before each; a UI test that the switch says it; a rig check with a hand over the lens and with the lights off. vision.rs may be held by another crew: check first.

## Docs & ADRs to update

- docs/interactive/hands.md, docs/ordinary-names.txt for new names on screen, a try-out line in tryout/try-your-hands-on-the-rig.md. No ADR expected.
