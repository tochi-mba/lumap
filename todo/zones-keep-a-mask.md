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

Where it lives (checked 2026-12-22): `MotionDetector::zone(poly, sensitivity)` in
crates/lumap-vision/src/motion.rs tests each pixel against the outline on every call; the worker
that calls it is crates/lumap-session/src/vision.rs; zones are drawn in
crates/lumap-app/src/editor/panels/steps/watch.rs. `one-camera-desk` is no longer on the list.

What a person notices: on a slow laptop with several zones the camera worker falls behind and
everything that follows the camera feels late. After this it does not.

UI/UX: No new UI: nothing to press and no new words. Two things a person could notice, to get
right:
- A zone must fire as it did. At most 10 looks a second adds up to a tenth of a second before a
  zone answers. That is fine for "somebody is on the sofa" and must be measured for "blackout
  while held": the test compares when a zone fires before and after, not only what it reads.
- A thin zone (a doorway line) on a picture 160 wide may be under two pixels wide. Such a zone
  keeps the full-size picture, or the person is told when drawing it: "This zone is too thin to
  see reliably. Make it wider."
The time each job takes is published for the expert (the log or the camera's details), not put
on the main screen. The guide page for zones is docs/interactive/zones-and-gestures.md; the
docs list below names docs/get-started/window.md, which this does not change. CHANGELOG only if
a measured speed-up is worth saying.

Done looks like, added: a test with a thin zone; a test that moving a zone's corner or changing
the picture's size rebuilds its mask and nothing else does (a counter); the worker's timing
read through the real worker in a session test.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-zones-keep-a-mask.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
