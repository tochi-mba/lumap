# filmtools.py: a film drawn surface by surface

For a designed piece with pictures on the objects (a character, scenery, a story), draw each
surface of the room flat, as its own small picture, and let this engine warp every picture onto
its measured place in the projector frame. Drawing straight in projector pixels works for lines
and fills; it does not work for a face, a word or a horizon, which come out leaning with every
leaning door. Made on the rig: a 106 s Christmas film over thirteen surfaces (a door with a
raised panel, a strip of wall with a light switch, two wardrobe doors, two far doors, three bits
of wall, a box, a round lamp, an egg carton, a bowl), with two characters.

Copy it into the run folder beside `showtools.py`:

```bash
cp .claude/skills/lumap-show/scripts/filmtools.py $RUN/filmtools.py
```

## The order of work

1. Fit and wall-check every surface first (`fitting.md`). The film is only as good as the
   outlines.
2. `faces.json`: every surface as a squared texture (below). Print each texture's size and where
   the object's features fall in it (a panel, a handle, a switch plate): those numbers are what
   you draw against.
3. `timeline.py`: every time the picture and the music share, as named constants and small
   functions (`bar(n, beat)`). The score and the film both import it; nothing is typed twice.
4. The score (below), or the user's song analysed for bars (`content.md`, "Music").
5. The cast: each character a function of a few numbers (arm angles, blink, mouth, walk phase)
   that returns an RGBA sprite. Make a contact sheet of poses and look at it before animating.
6. `film.py`: one function per surface, `scene(t) -> texture`, plus one overlay in the camera's
   view for things that cross the room; `draw(t)` composes them. `python film.py still T ...`
   writes projector frames; look at twenty or so across the film before rendering.
7. Put three or four stills on the wall with `show_pattern` and photograph them (Show step).
   This is where pale objects turn out to glare and a character turns out to be cut by a shelf.
   Fix, then render in parts over 3 or 4 processes (`write_parts(..., only=(i, n))`).

## faces.json: squared textures

```json
{"faces":  {"door": {"H": [[..3x3..]], "size": [508, 1079], "outline": [[x, y], ...], "inset": 3.0}},
 "views":  {"door": {"H": [[..3x3..]], "outline": [...], "inset": 3.0}},
 "feat":   {"panel": [[105, 106], [419, 106], [419, 893], [105, 893]]},
 "canvas": {"x0": 330, "y0": 90, "k": 3, "size": [2010, 1440]}}
```

`faces[name].H` carries texture px to projector px; `outline` is the lit shape in projector px
(the wall-checked outline), `inset` how far the light stays inside it. Build each face with the
squared-texture helpers in `showtools.py`:

```py
from showtools import *
# camera -> projector for the face, and its snapped, wall-checked sides as projector lines
H_door = face_h(m, cam_door)[0]
line = lambda a, b: line_through(apply_h(H_door, *a), apply_h(H_door, *b))      # a, b: camera px on one snapped side
vv = vanish([(line(*s), math.dist(*s)) for s in (panel_left, panel_right)])     # the plane's uprights
vh = vanish([(line(*s), math.dist(*s)) for s in (panel_top, panel_bottom)])     # its level lines
for s in (panel_left, panel_right):
    print(angle_off(vv, line(*s)))                    # each under about 0.5 degrees, or it is not that family
quad = rectified(door_proj_outline, vh, vv)           # a true rectangle on the door, round the lit shape
faces["door"] = tex_face(quad, door_proj_outline, cam_aspect(quad, H_door), inset=3.0)
feat["panel"] = [in_tex(faces["door"], p) for p in panel_proj]
```

What the rig taught:

- **Square to the object's own best edges.** A door was squared to its raised panel's four
  moulding edges (each within 0.8 camera px on the wall check); the door's own long edges were
  1.5 degrees off those and only bounded the lit shape. Mouldings, a switch plate, a wardrobe's
  top: short, clean, real edges beat long doubtful ones.
- **One vanishing point per plane, not one for the room.** In theory every upright in the room
  meets at one point. Each edge was carried through its own face's homography, and the far
  doors' uprights came out 1 to 2 degrees off the near wall's. Fit uprights per plane.
- **Never use an edge that is the projector's frame.** Where a face runs out of the picture, the
  "edge" the camera sees is the frame's, not the object's; it says nothing about the plane.
