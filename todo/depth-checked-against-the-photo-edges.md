---
id: depth-checked-against-the-photo-edges
title: Depth from two scans is checked against the photo's straight edges
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/stereo_pose.rs,crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---

The two-scan solver judges itself by how sure the fit is and by every point lying in front of both cameras. A check from outside is missing: the direction of each face against the straight edges the photo shows on it, refused when they are over 3 degrees apart. It needs the photo's long lines, which face each lies on, and the upright and level directions they share. Until then a wrong answer the fit is sure of would not be noticed.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-checked-against-the-photo-edges.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
