---
id: gpu-parity-property-test-four-corners
title: The property test turns four free corners, compares the GPU with the oracle, and fails when a warp does
status: open
priority: 2
area: render
files: [crates/lumap-render/tests/proptest_robustness.rs]
depends: []
added: 2026-12-22
---
Split from gpu-parity-proved-where-shows-run (2026-12-22), whose CI part and missing cases are done.

crates/lumap-render/tests/proptest_robustness.rs draws only axis-aligned rectangles (x0, y0, x1, y1), passes when Scene::build fails, and never runs the GPU.

Done looks like: four free corners; each scene that builds is drawn by the GPU too and compared with software::render_at under Thresholds::GPU (tolerances are never loosened: a mismatch is a bug in one renderer); a surface whose warp cannot be built fails the test unless its corners really have no homography, and the test says which those are; LUMAP_REQUIRE_GPU=1 makes a missing adapter a failure, as in tests/golden.rs. Make one GpuContext for all cases, not one a case. No UI.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
