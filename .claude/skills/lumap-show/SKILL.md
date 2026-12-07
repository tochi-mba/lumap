---
name: lumap-show
description: Make a projection-mapping show with lumap on the real rig, end to end. Scan the room through the camera, find the objects (a bowl, a door, a box, a frame), fit surfaces to their real edges, make the graphics, cue them (to music if asked), check the result through the camera and go live. Use when asked to "make a show", "map the room", "put something on the bowl/door/box", "animate the wall", "do a light show", or "time it to this song".
---

# Making a show with lumap

You drive the real editor through its lab service (`lumap --lab`, see `docs/lab.md`), write the
show file yourself, and judge everything through the camera. The work has two halves that must
not be mixed up:

1. **Geometry**: where each object is, in projector pixels, to within a few pixels. Measured, never
   guessed. `references/fitting.md`.
2. **Content**: what light goes on it. Designed, rendered, previewed. `references/content.md`.

The file format is in `references/project-format.md`. The tested Python helpers are in
`references/showtools.md` (scan map, edge and outline snapping, homographies, curved maps,
ellipses, outline checks for straight and curved edges, camera drift, squared textures,
surface TOML), `references/localscan.md` (a close-up scan of one object, or a table of them,
when the room scan is thin there) and `references/filmtools.md` (a film drawn surface by
surface: characters, scenery, a story, with a score made to the same clock). Read the reference for a step before doing it. Python here has Pillow but no numpy; ffmpeg
is on the path.

## 0. Brief

Turn the request into one line of creative direction: the idea, the palette, the mood, which
objects carry it, and how long it runs. Say it to the user and start. Ask only for things only they
can give (a song file, a photo they want used, which of two bowls). "Something cool on the round
bowl" is enough to go on: choose.

## 1. Attach to the editor, or start one

```bash
export MSYS_NO_PATHCONV=1     # Git Bash: otherwise "/lab/ping" reaches lab.py as "C:/Program Files/Git/lab/ping"
python scripts/lab/lab.py get /lab/ping
```

Set `MSYS_NO_PATHCONV=1` in every Bash command that passes a `/lab/...` path (each command
starts a fresh shell). `ping` also names the editor's `pid`: if another session's editor is
running (it owns the lab port, the camera and the projector), ask that session before sending
anything, and never start a second editor beside it.

If nothing answers, start one in the background with a sandbox settings folder, never the user's
real settings:

```bash
NAME=bowl                                          # a short name for this show
RUN=$(pwd -W 2>/dev/null || pwd)/lab-runs/$(date +%Y%m%d-%H%M)-$NAME
# absolute and C:/-style on Git Bash, because lumap.exe reads paths inside the JSON you send it;
# lab-runs/ is git-ignored scratch for everything in the run
mkdir -p $RUN/config $RUN/shows $RUN/art $RUN/photos
LUMAP_CONFIG_DIR=$RUN/config target/debug/lumap --lab    # run_in_background
```

No binary yet: `CARGO_PROFILE_DEV_OPT_LEVEL=2 cargo build -p lumap-app` (minutes; the release
profile takes half an hour). Then:

- `GET /lab/state` is the truth about the editor: `step`, `show.path`, `projectors[]` (size,
  placement, `window_open`, `scan`), `surfaces`, `content`, `cues`, `music`, `run`, `live`,
  `camera`, `recording`, `fps`, `pace`. Summaries of it hide things; read the JSON.
- A killed sandbox app reopens with a "Recover autosave?" dialog that swallows clicks. Use
  `GET /lab/ui/tree` to see it and `POST /lab/ui` to click Recover.
- The projector needs an output whose `placement` is the projector's display (the user's rig:
  Display 2, 1920x1080). Open its window with `{"do":"open_window","projector":"<id>"}`.
- The app rewrites its settings file between runs: set what a run needs through actions, not by
  editing `config/settings.toml` beforehand.

## 2. Save the show before scanning

