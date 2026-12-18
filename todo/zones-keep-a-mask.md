---
id: zones-keep-a-mask
title: Zones are measured on a small picture with a mask kept for each
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-session/src/vision.rs]
depends: []
added: 2026-12-15
---

MotionDetector::zone tests every pixel of the camera's picture against the zone's outline for every picture. Left over from one-camera-desk: keep a mask per zone until its outline or the picture's size changes, and look for motion on a picture 160 wide, at most 10 times a second. Presence alone is already read 5 times a second. Done when a test shows the same readings as before on both sizes and the worker publishes how long each job takes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-zones-keep-a-mask.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
