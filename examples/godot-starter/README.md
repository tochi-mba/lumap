# lumap Game Mode: Godot 4 starter

These files come in lumap's **Complete Game Kit** (Interactive -> Game Mode -> For game
developers -> **Export Complete Game Kit...**, or `lumap export-stage <show> --out <dir>
--complete`), in its `godot/` folder, beside the room's `stage.json`.

1. Copy the kit's `stage.json`, `stage_template.png` (and, for standalone play, `baked_warp.json`
   with the `warp_*.png` / `blend_*.png` maps) into `res://lumap/`, and `godot/*.gd` and
   `godot/lumap_baked_warp.gdshader` into your project.
2. Render your game into a `SubViewport`. Add a `LumapStage` node, set `stage_json_path` and
   `stage_viewport`: the viewport takes the stage canvas size. `surfaces("door")`,
   `outline_px(surface)` and `controller_px()` place things where the room has them.
3. Add a `LumapOsc` node for the room camera (`zone_changed`, and `stage_point` and `stage_hand`,
   which say where a light and a hand are on the stage), lumap's players (`player_here`,
   `player_colour`, `player_moved`, `player_pressed`, by seat), the
   phone remote's gamepad (`gamepad_steer`, `gamepad_pointer`, `gamepad_launch`,
   `gamepad_restart`) and controller feedback (`rumble("brick")`, `lightbar("cyan")`). The light
   bar colour lasts while the game runs; on exit `LumapOsc` sends `release` and the Room Lamp
   comes back as the show had it.

## Two ways onto the wall

- **Through lumap (Spout).** Godot has no Spout of its own. Add the `spout-gd` extension (free,
  MPL-2.0; lumap does not ship it) and send the SubViewport's texture with the name under
  **Spout sender** in lumap (default `lumap-game`). lumap maps it across the
  surfaces live; its Game Mode card shows the frame rate and size it receives,
  and *Check my game* there says which part is missing when no picture comes.
- **Standalone (baked warp).** Show a full-screen `TextureRect` with a `ShaderMaterial` using
  `lumap_baked_warp.gdshader` in the projector's window, and call
  `$LumapStage.bind_baked_warp(material, "<projector id>")`. The maps are read as raw pixels, so
  the 16-bit warp stays exact.

With **Auto-sync stage.json** on in lumap, `LumapStage` reads the file again within a second of
lumap rewriting it (`reload_when_changed`).
