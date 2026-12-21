---
id: beam-border-is-not-a-room-edge
title: The edge of the projector's own beam is never a room edge
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_fields/mod.rs]
depends: []
added: 2026-12-21
---
Seen by the owner on the real rig with 0.16 (2026-12-21): after a room scan, the traced outline sometimes follows the border of the projector's picture (where the light stops on the wall), and room effects then draw along that border, on the sides of the projected area. That shows the rectangle of the projector and kills the illusion. The border of the lit area is where the scan's signal ends, so it looks like a strong edge to anything that reads brightness, depth or reach.

Wanted: (1) nothing that finds room edges, outlines or surfaces takes the border of the projector's reach as one: an edge counts only when it is seen with lit, decoded wall on both sides, or well inside the picture; places within a margin of the reach border are 'unknown', not 'edge'. (2) Room effects never draw along the border and fade to nothing before they reach it, so the picture has no visible rectangle whatever the effect. (3) A scan that already has such edges stored opens without them (or they are ignored when read), so the owner does not have to scan again.

## Docs & ADRs to update

docs/rig/scan-details.md (what counts as an edge), the room effects page (effects fade before the border of the picture).
