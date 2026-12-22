---
updated: 2026-12-22
related: [unity.md, ../interactive/game-mode.md, film-kit.md]
---
# The game kit

Make a game in Unity, Godot or another engine that plays on the room.

For people making their own game (Unity, Godot or another engine) that plays on the room's
mapped surfaces. Everything is under **Interactive -> Game Mode -> For game developers**.

Making a film for the room instead? **Export Film & Story Kit...**, beside the game kit's button,
writes the same surfaces, roles and room features for Blender and video editors: see
[The film kit](film-kit.md).

## Export Complete Game Kit...

The button opens a dialog:

- **Packs**: *Baked warps for every projector*, *Unity Built-in pipeline*, *Unity URP*,
  *Unity HDRP*, *Godot 4*, *TouchDesigner*. All are ticked to start with. **URP** and **HDRP** are Unity's two newer ways
  of drawing a scene; you chose one, or the built-in one, when you made the Unity project.
- **A depth picture of the room** and **The photo of the room**: two pictures from the last scan,
  both off every time the dialog opens. See [The room's own pictures](#the-rooms-own-pictures).
- **Surface roles**: a *Role of \<surface>* menu for each surface. *Auto (...)* keeps the role
  the surface's name suggests (a surface called `door-left` is a door); any other choice is kept
  with the show (`[game.surface_roles]`), undoes like any edit, and follows a rename. Room
  Breaker uses the same roles: a portal warps the ball, a door unlocks.
- **Choose a folder and export the kit** asks for a folder and writes:

| File | What it is |
| --- | --- |
| `stage.json` | The room for a game, version 2 (below). |
| `stage_template.png` | Every surface to scale, to line a scene up on. |
| `baked_warp.json`, `warp_<projector>.png`, `blend_<projector>.png` | Each projector's warp (16-bit positions split over two bytes) and edge blend, to play mapped without lumap running. |
| `unity/*.cs` | `LumapStage` (loads stage.json, sizes the [RenderTexture](https://docs.unity3d.com/ScriptReference/RenderTexture.html), reloads on change), `LumapSpout` (gives the picture and its name to KlakSpout's sender), `LumapInput` (keys and buttons with either of Unity's input systems), `LumapWarpOutput` (the baked warp on a camera of its own), `LumapVisionOsc` (camera, players and phone gamepad over OSC), `LumapHaptics` (rumble and light bar), `LumapBakedWarpBinder` (feeds a warp material), `LumapRoomBreaker`. |
| `unity/builtin`, `unity/urp`, `unity/hdrp` | The baked warp shader for each pipeline. |
| `godot/` | `lumap_stage.gd`, `lumap_osc.gd`, `lumap_audio.gd`, and `lumap_baked_warp.gdshader`. |
| `touchdesigner/` | `lumap_touchdesigner.py`, a script that builds the network in TouchDesigner and knows this kit's folder: see [TouchDesigner, step by step](touchdesigner.md). |
| `unreal/` | `LumapStageAdapter.h` (C++ struct helper for `layout_profile` and `spatial_audio`). |
| `unity/*.cs` | Also includes `LumapSpatialAudio.cs` (maps stage coordinates onto calibrated audio speakers). |
| `depth.png` | Only when you tick it: how far each thing stands out from the wall. |
| `room.jpg` | Only when you tick it and say yes: the scan's photo of your room. |
| `README.md` | What is in the kit, for this room: canvas size, Spout name, ports, each surface's role. |

From the command line: `lumap export-stage <show> --out <folder> --complete`.

The command line never writes the two pictures of the room.

### The room's own pictures

Both are the size of the stage canvas (`canvas_width` by `canvas_height` in `stage.json`), so they
lie exactly under your game's picture. With one surface chosen for the game, they show that surface
from corner to corner. They are drawn from the last scan when you export, and auto-sync does not
draw them again.

- **`depth.png`** is 16-bit grey. The wall is 32768. Brighter is nearer to you, darker is further
  back than the wall, and 0 (black) means that lumap does not know. One width of that projector's
  picture is 65534 greys, so `(grey - 32768) / 65534` is how far a thing stands out, as a share of
  the picture's width. A scan cannot measure metres. lumap measures it at up to 160 by 90 places in
  each projector's picture, so the edge of a shelf comes out in small steps.
- **`room.jpg`** is the photo the scan took, seen from the projector. It is black where the camera
  saw nothing. It is a picture of your home, and anyone you give the kit to can see it, so lumap
  asks before every export and *Leave it out* is the answer Enter gives. An earlier `room.jpg` in
  the same folder stays there until you delete it; the line at the bottom of the window says so after
  an export without the photo.

An export with a picture writes over a file of the same name in the folder you choose. Do not choose
a folder that holds a `room.jpg` or `depth.png` of your own that you want to keep.

Without a scan neither box can be ticked. The depth picture also needs a scan from two places at
once (a second camera); the dialog says what is missing. Two spots of a walkaround do not count yet.

## stage.json version 2

On top of version 1 (canvas size, Spout sender, Vision OSC port, each surface's `bounds`,
`corners` and `aspect_ratio`), each surface has `corners_flat` (the four corners as eight
numbers: Unity's `JsonUtility` cannot read nested arrays), `masks` (each with `points` and
`points_flat` on the stage, `feather` and `subtract`), its `role` and `role_auto` (true when the
role is only what the name suggests). The file also has:

- `controller`: `located`, `stage_x`, `stage_y`, `surface_id`, `confidence`, always present
  (the nested `controller_location` stays for other readers). With lamps in the room it is the
  first of them.
- `lamps`: every controller that stands in the room as a lamp, each with `number`, `located`,
  `stage_x`, `stage_y`, `surface_id` and `confidence`. `/game/lamp/<number>/rgb` colours that one.
- `projectors`: where each projector's picture lies on the stage, as `[x, y, width, height]`.
  Keep words inside one of them. Left out when the game has one surface to itself.
- `room_features`: what the room scans found (ledges, lips, corners, clutter to keep dark),
  each with `kind`, `output_id`, `outline_flat` on the stage, `keep_dark` and `score`.
- `safe_map`, once the AI Companion has mapped the wall: the legibility grid of one projector
  (`width`, `height`, `legibility` and `cells` row by row from the top) and its best `spots`
  on the stage.
- `layout_profile`: precomputed adaptive room graph (`primary_surface`, left-to-right `surface_order`,
  adjacent `neighbors` with `left`/`right`/`floor`/`ceiling`/`corner` edges, `best_hud_spot`,
  `has_door`, `has_ledges`, `minimum_viable_room` as `"single_wall"` or `"multi_surface"`,
  `playable_bounds` excluding SafeMap blur/shadows/clutter/doors, privacy-safe `zone_tags`/`zones`
  for active Follower/Bed/Desk/Kitchen zones, and `surface_descriptors` with `role_tags`,
  normalized/pixel sizes, and optional physical dimensions).
- `spatial_audio`: calibrated room speaker topology (`channel_mode`, `speaker_channels`,
  `speakers` as `{ id, round_deg }`, and an honest `calibration_warning` when running on Mono),
  controller gyro `pointer_audio` parameters, and `surface_matrix` (`sound_angle_deg`,
  `sound_depth`, `sound_pan`, `weights`, and `[fl, fr, rl, rr, center, lfe]` `mix_5_1`).

A version 1 file still reads: every new field has a default.

## Adaptive room layout and simulator fixtures

Games can adapt automatically from one plain bedroom wall up to corner desks, door-and-shelf
walls, or multi-projector wrap-around rooms without hardcoding surface IDs:

- **Rust SDK helpers (`lumap_core::game`):** `adapt_game_viewports(&StageLayout, min_aspect, max_panes)`
  solves 1..N viewport panes respecting `playable_bounds` and `min_aspect`; query helpers
  `get_primary_surface`, `get_surfaces_left_to_right`, `find_by_role_or_fallback`,
  `get_best_hud_position`, and `generate_ledge_colliders` provide safe single-wall fallbacks.
- **Engine starter helpers (`lumap_core::game`):** Unity (`GetPrimarySurface()`,
  `GetSurfacesLeftToRight()`, `FindByRoleOrFallback()`, `GetBestHudPosition()`,
  `GenerateLedgeColliders()`), Godot 4 (`get_primary_surface()`, `get_surfaces_left_to_right()`,
  `find_by_role_or_fallback()`, `get_best_hud_position()`, `generate_ledge_colliders()`), and Unreal
  (`LumapStageAdapter.h`).
- **Synthetic room simulator fixtures:** `bundled_room_fixtures()` provides
  `single-wall-bedroom.stage.json`, `l-corner-desk.stage.json`, `wall-door-and-shelf.stage.json`,
  and `wide-dual-projector.stage.json` for testing room adaptation without owning multiple rooms.

## Spatial audio and Vision OSC audio bus

- **Panning oracle (`spatial_audio.surface_matrix` + `resolve_sfx_at` / `resolve_emitter_pos`):**
  Unity (`LumapSpatialAudio.cs`), Godot 4 (`lumap_audio.gd`), FMOD, and Wwise can read precomputed
  speaker weights and `mix_5_1` (`[fl, fr, rl, rr, center, lfe]`) directly when rendering their own
  audio engine.
- **Live OSC audio-reactivity & layout updates (Vision OSC port):**
  - `/lumap/stage/layout`: live stage summary emitted whenever the room layout or speaker count changes.
  - `/lumap/stage/audio/beat`, `/lumap/stage/audio/energy`, `/lumap/stage/audio/bands`: throttled
    normalized floats (`[low, mid, high]` for bands) while music or ambient audio plays, at most
    30 times a second. When it stops, each is sent once as 0.
  - `/lumap/stage/audio/heard`: sent with them. 0 is lumap's own sound: its beats come from a song
    that lumap has listened to from start to end. 1 is the music of another program, such as
    Spotify or a browser: lumap guesses those beats as it hears them, so they are less sure and
    come a little late. How late has not been measured.

  Other programs count only after you press **Listen to other programs** under *For game
  developers*. That also turns on *React to any music this computer plays* on the music card in
  Perform. The game gets the beat and the loudness, never the sound. When the game is on another
  computer, the words above the button name it. Only a press at this computer counts: a show file,
  OSC, MIDI, a phone, a rule, an assistant or the lab can turn listening on for the show's looks, but
  none of them can send it to a game. lumap does not remember your press. It ends when you press
  **Stop sending what other programs play**, turn listening off, change where the game's messages
  go, open another show or close lumap. lumap's own song wins while it plays. An app that does not
  let its sound be heard gives no beat; the card says so.
  - `/lumap/stage/audio/pointer/<n>`: controller gyro pointer ray audio feedback (`[pan, gain, freq_hz, angle_deg, trigger]`).
  - `/lumap/stage/audio/mix`: spatial mix guidance `[pan, gain, lowpass_hz, fl, fr, rl, rr, center, lfe]`.
- **Room-speaker SFX trigger (`/game/sound/place`):** sends `<cue> <x> <y> <gain>` (or comma-separated)
  through `room_sound::Place` and lumap's spatialized `MixerEngine` across stereo or surround speakers.

## Auto-sync stage.json

After a first export, *Auto-sync stage.json* rewrites `stage.json` in that folder whenever the
room changes (a surface moved, a mask drawn, a role chosen); lumap looks once a second and
writes only when something changed. `LumapStage` (Unity) and `LumapStage` (Godot) read it again
within a second.

## What the game hears

lumap tells the game where a light and a hand are on the stage, who holds which controller, and what
each player does with it. The addresses are in
[OSC addresses](../reference/osc.md#what-lumap-sends-to-a-game); the kit's scripts for Unity and Godot
read them. Without a room scan, the place on the stage is only roughly right.

*Check my game* says which part works, and what to do about the rest: the sender's name, the picture,
its size, whether the game hears lumap, and the controllers. For the fourth, press *Start listening*
under *Control from other apps (OSC)*, so the game can answer.

## Spout, the feed and OSC

- *Found Spout senders* lists the senders on this PC (while Game Mode is on, on Windows);
  picking one makes it the *Spout sender*.
- Under the status line: *Feed 1920x1080 at 60 fps*, the size and rate the game's picture
  arrives at, or *no new frames* when it stalls.
- *OSC monitor* lists what came in on lumap's OSC port and what went to the game (Vision OSC
  and the phone gamepad), with the counts both ways. A warning shows when lumap's own OSC port
  could not open, or when the Vision OSC port is lumap's own port.

## The controller light bar from a game

`/game/lightbar` with a colour (a name, `black`, `#RRGGBB`, `r,g,b` or `r,g,b,on,off`) holds the
controller's light bar while the game runs, above the Room Lamp, at the lamp's brightness. It is
never saved into the show and never undone: the Room Lamp settings stay as they were. `off`,
`release`, `false` or `0` hands the light back to the Room Lamp, and so does switching Game Mode
off. A blackout still darkens it. The Unity and Godot helpers send `release` when the game stops.

## What only the real rig shows

Built and tested without the engines or a Spout sender here; check on the rig:

- The URP and HDRP shaders compile and warp in Unity 2022.3 / Unity 6 (URP's Full Screen Pass
  Renderer Feature, HDRP's Fullscreen Custom Pass), and the Godot shader in Godot 4.
- `LumapSpout`, `LumapInput`, `LumapWarpOutput` and the newer messages in `LumapVisionOsc` and
  `lumap_osc.gd`: written from the engines' and KlakSpout's documentation, not yet run.
- *Found Spout senders* listing a running Unity or Godot sender on Windows.
