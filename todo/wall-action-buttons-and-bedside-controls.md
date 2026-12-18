---
id: wall-action-buttons-and-bedside-controls
title: Interactive Ambient wall buttons triggered by hand pinch, controller pointer, laser, or wall tap
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/ambient.rs, crates/lumap-core/src/rules/mod.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-sources/src/widget/mod.rs]
depends: []
added: 2026-12-18
---
Looking up at a bedside or doorway wall in Ambient Mode and triggering real room actions - turning off Home Assistant overhead lamps, switching on Evening wind-down, pinning a follower screen here, or advancing music - makes the wall itself an Ambient control surface without reaching for a phone.

The plan: Interactive Ambient button pieces placed with SafeMap and fired via one unified dwell hit-test pipeline.

**What:**
1. Add lightweight interactive **Wall button** pieces inside Ambient Mode (`crates/lumap-core/src/ambient.rs` via `#[serde(default)]`, reusing `SafeMap` obstacle nudging and standard `RuleAction`s such as Home Assistant lights, Evening wind-down, Pin follower here, Cue GO, and sound controls).
2. Unify hit-testing and `350 ms` radial fill confirmation + haptic tick + anti-bounce cooldown across all four pointing methods: camera hand pinch/dwell, gyro controller pointer + trigger, laser/torch spot, and `/lumap/bridge/touch/<id>` wall taps.
3. Render cleanly in `crates/lumap-sources/src/widget/mod.rs` with low-glare charcoal dark-room backing, progress arc, and wind-down luminance capping.

**Files:** `lumap-core/src/ambient.rs`, `lumap-core/src/rules/mod.rs`, `lumap-session/src/state/rules.rs`, `lumap-sources/src/widget/mod.rs`.

**Needs:** `smart-home-bridge-home-assistant-and-webhooks`, `point-with-the-controller`.

**Done when:** Unit tests verify radial dwell fill, cooldown anti-bounce, triggering via hand pinch, controller gyro pointer, laser spot, and bridge wall touch, and firing connected Home Assistant / Ambient rule actions.