- **Faces with fewer than two good edges in a direction** keep their fitted quad as the texture
  (`tex_face(quad, quad, cam_aspect(quad, H))`): slightly leaning beats wrongly squared.
- **Aspect from the camera.** `cam_aspect` makes the texture as wide for its height as the face
  looks from the camera, which stands where the audience sits: a circle drawn in the texture is
  a circle from the seats, however side-on the door is.
- **One picture across two faces** (wardrobe doors a few px apart in depth): make the texture
  on the left door's plane round both, and give the right door
  `H = H_right_cam2proj · inv(H_left_cam2proj) · H_texture`. The picture is continuous for the
  camera, and each door's light still lands on that door.
- **Round and curved things** (a lamp's disc, a bowl, a carton): the texture is the upright
  square or box round the outline, carried from the camera for a disc, plain in projector px for
  a small thing; the outline is the mask.
- **Inset 2 to 3 px wherever something far lies behind the edge.** Light past a door's edge
  lands on a wall a metre back and is the first thing anyone sees.

## The camera's view: things that cross the room

`views` are the same surfaces seen from the camera: one shared canvas, `k` canvas px per camera
px (3 on the rig), starting at camera px `(x0, y0)`. Each view's `H` is
`H_cam2proj · [[1/k, 0, x0], [0, 1/k, y0], [0, 0, 1]]`. Draw a sleigh, falling snow, a thrown
present or a spark once on that canvas (RGBA), and lay it over every surface with `view.over`:
it is in one piece for the audience and broken up correctly over the room's depth. If the camera
had moved when an object was measured, put that shift into its view's matrix. Keep anchor points
for the overlay in canvas px too (`feat["cam"]`: the bowl, the switch, the box's top).

## Drawing rules that held

- Scenes are pure functions of `t`. No state between frames: every part of the film can render
  in any order and in any process.
- A texture px is about a projector px. Lines 3 px or more; type at least 40 px tall; a
  character's eye at least 8 px.
- Draw characters and anything with curves at three times the size on an RGBA canvas and
  reduce with LANCZOS (`Pen` below); Pillow's own shapes are not anti-aliased.
- Use the room: the real door handle carried a stocking, the light switch plate was a
  calendar page and then the buckle on a character's belt, the raised panel was a window.
  Measured features are what make it mapping and not a slideshow.
- Black is no light; a dark blue night sky at 20 to 40 reads as night and still shows the
  object. Saturated fills on pale surfaces, white and warm on dark furniture.
- **Pale objects get less.** A white box, a white lamp and an egg carton were a blank glare,
  for the camera and for the eye, at the level that suits dark doors. Scale their textures
  (0.30 to 0.34 on the rig) before warping; decide the number from a wall photo, where the
  drawing on them must be readable.
- Fit a character inside its surface at its widest pose (arms up) and check that against the
  texture's width, not by eye.
- Keep content away from an edge the fit could not place (a surface the projector grazes): both
  sides dark for 20 px.

```py
class Pen:
    """Shapes in sprite units on a canvas SS times bigger; done() reduces it."""
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.im = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0)); self.d = ImageDraw.Draw(self.im)
    def ell(self, x, y, rx, ry, fill):
        self.d.ellipse([(x - rx) * SS, (y - ry) * SS, (x + rx) * SS, (y + ry) * SS], fill=fill)
    def limb(self, x0, y0, x1, y1, w, fill):                       # an arm or a leg: a thick line with round ends
        self.d.line([x0 * SS, y0 * SS, x1 * SS, y1 * SS], fill=fill, width=max(1, int(w * SS)))
        self.ell(x0, y0, w / 2, w / 2, fill); self.ell(x1, y1, w / 2, w / 2, fill)
    def done(self, scale=1.0):
        return self.im.resize((max(1, round(self.w * scale)), max(1, round(self.h * scale))), Image.LANCZOS)
```

A film file's skeleton:

```py
from filmtools import *
from timeline import *
F, V, feat, canvas = load_faces("faces.json")
GAIN = {"box": 0.32, "lamp": 0.30}                  # pale objects

def door_scene(t):
    im = F["door"].new((120, 20, 24)); d = ImageDraw.Draw(im)
    (x0, y0), _, (x1, y1), _ = feat["panel"]         # the raised panel, in this texture's px
    d.rectangle([x0, y0, x1, y1], fill=(10, 14, 60))
    return im

def overlay(t):
    ov = Image.new("RGBA", canvas["size"], (0, 0, 0, 0))
    return ov

def draw(t):
    frame = Image.new("RGB", (W, H), (0, 0, 0))
    for name, fn in (("door", door_scene),):
        tex = fn(t)
        if name in GAIN:
            tex = tex.point(lambda v, g=GAIN[name]: int(v * g))
        F[name].onto(frame, tex)
    ov = overlay(t)
    for v in V.values():
        v.over(frame, ov)
    return frame

write_parts("art/film.mp4", LENGTH, draw, part=5.0, only=None)      # or only=(i, n) in n processes
```

On the user's laptop a 1920x1080 frame with thirteen surfaces took about 0.4 s in one process
and about 1 s with four running; 106 s rendered in a quarter of an hour.

## A score made here

When there is no song, synthesise one: public-domain tunes on a music box and bells are a few
hundred lines of standard-library Python, and every note's time comes from `timeline.py`, so
the picture hits the notes by construction. A struck tone is a sum of damped partials, each a
two-pole resonator (no `sin` per sample):

```py
def ring(buf, sr, t, freq, amp, decay, partials, attack=0.004):
    """partials: (frequency ratio, level, decay scale). Music box: (1,1,1),(2,.45,.7),(3,.18,.5),
    (4.16,.10,.3). Bell: (.5,.35,1.2),(1,1,1),(1.19,.45,.8),(1.5,.3,.7),(2,.5,.6),(2.51,.25,.45)."""
    i0 = int(t * sr)
    for ratio, level, dk in partials:
        f = freq * ratio
        if f > sr * 0.45:
            continue
        tau = decay * dk; n = min(len(buf) - i0, int(sr * tau * 6))
        w = 2 * math.pi * f / sr; r = math.exp(-1.0 / (tau * sr))
        a1, a2 = 2 * r * math.cos(w), -r * r
        y1, y2 = 0.0, -amp * level * math.sin(w)
        na = int(attack * sr)
        for k in range(max(0, n)):
            y = a1 * y1 + a2 * y2; y2, y1 = y1, y
            buf[i0 + k] += y * (k / na if k < na else 1.0)
```

`buf` is `array.array("d")` of the whole piece; at the end scale to a peak near -1 dB, write
16-bit mono with `wave`, and check it with `ffmpeg -i score.wav -af volumedetect -f null -`
(the rig's score: mean -19 dB, peak -0.9 dB). 32 kHz mono rendered 106 s in about a minute.
Sleigh bells are 90 ms bursts of high-passed noise with three rings above 5 kHz. Only use tunes
that are in the public domain, and write the notes yourself.

## The code

The code is `.claude/skills/lumap-show/scripts/filmtools.py` (257 lines): read it there when a
name in the table needs more than its one line.

| Name | What it does |
| --- | --- |
| `Face(name, hm, size, outline, cut, inset)` | One surface. `.new(colour)` a blank texture; `.onto(frame, tex)` warps an RGB texture onto it under its mask; `.over(frame, rgba)` lays an RGBA layer over what is there; `.proj(x, y)` and `.tex(x, y)` go between texture and projector px. `cut` is projector polygons to keep dark (something standing in front). |
| `load_faces(path)` | `faces.json` as `(faces, views, feat, canvas)`. |
| `seg`, `ease`, `lerp`, `mix`, `dim`, `pop`, `bump` | Timing and colour: a ramp between two times, smooth step, blends, a pop-in with overshoot, a pulse. |
| `glow(r, colour)`, `add(im, sprite, cx, cy, k)` | A soft round light, and adding light to light (bulbs, stars, windows). |
| `put(im, sprite, cx, by, flip, sx, sy)` | An RGBA sprite standing on a point, mirrored or squashed (a hop, a landing). |
| `star_points`, `sparkle`, `text`, `font` | Small drawing helpers; `font` finds Georgia Bold on Windows and DejaVu Serif Bold on Linux. |
| `write_film(path, seconds, draw, start)` | H.264, 30 fps, a keyframe a second, no B-frames: what lumap's video source plays best. |
| `write_parts(path, seconds, draw, part, only)` | The same in resumable parts, shared between processes, joined when all exist. |

`W`, `H` and `FPS` at the top are the projector's; change them for another output.
