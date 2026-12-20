---
id: gpu-parity-proved-where-shows-run
title: GPU against oracle is required on Windows, and the goldens cover what they miss
status: open
priority: 2
area: render
files: [crates/lumap-render/tests/golden.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (render). Parity is required only on lavapipe (ci.yml 179-186; golden.rs 64-73 skips silently): set LUMAP_REQUIRE_GPU=1 on the Windows job if it finds an adapter. tests/proptest_robustness.rs 17-60 uses only axis-aligned rectangles, passes when the scene fails to build and never runs the GPU: four free corners, GPU comparison, assert on failed warps. Thresholds::GPU lets 1 percent of pixels be arbitrarily wrong and every golden is 256x144 (compare.rs 58-70): bound contiguous over-tolerance pixels and add one 1920x1080 case. No GPU-vs-oracle case for sharpen without linear light, mirrored meshes, night filter and sliver, sketch overlays.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
