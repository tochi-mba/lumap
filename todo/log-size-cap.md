---
id: log-size-cap
title: A run of several days cannot fill the disk with its log
status: open
priority: 2
area: perf
files: [crates/lumap-app/src/logging/queue.rs]
depends: []
added: 2026-12-20
---
The flight recorder writes a heartbeat a second and has no size limit, so the .jsonl of a room that runs for a week grows without end. Roll to a second file at a size, keep the first part (how the run started) and the newest part, and say in the file that the middle was dropped; lumap logs why must still read it. Also decide whether lumap_session logs at debug by default (most show logic lives there and its debug lines are filtered out today). Done when a test writes past the cap and the verdict still names the start and the end.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
