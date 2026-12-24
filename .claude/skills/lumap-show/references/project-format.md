# The show file (`*.lumap.toml`)

The source of truth is `crates/lumap-core/src/project/` (`mod.rs` types, `params.rs` addresses,
`validate.rs` rules) plus `crates/lumap-core/src/warp.rs`, `mask.rs` and `cues.rs`. When this
page and the code disagree, the code wins: check it, and fix this page.

Always run `lumap validate <file>` after writing one; `lumap render` refuses a file with errors.

## Top level

```toml
schema_version = 1            # keep what the editor wrote
name = "Bowl of light"
blackout = false
master = 1.0                  # 0..1, everything
```

Then `[[sources]]`, `[[outputs]]`, `[[surfaces]]`, `[[cues]]`, `[soundtrack]` (and `midi`,
`camera`, which the editor writes; leave them alone). Ids are `[A-Za-z0-9_-]+` and unique per kind.

## Outputs: keep the editor's

Save the show from the editor and keep its `[[outputs]]` block as written. What matters in it:

```toml
[[outputs]]
id = "wall"
width = 1920
height = 1080
enabled = true
scan = "bowl.scan/wall"       # the scan folder, relative to this file; without it, no scan
[outputs.placement]
monitor = "\\\\.\\DISPLAY2"     # the projector's display
x = 1920
y = 0
[outputs.color]
brightness = 1.0
contrast = 1.0
gamma = 1.0
```

Pointing `scan` at another show's scan folder reuses that scan (only if nothing moved since).

## Sources

Paths are relative to the show file unless absolute. Colours are RGBA in 0..1.

```toml
[[sources]]                   # a still: PNG or JPEG, alpha respected
id = "ring"
kind = "image"
path = "../art/ring.png"

[[sources]]                   # a film, decoded by ffmpeg
id = "film"
kind = "video"
path = "../art/film.mp4"
playback = { looping = false, speed = 1.0, paused = true }

[[sources]]                   # numbered frames in a folder, or a .gif (which keeps its own timing)
id = "sparks"
kind = "sequence"
path = "../art/sparks"
fps = 30.0
playback = { looping = true }

[[sources]]                   # built-in animation
id = "glow"
kind = "generator"
pattern = "kaleidoscope"
speed = 0.6
color = [1.0, 0.7, 0.3, 1.0]

[[sources]]
id = "black"
kind = "solid"
color = [0.0, 0.0, 0.0, 1.0]
```

Other sources can take turns on one surface, with a soft change of 1.5 seconds between them:

```toml
[[sources]]
id = "holiday"
kind = "turns"
of = ["beach", "forest", "film"]   # ids of other sources, not of another "turns"
seconds = 8.0                      # each is up this long, 2 to 3600
```

Generator patterns (drawn on the CPU at about 256x256 pixels, in the shape of the surface
that shows them, so keep them for soft, big shapes; what they do not light is true black):
`plasma`, `noise`, `color_cycle`, `strobe`, `radar`, `grid_pulse` (classic); `edge_chase`,
`outline`, `scan` (edges of boxes and frames); `bricks`, `windows`, `blocks`, `wireframe`
(facades); `water`, `fire`, `aurora`, `stars` (nature); `disco`, `kaleidoscope` (party);
`hearts`, `candle`. `strobe` flashes 2.5 times a second at `speed = 1.0`: past
1.2 it would pass 3 flashes a second, the photosensitivity limit, so it is drawn at 1.2 and
`lumap validate` warns. Every pattern is held at that limit (`disco` at speed 1.5).

Other kinds, for live effects: `test_pattern` (`grid`, `bars`, `checker`, `ramp`), `camera`
(`device`), `room` (`projector`, `effect` = `trace` | `letters` | `shadow_fill` |
`shadow_monsters` | `snow` | `bounce` | `marble_run` | `topography` | `room_arcs` | `kintsugi` |
`shadow_portals` | `waterfall` | `shadow_vines` | `acoustic_ripples` | `fireflies` |
`tide` | `blueprint` | `laser_sweep` | `frost` | `window_light` | `lanterns` | `peekaboo` |
`cobwebs` | `black_hole` | `thunderstorm` | `christmas_room` | `room_apart`, `color`, `speed`, and
for the last twenty `intensity`, `audio_react`, `respect_clutter`, `camera_react`: effects drawn from the
scan and the live camera, such as snow settling on the room's real ledges; `christmas_room` also takes `christmas_mood` = `golden` | `coloured` | `icy`,
`christmas_snow` 0 to 1, `christmas_tree` and `christmas_visitors`; `room_apart` also takes `wildness`,
`points`, `apart_seconds`, `room_colors` and `second_color`), `paint`
(`projector`, `input` = `light` | `hand`, `brush` = `neon` | `ink` | `sparkle` | `rainbow`,
`color`, `size`, `fade_seconds`), `spout` (Windows).

Designing on the room as the camera sees it: `room_view` (`content` = any source but another
room view) lays its content over the camera's whole picture of the room, and every output with
a `scan` shows its share through the scan's camera-to-projector map, so one picture spans every
surface and projector. Lay the content out in camera space (an image the size of
`camera.png`, drawn over it). A surface showing a room view ignores its own warp; give it one
per scanned output. Cells across a depth step of over about 14 camera pixels are left out.
`room_edges` (`projector`, `color`, `speed`) is the room's edges from that projector's
`black.png`, in camera space, with a light running along them: content for a room view.

