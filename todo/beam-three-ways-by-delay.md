---
id: beam-three-ways-by-delay
title: A late camera dims the whole picture while people walk, and its card says how late it is
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-app/src/editor/beams.rs, crates/lumap-app/src/editor/panels/steps/beam_ui.rs, crates/lumap-app/src/editor/ui_tests/beam_tests.rs]
depends: [beam-patch-as-wide-as-the-camera-is-late, beam-light-comes-back-softly]
added: 2026-12-22
---
Item 3: under 0.25 s the shape goes low; 0.25 to 1 s the shape for somebody who stands, the whole picture to 30 % while anybody moves; over 1 s the whole picture to 30 % while anybody is in the beam. An unmeasured lag counts as over 1 s. Where the shape would be dark it stays dark in every way: the 30 % is for the rest of the picture, so nobody gets more light than today.

The card's line is the plan's sentence with the measured delay. Choosing is a pure function of the lag, tested at 0.1, 0.6, 1.6 s and unmeasured. `STALE` (1 s since the judgement) is not the lag: keep both.

Done looks like: that test; a beam test at each lag with somebody walking; the UI test reads the three sentences.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
