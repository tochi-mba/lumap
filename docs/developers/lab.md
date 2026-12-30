---
updated: 2026-12-30
related: [mcp.md, logs.md, ../reference/cli.md]
---
# The lab

Drive the whole editor from a script on the same computer.

A script talks to lumap over **HTTP**, the way a web browser asks for a page, and the answers are
**JSON**, a plain-text way to write down lists of things and their values.

Start `lumap --lab` to open the normal editor with a local automation service. It listens only
on `127.0.0.1`, rejects browser-originated requests, and requires the random token written to
the platform data folder under `lumap/lab/session.json` (written with loopback-only permissions so
only your user account can read it on Unix-like systems; keep your user account private on Windows).
The token stays on this computer. Camera
images are served only to the local client connected to the lab, which may forward them if it is an
external AI tool; proof-sheet replies include base64 camera images only when **Allow sending room
photos to Claude** is ticked in Settings. The lab cannot grant itself live camera access for the AI
Companion (`allow_camera_view: true` is refused).

The standard-library client reads that session automatically:

```text
python scripts/lab/lab.py snap camera.png --frames 5
python scripts/lab/lab.py act '[{"do":"step","step":2}]'
python scripts/lab/lab.py get /lab/state
python scripts/lab/lab.py experiment scan-quality
python scripts/lab/lab.py post /lab/act '[{"do":"identify"}]'
```

`post PATH JSON` sends any JSON body (or `@file.json`) to any endpoint. The client names itself
on the Lab pill with `X-Lumap-Lab-Client` (`--client Claude`, or `LUMAP_LAB_CLIENT`; `lab.py`
by default), and says plainly when no lab is listening instead of printing a traceback. When an
assistant is active, the **Claude is working here** pill (showing **Claude is paused** when paused)
offers **Pause** / **Resume** (stopping a running batch within one step and blocking MCP edits with
HTTP 423 while reads still work), **End**, and a **Connected assistants** list where **Revoke**
rotates an assistant's key immediately (HTTP 401).

To have Claude Code make a whole show through the lab, use the `lumap-show` skill
(`.claude/skills/lumap-show/SKILL.md`): it covers the camera check, scanning, fitting surfaces to
real objects, content, music, cues and going live.

An experiment creates `lab-runs/<time>-<name>/` with the camera, editor, state, metrics and a
report ready for observations. This folder is ignored by Git. Use `act @actions.json` for a long
action list.

## Endpoints

### State, surfaces and ambient

