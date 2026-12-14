# Making the content

## What reads on real objects

Measured on the rig, through a phone camera:

- **Black is no light.** Everything you do not mean to light is pure black, in every frame. A
  dark grey "background" lights the whole wall and kills the illusion.
- Lines need 3 projector px or more to survive; 4 to 8 reads well. Hairlines vanish.
- White and warm colours read best on light walls and doors. Saturated colour on dark furniture
  reads poorly: lift colours 25 to 45 % towards white there, or light it white. Dark objects
  decode with fewer readings; bright or saturated ones (a white box, a carton, a lamp) decode
  only coarsely, so give those soft glows rather than hard outlines.
- Bright saturated fills on white doors and walls read strongly; black between faces makes the
  geometry obvious. 2 px lines photograph crisp on a flat face facing the projector.
- Leave glossy surfaces (a varnished table) unlit: they mirror everything onto the wall. Black
  foam and other light-eaters return nothing; no outline will show on them, only marks well
  inside. A thin line on a surface the light grazes smears into a band (about 10 camera px wide
  on the rig).
- A small object (under about 200 projector px across) wants a film or texture made for its own
  size: 2 to 3 texture px per projector px, every line 3+ projector px after scaling, and black
  outside its shape. A square texture with a round motif fits a round thing's ellipse quad.
- Bold shapes, high contrast, slow motion. Fast detail turns to mush on a phone recording.
- Light belongs to the objects: fill a face, trace its edges, send light from one object to the
  next, let a face breathe. With one projector, avoid forced-perspective tricks that only work
  from one seat.
- Keep content off scan holes and off things you could not fit.

## Built-ins first, for quick work

A generator or a look on a fitted surface is a show in one line (`references/project-format.md`
has the kinds): `edge_chase` or `outline` on boxes and frames, `bricks` or `windows` on a wall,
`water`, `fire`, `aurora`, `stars` for mood, `kaleidoscope` or `radar` on round things, `hearts`
or `candle` for a romantic brief. Tint with `color`, slow down with `speed`, combine two with
`screen`. Generators are drawn at about 256x256 pixels, in the shape of the largest surface
that shows them (a radar stays round on a 16:9 wall), so they are soft: fine for fills and
glows, not for crisp lines. What a generator does not light is true black (RGB 0), so it
throws nothing there: no grey rectangle round an outline, a starfield or a candle.

## A designed piece: one film in projector space

Two ways to draw it. Lines, fills, sweeps and light that travels between objects: draw
straight in projector pixels, as below. Pictures on the objects (a character, a window, a
word, a landscape, a story): give every surface its own squared texture and warp them into
the frame with `references/filmtools.md`; anything drawn straight in projector pixels leans
with the object it lands on. Both end as the same film on the same full-frame surface.

For anything with a design (a sequence, timing, crisp edges, light travelling between objects),
render **one film** the size of the projector and draw directly in projector pixels, using the
polygons and ellipses you fitted (`references/fitting.md`). Put it on one full-frame surface
(corners 0,0 / 1,0 / 1,1 / 0,1) and let cues start it. One decoder, full control, and the editor
held 58 to 60 fps with it on the rig.

The recipe (Pillow frames piped to ffmpeg; 0.1 to 0.25 s a frame at 1920x1080 on the laptop, so
a minute of film takes a few minutes, ten minutes of film half an hour or more). Use
`write_film_in_parts` for anything long: background jobs die when the session is interrupted, and
it resumes where it stopped. Render at 1280x720 (`W, H`) to halve the time if lines stay 2 px or
more there; lumap scales the film to the output.