Looks (`lumap looks` lists them) are a generator, colour, speed and blend mode applied to a
surface in one go: `{"do":"apply_look","look":"Campfire","surface":"<id>"}`.

## Surfaces

```toml
[[surfaces]]
id = "bowl"
output = "wall"
source = "ring"
z = 2                         # draw order on the output, higher on top
visible = true
opacity = 1.0
blend_mode = "screen"         # normal | add | multiply | screen
locked = true                 # no handles in the editor, so it cannot be knocked out of place
[surfaces.crop]               # the part of the source to use, 0..1 of the source
x = 0.0
y = 0.0
w = 1.0
h = 1.0
[surfaces.warp]
kind = "quad"
[[surfaces.warp.corners]]     # normalised output coords: top-left, top-right, bottom-right, bottom-left
x = 0.7459
y = 0.80176
# ... three more
[[surfaces.masks]]
feather = 0.01                # soft edge, in surface units
subtract = false              # false: keep only the inside (a window); true: cut a hole
[[surfaces.masks.points]]     # surface space: (0,0) = first corner, (1,1) = third corner
x = 1.0
y = 0.5
# ... at least three points
```

Warps:

- `kind = "quad"`: four `corners`, perspective-correct.
- `kind = "bezier"`: `cols`, `rows` (1..16 patches each) and `control_points`, a row-major grid of
  (3·cols+1) × (3·rows+1) points in normalised output coords. For surfaces that bend.

Masks are polygons only (no circle type): make a circle with 64 points (`circle_mask` in
`showtools`). Source alpha also cuts: a PNG with a transparent outside needs no mask.

Black is no light. Where several surfaces overlap, `screen` or `add` lets light build up;
`normal` covers what is below.

## Cues

A cue is a set of live parameter values and a fade time. GO fades from the current values to the
cue's: numbers interpolate, booleans switch half way.

```toml
[[cues]]
id = "ready"
name = "Ready"
fade_seconds = 0.0
follow_seconds = 3.0          # the next cue goes by itself 3 s after this one's GO
[cues.values]
"/show/blackout" = false
"/show/master" = 1.0
"/surface/bowl/opacity" = 0.0
"/source/film/play" = false

[[cues]]
id = "roll"
name = "Roll"
fade_seconds = 0.5
follow_seconds = 184.0        # the film's length: then the next cue
[cues.values]
"/source/film/play" = true
"/source/film/restart" = true
"/surface/bowl/opacity" = 1.0

[[cues]]
id = "dark"
name = "Dark"
fade_seconds = 4.0            # no follow_seconds: the show stops here
[cues.values]
"/show/master" = 0.0
```

Cues run in file order; `{"do":"go"}` runs the next, `{"do":"go","cue":"roll"}` a named one. A cue
without `follow_seconds` waits for GO; on the last cue, `follow_seconds` loops the list back to the
first. `wait_for_go = true` beside `follow_seconds` stops the show and its song at the end of that
cue until GO, and the cues after it keep their times in the music (leaving `follow_seconds` out
there would end the timeline). `{"do":"stop_show"}` (or `/cue/stop`) stops the follow-ons and the music.

## Music

```toml
[soundtrack]
crossfade = 4.0               # seconds each song overlaps the next
length = 300.0                # optional: end the music here with a 6 s fade
[[soundtrack.tracks]]
path = "../music/song.mp3"    # relative to the show file
title = "Song"                # optional
seconds = 241.3               # its length, required: measured when added
```

The music starts with GO on the first cue and follows the cue list's timeline; the cues wait if a
song is heard later than asked, so pictures stay on the beat. It plays through `ffplay`. Add
songs with `{"do":"add_songs","paths":[...]}` (it measures `seconds`), or measure them yourself
with `ffprobe -v error -show_entries format=duration -of csv=p=0 song.mp3`.

## Live parameter addresses

The same addresses work in cues, `{"do":"param","address":...,"value":...}`, OSC (UDP 9000) and
the phone remote.

| Address | Value |
| --- | --- |
| `/show/blackout` | bool |
| `/show/master` | 0..1 |
| `/surface/<id>/opacity` | 0..1 |
| `/surface/<id>/visible` | bool |
| `/surface/<id>/z` | integer |
| `/surface/<id>/corner/<0-3>/x`, `.../y` | normalised, quad warps only |
| `/source/<id>/speed` | generator or room-edges speed 0..10, or video/sequence rate 0..16 |
| `/source/<id>/play`, `/loop` | bool (videos and sequences) |
| `/source/<id>/restart` | any value restarts from the first frame |
| `/output/<id>/enabled` | bool |
| `/output/<id>/brightness`, `/contrast` | 0..4 |
| `/output/<id>/gamma` | 0.2..5 |
| `/output/<id>/sharpen` | 0..2 |
| `/output/<id>/blend/gamma`, `/blend/<left,right,top,bottom>/width` | edge blending |

Changing anything else (a source's file, a mask, a warp kind) means editing the file and
reopening it with `{"do":"open","path":...}`.

## Checking a file

```bash
lumap validate show.lumap.toml                       # problems, exit code 1 on errors
lumap render show.lumap.toml --out preview --size 960x540            # one PNG per output
lumap render show.lumap.toml -o wall --out wall.png --software      # one output, CPU renderer
```

Read the PNGs. Images and generators (at time 0) show; a video comes out black, because `render`
polls the sources once, before ffmpeg has a frame. Judge a film by its own frames (you rendered
them) and, once it is loaded, by `GET /lab/projector/<id>.png` from the running editor. The
render shows the file's own values, not a cue's: set opacities in the file to preview a scene.
