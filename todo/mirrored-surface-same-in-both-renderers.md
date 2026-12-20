---
id: mirrored-surface-same-in-both-renderers
title: A mirrored or folded surface draws the same on the GPU and in the oracle
status: open
priority: 2
area: render
files: [crates/lumap-render/src/gpu_draw.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (render). The oracle draws a mirrored or folded surface and the GPU drops it (gpu_draw.rs 401-404 against software.rs): black on the wall, visible in --software, the wall check and the shadow expectation. One behaviour in both (the pipeline already has cull_mode None), plus a golden.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
