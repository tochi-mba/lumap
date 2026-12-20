---
id: gpu-time-in-heartbeat
title: The heartbeat says how long the graphics card took
status: open
priority: 3
area: perf
files: [crates/lumap-render/src/gpu.rs]
depends: []
added: 2026-12-20
---
The flight recorder knows lumap's own time by part and by source but not the card's. wgpu timestamp queries were left out because they need a device feature and a readback. Try them behind a feature check on the projector pass only, read two frames later, with no change to a rendered pixel (gpu_matches_software_oracle stays green). Done when the heartbeat carries gpu_ms where the adapter has the feature and says so where it has not.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
