---
id: spatial-interaction-sound-effects
title: Optional subtle clicks, ticks and chimes when grabbing, snapping, dropping or pressing wall controls
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/spatial_grab.rs, crates/lumap-sources/src/audio/mod.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-18
---
Hand-pinch users do not hold a vibrating controller, so grabbing and snapping a screen across walls feels noticeably calmer and more physical when each lock, wall snap, drop, cancel, or wall button tap gives a tiny, intentional sound cue - either from built-in gentle presets or from the user's own sound files.

The plan: Unified spatial interaction sound bank sharing lumap's existing audio mixer with presets, custom files, and room-aware muting.

**What:**
1. Extend `GrabSoundPack` (`Off`, `SoftClick`, `WoodTick`, `GlassChime`, `Custom`) plus optional custom `.wav`/`.ogg`/`.mp3` paths per interaction (`grab`, `snap`, `drop`, `cancel`, `wall_button`, `layout_recall`) via `#[serde(default)]` without bumping `SCHEMA_VERSION`.
2. Generate crisp short procedural UI tones through `crates/lumap-sources/src/audio/mod.rs` (or decode user custom sound files safely) so there are zero asset-bloat regressions and playback shares lumap's audio sink.
3. Add a one-click **Preview** button and independent feedback volume slider in Ambient's Grab & Snap options, attenuating automatically during **Evening wind-down** and staying muted during **Focus / Do Not Disturb** and active Cue shows.

**Files:** `lumap-core/src/spatial_grab.rs`, `lumap-sources/src/audio/mod.rs`, `crates/lumap-session/src/state/ambient.rs`, `crates/lumap-app/src/editor/panels/steps/ambient.rs`.

**Needs:** `grab-and-snap-surfaces-by-hand-or-controller`.

**Done when:** Unit tests verify procedural synthesis for `SoftClick` / `WoodTick` / `GlassChime`, non-crashing handling of missing/invalid custom sound paths, automatic muting in Focus / Cue shows and attenuation in Evening wind-down, and `.lumap.toml` `#[serde(default)]` round-trip.
