# The Complete Game Kit

For people making their own game (Unity, Godot or another engine) that plays on the room's
mapped surfaces. Everything is under **Interactive -> Game Mode -> For game developers**.

## Export Complete Game Kit...

The button opens a dialog:

- **Packs**: *Baked warps for every projector*, *Unity Built-in pipeline*, *Unity URP*,
  *Unity HDRP*, *Godot 4*. All are ticked to start with.
- **Surface roles**: a *Role of <surface>* menu for each surface. *Auto (...)* keeps the role
  the surface's name suggests (a surface called `door-left` is a door); any other choice is kept
  with the show (`[game.surface_roles]`), undoes like any edit, and follows a rename. Room
  Breaker uses the same roles: a portal warps the ball, a door unlocks.
- **Choose a folder and export the kit** asks for a folder and writes:

| File | What it is |
| --- | --- |
| `stage.json` | The room for a game, version 2 (below). |
| `stage_template.png` | Every surface to scale, to line a scene up on. |
| `baked_warp.json`, `warp_<projector>.png`, `blend_<projector>.png` | Each projector's warp (16-bit positions split over two bytes) and edge blend, to play mapped without lumap running. |
| `unity/*.cs` | `LumapStage` (loads stage.json, sizes the RenderTexture, reloads on change), `LumapSpout` (gives the picture and its name to KlakSpout's sender), `LumapInput` (keys and buttons with either of Unity's input systems), `LumapWarpOutput` (the baked warp on a camera of its own), `LumapVisionOsc` (camera, players and phone gamepad over OSC), `LumapHaptics` (rumble and light bar), `LumapBakedWarpBinder` (feeds a warp material), `LumapRoomBreaker`. |
| `unity/builtin`, `unity/urp`, `unity/hdrp` | The baked warp shader for each pipeline. |
| `godot/` | `lumap_stage.gd`, `lumap_osc.gd` and `lumap_baked_warp.gdshader`. |
| `README.md` | What is in the kit, for this room: canvas size, Spout name, ports, each surface's role. |

From the command line: `lumap export-stage <show> --out <folder> --complete`.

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
- `room_features`: what the room scans found (ledges, lips, corners, clutter to keep dark),
  each with `kind`, `output_id`, `outline_flat` on the stage, `keep_dark` and `score`.
- `safe_map`, once the AI Companion has mapped the wall: the legibility grid of one projector
  (`width`, `height`, `legibility` and `cells` row by row from the top) and its best `spots`
  on the stage.

A version 1 file still reads: every new field has a default.

## Auto-sync stage.json

After a first export, *Auto-sync stage.json* rewrites `stage.json` in that folder whenever the
room changes (a surface moved, a mask drawn, a role chosen); lumap looks once a second and
writes only when something changed. `LumapStage` (Unity) and `LumapStage` (Godot) read it again
within a second.

## What the game hears

lumap sends these to the Vision OSC port (9001 unless changed), each as numbers:

| Address | Numbers | What it is |
| --- | --- | --- |
| `/lumap/stage/point/0` | `x, y, strength, seen` | A light the camera sees, where it is on the stage: 0 to 1 from the top left, as in `stage.json`. `seen` is 0 once when it is gone. |
| `/lumap/stage/hand/0` | `x, y, pinching, seen` | A hand, the same way. |
| `/lumap/player/<seat>/here` | `1` or `0` | A controller took that player's seat, or left it. |
| `/lumap/player/<seat>/colour` | `r, g, b` | The player's colour in lumap, each 0 to 1. |
| `/lumap/player/<seat>/move` | `x, y` | The left stick, -1 to 1, up is positive. Sent when it changes. |
| `/lumap/player/<seat>/press` | `1` or `0` | Cross (A) went down or up. |
| `/lumap/zone/<id>` | `0` to `1` | Movement in a camera zone. |
| `/lumap/hello` | `1` | Once a second. Answer with `/game/hello` to lumap's own OSC port; the kit's scripts do. |
| `/lumap/point/0`, `/lumap/hand/0` | `x, y, ...` | The light and the hand in the camera's own picture. That is not the stage. |

Without a room scan, the place on the stage is only roughly right.

*Check my game* says what of all this works, and what to do about what does not: the sender's name,
the picture, its size, whether the game hears lumap (that needs *Start listening* pressed under *Control from other apps (OSC)*) and the controllers.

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
- `LumapSpout`, `LumapInput`, `LumapWarpOutput` and the new messages in `LumapVisionOsc` and
  `lumap_osc.gd`: written from the engines' and KlakSpout's documentation, not yet run.
- *Found Spout senders* listing a running Unity or Godot sender on Windows.