```bash
python scripts/lab/lab.py act '[{"do":"save","path":"'$RUN/shows/$NAME.lumap.toml'"}]'
```

A scan is stored beside the show file it belongs to (`$NAME.scan/<projector>/`) and the output
names it with `scan = "$NAME.scan/<projector>"`. Scanning an unsaved show puts it in a temp
folder. The file on disk names a new scan only once the show is saved again, so save after
scanning too. A show file you write later must keep that `scan` line, or point it at another
show's scan folder to reuse it.

## 3. Look at the room

```bash
python scripts/lab/lab.py snap $RUN/photos/room.png --settle-ms 8000 --frames 5
```

Outside a scan nothing holds the camera open, so lumap opens it for each lab photo and closes it
after, and a phone camera sends black or a loading spinner for 5 to 8 s every time it opens.
Builds with "A lab photo waits for a camera it had to start" in `CHANGELOG.md` wait for the
room themselves (up to 15 s) and answer 503 with the reason when it never comes; there a settle
of 1000 to 2000 ms is plenty, and a 503 is a real camera problem. Older builds (check the one
you run: a binary copied from another worktree can predate its source) photograph the spinner
with a short settle (seen on the rig at 800 ms, and anything under about 5000 ms), and it looks
exactly like an asleep phone: use 8000 ms (the most is 10000) and 3 to 5 frames for every photo
there. Every command in this skill writes 8000; lower it on a build that waits. Do nothing else
until this shows the room. Read the photo, and check it is the room:

- Not black, not a spinner, not a crossed-out phone or a padlock. A camera failure is silent:
  `/lab/camera.png` still returns a valid PNG. Measure it too: mean brightness below about 3 (of
  255) is black, and the spinner measured about 1.4. In a dark room that test only means something
  with the projector lit (show plain grey first); a dark room measured 3.4 with a working camera.
  Two snaps a few seconds apart should differ only by noise.
- `GET /lab/camera.json` saying `"state": "off"` is normal whenever nothing is using the camera;
  it is not a fault.
- Not dark because Windows turned the displays off: `displays_held_on` in the state, and the
  projector window open.
- Not a person. Someone walking through the shot spoils that photo; take it again, and delete any
  photo with a person in it.

A black or spinner photo is almost always the settle, not the phone: retry with the long settle
first. Only when that still fails, say so in one line and ask the user to wake the phone. Then
say what you see and name the objects you will use.

## 4. Scan

Scanning is `POST /lab/scan` (body `{}` for every projector or `{"projector":"<id>"}`). `lab.py`
has no scan command, so post it through its `Lab` class:

```bash
python -c "import sys; sys.path.insert(0, 'scripts/lab'); import lab; print(lab.Lab().request('/lab/scan', {})[0].decode())"
```

The request returns when the scan ends (it can take minutes; run it in the background and read
`scan_story` in `GET /lab/state` meanwhile: the stage, the precision so far, how each stripe pair
read). A scan replaces the show's previous scan; because each run saves its own show file (step
2), an older run's scan stays untouched. While it runs, keep the machine idle: no cargo builds, no pixel loops, no other camera use. A
loaded CPU freezes a phone camera for seconds and ruins the scan.

Then read `GET /lab/state` → `projectors[].scan` (`coverage`, `valid_fraction`, `found`) and fetch
`/lab/scan/<id>/photo.png`, `/lab/scan/<id>/footprint.png` and `/lab/found/<id>`. Rescan whenever
the camera or the projector moved; the user moves them between sessions without saying so.

## 5. Find each object precisely

Follow `references/fitting.md`. In short: work in the sharp camera photo (`camera.png` in the scan
folder), never by tracing `photo.png`; snap each side to the real edge; carry the points into
projector pixels through a homography fitted to the scan's own readings around that object; write
them as normalised output coordinates. Faces are perspective quads or polygons, never upright
boxes. Round things get an ellipse fit and a polygon mask. Small, bright, curved or side-on
things (a bowl, a vase) get their outline snapped in the camera, a close-up scan, and a curved
map fitted to it (`references/fitting.md`, "Small, bright, curved or side-on objects").

