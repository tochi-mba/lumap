---
id: lens-from-two-scans-on-one-spot
title: Two scans from one spot give the camera's focal length
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/stereo_pose.rs,crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---

Two scans with the camera turned a little and hardly moved give no depth, but they can give its focal length and lens bend, which NotKnown::SameSpot throws away. Tried while the free projector went into the two-scan solver and left out, because it was wrong and sure of itself: with two unrelated cameras 1 to 15 cm apart and 3 m from the wall, about a third of the fits gave a focal length 20 to 300 percent off, some with a stated error under 3 percent. Starting from a pure turn made it worse. What should help: one shared focal length when both scans came from the same camera, the lens bend held from elsewhere, and giving nothing unless several starts agree. Test: turned 5 degrees and moved 1 percent of the distance gives the focal length within 2 percent over many noise seeds, and a projector moved between the scans is refused.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-lens-from-two-scans-on-one-spot.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
