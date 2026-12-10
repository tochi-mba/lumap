# lumap Game Mode — Unity Starter

Play games live across your calibrated projection-mapped surfaces on the same Windows PC — either with lumap's built-in **Room Breaker** game (**4 Show → Game Mode → Play Room Breaker**) or your own **Unity** project over Spout + OSC.

## 1. Export your room layout from lumap

1. Calibrate your projectors and map your surfaces in **lumap** (`Setup` → `Map`).
2. Go to **4 Show** → **Game Mode** and click **Export Stage Kit…** (or run from CLI):
   ```sh
   lumap export-stage examples/atelier-room-game.lumap.toml --out Assets/StreamingAssets
   ```
   This writes three files:
   - `stage.json`: stage resolution, expected Spout sender name, vision OSC port, and every surface's normalized `bounds`, `corners`, flattened `corners_flat` (for Unity `JsonUtility`), semantic `role` (`wall`, `portal`, `door`, `floor`, etc.), `is_backdrop` flag, layer `z`, and rectified `aspect_ratio`.
   - `stage_template.png`: a dark blueprint image with role-coloured perspective grids and 8% safe margins so you can align your Unity scene right on top of angled walls.
   - `stage_mask.png`: a hard white-on-pure-black stencil mask covering non-backdrop calibrated surfaces so shaders or cameras can stay strictly inside the mapped surfaces.

   Inside lumap (**4 Show → Game Mode → Surface adherence**), you can also toggle:
   - **Clip to calibrated surfaces only** (`clip_to_surfaces`): hides full-room backdrop surfaces while playing so external games adhere strictly to mapped walls, doors, and portals (just like Ambient Mode).
   - **Show surface alignment guides on wall** (`show_surface_guides`): overlays live calibrated surface borders, 8% safe margins, and role badges right on the projector wall while you tune your game.
   - **Link auto-sync folder…** (`stage_sync_dir`): keeps `stage.json`, `stage_template.png`, and `stage_mask.png` synced live to your `Assets/StreamingAssets` folder and broadcasts `/lumap/stage/reload` over OSC (`LumapStage` automatically reloads in Play Mode without restarting!).
   - **Live Spout & bleed diagnostics:** while Live, the Game Mode card reports incoming FPS, resolution match against `stage.json`, and non-black border bleed warnings (`> 25%` lit border pixels).

## 2. Set up your Unity scene (includes playable `LumapRoomBreaker.cs`)

1. Copy `LumapStage.cs`, `LumapVisionOsc.cs`, `LumapHaptics.cs`, and optionally `LumapRoomBreaker.cs` into `Assets/Scripts/Lumap/`.
2. Copy `stage.json` into `Assets/StreamingAssets/stage.json`.
3. Install **KlakSpout** (`jp.keijiro.klak.spout`) in Unity's Package Manager so Unity can share textures directly with lumap on the GPU.
4. Create an empty GameObject named `LumapStage` and attach `LumapStage` (plus `LumapVisionOsc`, `LumapHaptics`, and `LumapRoomBreaker` for an instant playable breakout game with dual-motor controller vibration).
5. On your main **Camera**, set Clear Flags to **Solid Color (`#000000` black)** and add a `SpoutSender` component:
   - Set **Source Texture** to the `stageTexture` created by `LumapStage` (or assign a `RenderTexture` matching `canvas_width × canvas_height` in sRGB).
   - Set **Spout Name** to `lumap-game` (matching **Spout sender** in lumap).
   - Ensure Unity uses **Direct3D 11** (or KlakSpout-compatible graphics API) and **sRGB** color space.

## 3. Play on the projector (same PC)

1. In lumap (**4 Show → Game Mode**), turn on **Game Mode**.
   - Keep **Keep game window focused** checked so clicking projector windows never steals keyboard/gamepad focus.
   - Keep **Fallback to Ambient when game closes** checked so your room gently returns to Ambient Mode whenever you stop Unity Play Mode.
2. Press **Play** in Unity (or launch your built `.exe`).
3. lumap switches immediately from `Waiting` / `Fallback` to `Live` and maps your game across every calibrated surface.

## 4. Optional: React to the room camera & trigger cues (OSC)

With **Stream camera events over OSC** enabled in lumap (default port `9001`), `LumapVisionOsc` fires UnityEvents for:
- `/lumap/zone/<id>` (`float` `0..1`): motion/presence inside a camera zone.
- `/lumap/point/0` (`x, y, strength`): tracked flashlight or laser dot in normalized camera coordinates.
- `/lumap/hand/0` (`x, y, pinching`): tracked hand pinch point when hand tracking is active.
- `/lumap/surface/<id>/hit` (`u, v, strength`): tracked spot projected into that calibrated surface's `0..1` coordinates.
- `/lumap/surface/<id>/hover` (`u, v, pinching`): tracked hand projected into that calibrated surface's `0..1` coordinates.
- `/lumap/stage/reload`: emitted whenever a linked Stage Kit auto-sync folder updates on disk (`LumapStage.ReloadStageKit()` reloads it live).

And with `LumapHaptics` (sending to lumap's OSC port `9000`), your game can drive the whole room show:
```csharp
LumapHaptics.NextCue();
LumapHaptics.TriggerCue("boss_defeat");
LumapHaptics.Notify("victory", "Wave Cleared!");
LumapHaptics.SetBlackout(false);
```

## 5. DS4Windows 3.9.9 Controller & Easy Vibration (`LumapHaptics.cs`)

1. Connect your DualShock 4 via **DS4Windows** (default Xbox 360 profile works out of the box, showing live animated controls + battery inside **4 Show → Game Mode**).
2. Optional for capacitive touchpad steering in Room Breaker: enable DS4Windows **Settings → UDP Server** (`127.0.0.1:26760`).
3. Turn **OSC → Listen** on in lumap (default port `9000`) and attach `LumapHaptics` in Unity to trigger dual-motor rumble, pulse speed (Hz), and DualShock 4 lightbar RGB + blink timing in 1 line:
   ```csharp
   LumapHaptics.Brick();                    // or Tap(), Portal(), Door(), Heavy(), Heartbeat(), Max(), Stop()
   LumapHaptics.Pulse(1f, 0.7f, 450, 12f);  // left, right (0..1), ms (<=4000), pulse rate Hz (0 = solid)
   LumapHaptics.SetLightbar(Color.cyan);    // live DualShock 4 lightbar RGB
   LumapHaptics.SetLightbarRgb(232, 111, 44, 25, 25); // RGB + hardware flash on/off
   ```
   `LumapHaptics` automatically sends `/game/rumble stop` and `/game/lightbar off` when stopping Play Mode, and lumap scales intensity by the **Strength** slider and zeroes motors/LED immediately on blackout.
4. **Lightbar & port tips (DS4Windows 3.9.9):**
   - If DS4Windows keeps overriding your custom lightbar colour to solid blue, switch your DS4Windows profile's Lightbar Mode to **Passthru** (direct Sony DS4 HID Report `0x11` is sent automatically alongside XInput).
   - DS4Windows' optional built-in OSC Server/Sender (`Profiles.xml` -> `UseOSCServer`/`UseOSCSender`) default to ports `9000` and `9001`, the same defaults as lumap. Keep DS4Windows' own OSC disabled (its default) or move it to another port (such as `9005`) while running lumap OSC / Vision OSC.
