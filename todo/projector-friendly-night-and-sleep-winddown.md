---
id: projector-friendly-night-and-sleep-winddown
title: Evening wind-down mode shifts all walls to warm amber, drops projector glare and dims smoothly into sleep
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-render/src/scene.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-17
---
Projectors fill a bedroom or living room with harsh cool blue-white light late at night, and even a bright companion bubble or weather card feels blinding once overhead lights are off. A true room-scale OS needs a built-in circadian wind-down that protects night vision and settles the whole room toward sleep.

The plan: Global warm-amber colour shift, peak-luminance ceiling, and calm stillness fade into sleep.

**What:** An Evening / Bedtime wind-down mode (toggled manually from the phone remote, bedside wall button, or companion "goodnight", OR scheduled automatically between evening wind-down and sleep times via `#[serde(default)]` settings in `.lumap.toml`):
1. Warm-amber colour temperature ramp across all projected surfaces in `crates/lumap-render/src/scene.rs`, attenuating blue channels without breaking dark masks or black levels.
2. Hard peak-luminance cap so bright companion cards, clocks, notifications, or widgets cannot spike pure `#FFFFFF` white glare in a dark room.
3. Suppresses jarring transitions (snaps become slow crossfades, flashes clamped).
4. Optional auto-sleep settle: after configurable stillness in the bedroom/bed zone, smoothly dims all surfaces to Blackout (or keeps a tiny low-glare floor/door orientation sliver).

**Files:** `lumap-core/src/project/mod.rs` (`#[serde(default)]`), `lumap-render/src/scene.rs`, `lumap-session/src/state/ambient.rs`, `lumap-app/src/editor/panels/steps/ambient.rs`.

**Needs:** Nothing new; pairs cleanly with `ambient-looks-and-idle`, `follower-slots-and-zone-overrides`, and `smart-home-bridge-home-assistant-and-webhooks`.

**Done when:** Unit tests in `lumap-render` and `lumap-session` verify warm-amber chromatic attenuation, strict peak-luminance clamping on `#FFFFFF` test inputs, smooth interpolation across the wind-down schedule, and automatic fade to sleep blackout after sustained stillness.
