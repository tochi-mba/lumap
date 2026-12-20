---
updated: 2026-12-20
related: [game-kit.md, ../perform/go-live.md]
---
# The film kit

Make a film in Blender, After Effects, DaVinci Resolve or Premiere that fits the room, and bring it back.

For people who animate or edit a film for the room's mapped surfaces in another program. The
two buttons sit beside **Export Complete Game Kit...**, under **Interactive -> Game Mode -> For
game developers**: **Export Film & Story Kit...** writes a folder to work from, and **Import
Creator Film / Folder...** puts the finished renders back on the surfaces.

## Export Film & Story Kit...

The button opens the **Film & Story Kit** dialog. Type or paste an *Export folder*, or press
**Browse export folder...**, then **Export Film & Story Kit**. The dialog lists each surface's
*Rectified surface texture sizes* and says how many room features, beats and markers went in.

The folder holds:

| File | What it is |
| --- | --- |
| `film-kit.json` | The room for a film: projectors, surfaces, room features and the music's timing (below). |
| `masks/<surface>.png` | One white-on-black matte per surface at its projector's size, with the surface's cut-outs and windows, to use as a track matte. |
| `uv-guide.png` | Every surface on the whole stage with its corners numbered `0:TL 1:TR 2:BR 3:BL`, a perspective grid inside, and its flat size, to spot a stretched or turned picture. |
| `room-backdrop.png` | A darkened picture of the room from each projector's scan on the whole stage, with the outlines of the ledges, corners and clutter the scan found, so you can see where the real door, ledge and switches are behind your timeline. A projector without a scan stays plain dark. |
| `open_in_blender.py` | A startup script for Blender 4 and 5 (below). |
| `README.txt` | A short guide to the kit for this room. |

**Note:** pure black, `#000000`, is wall that stays unlit. Paint each surface as a flat rectangle at
its `recommended_tex_size`; lumap bends it onto the wall.

## What film-kit.json holds

The top level:

| Field | What it is |
| --- | --- |
| `version` | The format's version, `1`. |
| `project_name` | The show's name, `Untitled show` when it has none. |
| `fps` | The timeline's frame rate, `30`. |
| `canvas_width`, `canvas_height` | The whole stage, every projector side by side, in pixels. |
| `outputs` | One per projector: `id`, `width`, `height`, `enabled`, and `stage_rect`, its place on the stage as `[x, y, width, height]` from 0 to 1. |
| `surfaces` | One per surface (below). |
| `room_features` | What the scan found, as in the game kit's `stage.json`: `id`, `kind` (`ledge`, `lip`, `upright`, `corner`, `clutter`), `output_id`, `outline_flat`, `keep_dark`, `score`. Left out when there are none. |
| `safe_map` | Where text stays readable on one projector: `output_id`, the grid's `width` and `height`, and `spots` (`stage_x`, `stage_y`, `surface`, `legibility`). Left out when there is none. |
| `soundtrack` | The music's timing (below). Left out when the show has no songs, no cues and no lyrics. |
| `files` | The names of the other files: `uv_guide`, `room_backdrop`, `blender_script`, `readme`, `masks`. |

Each surface:

| Field | What it is |
| --- | --- |
| `id`, `name`, `nicknames` | The surface's id (also used as its name) and any nicknames you gave it. |
| `output_id` | The projector it is on. |
| `role` | What it is for a game or a film, as in the game kit (`wall`, `door`, `floor` and so on). |
| `blend_mode` | `normal`, `add`, `multiply` or `screen`. |
| `z`, `visible`, `opacity` | Its drawing order on the projector, whether it shows, and how strongly (0 to 1). |
| `corners_norm`, `corners_px`, `stage_corners_norm` | The four corners, top left, top right, bottom right, bottom left: on the projector from 0 to 1, on the projector in pixels, and on the whole stage from 0 to 1. |
| `bezier` | For a curved surface only: `cols`, `rows`, and its control points in the same three ways (`control_points_norm`, `control_points_px`, `stage_control_points_norm`). |
| `aspect_ratio` | Width over height of the surface as it is on the wall. |
| `recommended_tex_size` | The `[width, height]` in pixels to paint it at: its long side between 512 and 2048, both even. |
| `masks` | Its cut-outs and windows on the stage, as in `stage.json`. |
| `mask_file` | Its matte, `masks/<surface>.png`. |

