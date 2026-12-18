---
id: game-kit-spatial-audio
title: Expose room speaker layout, wall sound angles, live audio reactivity, and spatial SFX triggers to the Game Kit
status: open
priority: 2
area: game
files: [crates/lumap-core/src/game/mod.rs, crates/lumap-session/src/state/game_dev.rs, crates/lumap-app/src/editor/live_camera_osc.rs, docs/developers/game-kit.md]
depends: []
added: 2026-12-18
---
Unity and Godot already have great built-in audio engines for playing their own SFX, but they do not know where speakers sit in the physical room or which wall is to the player's left or behind the sofa. Sharing the room's speaker geometry, mapped wall angles, optional live beat/energy floats, and an optional spatial room-speaker cue over OSC lets indie games align audio with projected hits and use multi-speaker rooms without device setup.

The plan: Add additive spatial sound geometry to `stage.json` v2 plus lightweight Vision OSC audio-reactivity and `/game/sound/place` triggers.

**What:**
1. **`stage.json` v2 spatial audio section (`#[serde(default)]`, backward compatible):**
   - Include calibrated speaker angles from `room_sound::Layout` (`speakers: [{ id, round_deg }]`) and per-surface spatial angle and depth (`sound_angle_deg`, `sound_depth`).
   - Provide drop-in Unity (`LumapSpatialAudio.cs`) and Godot 4 (`lumap_audio.gd`) helper components in Complete Game Kit exports that turn `(stage_x, stage_y)` hits into 3D/stereo listener panning aligned with the physical walls.
2. **Optional Vision OSC live audio-reactivity:**
   - Stream throttled room audio features when active on `/lumap/stage/audio/beat`, `/lumap/stage/audio/energy`, and `/lumap/stage/audio/bands` (`[low, mid, high]`, normalized `0..1`) so games can pulse shaders or spawn waves on the beat.
3. **Optional room-speaker SFX trigger (`/game/sound/place`):**
   - Allow games to send `/game/sound/place <cue> <x> <y> <gain>` so simple room hits play straight through lumap's spatialized `MixerEngine` across stereo, 5.1/7.1, or paired room speakers.

**Files:** `crates/lumap-core/src/game.rs`, `crates/lumap-session/src/state/game_dev.rs`, `crates/lumap-app/src/editor/live_camera_osc.rs`, `docs/developers/game-kit.md`.

**Needs:** `sound-comes-from-where-it-is`.

**Done when:** Unit tests verify additive `stage.json` speaker and wall-angle export without breaking existing Unity/Godot parsers, Vision OSC beat/energy/band throttling, `/game/sound/place` spatial dispatch through `room_sound::Place`, and updated `docs/developers/game-kit.md` documentation.
