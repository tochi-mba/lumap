---
id: ten-more-room-effects
title: Ten more room effects that use the real shape of the room
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21: ten new room effects, out of the ordinary, each built on what the scan knows of the real room (its edges, faces, depth, corners and things), not generic patterns. Each is reachable where the other room effects are, has its settings, tests and a line in the guide, and never draws along the border of the projector's picture (see beam-border-is-not-a-room-edge).

## Docs & ADRs to update

The room effects page of the guide and docs/design/library.md.
