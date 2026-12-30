# lumap

**Turn a wall, a door or a whole room into a screen.** Point one or more projectors at something
real, blend any overlaps smoothly with soft-edge blending, drag the corners of a picture until it
fits, then choose what plays there: your films and photos, or a ready-made look. This is called
projection mapping. lumap is a Windows program by REX Technologies, free for non-commercial use.

Run a show to your music, leave something calm on the wall all evening, or play games across the
room. No projector yet? The demo plays in a preview window.

**New here?** Install lumap, open it and press **Light up my wall**:
[Light up your wall](docs/get-started/first-light.md) takes you through it, one step at a time.
To build a show by hand from start to **GO**, follow [Your first show](docs/get-started/first-show.md).

[Website](https://tochi-mba.github.io/lumap/) ·
[Download for Windows](https://github.com/tochi-mba/lumap/releases/latest) ·
[Docs](https://tochi-mba.github.io/lumap/docs.html) ·
[For developers](https://tochi-mba.github.io/lumap/docs.html#developers)

## What is in it

lumap puts video, images, loops, shaders, games and AI companions onto real surfaces through one
or many projectors. It is a native Rust application (`egui` editor,
`wgpu` renderer) with a few deliberate differences from the usual tools:

- **Fast calibration & whole-room mapping.** Plug in projectors, click *Use every display*
  in Rig (every display gets a borderless grid), and drag corners on the canvas or directly on the wall.
  Or point a webcam and *Scan the room*: lumap maps every pixel, reveals the wall under the
  canvas, flags soft-focus or obscured surfaces, sets overlap blends, and re-aligns a bumped
  projector in one click. Toggle *Whole room* or *Design on the room* (`room_view`) to span
  content continuously across all scanned projectors.
- **Provably correct geometry.** Corner-pin warps are true homographies with
  perspective-correct sampling; curved surfaces use bicubic Bezier meshes; overlaps blend in
  linear light with gamma-correct falloffs. A CPU reference renderer is the specification,
  golden images come from it, and the GPU renderer is compared against it on every push.
- **Built-in looks, live widgets & always-on Ambient Mode.** Painted architectural scenes,
  view-independent optical illusions and procedural shaders, plus live widgets (*Now playing*,
  *Device status*, eight clock faces, notifications, timers, a message board) fill rooms with
  zero media files.
  *Ambient Mode* fades in gracefully between shows and on boot (*Keep the room running (start with Windows)*).
- **A show that makes itself.** Add songs and press *Make the show*: lumap analyses tempo,
  bars, and loudness to build a beat-synced cue list with crossfades and synchronized soundtrack
  playback.
- **Game Mode & Developer Stage Kit.** Play the built-in **Room Breaker** right across mapped
  walls, portals, and doors, or build custom Unity and other games over GPU Spout (`Stage
  Kit` export of `stage.json` + `stage_template.png`, Vision OSC camera tracking, granular
  DS4Windows/Sony HID rumble & lightbar LEDs, and *Room Lamp* / *Light Bridge* show integration).
- **Room-aware AI Companion SDK.** Plug in any LLM or script over HTTP/OSC or the exported
  Python/Node SDK (`lumap.companion.v1`). lumap's `SafeMap` solver and *What your AI sees*
  vision simulation keep avatars and speech bubbles off blurry, shadowed, or cluttered areas.
- **Show-day reliability & automation.** A `Ctrl+K` command palette while editing, locked show
  mode (double-Escape to leave), autosave with crash recovery, atomic `.lumap.toml` saves, a render watchdog, IFTTT
  *When -> Then* automations, *Power & battery* settings that dim the controllers, and a 5-tab phone remote with links per role.
- **Scriptable, testable, free.** `lumap render`, `export-stage`, `export-mapping`,
  `crop-recording`, `validate`, `migrate`, `assistant`, `mcp-companion` and `/lab` HTTP automation cover headless workflows. Free for non-commercial use, one
  executable, no subscription.

| Left output of the demo, blended right edge | Right output: overlap, screen-mode logo, feathered mask | Bezier mesh on a curve |
|---|---|---|
| ![left](docs/images/left.png) | ![right](docs/images/right.png) | ![bezier](docs/images/bezier.png) |

| Six generators at one instant | Grid overlay on a checker (never shown in show mode) |
|---|---|
| ![generators](docs/images/generators.png) | ![overlay](docs/images/overlay-grid.png) |

| The editor on the demo project | The welcome screen |
|---|---|
| ![editor](docs/images/editor.png) | ![welcome](docs/images/welcome.png) |

## Two-minute start

1. Download and run [`lumap-Setup.exe`](https://github.com/tochi-mba/lumap/releases/latest/download/lumap-Setup.exe)
   (installs for you only, no administrator prompt, `ffmpeg` included). Prefer no installer? Each
   release also has `lumap-<version>-windows-x64.zip`: unzip and run `lumap.exe`. Or build:
   `cargo build --release -p lumap-app --features spout,hands`. The installer is not signed, so
   Windows shows "Windows protected your PC" with only "Don't run": click "More info", then
   "Run anyway".
2. **First light.** New here? Press **Light up my wall** on the welcome screen: it lights your
   projector, looks at the wall through your camera and saves a show, one question a page
   ([Light up your wall](docs/get-started/first-light.md)). No projector? Press **I have no
   projector here** on its first page, or **Start from the demo**. The steps below are the same
   by hand.
3. **Rig.** The welcome screen lists your displays. Click **Use every display** (every
   secondary display gets a borderless grid) and, with a webcam, **Scan the room** on the
   *Camera* card. Press **I** to flash each projector's name on the wall.
4. **Design.** Drag corner handles on the canvas (or on the wall itself), or make a surface
   curved (**Bend into a curve**). Use **Stage view** (`T`), the *View* switcher's **Whole room**,
   **G** for grid, **S** for snapping, and **Suggest blends** in Rig. Put content on surfaces
   from the **Library** (*Looks*, *Widgets*, *Room FX*, *Creatures & 3D*, *Wall apps*, *Project Media*,
   *Light*, *Set up*), or drag a photo or a film from a folder onto a surface.
5. **Ambient** and **Interactive** hold what the room does between shows and the room games,
   creatures and the AI Companion. **Perform** stores cues (*Keep this look as a new cue*), plays the music,
   and holds the *Control* cards (keyboard, phone remote, OSC, camera, MIDI). **GO** is
   `Space`; **Go live** (`F10`) locks the show. `Ctrl+S` saves everything to one plain-text
   `.lumap.toml`. The workspaces are described in [The window](https://tochi-mba.github.io/lumap/docs/get-started/window.html).

Read the full [documentation](https://tochi-mba.github.io/lumap/docs.html). New here? Start with [Light up your wall](docs/get-started/first-light.md).

## Looks

Built-in animated content, architectural scenes, and optical illusions that need no media: pick
one on the welcome screen (*Try a look*), from Design's *Library*, or from the CLI with `lumap new show.lumap.toml --look "Astrolabe vault"`. The
**built-in looks** (`lumap looks` lists them all) include spatial scenes (*Astrolabe vault*,
*Kyoto rain window*, *Cathedral corridor*, *Kintsugi moon*, *Cove molding*, *Water caustics*,
*Orbital airlock*, *Escher stairwell*, *Neon subway portal*, *Cathedral stained glass*, ...), eleven
view-independent optical illusions (*Cafe wall*, *Barber pole*, *Infinite shaft*, *Spinning column*,
*Stepping feet*, *Lilac chaser*, *Waterfall drift*), architectural and kinetic graphics (*Topo contours*, *Bauhaus grid*,
*Sun shafts*, *CRT phosphor*, *Kinetic moire*), the hearth and the sky (*Hearth embers*, *Solar
nebula*, *Ink flow*), *Laser lissajous* for a dance floor, seasonal looks (*Cherry blossoms*, *Sky
lanterns*, *Frost crystal*, *Winter window*, *Christmas tree*, *Christmas fireside*), and ambient generators. Every generator can move with the music
that plays (`/source/<id>/audio_reactive`). Live widgets and clock faces are separate content:
see [Widgets](https://tochi-mba.github.io/lumap/docs/design/widgets.html) and [Clocks](https://tochi-mba.github.io/lumap/docs/design/clocks.html).

| Look | What it does | Preview |
|---|---|---|
| **Anniversary** | Soft hearts drifting up, beating together | ![Anniversary](docs/images/looks/hearts.png) |
| **Edge chase** | A light running round the edge | ![Edge chase](docs/images/looks/edge-chase.png) |
| **Neon outline** | A breathing neon border | ![Neon outline](docs/images/looks/outline.png) |
| **Scanner** | A light bar sweeping across, then down | ![Scanner](docs/images/looks/scan.png) |
| **Breathing bricks** | A brick wall breathing in waves | ![Breathing bricks](docs/images/looks/bricks.png) |
| **Night windows** | Windows lighting up and going dark | ![Night windows](docs/images/looks/windows.png) |
| **Tetris** | Blocks falling and stacking | ![Tetris](docs/images/looks/blocks.png) |
| **Wire cube** | A rotating wireframe cube | ![Wire cube](docs/images/looks/wireframe.png) |
| **Rain on glass** | Ripples spreading across | ![Rain on glass](docs/images/looks/water.png) |
| **Campfire** | Flames rising | ![Campfire](docs/images/looks/fire.png) |
| **Northern lights** | Slow curtains of light | ![Northern lights](docs/images/looks/aurora.png) |
| **Starfield** | Twinkling stars drifting | ![Starfield](docs/images/looks/stars.png) |
| **Disco floor** | Tiles flashing on the beat | ![Disco floor](docs/images/looks/disco.png) |
| **Kaleido** | A turning kaleidoscope | ![Kaleido](docs/images/looks/kaleidoscope.png) |

## Game Mode & Developer Kits

- **Build projection-mapped games (Unity / Godot over Spout + the Complete Game Kit):** Export
  `stage.json` (v2: flat corners, masks, roles, room features, readable places, the controller),
  `stage_template.png`, each projector's baked warp, and Unity Built-in / URP / HDRP, Godot 4
  and TouchDesigner starter packs via **Interactive → Game Mode → For game developers → Export
  Complete Game Kit...** (or `lumap export-stage show.lumap.toml --out Assets/StreamingAssets --complete`;
  see [The game kit](https://tochi-mba.github.io/lumap/docs/developers/game-kit.html)). Render your game to a flat
  sRGB Spout texture over pure `#000000` black - lumap handles all projector `source_quad` warps,
  focus protection (`keep_game_focus`), Ambient fallback, camera Vision OSC events
  (`/lumap/zone/<id>`, `/lumap/point/0`, `/lumap/hand/0` on port `9001`), and DS4Windows/Sony
  HID haptics & lightbar LEDs (`/game/rumble`, `/game/lightbar`). See
  [examples/unity-starter/README.md](examples/unity-starter/README.md) and
  [the Game Dev Guide](https://tochi-mba.github.io/lumap/docs.html#games).
- **Built-in Room Breaker:** Launch **Play Room Breaker** (welcome screen, the Interactive
  workspace's *Game Mode* card, or `Ctrl+K`) to turn mapped walls into
  brick banks, `*_portal` surfaces into warp portals, and `*_door` surfaces into an unlockable
  Boss Vault Door with keyboard, DualShock/XInput, or camera pointer control.
- **AI Companion (`lumap.companion.v1`):** Plug Python, Node, or local LLMs into
  `GET/POST /api/companion/*`, `OSC /companion/*`, or `/lab/companion/*` with automatic focus
  and shadow avoidance (`SafeMap`). See [the companion page](https://tochi-mba.github.io/lumap/docs/interactive/companion.html) and
  [docs.html#companion](https://tochi-mba.github.io/lumap/docs.html#companion).

## Use

```text
lumap                             open the editor (the welcome screen)
lumap show.lumap.toml             open a show
lumap show show.lumap.toml        start the show locked, with its projectors open
lumap validate show.lumap.toml    say what is wrong with a show
```

Every command, with its options and an example, is in
[Command line](docs/reference/cli.md).

### Objects

- **Outputs** are projectors: size, enabled-in-show, colour (brightness, contrast, gamma),
  four-edge blend (width, curve, blend gamma), monitor placement, and calibration overlays
  (grid, crosshair, colour bars, grey steps, blend check).
- **Surfaces** place a source on an output: corner-pin homography or Bezier mesh, opacity,
  z-order, blend mode, source crop, feathered polygon masks, lock, duplicate, reorder, and align.
- **Sources**: test patterns, solid colours, PNG/JPEG, video (any format `ffmpeg` reads),
  numbered image sequences, GIFs, animated generators, the built-in looks, the live camera, room
  effects and paint, clocks, notifications, device status, now playing, live widgets, pets and
  3D illusions, `room_view` / `room_edges`, and Spout senders.
- **Cues** snapshot every live parameter (including surface warps/opacity and Room Lamp shade)
  with a fade time. GO fades numbers, crossfades lighting, and switches booleans half way.

### Control

| Way in | What it does |
|---|---|
| Keyboard & Palette | `Ctrl+K` command palette, `Space` GO, `B` blackout, `I` identify, `T` stage view, `Alt+[`/`Alt+]` blend gamma, `?` all shortcuts |
| OSC (`--osc-port 9000`) | `/show/blackout`, `/show/master`, `/surface/<id>/opacity`, `/output/<id>/blend/<edge>/width`, `/source/<id>/play`, `/cue/go`, `/cue/<id>/go`, `/cue/stop`, `/game/rumble`, `/game/lightbar`, `/lightbar/*`, `/notify/<topic>` |
| OSC feedback | Perform ▸ *Control* ▸ OSC card ▸ *Send changes to (address:port)*: echoes every change live |
| Vision OSC (`port 9001`) | Streams `/lumap/zone/<id>`, `/lumap/point/0`, and `/lumap/hand/0` to Unity / Spout games |
| MIDI | Open a port, press *MIDI learn* on any parameter, move a fader or pad; saved in the project |
| Phone remote (`--remote-port 8080`) | Scan the QR code for 5-tab mobile control, synced live: *Show*, *Room* (Ambient, Room Lamp, notices), *Companion*, *Game* touchpad and *Ask*; separate links for a show operator, the room, a guest or a game pad |
| Gamepad & Room Lamp | DS4Windows XInput + direct Sony DualShock 4 HID lightbar LEDs, 0–30 Hz modulated motors, Optical Beacon scan, and Light Bridge |
| Automations | *When -> Then* rules linking HTTP/OSC notifications, cues, Ambient transitions, camera zones/gestures, time of day, and controller buttons |
| Local Lab HTTP (`--lab`) | Scriptable rig API (`docs/developers/lab.md`): screenshots, scans, camera frames, companion vision, and `POST /lab/act` |

### Project file

```toml
schema_version = 2
name = "Two projector demo"

[[sources]]
id = "loop"
kind = "video"
path = "media/loop.mp4"
playback = { looping = true, speed = 1.0 }

[[outputs]]
id = "left"
width = 1920
height = 1080
placement = { monitor = '\\.\DISPLAY2', x = 1920, y = 0 }
[outputs.blend]
right = { width = 0.2, curve = "smooth" }
gamma = 2.2

[[surfaces]]
id = "wall-left"
output = "left"
source = "loop"
warp = { kind = "quad", corners = [{ x = 0.05, y = 0.08 }, { x = 0.98, y = 0.04 }, { x = 0.96, y = 0.95 }, { x = 0.03, y = 0.9 }] }

[[cues]]
id = "opening"
fade_seconds = 3.0
[cues.values]
"/show/master" = 1.0
"/surface/wall-left/opacity" = 1.0
```

See `examples/two-projector-demo.lumap.toml` and `examples/atelier-room-game.lumap.toml`.

## Documentation

- [Documentation Hub (Web)](https://tochi-mba.github.io/lumap/docs.html): every guide, in order
- [The window](https://tochi-mba.github.io/lumap/docs/get-started/window.html), [Scan the room](https://tochi-mba.github.io/lumap/docs/rig/scan.html), [The content library](https://tochi-mba.github.io/lumap/docs/design/library.html), [The ambient scene](https://tochi-mba.github.io/lumap/docs/ambient/room-switch.html), [The built-in room games](https://tochi-mba.github.io/lumap/docs/interactive/room-games.html), [Go live](https://tochi-mba.github.io/lumap/docs/perform/go-live.html)
- [Keyboard shortcuts](https://tochi-mba.github.io/lumap/docs/reference/shortcuts.html), [OSC addresses](https://tochi-mba.github.io/lumap/docs/reference/osc.html) and [Command line](https://tochi-mba.github.io/lumap/docs/reference/cli.html), written from the code
- [Troubleshooting](https://tochi-mba.github.io/lumap/docs/reference/troubleshooting.html), [System requirements](https://tochi-mba.github.io/lumap/docs/reference/requirements.html) and [Glossary](https://tochi-mba.github.io/lumap/docs/reference/glossary.html)
- For developers: [The game kit](https://tochi-mba.github.io/lumap/docs/developers/game-kit.html), [Unity, step by step](https://tochi-mba.github.io/lumap/docs/developers/unity.html), [TouchDesigner, step by step](https://tochi-mba.github.io/lumap/docs/developers/touchdesigner.html), [The companion API](https://tochi-mba.github.io/lumap/docs/developers/companion.html), [MCP](https://tochi-mba.github.io/lumap/docs/developers/mcp.html), [The lab](https://tochi-mba.github.io/lumap/docs/developers/lab.html), and the [Unity](examples/unity-starter/README.md) and [Godot](examples/godot-starter/README.md) starters
- [How to write a docs page](docs/STYLE.md)
- [Changelog](CHANGELOG.md)

## Development

```bash
cargo xtask ci          # file lengths, fmt, clippy -D warnings, docs, site checks, cargo-deny, tests, coverage floors
```

Crates: `lumap-core` (geometry, blending, project format, cues, show maker, game Stage Kit & Room Breaker, haptics, rules, companion SafeMap),
`lumap-vision` (camera structured-light scan, focus/shadow diagnostics, optical beacon, ONNX hands),
`lumap-sources` (patterns, looks, widgets, video, songs, Spout, DS4Windows/HID gamepad),
`lumap-render` (CPU reference oracle + `wgpu`),
`lumap-control` (OSC in/out, MIDI, phone remote, Lab HTTP),
`lumap-session` (headless editor state, scans, settings, autosave, updater, vision worker, AI assistant),
`lumap-app` (`egui` editor, show player, CLI). `CLAUDE.md` describes conventions; `CONTRIBUTING.md` the workflow.

Headless GPU tests need a Vulkan adapter; on Linux without a GPU install Mesa's lavapipe
(`mesa-vulkan-drivers`) and run with `WGPU_BACKEND=vulkan`. Video tests need `ffmpeg`; MIDI
needs `libasound2-dev` to build on Linux.

Spout is compiled on Windows (MSVC, x64) through the pinned `spout2-rs` crate (whose `spout2-sys`
dependency vendors and builds the Spout2 SDK C++ sources) and needs a GPU at run time; CI builds
it, a projector proves it.

## Roadmap

NDI, Spout sending, true 3-D projector pose calibration, DMX/Art-Net, LED pixel mapping, and
macOS / Linux output windows with per-monitor DPI.

## Licence

Copyright REX Technologies. lumap is free for personal and other non-commercial use under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md). Making money with it needs a commercial licence:
ask in an [issue](https://github.com/tochi-mba/lumap/issues). Versions up to 0.14.0 were released
under MIT OR Apache-2.0. [NOTICE.md](NOTICE.md) lists the parts that are other people's work.
To report a security issue, see [SECURITY.md](SECURITY.md).
