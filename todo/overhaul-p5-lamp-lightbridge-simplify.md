---
id: overhaul-p5-lamp-lightbridge-simplify
title: Merge overlapping LampMode/AmbientLampMode selectors and unify Light Bridge anchors
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/light_bridge.rs, crates/lumap-core/src/light_bridge.rs, crates/lumap-core/src/haptics/mod.rs, crates/lumap-session/src/state/game.rs]
depends: [overhaul-p5-ambient-studio-presets]
added: 2026-12-12
---
Simplify Room Lamp setup and align Light Bridge visuals with Ambient pieces, solar time, and beacon readiness.

What & Why:
- Users must configure two separate overlapping dropdowns (`LampMode` AND `AmbientLampMode`) plus `Shade` vs `ambient_rgb` (`lamp_ui.rs:73-165`); Light Bridge animates hardware LEDs even when `controller_location` is `None` (`haptics.rs:573`); surface anchors ignore active `ambient.pieces` (`editor/light_bridge.rs:35-45`); `day_cycle_rgb` ignores `SunSchedule::Solar`; clicking a color chip while not in `Manual` mode gets overwritten next frame (`live_camera.rs:535`).

Changes:
1. Merge `LampMode` + `AmbientLampMode` in UI into one 4-tile **Controller Lamp** card (`Follow Show`, `Ambient Glow [Fixed / Solar Sun]`, `Light Bridge`, `Off`) with hoverable priority badge (`Blackout > Game > Notification > Show > Ambient > Manual`).
2. Feed active ambient pieces as Light Bridge surface anchors, gate full projector-to-LED orbital animation on `controller_location.is_some()` (showing a crisp `"1. Controller OK -- 2. Locate in beam [Locate now]"` readiness banner), sync `DayCycle` with `today_sun()`, and auto-switch or inform clearly when picking a manual color chip.

Done looks like:
- Unit/UI tests for merged 4-tile selector round-trip, Solar `DayCycle` color curve, Ambient-piece Light Bridge anchors, and locating readiness banner.