```python
import math, os, subprocess, sys
from PIL import Image, ImageDraw, ImageFilter

W, H, FPS = 1920, 1080, 30


def write_film(path, seconds, draw, start=0.0):
    """Renders draw(t) -> RGB Image (W x H, projector pixels) for t from `start` into an H.264
    film lumap plays: a keyframe every second and no B-frames, so it seeks and restarts cleanly."""
    ff = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
                           "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-c:v", "libx264",
                           "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p",
                           "-g", str(FPS), "-bf", "0", path], stdin=subprocess.PIPE)
    for i in range(round(seconds * FPS)):
        ff.stdin.write(draw(start + i / FPS).convert("RGB").tobytes())
    ff.stdin.close()
    if ff.wait():
        raise SystemExit("ffmpeg failed")


def write_film_in_parts(path, seconds, draw, part=30.0):
    """The same, in parts of `part` seconds beside `path`, skipping parts already written, then
    joined: a render that is interrupted picks up where it stopped."""
    folder = os.path.splitext(path)[0] + ".parts"
    os.makedirs(folder, exist_ok=True)
    names, t = [], 0.0
    while t < seconds - 1e-9:
        name = os.path.join(folder, f"{len(names):04d}.mp4")
        if not os.path.exists(name):
            write_film(name + ".tmp.mp4", min(part, seconds - t), draw, start=t)
            os.replace(name + ".tmp.mp4", name)
        names.append(name); t += part
    with open(os.path.join(folder, "list.txt"), "w", encoding="utf-8") as f:
        f.writelines(f"file '{os.path.abspath(n)}'\n" for n in names)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i",
                    os.path.join(folder, "list.txt"), "-c", "copy", path], check=True)


def along(poly, u):
    """The point a fraction u (0..1) of the way around a closed polygon."""
    sides = [(poly[i], poly[(i + 1) % len(poly)]) for i in range(len(poly))]
    total = sum(math.dist(a, b) for a, b in sides); d = (u % 1.0) * total
    for a, b in sides:
        L = math.dist(a, b)
        if d <= L:
            return (a[0] + (b[0] - a[0]) * d / L, a[1] + (b[1] - a[1]) * d / L)
        d -= L
    return poly[0]


DOOR = [(131.5, 40), (595.4, 128.7), (602.8, 991.7), (140.9, 985.5)]   # projector px, from the fit

def frame(t):
    im = Image.new("RGB", (W, H)); d = ImageDraw.Draw(im)
    d.polygon(DOOR, fill=(int(40 + 30 * math.sin(t * 2)),) * 3)          # the face breathes
    for k in range(12):                                                  # a comet runs its edge
        p = along(DOOR, t * 0.25 - k * 0.004)
        r = 14 - k
        d.ellipse([p[0] - r, p[1] - r, p[0] + r, p[1] + r], fill=(255, 200 - 10 * k, 120))
    return im

if __name__ == "__main__":
    write_film_in_parts(sys.argv[1], float(sys.argv[2]), frame, part=1.0)
```

`write_film` and `write_film_in_parts` are the parts to keep; `frame` is an example (a face that
breathes and a comet running round its edge). `draw(t)` must depend only on `t`, so parts join
seamlessly. To give a face a texture, draw it flat in a small image and place it with
`Image.transform(size, Image.Transform.PERSPECTIVE, coeffs)` under the face's polygon as a mask. Look at a few frames before loading it
(`ffmpeg -ss 12 -i film.mp4 -frames:v 1 f.png`). In the show file:

```toml
[[sources]]
id = "film"
kind = "video"
path = "../art/film.mp4"
playback = { looping = false, paused = true }
```

and cue it with `/source/film/play` and `/source/film/restart` (the `ready` / `roll` pattern in
`project-format.md`). If ffmpeg has no `libx264`, use `-c:v mpeg4 -q:v 2`.

Smaller jobs: a PNG with a transparent outside for one surface (sized to the surface's aspect,
square for round things), a folder of numbered PNG frames as a `sequence` with `fps`, or a GIF.

## Music

Get the song file from the user (lumap has no way to fetch one). Find its tempo and beats, design
the film to them, and bake the cut points in:

```python
import array, math, subprocess, sys


def beats(path, rate=11025, hop=128):
    """Tempo (BPM), beat times (s) and loudness per beat of any audio file ffmpeg can read."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(rate),
                          "-f", "s16le", "-"], stdout=subprocess.PIPE, check=True).stdout
    s = array.array("h"); s.frombytes(raw[: len(raw) // 2 * 2])
    fps = rate / hop
    loud = [math.log(sum(v * v for v in s[i:i + hop]) / hop + 1.0) for i in range(0, len(s) - hop, hop)]
    onset = [0.0] + [max(0.0, loud[i] - loud[i - 1]) for i in range(1, len(loud))]
    n = len(onset); mean = sum(onset) / n
    o = [v - mean for v in onset]

    def autocorr(bpm):
        lag = fps * 60.0 / bpm; l0 = int(lag); f = lag - l0; m = n - l0 - 1
        return sum(o[i] * (o[i + l0] * (1 - f) + o[i + l0 + 1] * f) for i in range(m)) / m

    bpm = max((b / 2 for b in range(140, 361)), key=autocorr)            # 70..180 in 0.5 steps
    bpm = max((bpm + d / 20 for d in range(-10, 11)), key=autocorr)      # then 0.05 steps
    for _ in range(3):                                                   # phase, follow, refit
        period = fps * 60.0 / bpm
        phase = max(range(int(period)), key=lambda p: sum(onset[int(p + k * period)]
                    for k in range(int((n - 1 - p) / period))))
        frames, f = [], float(phase)
        while f < n - 1:
            w = max(1, int(0.1 * period))
            k = max(range(max(0, int(f) - w), min(n, int(f) + w + 1)), key=onset.__getitem__)
            if onset[k] > 2 * mean:
                f = 0.5 * f + 0.5 * k
            frames.append(f); f += period
        k = len(frames)
        if k < 8:
            break
        idx = list(range(k))
        for _ in range(3):                                               # trimmed line fit
            mi = sum(idx) / len(idx); mf = sum(frames[i] for i in idx) / len(idx)
            slope = sum((i - mi) * (frames[i] - mf) for i in idx) / sum((i - mi) ** 2 for i in idx)
            res = [abs(frames[i] - (mf + slope * (i - mi))) for i in range(k)]
            cut = max(1.0, 2.5 * sorted(res)[k // 2])
            idx = [i for i in range(k) if res[i] <= cut] or idx
        bpm = 60.0 * fps / slope
    frames = [mf + slope * (i - mi) for i in range(k)]                  # the grid, then each
    for j, f in enumerate(frames):                                       # beat onto its own hit
        w = max(1, int(0.06 * period))
        c = max(range(max(0, int(f) - w), min(n, int(f) + w + 1)), key=onset.__getitem__)
        if onset[c] > 2 * mean:
            frames[j] = float(c)
    times = [x / fps for x in frames]
    level = [sum(loud[int(x):int(x + period)]) / max(1, int(period)) for x in frames]
    return bpm, times, level


if __name__ == "__main__":
    bpm, times, level = beats(sys.argv[1])
    print(f"{bpm:.2f} BPM, {len(times)} beats, first at {times[0]:.3f} s, last at {times[-1]:.3f} s")
```

