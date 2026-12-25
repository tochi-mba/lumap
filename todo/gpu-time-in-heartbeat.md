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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Why:** when a show stutters, the log says how long lumap's own work took but not how long the graphics card took, so "the card is too slow" cannot be told from "lumap is too slow".

**Where it lives:** the renderer is crates/lumap-render/src/gpu.rs; the heartbeat and the `frame.slow` line are written by crates/lumap-app/src/editor/flight.rs and described in docs/developers/logs.md ("The heartbeat") and docs/adr/0014-flight-recorder.md. `gpu_ms` and `TIMESTAMP_QUERY` were not found by grep in crates/: nothing of this exists yet.

**UI/UX:** no new control. What a person (a helper reading a report) sees:
- The heartbeat gains `gpu_ms` (a number) where the card can tell, and `gpu_ms_known: false` where it cannot, so a missing number is never read as zero.
- `frame.slow` gains the same, so the line says in one place whether the card or lumap was late.
- docs/developers/logs.md explains both in a sentence each, with what a normal value is on the laptop.
- No cost during a show: the query is read two frames later and never waits. Measure the frame time with and without it and put both in the pull request.

**Done looks like:** a test with lavapipe (where the feature may be missing) proves the "not known" path; where the adapter has the feature, a test renders three frames and finds a `gpu_ms` over zero in the heartbeat's JSON read back from the file; `gpu_matches_software_oracle` unchanged; CHANGELOG.md only if a person would notice (probably not).

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.

Note (2026-12-22, worktree-agent-add2f20a8220c5c52): Written 2026-12-22, not built or run: see docs/plans/untested/gpu-time-in-heartbeat.md. Left: the app's device does not ask for TIMESTAMP_QUERY yet (start-up path), so gpu_by is never 'card' there; a normal value for the laptop in logs.md; the cost with and without.
