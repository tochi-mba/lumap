# Games in lumap

A projection-mapped game runs across the room's calibrated surfaces on the same PC without
re-mapping geometry in the game engine. Geometry stays in lumap (calibrated by scan); the game
renders into a flat 2D stage canvas (`stage.json`) and lumap maps each surface back onto the
physical wall using `source_quad` perspective warps.

## 1. Surface Roles and Stage Kit Conventions

`build_stage_kit` (and `lumap export-stage <project> --out <dir>`) classifies surfaces by `id`:

- `*_portal` -> `"role": "portal"` (linked warp portals in Room Breaker).
- `*_door` -> `"role": "door"` (boss vault door: locked while bricks remain, gold when clear).
- `*_wall`, `*_floor`, `*_ceiling`, `*_window`, `*_pillar`, `*_table`, `*_screen` -> matching role.
- Full-frame backdrop surfaces (`bounds[2] >= 0.92 && bounds[3] >= 0.92`) are left out of brick
  spawning so gameplay stays on real architectural features and never floods the whole room.
- Every surface includes `bounds` (`[x, y, w, h]` normalised 0..1), `corners` (4 normalised quad
  points), and `aspect_ratio` (rectified physical ratio so sprites/UI never stretch).

- Built-in games besides Room Breaker (`lumap-core::arcade`, each in its own file behind
  `RoomGame`): `light_chase`, `echo_the_room`, `cool_wall`, `paint_the_room`, `beat_catch`,
  `pass_it_on` (one controller handed round), `mote_fetch`. All but Light Chase share `table.rs`
  (which surfaces, cursors, queues) and `words.rs` (labels, score lines, prompts). Start one by
  name with the command `play_room_game`; `GET /v1/state` game `hud.game` says which one runs.
