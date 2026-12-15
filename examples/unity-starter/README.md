# lumap Game Mode - Unity Starter

Play games live across your calibrated projection-mapped surfaces on the same Windows PC - either with lumap's built-in **Room Breaker** game (**4 Interactive → Game Mode → Play Room Breaker**) or your own **Unity** project over Spout + OSC.

## 1. Export your room layout from lumap

1. Calibrate your projectors and map your surfaces in **lumap** (**1 Setup** and **2 Map**).
2. Go to **Interactive** -> **Game Mode** -> **For game developers** and click **Export Complete Game Kit...**. Pick the packs (baked warps, Unity Built-in, URP, HDRP, Godot 4), give surfaces the roles your game wants, and choose a folder. Or from the CLI:
   ```sh
   lumap export-stage examples/atelier-room-game.lumap.toml --out Assets/StreamingAssets --complete
   ```
   The kit holds:
   - `stage.json` (version 2): stage resolution, Spout sender, vision OSC port, and every surface's bounds, corners (also flat in `corners_flat`, which Unity's `JsonUtility` can read), masks, role (the one you chose, else the one its name suggests), and rectified aspect ratio; plus the scanned `room_features`, the companion's `safe_map` of readable places, and the located `controller`.
   - `stage_template.png`: a dark blueprint of every surface to scale, to line your scene up on.
   - `baked_warp.json` with `warp_<projector>.png` and `blend_<projector>.png`: each projector's warp and edge blend, for playing mapped without lumap running.
   - `unity/` (these scripts), `unity/builtin`, `unity/urp`, `unity/hdrp`, and `godot/` (see `examples/godot-starter`).
3. Turn on **Auto-sync stage.json** under For game developers and lumap rewrites `stage.json` in that folder whenever the room changes; `LumapStage` reloads it (`reloadWhenChanged`).

## 2. Set up your Unity scene (includes playable `LumapRoomBreaker.cs`)

1. Copy every `.cs` file of the kit's `unity/` folder into `Assets/Scripts/Lumap/`.
2. Copy `stage.json` into `Assets/StreamingAssets/stage.json`.
3. Install **KlakSpout**, which shares the picture with lumap on the GPU. It is in its author's own registry, so add that first: **Edit → Project Settings → Package Manager**, a new scoped registry with
   - Name: `Keijiro`
   - URL: `https://registry.npmjs.com`
   - Scope: `jp.keijiro`

   Then **Window → Package Manager → My Registries → KlakSpout → Install**.
4. Create an empty GameObject named `LumapStage` and attach `LumapStage` and `LumapSpout` (plus `LumapVisionOsc`, `LumapHaptics`, and `LumapRoomBreaker` for an instant playable breakout game with dual-motor controller vibration).
5. On your main **Camera**, set Clear Flags to **Solid Color (`#000000` black)** and add a **Spout Sender** component. Leave its fields as they are: `LumapSpout` gives it the stage's picture and the name lumap looks for when you press Play, and again after the room changes.
   - Ensure Unity uses **Direct3D 11** (or KlakSpout-compatible graphics API) and **sRGB** color space.

## 3. Play on the projector (same PC)

1. In lumap (**4 Interactive → Game Mode → For game developers**), turn on **Show a game's picture on the walls (Spout)**.
   - Keep **Keep game window focused** checked so clicking projector windows never steals keyboard/gamepad focus.
   - Keep **Fallback to Ambient when game closes** checked so your room gently returns to Ambient Mode whenever you stop Unity Play Mode.
2. Press **Play** in Unity (or launch your built `.exe`).
3. lumap switches immediately from `Waiting` / `Fallback` to `Live` and maps your game across every calibrated surface.

No picture? **Check my game**, in the same place in lumap, says which part is missing: the name, the picture, its size, whether the game hears lumap, and the controllers.

## 4. Optional: React to the room camera (OSC)

