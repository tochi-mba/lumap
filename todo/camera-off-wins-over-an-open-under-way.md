---
id: camera-off-wins-over-an-open-under-way
title: A camera turned off can never be opened by a start already under way
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/mod.rs]
depends: []
added: 2026-12-21
---
A camera turned off in lumap could be opened again by an open that had begun before the turn-off. 383b78b6 checks again just before opening, which narrows the window and cannot close it: the open itself takes time and the turn-off can land during it. Close it for good: an open that finishes after its camera was turned off is closed at once and never handed to a user, and a test holds an open in flight across the turn-off. This is a privacy rule: off means no stream.

## Docs & ADRs to update

docs/reference/troubleshooting.md if the wording on turning a camera off changes.
