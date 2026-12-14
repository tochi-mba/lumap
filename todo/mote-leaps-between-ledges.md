---
id: mote-leaps-between-ledges
title: Mote leaps across the gaps when it roams every ledge
status: open
priority: 3
area: interactive
files: [crates/lumap-core/src/pet.rs, crates/lumap-sources/src/pet.rs]
depends: []
added: 2026-12-14
---
Roam every ledge chains the scanned ledges into one path, so between two ledges Mote walks across the gap through the air. Mark the joins (a per-waypoint flag or a list of gap indices in PetConfig, serde default) and have placement() report a leap there so the renderer uses the Leap pose. Done: a pure test of placement over a two-ledge path showing a leap in the gap, and the pet renderer test updated.
