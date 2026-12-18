---
id: phone-spatial-soundboard-minimap
title: Phone mini-map spatial soundboard ("Throw Sound to a Wall")
status: open
priority: 1
area: audio
files: [crates/lumap-control/src/web/types.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets, crates/lumap-session/src/state/room_audio.rs, crates/lumap-session/src/state/ambient.rs, tests/remote]
depends: [phone-wall-inventory-and-item-menu, sound-surround-set]
added: 2026-12-18
---
Build a touch-first **Mini-Map Spatial Soundboard** right on top of the phone's Room tab mini-map and lumap's `lumap_core::room_sound` mixer so users can drag ambient loops (rain, fireplace, distant train, chimes) onto specific walls -- or tap any corner/wall to throw a live one-shot SFX there for tabletop RPGs, storytelling, or hosting.

**What to build & every edge case to handle:**

1. **Honest Speaker Hardware Capability Banner (Mono / Stereo / Surround):**
   - Publish the active speaker mode (`speaker_layout`: `"mono"`, `"stereo"`, or `"surround"`, plus channel count/labels) in `RemoteState::ambient` and desktop Room Audio status.
   - Display a plain, honest banner at the top of the Soundboard:
     - **Surround (`4.0+` / `5.1` / `7.1`):** `"Surround sound detected -- throwing sounds to front, side, or rear walls places them around your room."`
     - **Stereo (2 speakers / headphones):** `"Stereo speakers -- placing sounds on walls moves them left <-> right across the front."`
     - **Mono / Single speaker:** `"Single speaker detected -- all sounds still play, centered. Connect stereo or surround speakers to hear wall placement."`
   - Never pretend rear surround panning works when the rig only has stereo or mono hardware.

2. **Drag/Tap Loops & One-Shot Triggers on the Room Mini-Map:**
   - Palette tray of built-in ambient soundscapes (`Rain`, `Fireplace`, `Train`, `Wind`, `Chimes`, plus custom room audio clips) and crisp storytelling/tabletop one-shot SFX (`Door Knock`, `Bell`, `Thunder`, `Sparkle`, `Chime`).
   - **Touch drag or 1-tap place (`>= 44x44` px targets):** Drag a loop onto any mapped surface box (or tap a loop, then tap a wall) to anchor that sound onto that surface's real `lumap_core::room_sound::Place` + depth. Show an active glowing audio ring on walls with loops playing, with per-wall volume slider and 1-tap Mute/Remove (`aria-pressed`).
   - **One-shot corner tap:** Switch between `Place loops` and `Tap to throw SFX`; tapping any wall spot plays the chosen one-shot immediately from that `(surface, [u, v])` coordinate (`play_surface_clip`), honouring `EffectiveAudioEnv` (Focus / Asleep gating).

3. **Persistence, Multi-Phone Sync & Tests:**
   - Placing/moving/removing wall loops is undoable in `lumap-session`, saves cleanly in `ambient-room.toml` + `.lumap.toml` without bumping `SCHEMA_VERSION`, and updates every connected phone live via SSE.
   - Cover speaker capability honesty messaging, touch placement, per-wall mute/volume, and one-shot corner trigger routing in `tests/remote/soundboard.test.mjs` and Rust route tests.
