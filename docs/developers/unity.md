---
updated: 2026-12-22
related: [game-kit.md, ../reference/osc.md]
---
# Unity, step by step

Send your Unity game to lumap and draw on the real walls.

Your game draws an ordinary flat picture on black. lumap bends that picture onto every wall and
door, so you never put projector corners or angles into Unity. The picture goes to lumap over
Spout, which shares it on the graphics card of one computer.

## Try the built-in game first

Press **Play Room Breaker** on the *Game Mode* card in Interactive, or open
[examples/atelier-room-game.lumap.toml](../../examples/atelier-room-game.lumap.toml). Every mapped
surface becomes part of the game: walls are banks of bricks, surfaces named `*_portal` are linked
portals, and a surface named `*_door` is the locked door at the end. A surface that fills the
projector (0.92 of its width and height or more) is left out.

## Export the room

```text
lumap export-stage examples/atelier-room-game.lumap.toml --out Assets/StreamingAssets
```

This writes `stage.json` and `stage_template.png`, a dark plan with every surface to scale. One
surface in `stage.json` looks like this ([all the fields](game-kit.md#stagejson-version-2)):

```json
{
  "id": "status_door",
  "output_id": "wall",
  "role": "door",
  "bounds": [0.335, 0.513, 0.119, 0.243],
  "corners": [[0.336, 0.513], [0.454, 0.531], [0.451, 0.751], [0.335, 0.756]],
  "aspect_ratio": 0.896
}
```

The role comes from the surface's name:

| Name | Role | What a game can do with it |
|---|---|---|
| `*_portal` | `portal` | Pairs to jump between, also from one projector to another |
| `*_door` | `door` | A locked way out that opens when every target is gone |
| `*_wall`, `*_floor`, `*_ceiling`, `*_window`, `*_pillar`, `*_table`, `*_screen` | the same word | Places for bricks, scores and things that appear; use `aspect_ratio` so pictures are not stretched |
| anything that fills the projector | `surface` | A background; Room Breaker puts no targets on it |

## Set up Unity

1. Copy every `.cs` file from [examples/unity-starter](../../examples/unity-starter) into
   `Assets/Scripts/Lumap/`.
2. Install `jp.keijiro.klak.spout` in Unity's Package Manager. This is **KlakSpout**, a free add-on
   that lets a Unity game send its picture over Spout. It is in its author's own registry: add
   the URL `https://registry.npmjs.com` with the scope `jp.keijiro` under Project Settings, Package
   Manager, first.
3. Set the main camera's Clear Flags to Solid Color, `#000000`. Where the picture is black the
   projector sends no light. A dark grey sky would light the whole wall.
4. Add KlakSpout's Spout Sender component to the camera. `LumapStage` makes a `RenderTexture` of
   `canvas_width` x `canvas_height`, and `LumapSpout` gives it to the sender with the name lumap looks
   for.
5. `LumapStage` also sets `Application.runInBackground` and 60 frames a second. Leave both as they
   are.
6. In lumap, leave **Keep game window focused** ticked, so a click on a projector does not take the
   keyboard from Unity. Leave **Fallback to Ambient** ticked, so the ambient scene comes back when
   you stop the game.

```csharp
// The room, the camera and the controller, from Unity.
var door = stage.FindSurface("status_door");
Rect doorWorldRect = stage.SurfaceWorldRect(door);

visionOsc.onHandMoved.AddListener((pos, pinching) => {
    if (pinching > 0.5f) {
        LumapHaptics.Portal();              // a rumble and a flash of the light bar
        LumapHaptics.SetLightbar(Color.cyan);
    }
});
```

## The beat of the music

lumap sends the beat and the loudness of the music to the *Vision OSC port* (9001 at first), so
your game can pulse with the room: `/lumap/stage/audio/beat`, `energy` and `bands`. Read them with
the OSC receiver you use. For Spotify, a browser or any other program, press **Listen to other
programs** under **For game developers**, each time you open the show;
`/lumap/stage/audio/heard` is then 1, because those beats are guessed as they are heard. See [the audio bus](game-kit.md#spatial-audio-and-vision-osc-audio-bus).

## Rumble and light in one line

Press **Start listening** on the OSC card in Perform first (port 9000).

```csharp
LumapHaptics.Brick();
LumapHaptics.Pulse(1.0f, 0.7f, 450, 12f);       // left, right, milliseconds, pulses a second
LumapHaptics.SetLightbar(Color.cyan);
LumapHaptics.SetLightbarRgb(232, 111, 44, 25, 25); // a colour, then its blink on and off times
```

The motors take 0 to 1, up to 30 pulses a second and up to 4000 milliseconds. What `/game/rumble`
and `/game/lightbar` take is in [OSC addresses](../reference/osc.md#game). Cues can store the
lamp's own colour (`/lightbar/r`, `g`, `b` and `brightness`), so GO fades the controller with the
walls.

## Other engines

TouchDesigner has [a page and a script of its own](touchdesigner.md). Godot, Unreal or your own
program work the same way, if it can publish a Spout sender on Windows and read JSON:

- read the canvas size and each surface's `bounds` and `aspect_ratio` from `stage.json`, or line
  things up on `stage_template.png`;
- draw on black;
- listen on UDP port 9001 for [what the camera sees](../reference/osc.md#what-lumap-sends-to-a-game);
- send rumble and light bar messages to port 9000.

If your game has a paddle at the bottom, keep targets above `y = 0.79`.