- `GET /lab/ping` reports whether the server and editor are responsive.
- `GET /lab/state` returns the editor, show, outputs, selections, readiness, scan and frame-rate
  state. A projector's `scan` is `{"loading": true}` while the scan its show names is being
  read and `{"error": "..."}` when it could not be. Each surface's `seen` is what its
  projector's scan says about it (`null` without a scan): `sharpest_px`, the finest stripe
  width (4, 8, 16 or 32 projector pixels; 64 for softer) that keeps half the contrast of the
  coarse stripes there, `sharp` (8 px or finer: text and thin lines read), `kept` (that share
  for each width), `black` (its typical brightness with the projector black, 0 to 255),
  `lift` (how much the projector's white brightens it), `dark` (`black` 40 or under: a
  picture keeps its contrast there by day) and `say`, plain words for a soft surface ("box is
  out of the projector's focus: nothing thinner than about 32 px will read on it"). A box near
  the projector is out of its depth of field. Scans made before this was kept (no
  `sharp.png` in the scan's folder) give `sharpest_px: null`. `{"do": "outline_surface", "projector":
  "wall", "points": [[x, y], ...]}` adds a surface for an outline of any shape (normalised
  output coordinates): a level rectangle on the wall the outline is on, that shows only inside
  the outline. The result's `guess` is null when the scan told how that wall leans, else the
  sentence the inspector shows; with no scan the surface is the upright box round the outline.
  When the projector has a scan, the sides that run along a step back in the room (the front
  edge of something standing before what is behind it) are pulled in by `guard` projector
  pixels (default 4, 0 for none) so light meant for the object does not spill past it; the
  result's `guarded` lists those sides (side i runs from point i to point i + 1).
  `{"do": "balance_levels"}` sets each surface's level (`/surface/<id>/level`, 0 to 1, a
  scale on its colour) from the scan: what it sent back under white less black, median over
  its area; surfaces brighter than the darker third on their projector come down towards
  them, never below 0.25, and unseen ones go back to full. The result lists each surface's
  `brightness` and `level`. `{"do": "across_room", "source": "film"}` lays one picture over the
  camera's whole view: every surface on a scanned projector (or those named in `surfaces`)
  shows the part of it where it stands, read through its face's plane (`source_quad`), so the
  picture runs on from one surface to the next and nothing is drawn in the gaps.
  `{"do": "share_picture", "surfaces": ["a", "b"]}` does the same for a group, the smallest
  box round them being the whole picture; `own_picture` undoes either. The result names the
  surfaces laid and those `skipped` (no scan, or not seen). `{"do": "pin", "surface": "face",
  "name": "nose", "at": [x, y]}` puts a named pin on a four-corner surface (output 0..1; the
  same name moves it), `unpin` takes it off, and `GET /lab/surface/<id>/pins` lists them in
  the surface's own space (`at`), the output's, the projector's pixels and the camera's. `{"do": "seek", "source": "film", "seconds": 69.2}` puts that
  moment of a film on the wall (answering `at`, where it went, and the film's `length`);
  pause the film first with `{"do": "param", "address": "/source/film/play", "value":
  false}` to hold the frame while it is photographed. The ambient scene (what the room shows
  between shows) is changed one piece at a time, live or not:
  `{"do": "ambient_put", "surface": "lamp", "content": {"kind": "clock", "face": "analog"}}`
  puts a piece on a surface (give exactly one of `content`, `look` and `source`; `id` names it
  or replaces the piece of that id; `opacity`, `blend` and the part of the
  day are optional: `when` names it (`always`, `dawn`, `morning`, `midday`, `afternoon`,
  `golden`, `dusk`, `evening`, `night`), or `from` and `until` give its own hours, 0 to 24,
  past midnight when `until` is the smaller) and answers
  `piece`; every other piece stays as it is. `ambient_remove` (`id`), `ambient_clear` and
  `ambient_keep_wall` (one piece for every lit surface) are the rest.
  `{"do": "notice", "app": "Mail", "title": "Dinner at 8", "body": "see you there"}` shows a
  notification on every notifications banner (`"content": {"kind": "notifications"}`), as if
  the computer had just had one: how a banner is checked on the wall. It takes the same road
  as the computer's own (it reaches the wall on the next frame and fires any notification rule
  whose topic matches the app). `"image": "<path>"`
  gives it a picture (PNG, JPEG or GIF) as a message's photo would have: the file is read in
  the background and the notice comes once it has been (`{"image": "reading"}`; no such file
  is an error).
  `{"do": "ambient_put", "surface": "door", "content": {"kind": "now_playing", "style":
  "atelier"}}` puts a live Now Playing + spectrum visualizer + master speaker volume panel there;
  `style` is `atelier`, `minimal`, `neon` or `retro`, and `show_art`, `show_visualizer`,
  `show_volume`, `show_progress`, `color`, `peak` and `wide` are optional and live-editable at
  `/source/<id>/*`.
  `{"do": "ambient_put", "surface": "panel", "content": {"kind": "device_status", "style":
  "neon"}}` puts a live device status panel there (the laptop's battery, its Wi-Fi and the
  phone's battery); `style` is `orb`, `minimal`, `neon` or `retro`, and `show_laptop`,
  `show_wifi`, `show_phone`, `show_labels`, `show_ssid`, `color` (`[r, g, b, a]`), `peak`,
  `layout` (`auto`, `row`, `stack`) and `wide` are optional. Its shape is measured from the
  surface, and `/source/<id>/style` and the rest change it live.
  `{"do": "ambient", "enabled": true, "after": 20, "fade": 3, "level": 0.8, "on": true}`
  sets what is given: `on` shows it now or sends it away, `hold` keeps it off, `hour` holds an hour of the day
  (0 to 24) on the wall in place of the clock's, so the pieces of that part of the day can be looked
  at and photographed now (`"hour": null` follows the clock again, as it does by itself after ten
  minutes; automations and the lamp keep the real time). `ambient` in
  `/lab/state` has the settings, `state` (`off`, `waiting`, `fading_in`, `on`, `fading_out`),
  `mix`, `next_in`, `hour` (the hour it is at; null while no piece has hours of its own), `held_hour` and every piece in full. Never rewrite the show file for content:
  `{"do": "add_source", "id": "film", "content": {"kind": "video", "path": "a.mp4"}}` and
  `{"do": "set_content", "surface": "box", "source": "film"}` add it without closing a window
  (out of show mode only; `ambient_put` is the one that works while live), and `param` works while
  live (it arrives as a controller's value would). `{"do": "square_surface", "surface": "box", "checker": true}`
  moves a four-corner surface's corners so its picture is a rectangle on the face it lies on,
  as the camera sees it (the face's plane is fitted from the scan; `flat` says how much of the
  surface lies on it, `moved` how far the farthest corner went); `checker` puts a
  checkerboard on it in the same undo step. While a scan runs, `scan_story` says how it is going: what it is doing with the pattern
  that is up (`stage`), how exactly pixels are placed so far (`precision`, in projector pixels
  across and down), how clearly each stripe pair read (`pairs`), and what is being set on the
  camera (`camera_setting`) and what became of that (`camera`, `null` until the photos are
  taken). `POST /lab/act` runs one or more editor actions.
### Camera, drift and raw fixture recording

- `GET /lab/camera/drift` compares a fresh camera picture with each scan's photo of the room
  and answers, per projector, how far the camera has moved since that scan (`dx`, `dy`,
  `moved` in camera pixels; `score` and `sure` say how well the pictures matched). The light
  may differ: the pictures are matched by their edges. `{"do": "follow_camera", "dx": ...,
  "dy": ...}` shifts every scan by that move so it fits the camera where it stands now; the
  scans reload for a few seconds. The editor checks on its own every 15 s while the camera
  is on (never during a show or scan) and shows "Camera moved N px since the scan" with
  *Re-align* and *Scan the room again* when two checks in a row agree on 2 px or more.
- `GET /lab/cameras.json` lists every configured camera slot (`id`, `name`, `role`, `device`,
  `busy`, `status`) along with `available` devices; `GET /lab/camera.png?camera=<id>`
  photographs a chosen camera slot or role (`main`, `second_view`, `audience_view`, `drawing`,
  `film_only`), and `{"do": "camera", "camera": "<id>", ...}` configures or holds a specific
  camera busy. `GET /lab/camera.json` returns camera details (`looking` is true while the cameras are still
  being listed, when an empty `devices` means "not known yet", and `lag_ms` reports the last
  measured scan lag in milliseconds). `GET /lab/camera.png` (or `?settle_ms=300&frames=3`)
  defaults its settle wait and median frame count from `camera_lag` when query parameters are
  omitted, and returns a settled per-pixel median. A camera that had to be started for the photo is waited
  for (up to 15 s): the settle time counts from its first picture of the room, and a camera
  that sends only black or a sign (a phone's loading spinner) is answered with 503 and why,
  never with a black photo (a camera that sends none for 15 s is started afresh once before
  that answer). A photo also leaves out frames that are a sign and frames taken
  while the camera's exposure is still moving (it waits up to 3 s for two frames in a row that
  agree), so one photo can be trusted without retaking it. During a show a photo is a still of
  the moment: one frame, taken as it comes. The camera stays open for a minute after each
  photo, and `{"do": "camera", "hold": true}` keeps it open for 30 minutes (a number holds it
  that many seconds, `false` lets it go): a phone's camera opened afresh can frame the room up
  to a hundred pixels differently, which a scan does not survive. Design keeps the camera
  open too, once a projector has a scan. Each photo's `X-Lumap-Framing` header says, per
  scanned projector, how far its framing is from the scan's photo of the room (`dx`, `dy`,
  `moved` in camera pixels, `score`, `sure`); `lab.py snap` prints it. Photos only accept frames
  captured after the request arrived and attach `X-Lumap-Captured-At` (Unix ms) and
  `X-Lumap-Frame` (stream frame counter). If the stream stalls or sends repeated byte-identical
  frames (`frozen`), `/lab/state` reports `camera.status.state: "frozen"` and `GET /lab/camera.png`
  refuses with `503` instead of returning a stale or frozen frame. An action camera whose one
  live picture has ended reports `needs_restart`: only a person can bring it back (battery out
  and in), so waiting or asking again is no use. `{"do": "camera",
  "busy": true}` holds the camera off (the phone is taking a call): it closes, and every
  photo, scan, check and recording answers 409 at once that it is busy, until `"busy":
  false`; the state's `camera_busy` says so. The state's `camera_moved` is the camera's
  agreed shift since the scans with a plain `say`: content drawn through the scan is
  unaffected, anything kept in camera pixels from before is off by that much. `POST /lab/record` captures a raw camera fixture clip (`{"seconds": 5}`, at most 120) for debugging or calibration; it is separate from show recording, which only a person can start or stop.

### Projector, editor UI and scans

- `GET /lab/projector/<id>.png` and `GET /lab/ui.png` capture the exact output and editor.
  A projector window that cannot be photographed (the editor is minimised, and then nothing
  paints) is drawn instead by the reference renderer, without the editor's handles or hand
  cursor. A shared screen's pixels never leave in either: while the show has a screen source,
  a projector's picture is always drawn this way with each screen a dark card carrying its
  name, and `GET /lab/ui.png` answers `409` while a screen is uncovered or the screen picker is
  open (cover the screens with *Cover all* first). No switch lets them out. Keep the editor window up during a show: while it is minimised, eframe sleeps 10 ms
  every frame, so the projectors run a little slower.
  `GET /lab/ui/tree` returns accessible widgets, with window titles offered to be shown again or
  listed in the open window picker replaced by `(the title of a window)` (also inside longer labels
  and values); clicking a picker row by its `rect` with `click_at` still selects it. `POST /lab/ui` injects ONE event, a single
  object named by `kind` (not a list): `{"kind": "click", "label": "Scan the room"}` (with
  `"nth": 1` for the second of that label), `{"kind": "click_at", "x": 120, "y": 40}`,
  `{"kind": "type", "label": "Name", "text": "Dream"}` (no `label`: the focused field; with
  one, the text field named by those words or by the caption beside it, and an error that says
  so when no field takes text there),
  `{"kind": "key", "key": "Enter", "modifiers": ["ctrl"]}`, `{"kind": "drag", "from": [x, y],
  "to": [x, y]}` or `{"kind": "scroll", "x": 600, "y": 400, "dy": -120}`, in editor points
  from the window's top-left. Some answers are for a person only: the lab's click or key on one of
  them is refused with `403`, and the lab can press *Ask me later* and go on. While the question of a
  phone is open, `/lab/ui` waits and then answers `409`.
- `POST /lab/scan` scans every output; `{"projector":"left"}` scans one; `{"careful": true}`
  scans carefully whatever the room (slower, for daylight: each stripe photographed slowly as
  the median of seven frames, fainter stripes read; a bright room gets it by itself). The
  answer's `careful` lists the projectors scanned carefully. Read results from
  `/lab/scan/<id>/photo.png`, `map.png`, `footprint.png`, `steps.png` (white where the room
  steps back, in the camera's view: the edges of things that stand in front of what is behind
  them), `unreached.png` (camera pixels inside the lit area that received no projector light,
  with occluding edges highlighted), `/lab/scan/<id>/features.json` (the edges worth
  lighting and the clutter to keep dark, as the **Library** lists them: `id`, `name`, `kind`,
  `outline`, `normal`, `sure`, `why`, `keep_dark`, `score`, and `light`: `off`, `on`,
  `kept` or `covered`, with the `surface` that lights it;
  `{"do": "room_edge", "edge": "Long ledge, upper left", "on": true, "look": "line"}` switches
  one, and without `edge` all the sure ones), and `/lab/found/<id>` (each surface's `depth_step` is the share of its outline
  that runs along such a step). Each surface in `/lab/state` also includes `occlusion`
  (a plain note when an unreached shadow sits right beside one of its edges, or `null`). A
  projector's `scan` in the state lists `troubles`: areas of the camera's picture that
  were clipped white, whose fine stripes blurred, or that the room's
  light washed out (`washed`: pale surfaces in daylight, which the projector brightens too
  little for stripes to read), with what to do. The state's `scan_running` says whether a scan is still going, and `scan_outcome` how it ended: `done`, `cancelled` or `failed: why`. A scan the lab starts closes the scan sheet automatically once it finishes while preserving `scan_outcome` and `warnings` in state.
  It moves no surface, since nobody is there to answer the review: the outcome's `surfaces` names those
  left where they were, to be put right by hand. A review a person has open is theirs: `start`,
  `close` and `cancel` are refused with the reason until it is answered.
  A scan the lab starts does not stop for advice about the camera's aim unless the camera
  sees nothing; the advice comes back as `warnings`. When the camera sees nothing, the answer is
  `{"ok": false, "adjust": [...], "next": "..."}` and the scan waits with the projector white:
  it looks again by itself once the light is in view, `{"do": "scan_control", "verb": "retry"}`
  looks again now and `"cancel"` gives the wall back. With no answer it stops by itself after two
  minutes (a person at the editor, moving the mouse, keeps it waiting). The rest of the lab works
  meanwhile.
  A full scan then checks its unsure places close up ([How the scan checks itself](../rig/scan-details.md#how-the-scan-checks-itself)); `{"closeups": false}` leaves that out. The outcome's `closeups` gives `checked`,
  `planned`, `left_out`, `stopped` and `places[]`, each with its `projector`, `what`, `box`, `reason`, `surfaces`,
  settings (`level`, `low`, `surround`, `finest`, `frames`, `settle_ms`, `min_diff`) and what it
  changed (`read`, `improved`, `filled`, `flagged`, `moved`), or its `error` (`too bright here
  to read` where the projector brightens the box by under 3 grey levels).
- `{"do": "scan_closer", "surface": "box"}` checks one surface close up, as its inspector's
  *Look closer* does; `{"do": "scan_closer", "box": [x0, y0, x1, y1]}` (projector pixels, with
  `"projector"`, else the first scanned one) checks a box. The action list waits for it and
  answers the same `closeups` record. Refused while live.
- `closeup`, `projector_check` and `outline_check` work while live as long as no show is
  running: a room that idles in its ambient scene is always live, and the scene steps aside for
  the check's pictures and comes back afterwards. During a show they refuse, and
  `projector_check` also refuses while the wall is blacked out.
- `POST /lab/closeup` with `{"projector": "wall", "box": [x, y, w, h]}` (projector
  pixels) scans that box again close-up and reads it into the room scan: grey everywhere
  else so a phone's exposure holds still, stripes lit for what the object reads under that
  grey (or `"level"` and `"low"`), 4 pixel stripes at the finest (`"finest": 2`). The
  answer says how many camera pixels read and to what band width. About a minute.
  `"slow": true` reads an area daylight washes out (a `washed` trouble): full-brightness
  stripes, each photo the median of 7 frames taken 1.8 s after it goes up, and a floor of 3
  levels between a stripe and its inverse where the usual is 6. Several minutes for a box.
- `POST /lab/projector_check` with `{"projector": "wall"}` puts the projector white, then
  black, and says whether its light still lands where its scan saw it land: `moved` (`null`
  when that cannot be told), `answer`, `slide` (`dx` and `dy` in the projector's own pixels, when
  it moved as a whole), `overlap` (how much of the two footprints agree, 0 to 1), `dx` and `dy`
  (how far the footprint's centre moved, camera pixels; somebody in the light moves it too),
  `size` (now over then), `camera` (the camera's own shift, found from the black photos or, in a
  dark room, from the middle of the white ones, and taken out; `sure` is false when neither
  showed it), `inside` (the share of the light seen now that lands inside the scan's footprint),
  `seen` (the share of the scan's footprint seen lit now) and `say`. The `answer` asks the four
  sides of the light, each on its own: `still`; `moved`, only when opposite sides say the same;
  `reshaped` (zoomed or tilted); `in_the_way` when they disagree, which is what a person, a cat or
  a new chair in the light does; `cannot_tell` when too little of the outline is in the picture, or
  by day. Act only on `moved`. By day
  the camera sees the projector's light only on dark surfaces (pale paint brightens by a few
  levels), so `seen` falls: that is not a move. Where it can be seen its brightening is then
  matched with the scan's to find any shift, and when that cannot be told `moved` is `null`
  and `say` asks for the curtains closed or after dark. Two photos, a few seconds.
- `{"do": "align_check", "surfaces": ["box"], "apply": false}` is the editor's alignment
  check (every visible surface when `surfaces` is empty or left out): each surface's outline
  is projected as thin lines on grey and photographed with and without, and every side
  measured against the object's edge. The action list waits for it (a few seconds a
  projector). `result.surfaces[].sides[]` gives each side's `name`, `offset` (median, camera
  pixels, + = the line landed outside the object), `ends` (a straight side's offsets at its
  two ends), `worst`, `samples`, `within` (the `tolerance`, 1 camera pixel unless given) and
  `move_px` (the correction, projector pixels), or `measured: false` with `why` (`on_frame`,
  `not_in_camera`, `too_short`, `no_edge`, `no_line`, `over_exposed`) and `reason`. A surface
  that could not be checked at all has `checked: false` and `why`. `"apply": true` moves the
  surfaces by the corrections as one undo step after the check (`applied`); `"auto": true`
  applies and checks again until `aligned`, three rounds at most (`worst_by_round`). Refused
  while live.
- `POST /lab/outline_check` with `{"projector": "wall", "points": [[x, y], ...]}`
  (projector pixels) draws the outline on the wall as a thin line on grey, photographs it
  with and without, finds the object's real edge in the photo (`"step"`: `darker` when the
  object is brighter than what is behind it, `brighter`, or `either`) and measures the line
  against it all the way round. The answer has `median` and `worst` in camera pixels, how
  much of the line was `seen`, and `corrected`: the outline put right, in projector pixels.
  The edge is found in the grey photo taken for the check, not in the scan's, so a camera
  that has moved since the scan does not show up as a miss. `over_exposed` is the share of
  the outline where the object reads white (a line blooms there and no number is given;
  dim the room's light on it or the grey), and `on_frame` the share that is the edge of
  the projector's own picture, not of the object. Several outlines go as `"outlines": [[[x,
  y], ...], ...]` (up to 64): two lines side by side read as one, so outlines that share an
  edge or run within 16 projector pixels of each other are photographed in different `sets`
  after one shared grey photo, and the answer's `outlines` has one answer per outline (an
  outline the camera does not see answers `ok: false` with its `error`).
- `GET /lab/found/<projector>` lists the surfaces the scan found, each with `depth_step` (how
  much of its outline runs along a step back in the room), `stretch` (how much more the
  projector's pixels spread on it than on the main wall) and `shallow` (over 2.5: the light
  grazes it and nothing drawn there reads).
- `POST /lab/realign` performs the drift check and re-alignment.
- `POST /lab/locate_controller` finds the lamps in the room one after another: every light bar
  goes dark, one is lit white, the camera finds it, and its place is put on any scanned
  projector and surface. With no body it is every lamp that is switched on (with no lamp chosen,
  the one controller); `{"pad": "Shelf"}` is one, by its name, its id or its number as a lamp. It
  returns `{"ok": true, "location": ..., "lamps": [...]}`: `location` is the place of the first
  lamp that has one, and `lamps` has every lamp with its `number`, `id`, `name`, `here`,
  `location` and `stands` (what its card says of the place). Places are kept in the show (`[[game.lamps]]`, or `[game].controller_location`
  with no lamp chosen) and in `stage.json`. `GET /lab/state` has `game.controllers` (every
  controller with its name, role and battery) and `game.lamps`.
- `POST /lab/preview` takes `{"projector": "<id>", "png": "<base64 PNG>", "seconds": 1.2}`,
  displays the image on `projector`, waits `seconds` (scaled up for measured camera lag when
  needed) until exposure settles, photographs it through the camera, clears the projector back to
  normal, and returns the camera PNG. Concurrent requests are queued one at a time so multiple
  clients never collide on the wall.
- `POST /lab/preview/schedule` (`{"projector": "<id>", "hour": 21, "lock_exposure": true,
  "seconds": 1.2}`) is not run yet: it checks its body and answers `501`. Call `POST /lab/preview`
  once the room is dark.
- Editor-only surface & scan actions let lab scripts act without raw clicks:
  `{"do": "delete"}` (`surface`, `cue`, `source`, or selection), `{"do": "duplicate"}` (`surface`
  or `cue`), `{"do": "lock", "surface": "...", "locked": true}`, `{"do": "align", "surface": "...",
  "op": "flip_h"}` (`flip_h`, `flip_v`, `rotate`, `fit`, `center`, `match_aspect`),
  `{"do": "curve", "surface": "...", "curved": true}`, `{"do": "mask", "surface": "...",
  "action": "add"}` (`add`, `clear`, `invert`, with optional `points`), `{"do": "scan_control",
  "verb": "close"}` (`start`, `cancel`, `close`, `retry`, `accept`; the last two answer a scan
  that waits, also one a person started, and the lab has it from there on), and
  `{"do": "illusion_viewpoint", "id": "sofa", "pairs": [...]}` for 3D perspective viewpoints.
### Vision, logs, activity and lint

- `GET /lab/vision/<name>.png` returns one of the pictures the camera's helpers work from: `camera`
  (the picture as it is now), `edges-<projector>` (the edges in that projector's scan),
  `shadow-<projector>` (while a shadow effect runs) and `spot` (the camera's picture with a ring
  round the light it follows). Any other name answers `404`.
- `POST /lab/vision/to_projector` with `{"projector": "wall", "points": [[x, y], ...]}` (pixels of
  the scan's photo, or 0 to 1 with `"normalized": true`; up to 4000 points) says where each point lies on
  that projector, through its scan: `camera_size`, `projector_size` and `points[]`, each with
  `camera`, `projector` and `normalized` (the last two `null` where the scan saw nothing).
- `POST /lab/vision/snap` with `{"projector": "wall", "points": [[x, y], ...]}` pulls an outline (3 to
  4000 points, in pixels of that projector's scan photo) to the strongest edge near it, no further than
  `reach` pixels (1 to 64, 8 unless given). `step` says which edges count, going outward: `either`
  (unless given), `darker` or `brighter`. It answers `points` (more of them than you sent, close
  together along the outline), `found` (how many met an edge) and `moved` (how far, typically).
- `POST /lab/glare_check` with `{"projector": "wall"}` looks for light that comes back too strongly or
  lands where it should not: `max_window_luma`, `stray_fraction` and `spots[]`, each with its `kind`,
  its place (`camera_rect`, `projector_rect`, `projector_norm_rect`), `mean_luma`, `peak_luma` and
  `surface_id`.
- `GET /lab/logs?lines=300&level=debug&grep=text` returns the app's most recent log lines
  (1 to 5000, at `error`, `warn`, `info`, `debug` or `trace` and up, only those containing
  `grep`) and the path of this run's log file.
- `GET /lab/why` returns the verdict on the run before this one: `run`, `text` (the verdict in
  words) and `verdict`, which has how it ended (`ending`, `summary`), the first error, the hang or
  the panic, what was slow, the processor and memory at the end, the last minute of lines, and
  `cannot_tell` for what the file does not hold. `GET /lab/why?run=<id>` reads another run (the
  end of its id is enough; this run's own id reads the run under way). `verdict` is what
  `lumap logs why --json` prints; [The logs](logs.md) has the fields.
- `GET /lab/activity?since=N` returns the last 50 recorded automation actions, the active
  `X-Lumap-Lab-Client` label (`"Claude"`, or `"Lab"` by default), and whether the operator has
  clicked **Pause the lab** in the top-bar Lab pill (while paused, mutating calls answer HTTP
  `423` while read endpoints keep working).
- `GET /lab/rig` says what has the wall or the camera now, so a script can wait without guessing:
  `busy`, `holder` (`scan`, `align`, `closeup`, `beacon`, `placed_check`, `recording`, `camera_busy`,
  `camera_hold`, or `null` for nothing) and `holds`, one flag for each of these and
  `hold_remaining_secs`. Its `camera` has `configured`, `state` (`off`, `starting`, `on`, `frozen`,
  `failed`, `needs_restart`), `streaming`, `starting`, `frames_seen`, `has_frame`, `problem` and
  `lag_ms`.
- `POST /lab/lint` (`?projector=<id>` + raw PNG body, or `{"projector", "png_base64"}`): inspects a candidate projector PNG frame against edge blends, scanned depth steps/unseen gaps, pale overdrive caps, scanned room edges, and focus sharpness without modifying the show.
- `POST /lab/ambient/lint` (`{"surface": "door"}`, or `?surface=<id>` + raw PNG body) looks at an
  ambient piece on its surface the same way and answers `ok`, `surface`, `count` and `findings`.

Every raw request needs `X-Lumap-Lab: <token>` and a localhost `Host` header (when HTTP `401` is returned after a lab restart, re-read the lab session file on disk for the new token). Camera names
never leave the lab: every answer calls each camera by its alias, `camera 1`, `camera 2` (in
the order `GET /lab/camera.json` lists them), and `{"do": "camera", "device": "camera 2"}`
chooses one by it. `open` keeps the camera and the open projector windows the lab chose, and
`{"do": "new", "keep": "outputs"}` starts a new show with this one's projectors, their scans,
their open windows and the camera (the result lists the projectors kept). Actions mirror the
editor: open/demo/new/save, step/select, add a surface, set corners, apply a look, set a parameter,
store or GO a cue, identify, overlay or show a pattern, open/close outputs, go live/leave, undo,
redo, wait, choose a camera, set the camera's picture upright (`{"do": "camera_rotation",
"degrees": 90}` turns it a quarter clockwise from the picture as the camera sends it, finds and
cuts off the black bars a phone on its side sends, and takes `"mirror": true` to flip it; the
answer says the turn, the flip and the crop; refused live, and scans taken another way are not
used until the projectors are scanned again). Show recording (`{"do":"recording","on":true}`) is refused from the lab: a person must start or stop show recording at the computer (or via the **Full** phone remote, `R`, plugged-in MIDI/gamepad, or loopback OSC). For raw camera fixture clips instead, see `POST /lab/record`. The
state's `recording` block still says how it stands and how the last one ended: `adding_sound` while
the show's music is laid under the film, and in `last`, `sound` (true when the saved video has
the music) and `sound_problem` (why not, when music played but could not be added). Run the
client with `--help` for its commands.

### Actions (`POST /lab/act`)

Every action, by its `do`, with the control that does the same in the editor:

| `do` | In the editor |
|---|---|
| `open`, `demo`, `new`, `save` | Menu: Open, the start page's demo, New show, Save |
| `step`, `select` | the workspace tabs, `"step"` 1 to 5 for Rig, Design, Ambient, Interactive and Perform; clicking a projector, surface, content or cue (`"what": "cue"` picks it in the cue list) |
| `map_room` | the finished scan's and the canvas strip's "Use these": optional `"projector"` (every scanned one without it) and `"leave_out": ["door"]`; answers `surfaces` and `said`. `GET /lab/found/<projector>` says how each place stands (`name`, `map`: `on`, `off` or `in_show`, `surface`, `left_out_because`) |
| `add_surface`, `rename_surface`, `straight_screen`, `outline_surface` | Design's "+ surface" (accepts optional `"name"` and `"corners"`); its "Name" box in the inspector (both also work live when idle); "+ Add" ▸ "Straight screen"; "Tools" ▸ "Pick a thing in the photo" |
| `set_corners`, `square_surface`, `snap_edges`, `make_level`, `pin`, `unpin` | dragging corners; the surface inspector's "Fit to scan" ▸ "Square to the object", "Snap to edges" (answers `moved`, and `said`: which sides it left alone and why), "Make level"; "Tools" ▸ "Pin a point" |
| `room_edge` | the library's "Light on the room's edges": a row's switch and its look, "All on", "All off" |
| `align_check` | "Check alignment of all surfaces"; a surface inspector's "Check alignment"; the sheet's "Apply corrections" |
| `scan_closer` | a surface's "Look closer"; the sheet's "Skip the close-up checks" |
| `balance_levels`, `across_room`, `share_picture`, `own_picture`, `follow_camera` | Design's "Tools" ▸ "Even out bright and pale"; the surface inspector's "Across the room", "Share one picture" and "A picture of its own"; the status bar's "Re-align" |
| `apply_look`, `seek`, `param` | "Apply look"; the content's "Position"; any slider or toggle with an address |
| `store_cue`, `go`, `stop_show`, `add_songs`, `make_show`, `clear_show` | Perform: "Keep this look as a new cue", "GO", "Stop all", "Add songs", "Make the show", "Remove made show" |
| `identify`, `overlay`, `show_pattern`, `open_window`, `close_window` | "Identify"; a projector's Calibration ("Match the greys"); its "Test pattern" picker; "Turn this projector on" / "Turn this projector off" |
| `go_live`, `leave_live`, `undo`, `redo`, `wait` | "Go live"; Escape twice; Undo; Redo; (pacing only) |
| `pace` | how fast the lab works on screen: `{"do": "pace", "pace": "instant"}`, `watch` or `slow` |
| `camera`, `camera_rotation`, `recording` (refused; read-only status) | Rig's camera; turning its picture; Perform's "Record now" (person only) |
| `add_source`, `set_content` | Design's "+ Add" in the Library; choosing a surface's content |
| `delete`, `duplicate`, `lock`, `align`, `curve`, `mask`, `illusion_viewpoint` | the surface, cue and content menus; the surface inspector |
| `scan_control` | the scan sheet's own buttons |
| `ambient`, `ambient_put`, `ambient_remove`, `ambient_clear`, `ambient_keep_wall`, `notice` | the Ambient workspace |
| `save_mapping`, `apply_mapping`, `export_mapping`, `import_mapping`, `delete_mapping` | Design's "Tools" ▸ "Mappings": "Save current spot…", "Export mapping…", "Import mapping…" and the saved room spots |
| `game`, `lamp` | Interactive's Game Mode, its kit export and rumble; the Room Lamp and Light Bridge |
| `rule`, `notify` | the Automations card's rules; "Send test notification" |
| `companion` | Interactive's AI Companion (`lumap.companion.v1`): face, speech bubble/TTS, safe move, dead zones, show pause, idle sleep, clutter avoidance, adaptive text scaling, simulated view (`GET /lab/companion/view.png`, `zones.json`, `events.json`), SDK |

Every action answers `ok`, or `ok: false` with an `error` saying why: a name that is not there,
nothing to undo, or something the show cannot do now. While the show is live the lab may do
what a person at the show-mode screen can (step, select, `go`, `stop_show`, `param` the way OSC
sets it, `seek`, `save`, `open_window`, `follow_camera`, keeping the camera open or
holding it off, the ambient actions and `notice`, `lamp`, `notify`, `rule`, `companion`, `game`, and
saving, exporting or deleting a mapping) and is refused the rest with the reason, never answered `ok` for an edit it did
not make. What a button, a key, the phone or OSC also does is the same command for the lab and
keeps the same rules: `go` is held back by the GO guard and starts the countdown before a show
(the answer's `counting_down`, and the state's, are the seconds left), and an address that is a
command (`/cue/stop`) works in `param` as it does over OSC. A close-up, projector check or outline check has the wall to itself: a scan, another
check or `show_pattern` asked for meanwhile is refused until it is done. Under Blackout
`show_pattern` is refused too, and `go_live` takes down a pattern left up; taking one down
(`show_pattern` with `clear`, `overlay` off) is always allowed, live too.

The person at the editor comes first. While they drag, type in a field, adjust a scan they
started, or have Settings, the Go live check or a question open, a request that changes something
waits up to 10 s and then answers `409` with what they are doing: ask again. Reads never wait.
Only a person holds the lab up: the caret that the lab's own typing left, a dialog its click
opened and its own scan do not. Typing counts for 10 s after the last key or move, and anything
left open for 2 minutes.

The music and the show maker are actions too. `{"do": "add_songs", "paths": [...]}` adds audio
files to the show's music and `{"do": "make_show"}` makes the show (`"minutes": 10` for a set
length; as long as the music otherwise). Both do their slow part in the background: `music` in
`/lab/state` lists the songs once they are read, and `music.making` says what the show maker is
doing and is `null` when it is done. Neither ever stops a show that is on: what is ready waits
until it is over, and `music.ready_and_waiting` says so (`null` otherwise). `{"do": "go"}` starts a made show and its music, `run` in
`/lab/state` says where it is (`elapsed`, `total`, `song`, `next_in`), `{"do": "stop_show"}` stops
it, and `{"do": "clear_show"}` takes a made show out again.

`missed` in `/lab/state` counts the pictures the projectors did not get (a late picture leaves
the last one on the wall): `last_minute`, `show` (since show mode began), `longest_gap_ms`, and
`projectors`, each with its own three counts. The show screen says *Smooth* when the last minute
missed none. [The logs](logs.md#missed-pictures) says how they are counted.

`busy` in `/lab/state` becomes `true` if the show stays below 20 fps for several seconds while live, and `pace` says where the frames of the last two seconds went, in milliseconds a
frame: `frame_ms` from one frame to the next, lumap's own work by part (`show_ms`, `camera_ms`,
`upkeep_ms`, `panels_ms`, `windows_ms`), `waiting_ms` for the rest (the graphics card showing
the frame, a display's refresh), `worst_ms`, `slowest_part` (`slowest_ms`), and
`heaviest_sources` (`[{id, ms}]`). A show that runs slow with little work and much waiting is not
short of processor.

- `GET /lab/state` also gives each mapped surface a `usable_area` object reporting the clear,
  un-feathered projector area (`clear_fraction`, pixel rect `clear_px`), scan focus
  (`sharpest_px`, `sharp`), and ambient brightness (`black`, `lift`, `dark`). Each entry of `content` says how late its picture is (`behind`, in seconds): a film whose decoder
  does not keep up with the show's clock falls behind against the live cue clock, and anything over `0.5 s`
  shows in both `/lab/state` (`content[].behind`) and the status bar.

`game` in `/lab/state` reports Game Mode (`enabled`, `phase`, `sender`, `builtin`, `name`, `hud`,
`last_export`), connected controller status + `location`, beacon scan state, and Room Lamp /
Ambient Light Bridge state (`lamp.mode`, `tile` (the editor's Controller Lamp tile: `Follow
Show`, `Ambient Glow`, `Light Bridge` or `Lamp off`), `effect`, `ambient`, `brightness`,
`active_rgb`, `owner`, `bridge` with `ready` and its `readiness` banner: the bridge animates
only once the controller is located inside a projector's light). `{"do": "game", "builtin": "Light Chase", "rumble": "portal", "export": "<dir>"}` starts a room game by its name (`true` is Room Breaker, `false`
stops whichever runs; `name` in the state says which that is), toggles Spout Game Mode (`enabled`), restarts (`restart`), exports Stage Kit,
or triggers haptic rumble (`rumble`); `{"do": "lamp", "mode": "ambient", "ambient":
"light_bridge"}` drives the Room Lamp and Ambient Light Bridge live.

`automations` in `/lab/state` lists active IFTTT `When -> Then` rules (`rules`, `enabled_count`),
recent notifications (`recent`), and starter `presets` (`sunset_evening`, `messages_hallway`,
`battery_low_status`, `nobody_home_blackout`, `friday_night_mix`, and more). Rules support
triggers (notifications, cues, ambient changes, sun events, weekday/time schedules, battery
low, Wi-Fi lost, room empty, someone comes in, presence, music changes, projector moved,
camera/controller inputs), optional `IF` conditions (including `sun_is`), `run_during_show` (off
by default during a running show), `Blackout` / `ShowSurface` / `FlashSurface` /
`AmbientPreset` / `StylePack` / `AmbientPieceVisible` / `CreatureAct` / `EffectMoment` actions, and each rule's
Live Trace line (`trace`: `"Fired 2m ago"`, `"Blocked: After sunset false (just now)"`). A
`preset` is fitted to the show (its surface, cue and zone names) the way the card's blueprint
buttons fit it. Use `{"do": "rule", "preset":
"sunset_evening"}` (or `rule`, `enable`, `disable`, `remove`, `test`) and
`{"do": "notify", "topic": "alert", "title": "..."}` to trigger notification haptics, lightbar
flashes, and projector wall toasts cleanly while live.

### `POST /lab/preview_clip` (`motion-preview`)
Shows a live source (`source`) on `projector` over `seconds` (`0.5..=15.0`) and captures `frames` (`3..=5`, default `4`) fresh camera photos spread across that motion window, returning JSON:
`{"projector", "source", "seconds", "frames": [{"index", "at_seconds", "width", "height", "png_base64"}, ...]}`.

### `GET /lab/state?brief=1`
Returns a compact one-screen summary instead of the full show payload: `version`, `home`, `step`, `show`, `live`, `blackout`, `master`, `status`, `paused`, `counting_down`, `scan_running`, `scan_outcome`, `camera_busy`, `camera` (`state` and `chosen`), `camera_moved`, `run`, `fps`, `busy`, compact `projectors` (`id`, `size`, `window_open`, `scanned`), compact `surfaces` (`id`, `projector`, `content`, `visible`, `locked`), `content_count`, compact `cues` (`id`, `name`, `running`), and `more` pointing back to `GET /lab/state`.

### Structured refusals
Known lab and MCP refusals return:

```json
{
  "error": "Projector left's window is not open.",
  "code": "window_not_open",
  "because": "A projector frame can only be captured while its output window is open.",
  "fix": {"do": "open_window", "projector": "left"},
  "retry_after_ms": null
}
```

- Old clients can keep reading `error` alone.
- `code` is a stable `snake_case` identifier from `lumap_control::lab::catalog()`.
- `because` explains why the request was refused in one sentence.
- `fix` is either a ready `POST /lab/act` action (for example `{"do": "open_window", "projector": "left"}`, `{"do": "scan_control", "verb": "accept"}`, `{"do": "camera", "busy": false}`, `{"do": "ambient", "hold": false}`, `{"do": "save", "path": "show.lumap"}`), an HTTP route descriptor (`{"method": "POST", "path": "/lab/act"}`), or `{"ask_person": "..."}` when only a person can resolve it (such as waking a sleeping phone camera or clicking Resume on the Lab pill).
- `retry_after_ms` gives a wait hint in milliseconds when retrying makes sense (`null` otherwise).
- MCP bus command refusals and timeouts keep `content[0].text` as the human-readable error and attach the same structured object in `structuredContent`.
- Unknown surface, output, cue, and look errors from the command bus append up to three nearest known names (`Did you mean ...?`).
- Unclassified free-form `Reply::Error` strings keep the legacy `{"error": "..."}` body so existing callers stay compatible.

| Code | Status | Why | Fix | Retry (ms) |
| --- | --- | --- | --- | --- |
| `unauthorized` | 401 | The request is missing a valid X-Lumap-Lab session token. | `GET /lab/ping` (read `session.json` for the current token) | - |
| `forbidden_origin` | 403 | Browser requests carrying an Origin header are blocked for security. | Ask a person to send the request from a local script without an Origin header | - |
| `forbidden_host` | 403 | Only loopback Host headers matching the bound port are accepted. | `GET /lab/ping` with `Host: 127.0.0.1:7414` | - |
| `paused_at_editor` | 423 | The operator paused lab automation from the editor Lab pill. | Ask the person at the editor to click Resume on the Lab pill | 2000 |
| `operator_busy` | 409 | The person at the editor is interacting with the UI or has a dialog open. | `GET /lab/rig` | 1500 |
| `window_not_open` | 409 | A projector frame can only be captured while its output window is open. | `{"do":"open_window"}` | - |
| `no_camera` | 409 | No camera is configured or connected for this show. | `GET /lab/camera.json` | - |
| `camera_asleep` | 503 | The camera did not send a live room picture in time (for example, a phone screen went to sleep). | Ask the person to wake the phone or open the camera app | 3000 |
| `camera_frozen` | 503 | The camera is repeating identical frames instead of sending fresh video. | Ask the person to restart the camera stream or check the camera cable | 3000 |
| `camera_needs_restart` | 503 | The camera stopped streaming live frames and cannot recover on its own. | Ask the person to turn the camera off and back on | - |
| `camera_busy` | 409 | The camera is held busy so photos, scans, and recordings are temporarily paused. | `{"do":"camera","busy":false}` | 2000 |
| `scan_waiting_advice` | 409 | A room scan is paused waiting for confirmation or adjustment advice. | `{"do":"scan_control","verb":"accept"}` | - |
| `scan_already_running` | 409 | A room scan or wall check already owns the projectors and camera. | `GET /lab/rig` | 2000 |
| `show_running` | 409 | Show mode or a running show prevents destructive edits while the wall is live. | `GET /lab/state?brief=1` (wait until `run` is null or `live` is false) | 2000 |
| `unknown_surface` | 404 | No surface in the current show matches that id or name. | `GET /lab/state?brief=1` (includes up to three nearest names) | - |
| `unknown_projector` | 404 | No projector output in the current show matches that id. | `GET /lab/state?brief=1` (includes up to three nearest names) | - |
| `unknown_cue` | 404 | No cue in the current show matches that request. | `GET /lab/state?brief=1` (includes up to three nearest names) | - |
| `unknown_look` | 404 | No built-in look matches that name. | `GET /lab/state?brief=1` (includes up to three nearest names) | - |
| `unknown_param` | 400 | No parameter in the current show matches that address. | `GET /lab/state?brief=1` | - |
| `nothing_to_undo` | 409 | There are no steps available on the undo or redo stack. | `GET /lab/state?brief=1` | - |
| `go_guard_held` | 409 | The GO guard is holding the next cue to prevent accidental double-triggers. | `GET /lab/state?brief=1` | 1000 |
| `manual_override` | 409 | Manual ambient takeover is active, so rules leave the scene alone. | `{"do":"ambient","hold":false}` | - |
| `no_show_file` | 409 | The current show has not been saved to a file path yet. | `{"do":"save","path":"show.lumap"}` | - |
| `stopped_at_editor` | 409 | The person at the editor clicked Stop on the active lab task. | Ask the person at the editor before running again | - |
| `bad_request` | 400 | The request syntax, query parameter, id, or JSON body was invalid. | `GET /lab/state?brief=1` | - |
| `not_found` | 404 | No lab endpoint exists at that path. | `GET /lab/ping` | - |
| `method_not_allowed` | 405 | That endpoint requires a different HTTP method. | `GET /lab/ping` (or the method named in `fix`) | - |
| `body_too_large` | 413 | The request body exceeded the server size limit. | `POST /lab/act` with smaller bodies | - |
| `timeout` | 504 | The app did not respond before the request timeout expired. | `GET /lab/ping` | 1000 |
| `lab_shutting_down` | 503 | The lab server is shutting down and cannot serve new requests. | Ask the person to restart lumap with `--lab` | 2000 |
| `request_dropped` | 500 | The app dropped the pending request before sending a reply. | `GET /lab/ping` | 500 |
| `mcp_timeout` | 504 | The editor did not execute the MCP bus command within 3 seconds. | `GET /lab/ping` | 1000 |
| `mcp_profile_forbidden` | 403 | The active MCP capability profile does not expose that tool. | Ask the person to restart the MCP server with the show or studio profile | - |

### `POST /lab/proof` (`proof-sheet`)
Steps through cues (`{"cues": "all"}` for every non-hit cue or the current look when no cues exist, `{"cues": "current"}` for the current look only, or `{"cues": ["id-or-name", ...]}` with optional `"surfaces": [...]`), waits out fades, waits up to `20 s` with a status warning if room presence sees someone in the view, photographs through the camera, projects what was meant into camera pixels via each projector's room scan map, and scores every surface worst-first using `outline_check` (edges), `glare_check` + `lint` (light), and meant-vs-captured diff (`nothing_arrived`). Without a scan, degrades gracefully to `photos_only`. Writes the visual proof sheet PNG locally to `sheet_path` and omits `sheet_png_base64` (`photos_local_only: true`) unless Co-Pilot photo permission (`allow_photos`) is enabled. Returns JSON:
`{"ok": true, "mode": "scanned" | "photos_only" | "mixed", "sheet_path", "sheet_png_base64", "photos_local_only", "warnings": [...], "marks": [{"scene", "cue_id", "cue_name", "surface", "projector", "mark", "severity", "summary", "edge_offset_px", "meant_luma", "captured_luma", "glare_peak", "lint_codes", "fix"}, ...], "scenes": [...]}`. Every non-`ok` mark carries a directly runnable `fix` action payload for `POST /lab/act`.
