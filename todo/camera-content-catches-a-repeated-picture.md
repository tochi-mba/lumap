---
id: camera-content-catches-a-repeated-picture
title: Camera content notices a stream repeating one picture
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/camera/reopen.rs]
depends: []
added: 2026-12-21
---
Left from frozen-camera-and-screen-capture-restart (2026-12-21). Camera content now reopens a stream that sends no new picture for 10 s, but not one that repeats the identical picture; the hub's Stuck does, with a back-off of its own (8 s to 60 s). Share one rule. Also: a probe started in the seconds while lumap is opening an action camera is not short-circuited (actioncam::life says NotAsked).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
