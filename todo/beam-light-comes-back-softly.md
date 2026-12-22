---
id: beam-light-comes-back-softly
title: Light that was held off somebody comes back over half a second, never in one step
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-session/src/beam_tests.rs, crates/lumap-app/src/editor/beams.rs]
depends: [beam-over-the-window-dims-by-share]
added: 2026-12-22
---
Item 6 of the plan. Today a raster value goes from 255 to 0 in one frame (beam.rs `raster`, `dark`), for one place after `Hold` and for the whole wall when a late camera's picture arrives.

Dark comes at once; light rises from dark to full in no less than 0.5 s, for each place, on the frame clock (not the camera's, which may be late). It is a pure function over the last raster, the wanted one and the seconds since, in a file of its own; `tick_beams` keeps the last raster of each projector. While somebody was seen in the last 10 s, the show's own jump to white is slowed the same way.

Take care: item 1's 'light returns 0.3 s after the shadow is gone' lets a detection that flickers switch the light 3.3 times a second. Whatever replaces `Hold` must keep three a second for each place: test it with a detection that alternates on every camera picture at 30 a second.

Done looks like: that test, a rise measured at 0.1 s steps, and a UI test in which the camera's picture comes back and no frame jumps more than a fifth.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