Count the scan's readings on each object before trusting it (`len(m.readings(poly))`): a face
with a few dozen readings, or readings that disagree by more than a few pixels, needs a
close-up scan, not a guess.

## 6. Prove the geometry on the wall, before any content

Project the outlines (3 to 4 px bright lines on dim grey) with `show_pattern`, photograph them and
plain grey, and measure each side against the object's edge in camera pixels. Nudge and repeat, up
to three rounds, until every side is within about 2 camera pixels. Recipe in
`references/fitting.md` ("Closed-loop check"). Measure how far the camera has moved since the
scan first (`camera_shift`): a phone drifts a pixel or two in an hour, and that reads as every
left side in and every right side out. Outlines that share an edge go in separate pictures. Stay on the Show step (4) while a PNG pattern is
up: on the Setup step it has crashed the GPU device on the user's Intel laptop. Clear the pattern
with `{"kind":"clear"}` when done.

## 7. Make the content

Two ways, and the brief decides:

- **The show maker** (quick, and good): with the surfaces fitted and saved, add the music and let
  lumap choreograph it. It puts a stack of looks on every surface, room effects on a scanned
  projector, and a cue list that runs itself, changing scene on phrase starts and hitting bars in
  the loud passages:

  ```bash
  python scripts/lab/lab.py act '[{"do":"add_songs","paths":["C:/.../song.mp3"]},{"do":"make_show"}]'
  ```

  Both finish in the background: wait until `music.songs` lists the songs and `music.making` is
  `null` in `GET /lab/state`. `"minutes": N` sets a length (it runs as long as the music, or ten
  minutes without any). `clear_show` takes it out again; making it again replaces it and leaves
  your own surfaces, content and cues alone.
- **A designed piece**: follow `references/content.md`: a film drawn in projector space with the
  fitted shapes, timed to the beats, black wherever nothing should be lit. For a story, a
  character or scenery, `references/filmtools.md`: every surface drawn flat as its own picture,
  squared to the object, with the room's real details in the picture (a handle, a switch, a
  panel). Before rendering, put three or four frames on the wall with `show_pattern` and
  photograph them: pale objects need a third of the light dark ones do.

The two mix: a film on some surfaces, the show maker's looks on others.

## 8. Write the show file and preview it

Edit the saved show file: keep its `[[outputs]]` as the editor wrote them (placement, scan), add
`[[sources]]`, `[[surfaces]]` and `[[cues]]`. Paths are relative to the show file. Then:

```bash
target/debug/lumap validate $RUN/shows/$NAME.lumap.toml
target/debug/lumap render $RUN/shows/$NAME.lumap.toml --out $RUN/preview --size 960x540
```

Read the preview PNGs. Then load it into the running editor:

```bash
python scripts/lab/lab.py act '[{"do":"open","path":"'$RUN/shows/$NAME.lumap.toml'"}]'
```

