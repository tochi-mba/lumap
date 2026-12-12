---
id: overhaul-p5-presence-manual-override
title: Wire camera PresenceFlow, Resting/Greeting modes, and Manual Override takeover guardrail
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/presence.rs, crates/lumap-core/src/ambient.rs, crates/lumap-app/src/editor/state/ambient.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: [overhaul-p5-ambient-studio-presets]
added: 2026-12-12
---
Connect dead `presence.rs` end-to-end with smart-home debounce, hysteresis, and manual-override protection.

What & Why:
- `Flow::tick_presence` (`presence.rs`) has 0 callers in `lumap-app`; `PresenceConfig` has 0 UI/OSC controls; `PresenceOutput::clock_only` and `greeting_strength` are unused; and users manually dimming or switching looks get fought by automatic schedule/circadian ticks.

Changes:
1. Feed camera motion energy & region centroid from `live_camera.rs` into `editor.ambient.tick_presence`, applying `presence_out.clock_only` and `greeting_strength` inside `with_ambient_at_with_sun` and `ambient_sound`.
2. Add a clean Presence Card in `Ambient` Studio (enable switch, fade-in greeting pulse, quiet-to-Resting delay, Resting-to-Dark debounce, lux hysteresis thresholds, and live `Active | Greeting | Resting | Dark` status badge + OSC addresses).
3. Add Apple-Home/Home-Assistant-style `Manual Override`: manual dimming or scene changes pause automated circadian/ambient changes (`"Manual override active -- [Resume Auto]"`) until resumed or after configurable vacancy expiry.

Done looks like:
- Tests driving synthetic motion into `tick_presence`, verifying `Resting` hides non-clock pieces, `Dark` triggers `RuleEvent::RoomEmpty`, and manual dimmer pauses auto schedules until `[Resume Auto]` or room vacancy.