Tested: a 120 BPM and a 96 BPM kick track came out at 120.01 and 96.00 BPM, every beat within
10 ms. On a real song, sanity-check it: the tempo should suit the genre (halve or double it if
not), and the beat count over a minute should match. Look at `level` (log loudness per beat) to find the loud and quiet passages for scene changes.
Bars are usually 4 beats; scene changes land best on a bar.

Song structure from the beats: bars are usually 4 beats (the downbeat is a guess: check that
scene changes feel on the one). A drop is a bar where `level` jumps; a breakdown is a run of quiet
bars. Change scene on the first bar of a phrase (every 8 bars); for a song with flat energy use
fixed 8-bar figures with one whole-room event on bar one of each.

Playing it with the picture: put the song in the show's `[soundtrack]` (best with
`{"do":"add_songs","paths":[...]}`, which measures its length) and make the first cue a dark
lead of about 3 s with `follow_seconds`, so the film's restart in the next cue fires after the
audio has started; GO on the first cue starts both. `length` in `[soundtrack]` ends a song with a
long quiet tail early, with a 6 s fade. Or skip your own timing and let the show maker (`make_show`)
choreograph looks to the music.

Builds with "Recordings carry the show's music" in `CHANGELOG.md` lay the soundtrack under a
recording themselves when it stops (wait until `recording.phase` is `off` before using the file;
the pill says *adding the music* meanwhile). Older builds record silently: note the wall-clock
time of GO and of the recording's start, then mux the song in at that offset with ffmpeg.
Matching brightness to the film does not work on phone footage.

## Footage, words and downloads

- **Downloaded footage** goes through the same engine as drawings (`references/filmtools.md`):
  cut every clip once to 30 fps JPEG plates with ffmpeg (`art/frames/<clip>/%05d.jpg`; eleven
  clips took 212 MB), build one wide "world" picture per frame, and let each surface take its
  own crop of it, so a tall narrow door pans across a wide shot. Footage shot on black (a
  candle, smoke) is added to what is there (`ImageChops.lighter` or `add`) after cutting its
  black level (`max(0, v - 20)`), so the clip's rectangle never shows.
- **Rendering** such a film took about 1.4 s a frame for each process on the user's laptop:
  start the render before writing the sound and the show file.
- **Speech bubbles.** A wall 232 px wide holds about nine letters of 40 px type a line. Put a
  narrow character's bubble on the wide surface beside it, with the tail pointing back. White
  bubbles with near-black type read well, even on dark wood.
- **Pale objects** take a third of the light: a moon on the white lamp blew out the camera at
  gain 0.5 and was right at 0.42.
- **Where to download from, when the brief allows it.** Pictures, sounds and films only, never
  programs, and only under a licence the brief accepts (CC BY-SA is not "CC0 or CC BY"). Direct
  files work from Wikimedia Commons (`upload.wikimedia.org`), `download.blender.org`,
  `assets.mixkit.co` and incompetech. Commons answers 429 after about sixteen originals, for
  twenty minutes or more; its renditions keep working (audio `.../commons/transcoded/x/xx/NAME.ogg/NAME.ogg.mp3`,
  images `.../commons/thumb/x/xx/NAME.png/960px-NAME.png`). One API call with `titles=A|B|C`
  and `iiprop=extmetadata` gives the author and licence of every file: write them into a
  `CREDITS.md` in the run folder.
- Never print ffmpeg's per-frame audio statistics (thousands of lines): decode to 8 kHz and
  take the RMS of each second in Python.