- Room Breaker's difficulty is `/game/difficulty` (`chill` default, `normal`, `arcade`;
  `lumap-core::arcade::Difficulty`). Most people at a show want Chill: leave it there unless the
  user asks for a harder game. `RoomBreaker::from_stage_kit` alone plays Normal (the arcade
  tests' numbers); the editor applies the show's difficulty with `with_difficulty`.

## 2. Pure Black & No Edge Bleed

Projector light falls wherever pixels are non-black. In both the built-in arcade renderer and any
Unity/external scene:

- Clear unmapped background pixels to pure `#000000` (not dark grey or Unity's default skybox).
- When `surface_id` is `None`, `Project::with_game` assigns `source_quad` from each surface's
  stage corners (`Crop::default()`), so skewed quads sample the exact perspective region of the
  game frame with zero edge bleed.
- Leave `fallback_to_ambient = true` so if Unity stops or crashes, the wall gently returns to
  Ambient Mode (or black) instead of freezing a stale frame or showing the desktop.

## 3. Running on One PC (Same-Machine Checklist)

1. **Focus protection:** Keep `keep_game_focus = true` (`ViewportBuilder::with_active(false)`) so
   clicking or touching projector windows never steals keyboard/gamepad focus from Unity.
2. **Background execution & frame cap:** In Unity (`LumapStage.cs`), `Application.runInBackground
   = true` and `Application.targetFrameRate = 60` prevent Unity from pausing when unfocused or
   starving lumap's GPU queue on 144Hz displays.
3. **Color space:** Exported `stage.json` specifies `"color_space": "sRGB"`. Create Unity
   `RenderTexture` with `RenderTextureReadWrite.sRGB`.
4. **Spout sender:** Default sender name is `"lumap-game"` (set under `[game].spout_sender` or
   the Game Mode card). Windows builds with `--features spout` receive frames directly.

## 4. Camera-to-Game Vision OSC Bridge

When `enabled && stream_vision` (`osc_port` default `9001`), lumap forwards camera events over
non-blocking UDP OSC to `osc_host:osc_port`:

- `/lumap/zone/<id>` (`float` `0..1`): motion/presence in a calibrated camera zone.
- `/lumap/point/0` (`x, y, strength` normalised `0..1`): brightest moving torch/laser spot.
- `/lumap/hand/0` (`x, y, pinching` normalised `0..1`): tracked hand tip + pinch state (`0`/`1`).

## 5. DS4Windows 3.9.9 Controller, Granular Haptics & Direct HID Lightbar

- **Live controller detection:** `GamepadHub` (`crates/lumap-sources/src/live_input/gamepad.rs`)
  polls Windows XInput (`xinput1_4` / `xinput9_1_0` for DS4Windows' virtual Xbox 360 slot),
  DS4Windows' optional DSU/Cemuhook UDP server (`127.0.0.1:26760`, adding DualShock 4 touchpad
  steering), and opens Sony DualShock 4 HID handles (`VID_054C`, `PID_09CC`/`05C4`/`0BA0`) in
  shared mode while **4 Show** or Game Mode is open. Headless tests skip spawning the child helper
  whenever `live.keep_awake == false`.
- **Several controllers and roles** (`gamepad/devices.rs`, `lumap-core::haptics::roles`,
  `lumap-session::state::pads`, user page `docs/rig/controllers.md`): every XInput slot and every
  DSU slot (told apart by slot `pkt[20]` and MAC `pkt[24..30]`) is one card with a role (Player
  1..4, Room lamp, Show remote, Off), kept by id in `[[game.controller_roles]]`. Room effects,
  the light bar, locating and Tesla-arc rumble follow the room pad (room lamp, else Player 1);
  rules follow the show remote (else Player 1). Shaped rumble: `/game/rumble "clip:heartbeat"`
  (clips saved with the show, then `HapticClip` presets). Sticks arrive raw; each pad's rest measured by *Centre sticks* (settings file, by pad id) is taken off in `set_pads` (`gamepad/rest.rs`), then `/game/deadzone` is the only deadzone. DualSense
  (`PID_0CE6`/`0DF2`) light bar reports are built in Rust (`gamepad/dualsense.rs`).
- **Granular dual-motor vibration, Hz pulse rate & lightbar control:**
  - `RumblePulse` (`crates/lumap-core/src/haptics.rs`) supports independent `left`/`right` motors
    (`0..=1`), durations up to `MAX_RUMBLE_MS = 4000`, software pulse speed `rate_hz` (`0..=30` Hz,
    with `0` = steady solid rumble), `[game].vibration_percent` scaling, and frame coalescing.
  - `LightbarConfig` controls `[game].lightbar` (`rgb`, `flash_on`, `flash_off`, `reactive`) via
    direct Sony DS4 HID Output Reports (Bluetooth Report `0x11` padded to `caps.OutputLen` with
    `0xA2`-seeded IEEE CRC-32 at bytes `74..78`, or USB Report `0x05`) using flag `0x06` when XInput
    is active so lightbar writes never interrupt DS4Windows' rumble motors.
  - External Unity games drive both via `LumapHaptics`: OSC `/game/rumble` (`"tap"`, `"brick"`,
    `"portal"`, `"door"`, `"heavy"`, `"heartbeat"`, `"max"`, `"stop"`, `0..1`, or `"l,r,ms,hz"`)
    and `/game/lightbar` (preset name, `"black"`, `"#RRGGBB"`, `"r,g,b"`, or `"r,g,b,on,off"`
    holds a colour while the game runs; `"off"` / `"release"` hands the light back to the Room
    Lamp). The game's colour is a runtime override (`game.dev.osc_lightbar`): it never changes
    `[game].lightbar` or the undo history. Both zero immediately on blackout or helper exit.
  - **Room Lamp colour in one message:** send `/lightbar/rgb` with `"#RRGGBB"` to set the lamp's
    colour at once, so it never shows a mix of the old and the new channel (the phone remote
    does). `/lightbar/r`, `/g` and `/b` remain for a fader per channel.
  - **Room Lamp integration (`/lightbar/*`):** `/lightbar/r`, `/lightbar/g`, `/lightbar/b`, and
    `/lightbar/brightness` are included in `cues::live_addresses`, so storing a Cue captures
    the controller lamp shade and **GO** crossfades it alongside projector surfaces (shown as a
    colour dot in the Cue list). `resolve_lamp` (`crates/lumap-core/src/haptics.rs`) enforces
    `Blackout > Game > Off > Manual > Ambient > Show Cue`, supports `Solid` / `Breathe` / `Candle`
    / `Pulse` / `AudioPulse` (music glow, smoothed to 3 Hz; `resolve_lamp_heard`) /
    `BreathSync` (5.5 s in, 5.5 s out, or the rhythm of the Breath pacer widget on the wall, from `lumap_core::haptics::breath`; `/lightbar/breath_rumble` adds a faint swell at each
    turn, `/game/rumble breath_in|breath_out|milestone`) effects plus `AmbientLampMode::DayCycle` and `AmbientLampMode::LightBridge`
    (`crates/lumap-core/src/light_bridge.rs` + `crates/lumap-app/src/editor/light_bridge.rs`: an
    animated comet orb glides across projector surfaces into the optically located controller,
    dives into its physical lightbar while shifting colour, and launches back onto the wall,
    travelling between the ambient pieces that are up; it animates only once the controller is
    located inside a projector's light, glowing the steady ambient shade until then), and
    throttles Bluetooth HID writes to 20 Hz.
  - **One Controller Lamp selector in the editor:** the Room Lamp card shows four tiles over the
    two stored enums (`LampChoice` in `crates/lumap-core/src/haptics/choice.rs`): *Follow Show*
    (*Hold my shade* = `LampMode::Manual`), *Ambient Glow* (*Fixed shade* = `Fixed`, *Solar Sun*
    = `DayCycle`, which follows today's sunrise and sunset when the Ambient schedule follows the
    real sun), *Light Bridge*, *Lamp off*; *Glow through shows* = `LampMode::Ambient`. OSC, the
    phone and `/lab/act` still send `mode` and `ambient`. A shade chip that another owner would
    cover switches the lamp to Follow Show holding it, so the colour is seen.
  - **`/lab` rig automation:** `GET /lab/state` exposes `game.*` (Game Mode, HUD, controller
    status + location, lamp, Light Bridge phase) and `automations.*`, `POST /lab/locate_controller`
    runs the dark->white optical beacon scan, and `POST /lab/act` accepts `{"do": "game", ...}`,
    `{"do": "lamp", ...}`, `{"do": "rule", ...}`, and `{"do": "notify", ...}` (see `docs/developers/lab.md`).
  - **Automations (`When -> Then` IFTTT & notifications, on the Ambient workspace):**
    `crates/lumap-core/src/rules/` + `crates/lumap-session/src/state/rules.rs` (and
    `rules_watch.rs`, which turns the clock, sun, battery, Wi-Fi, room, music and rig into
    triggers) + `panels/steps/rules_ui.rs` connect incoming
    notifications (`POST /api/notify` on the phone remote server, OSC `/notify/<topic>`,
    `{"do": "notify", ...}`, or the card's tester), cues, Ambient transitions, camera zones/gestures,
    controller buttons, and time-of-day shifts to controller rumble, `"Notification"` priority
    lightbar flashes, projector wall toasts, cues, and parameters with per-rule cooldowns.
  - **Any number of controllers, any number of them lamps** (`docs/controllers.md`): roles per
    controller in `[[game.controller_roles]]`, each lamp's place, colour, brightness and buzz in
    `[[game.lamps]]` (`lumap-core/src/game/lamps.rs`), what each light bar shows in
    `lumap-session/src/state/lamps.rs`. To choose a lamp press *Use as a lamp* on its card.
  - **A player who drops out** (`lumap-session/src/state/game_players.rs`): a built-in game holds
    still and `GET /lab/state` says who in `game.waiting_for`. How many a game takes is
    `lumap_core::arcade::most_players`, the players' colours `arcade::player_rgb`: a new game
    gives its number there and draws with those colours.
  - **Locating lamps (`crates/lumap-session/src/scan/beacon.rs`):** every light bar goes dark, one
    lamp at a time turns white, `lumap_vision::spots::locate_beacon` finds it, and it is put on
    the mapped surfaces and in `stage.json` (`lamps`; `controller_location` is the first).
    `POST /lab/locate_controller` does all of them, `{"pad": "<name>"}` one. One that has no
    light bar, or that the camera does not see, says so on its card and is placed by hand.
  - **DS4Windows 3.9.9 notes:** set DS4Windows Lightbar Mode to `Passthru` if DS4Windows' `DS4Win`
    mode resets custom colours; keep DS4Windows' optional `UseOSCServer`/`UseOSCSender` off (or
    off ports `9000`/`9001`) so lumap OSC (`9000`) and Vision OSC (`9001`) can bind cleanly.

## 6. Ground Rules for Game Sessions

- Never commit a `[camera] device = "..."` line into example `.lumap.toml` files (device names
  can contain a person's name).
- Keep brick/gameplay targets above the bottom paddle band (`y < 0.79`) so tall wall surfaces
  never spawn bricks inside the paddle zone.
- Check `lumap validate <show.lumap.toml>` and `lumap export-stage` after editing stage layouts.
