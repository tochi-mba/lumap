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

The file format is in `references/project-format.md`, and the tested Python helpers (scan map,
edge snapping, homographies, ellipses, outline checks) in `references/showtools.md`. Read the
reference for a step before doing it. Python here has Pillow but no numpy; ffmpeg is on the path.

## 0. Brief

Turn the request into one line of creative direction: the idea, the palette, the mood, which
objects carry it, and how long it runs. Say it to the user and start. Ask only for things only they
can give (a song file, a photo they want used, which of two bowls). "Something cool on the round
bowl" is enough to go on: choose.

## 1. Attach to the editor, or start one

```bash
python scripts/lab/lab.py get /lab/ping
```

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
python scripts/lab/lab.py snap $RUN/photos/room.png --settle-ms 800 --frames 5
```

Do nothing else until this shows the room. Read the photo, and check it is the room:

- Not black, not a spinner, not a crossed-out phone or a padlock (a phone webcam sends those while
  it starts, sleeps or loses its link). A camera failure is silent: `/lab/camera.png` still
  returns a valid PNG. Measure it too: mean brightness below about 3 (of 255) is an asleep camera.
  Two snaps a few seconds apart should differ only by noise.
- `GET /lab/camera.json` saying `"state": "off"` is normal whenever nothing is using the camera;
  it is not a fault.
- Not dark because Windows turned the displays off: `displays_held_on` in the state, and the
  projector window open.

If the picture is wrong, say so in one line, tell the user what it shows, and retry; only they can
wake the phone. Then say what you see and name the objects you will use.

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
boxes. Round things get an ellipse fit and a polygon mask.

## 6. Prove the geometry on the wall, before any content

Project the outlines (3 to 4 px bright lines on dim grey) with `show_pattern`, photograph them and
plain grey, and measure each side against the object's edge in camera pixels. Nudge and repeat, up
to three rounds, until every side is within about 2 camera pixels. Recipe in
`references/fitting.md` ("Closed-loop check"). Stay on the Show step (4) while a PNG pattern is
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
  fitted shapes, timed to the beats, black wherever nothing should be lit.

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

Check `GET /lab/state`: every source `live`, every surface where you put it, the scan still
attached. `GET /lab/projector/<id>.png` is the exact frame sent to the projector (it answers 504
while the editor window is minimised).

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

## 10. Show it

```bash
python scripts/lab/lab.py act '[{"do":"go_live"},{"do":"recording","on":true},{"do":"go"}]'
```

While it runs, read `GET /lab/state` every few seconds: `run` (`elapsed`, `total`, `song`,
`next_in`), `fps`, `pace` (where each frame's time went), `content[].behind` (seconds a film runs
late; more than a frame or two shows), `recording`. Take camera stills at chosen moments.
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
- Background jobs die when the session is interrupted. Make long renders write in parts (a
  numbered chunk at a time) so they can resume.
- Write scripts and anything with backslashes with the Write tool, not through shell heredocs.