The soundtrack:

| Field | What it is |
| --- | --- |
| `tracks` | Each song in playing order: `filename` (the file's name only, never its folder), `title`, `start_seconds`, `duration_seconds`. |
| `total_duration_seconds` | The songs' length, or the cues' if they run longer. |
| `bpm` | The first song's tempo, when lumap heard one. |
| `beats_seconds` | Every beat on the show's timeline, from the bars lumap heard. |
| `sections` | One per cue: `id`, `name`, `start_seconds`, `end_seconds`, and `role`, `part` or `hit`. |
| `markers` | Points on the timeline: `time_seconds`, `label` and `kind`: `cue`, `hit`, or `lyric` for each timed line of a Kinetic lyrics widget's words (`[mm:ss] words`, typed in or from its file). |

## Open it in Blender

Run `blender --python open_in_blender.py` in the kit's folder. The script needs nothing else
installed. It clears the default scene, sets a black world, sets the render size to the stage and
the frame rate to `fps`, and makes:

- one flat mesh per surface, named by its id, at its place on the stage with its corners in the
  right order, showing `uv-guide.png` until you give it your own picture;
- `lumap_room_backdrop`, a plane behind them with `room-backdrop.png`, seen in the viewport and
  left out of the render;
- `LumapProjectorCamera`, an orthographic camera that sees the whole stage;
- a timeline marker for every marker in the soundtrack, and one at the start of each bar
  (`Bar_1`, `Bar_2`, ... for the first 256 beats).

## Bring the film back

Press **Import Creator Film / Folder...**. In **Import Creator Film / Folder**, type a *Film path*
or press **Choose render folder...** or **Choose master video or image...**, then **Import onto
surfaces**. It is one undo step.

- **A folder with a file per surface.** Name each render after its surface: `door_upper.mp4`,
  `left_wall.png`, or a folder of numbered frames called `door_upper`. lumap matches a name that is
  the surface's id, then the same letters without spaces and marks, then the id followed by `_` or
  `-` and more. A file ending `_add`, `_screen` or `_multiply` gets that blend. Files the kit wrote
  (`masks`, `uv-guide`, `room-backdrop`) are passed over, and when the folder has no media lumap
  looks in a `renders` folder inside it.
- **One master file.** Pick one video or picture made at the stage's size. Every surface shows its
  own part of it.
- **`markers.json`**, beside the files or picked by itself, becomes cues: one per marker, each with a
  quarter-second fade that runs on to the next marker without waiting for GO. It is a list of
  `{"time": 12.5, "label": "Door opens", "kind": "hit"}` (or `time_seconds`, `t` or `at` for the
  time, `text` or `name` for the label), bare or under `"markers"`. `hit` makes a hit cue; any other
  kind a part.

The dialog then shows the mode it used, a line for each surface and the file it got, how many
markers became cues, and the surfaces it left untouched. The status bar says the same in one line,
`Matched 7 surfaces: door_upper.mp4, ...`.

## What stays on the computer

Camera names never go in the kit: the camera the show uses, its extra cameras and the camera each
scan was made with are replaced by `[redacted-camera]` in `film-kit.json`, `open_in_blender.py` and
`README.txt`, and `room-backdrop.png` carries no camera details. Songs are named by their file's
name alone, without the folder they are in.

## Related

- [The game kit](game-kit.md), the same room for a game engine.
- [Go live](../perform/go-live.md), to play the film on the wall.
