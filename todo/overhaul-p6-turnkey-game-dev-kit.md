---
id: overhaul-p6-turnkey-game-dev-kit
title: Build GUI Export Complete Game Kit (stage v2, Baked Warps, URP/HDRP) and live Spout/OSC monitor
status: open
priority: 3
area: game
files: [crates/lumap-core/src/game/mod.rs, crates/lumap-core/src/game_warp.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/src/editor/panels/steps/game.rs]
depends: [overhaul-p6-arcade-launcher-ux]
added: 2026-12-12
---
Eliminate game-developer friction between lumap GUI, Unity/Godot engines, Spout discovery, and haptics OSC.

What & Why:
- GUI `"Export Stage Kit..."` only writes `stage.json` + PNG, omitting Baked Warps (`cli.rs:463`), Unity scripts, and URP/HDRP support (`UNITY_BAKED_WARP_SHADER` is Legacy pipeline only); `LumapStage.cs` uses Unity `JsonUtility` which fails on nested `[[f32;2];4]` `corners` and omits `controller_location`; `stage.json` omits `masks`, `room_features`, `safe_map`, and explicit `Surface.role`; `LumapVisionOsc.cs` ignores `/lumap/gamepad/*`; `/game/lightbar` (`state/game.rs:648`) mutates `project.game.lightbar.rgb` & spams Undo (`LumapHaptics.cs` resets room lamp to black on quit!); no Spout sender picker, FPS badge, OSC live monitor, or auto-sync `stage.json`.

Changes:
1. Build GUI `"Export Complete Game Kit..."` modal exporting `stage.json` v2 (adding flat `JsonUtility`-safe corners alongside `corners`, `masks`, `room_features`, `safe_map`, editable `Surface.role`, and `controller_location`), Baked Warp PNGs/JSON for all projectors, and **Unity URP / HDRP / Built-in + Godot 4** starter packs.
2. Separate `/game/lightbar` into an ephemeral runtime `game_osc_lightbar` override so Unity gameplay & quit never corrupt persisted Room Lamp settings or undo history.
3. Add live Spout sender browser dropdown + FPS/resolution readout, live OSC In/Out monitor (surfacing `osc_sent` & port collision check), and `"Auto-sync stage.json"` toggle.

Done looks like:
- Tests verifying `stage.json` v2 serialization, `/game/lightbar off` zeroing runtime game override without dirtying `Project` or `History`, and GUI kit export writing Baked Warps + starter shaders.