`open` closes the projector windows and forgets a camera chosen through the lab (the editor
fell back to the laptop's own camera on the rig). After every `open`, choose the camera again
and open the window:

```bash
python scripts/lab/lab.py act '[{"do":"camera","device":"<name from GET /lab/camera.json>"},{"do":"open_window","projector":"<id>"},{"do":"save"}]'
```

The save writes `[camera] device` into the show, so the next `open` keeps it. Check `GET
/lab/state`: every source `live`, every surface where you put it, the scan still attached, the
camera the one you chose. `GET /lab/projector/<id>.png` is the exact frame sent to the projector
(it answers 504 while the editor window is minimised).

## 9. Cues and timing

Cues hold live parameters only (opacity, visibility, master, blackout, levels, playback). The
pattern that works: `ready` (film paused, surfaces dark) → `roll` (play, `/source/<id>/restart`) →
scenes → `dark`. Store them in the file or with `store_cue` after setting values with `param`.

A cue with `follow_seconds` sends the next one by itself that long after its own GO, so a run
of them is a timeline, and the show's `[soundtrack]` plays along it from GO on the first cue
(`references/project-format.md`). Add songs with `add_songs` rather than by hand: it measures
their lengths. Give the first cue a lead of about 3 s (snap, everything dark, `follow_seconds =
3`), so the film's restart in the next cue fires after the audio has started. For a film timed to
the music, bake the cut points into the film and use a few cues (ready, roll, dark) rather than
many.

When the film and the score were made to one clock (`references/filmtools.md`), the lead would
put the picture 3 s behind the sound. There, make `roll` the first cue (fade 0, play, restart,
`follow_seconds` = the film's length plus a second) with the film source `paused = true` in the
file, and `dark` the second. On the rig that ran 106 s at 56 to 60 fps with the film never
behind and the music playing from GO; how closely picture and sound start together was not
measured, so listen to the recording's first bar before trusting a tight hit.

A run with stills: one script that sends `go`, then at each chosen film time takes a photo
(`snap ... --settle-ms 1500 --frames 1`, started 1.6 s early) and logs `run`, `fps` and
`content[].behind` from the state. Thirteen stills fitted in 106 s. Build a contact sheet of
their crops and read that, not thirteen files.

## 10. Show it

```bash
python scripts/lab/lab.py act '[{"do":"go_live"},{"do":"recording","on":true},{"do":"go"}]'
```

While it runs, read `GET /lab/state` every few seconds: `run` (`elapsed`, `total`, `song`,
`next_in`), `fps`, `pace` (where each frame's time went), `content[].behind` (seconds a film runs
late; more than a frame or two shows), `recording`. Take camera stills at chosen moments; while
a recording runs the camera is already open, so a 2.5 s settle is enough (photo means of 7 to 8
in a dark room with one lit object were real pictures, not a sleeping camera). A phone exposes
a dark room for its darkest parts, so one lit object comes out flat white in stills and in the
recording, its detail gone, though the eye sees it fine. Say so in the report rather than
dimming the show for the camera.
`GET /lab/logs?lines=200&level=warn` shows what the app complained about. Do nothing heavy on the
machine during the run: the film falls behind under load. `{"do":"stop_show"}` stops cues and
music together. Afterwards stop the recording, `leave_live`, and report: the idea in a line, the best
stills (Read them, attach them), the show file's path, and anything that did not land (a side
off by N pixels, a scan hole on the bowl).

## Ground rules

- `lab-runs/` is git-ignored scratch. Shows, art, photos and scripts for a run live in `$RUN`.
- The camera's device name can contain a person's name. Keep it out of anything you print, commit
  or report; say "the phone camera".
- Read `GET /lab/state` rather than assuming an action worked; every action answers `ok` or an
  `error`, read it.
- A failure you can see on the rig (a crash, a lost GPU device, a scan that will not finish) is a
  lumap bug: report it with what you saw and what you were doing, and propose a fix; do not hide
  it behind a workaround.
- Two widgets with the same label break `/lab/ui` clicks by label; prefer `/lab/act` actions.
- Background jobs die when the session is interrupted, and after about 10 minutes. Make long
  renders write in parts (a numbered chunk to a `.tmp` name, renamed when done) so they can
  resume, and count each part's frames with `ffprobe`: a full disk fails silently mid-render.
  Check free disk before rendering and before recording. On the user's laptop, Pillow drew
  1280x720 frames at 215 to 250 ms each per process; split a long film over 3 or 4 processes.
- `wait` in one `act` list is capped at about 20 s in total; longer timelines are cues with
  `follow_seconds`, or several calls.
- Git Bash with `MSYS_NO_PATHCONV=1`: write file paths `C:/...`, never `/c/...` (lumap.exe and
  Windows Python do not know the second form).
- Write scripts and anything with backslashes with the Write tool, not through shell heredocs.