With **Send what the camera sees to the game (OSC)** enabled in lumap (default port `9001`), `LumapVisionOsc` fires UnityEvents for:
- `/lumap/zone/<id>` (`float` `0..1`): motion/presence inside a camera zone.
- `/lumap/stage/point/0` (`x, y, strength, seen`) and `/lumap/stage/hand/0` (`x, y, pinching, seen`): a flashlight or laser dot, and a hand, where they are **on the stage** (0..1 from the top left, as in `stage.json`). `seen` is 0 once when it is gone. Use these (`onStagePoint`, `onStageHand`).
- `/lumap/point/0` and `/lumap/hand/0`: the same two in the camera's own picture, which is not the stage.
- `/lumap/player/<seat>/here`, `colour`, `move` and `press`: every controller in a player's seat in lumap (`onPlayerHere`, `PlayerColours`, `onPlayerMove`, `onPlayerPress`). The seats, names and colours are lumap's.
- `/lumap/gamepad/steer` (`-1..1`), `/lumap/gamepad/pointer` (`0..1`), `/lumap/gamepad/launch` and `/lumap/gamepad/restart`: the phone remote's gamepad (`onGamepadSteer`, `onGamepadPointer`, `onGamepadLaunch`, `onGamepadRestart`).

lumap's Game Mode card has an **OSC monitor** listing what goes in and out, and it warns when the Vision OSC port is lumap's own listen port.

## Playing mapped without lumap (baked warp)

- **Built-in pipeline:** add a second camera that draws nothing (Culling Mask: Nothing) and put `LumapWarpOutput` on it. It shows the stage's picture with `unity/builtin/LumapBakedWarp.shader` once `bakedWarpMaterial` is set on `LumapStage`; `LumapBakedWarpBinder` loads the maps.
- **URP (14+):** the game camera renders into `LumapStage.stageTexture`. Add a second, output camera that draws nothing (Culling Mask: Nothing), and on its renderer add URP's **Full Screen Pass Renderer Feature** with a material using `Lumap/BakedWarp URP` (`unity/urp/LumapBakedWarpURP.shader`). Put `LumapBakedWarpBinder` on any object with that material and the stage.
- **HDRP (14+):** the same output camera, with a **Custom Pass Volume** (After Post Process) holding a **Fullscreen Custom Pass** whose material uses `Lumap/BakedWarp HDRP` (`unity/hdrp/LumapBakedWarpHDRP.shader`), bound by `LumapBakedWarpBinder`.

The binder reads the maps from StreamingAssets as linear, unfiltered textures: the warp map holds 16-bit positions split over two bytes and must never be compressed, filtered or sRGB-converted.

## 5. DS4Windows 3.9.9 Controller & Easy Vibration (`LumapHaptics.cs`)

1. Connect your DualShock 4 via **DS4Windows** (default Xbox 360 profile works out of the box, showing live animated controls + battery inside **4 Interactive → Game Mode**).
2. Optional for capacitive touchpad steering in Room Breaker: enable DS4Windows **Settings → UDP Server** (`127.0.0.1:26760`).
3. Turn **OSC → Listen** on in lumap (default port `9000`) and attach `LumapHaptics` in Unity to trigger dual-motor rumble, pulse speed (Hz), and DualShock 4 lightbar RGB + blink timing in 1 line:
   ```csharp
   LumapHaptics.Brick();                    // or Tap(), Portal(), Door(), Heavy(), Heartbeat(), Max(), Stop()
   LumapHaptics.Pulse(1f, 0.7f, 450, 12f);  // left, right (0..1), ms (<=4000), pulse rate Hz (0 = solid)
   LumapHaptics.SetLightbar(Color.cyan);    // live DualShock 4 lightbar RGB
   LumapHaptics.SetLightbarRgb(232, 111, 44, 25, 25); // RGB + hardware flash on/off
   ```
   A light bar colour from the game lasts while it runs and never changes lumap's saved Room Lamp settings or undo history. `LumapHaptics` sends `/game/rumble stop` and `/game/lightbar release` when stopping Play Mode, which hands the light back to the Room Lamp as the show had it (`LightbarOff()` holds it dark instead). lumap scales intensity by the **Strength** slider and zeroes motors/LED immediately on blackout.
4. **Lightbar & port tips (DS4Windows 3.9.9):**
   - If DS4Windows keeps overriding your custom lightbar colour to solid blue, switch your DS4Windows profile's Lightbar Mode to **Passthru** (direct Sony DS4 HID Report `0x11` is sent automatically alongside XInput).
   - DS4Windows' optional built-in OSC Server/Sender (`Profiles.xml` -> `UseOSCServer`/`UseOSCSender`) default to ports `9000` and `9001`, the same defaults as lumap. Keep DS4Windows' own OSC disabled (its default) or move it to another port (such as `9005`) while running lumap OSC / Vision OSC.
