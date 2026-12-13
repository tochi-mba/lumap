---
id: ux-clarity-stage-and-wallsim
title: Stage view and offline Wall Sim: clear assign and drag flow, tooltips, an Options button
status: open
priority: 2
area: canvas
files: [crates/lumap-app/src/editor/stage.rs]
depends: []
added: 2026-12-13
---
Stage: the monitor hover should name the projector that will land there; allow drag from the unplaced dock; label overlaps ("Overlap 384x1080 px"); scroll the dock instead of silently cutting off extra projectors (stage.rs:411-413). Wall Sim (wall_sim.rs): tooltips on Simulated/Raw/Wipe/Optics/Lamp; rename Lamp to Controller glow and Optics to Blur and shadows; an Options button exposing the presets that are right-click only today; disable the touch sim in Wipe mode, where the divider drag swallows it (wall_sim.rs:560-571); add BARE WALL / PROJECTED labels to the horizontal wipe; a resize cursor on the grip.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
