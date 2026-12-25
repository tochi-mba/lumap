---
id: beam-camera-lost-is-thirty-percent
title: When the camera that watches the beam is lost the wall goes to 30 % and the card says so
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/beams.rs, crates/lumap-session/src/beam.rs, crates/lumap-app/src/editor/panels/steps/beam_ui.rs, crates/lumap-app/src/editor/ui_tests/beam_tests.rs]
depends: [beam-over-the-window-dims-by-share, beam-light-comes-back-softly]
added: 2026-12-22
---
Item 8, decided in D1. Today the wall goes black (`dark()` in beams.rs `judge_beam`): camera stopped, frozen, held off, turned, scan loading, nothing judged yet.

This is the one part that gives more light than today, by the owner's decision, so say it in the commit. It is for a camera that is LOST. A place where somebody was seen when it was lost stays dark for `Hold`'s wait, and before the first judgement ever and while the scan loads it stays dark (nobody decided otherwise).

The card: 'The camera stopped, so lumap cannot see people. The picture is dimmed to be gentle. Fix the camera or turn dimming off.' with *Retry camera* and *Turn dimming off*. In the editor only, never on the projector. Following a face does not exist yet; its to-do stops it by reading the same state.

Done looks like: ui_tests/beam_tests.rs `a_person_in_the_beam_is_kept_dark_and_so_is_everything_when_the_camera_stops` says 30 % where it said nothing, with a comment naming D1, and one more test: the place where somebody stood stays dark. beam-dimming-on-the-real-rig checks it on the wall.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
