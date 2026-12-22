---
id: beam-main-camera-may-watch-too
title: Any camera that scanned the projector may dim the beam, the main one too
status: open
priority: 2
area: vision
files: [crates/lumap-app/src/editor/beams.rs, crates/lumap-session/src/beam.rs, crates/lumap-app/src/editor/panels/steps/beam_ui.rs, crates/lumap-session/src/scan/times.rs, crates/lumap-app/src/editor/ui_tests/beam_tests.rs]
depends: [beam-three-ways-by-delay]
added: 2026-12-22
---
Item 4. Only a *Second view* may (beams.rs:38, beam_ui.rs:12), though an *Audience view* is scanned too (scan/multicam.rs). Two cameras on one projector are done already: `both` lets the darker answer win.

The main camera's scan is `ScanData` itself, not an `AuxScanView`: `SideView::new` needs to take either. It holds no lag; scan/times.rs keeps one for each camera. The main camera has no slot with a `beam_dimming` tick: it needs an optional field in the show file (serde default), which is a built change. The main camera is often held by a scan or a check, and the wall then dims: the card says so.

Beside the projector a body hides its own shadow, so a white shirt can pass for the wall (in_the_light.rs says this): better after shadow-body-or-only-dark, and the card says 'to the side is better'.

Done looks like: a UI test with one main camera, scanned, dims somebody; one with two cameras shows the darker answer.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`, `docs/rig/several-cameras.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
