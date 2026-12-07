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
python -c "import re,pathlib,sys; md=pathlib.Path('.claude/skills/lumap-show/references/filmtools.md').read_text(encoding='utf-8'); pathlib.Path(sys.argv[1]).write_text(re.search(r'\`\`\`python\n(.*?)\`\`\`', md, re.S).group(1), encoding='utf-8')" $RUN/filmtools.py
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

```python
"""Drawing engine for a film made of surfaces: each surface is drawn flat (a texture, about one
texture px per projector px) and warped onto its measured quad in projector pixels, under its own
mask. Standard library + Pillow. Geometry comes from faces.json (see filmtools.md)."""
import math, os, random, subprocess, sys
from PIL import Image, ImageChops, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from showtools import fit_h, apply_h, inv3, matmul

W, H, FPS = 1920, 1080, 30


# ---------- small maths ----------
def clamp(v, a=0.0, b=1.0):
    return a if v < a else b if v > b else v


def seg(t, a, b):
    """0 before a, 1 after b, linear between."""
    return clamp((t - a) / (b - a))


def ease(k):
    return k * k * (3 - 2 * k)


def lerp(a, b, k):
    return a + (b - a) * k


def mix(c1, c2, k):
    return tuple(int(a + (b - a) * k) for a, b in zip(c1, c2))


def dim(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c)


def pop(k):
    """Scale of something popping in: 0 -> overshoots to about 1.2 -> settles at 1."""
    if k <= 0:
        return 0.0
    if k >= 1:
        return 1.0
    return 1.0 - math.cos(k * math.pi * 1.5) * (1 - k) ** 1.5 if k > 0.33 else 1.0 * k / 0.33 * (1.0 - math.cos(0.33 * math.pi * 1.5) * 0.67 ** 1.5)


def bump(t, t0, length=0.35):
    """0 -> 1 -> 0 over `length` seconds from t0: a flash, a hop, a pulse."""
    k = (t - t0) / length
    return math.sin(k * math.pi) if 0 < k < 1 else 0.0


# ---------- surfaces ----------
class Face:
    """One surface of the room. hm: 3x3, texture px -> projector px. size: the texture it samples
    (several faces may sample one texture). outline: the lit shape in projector px. cut: projector
    polygons to keep dark (things standing in front). inset: px to keep the light inside the
    outline (use 2-3 at edges with something far behind them)."""

    def __init__(self, name, hm, size, outline, cut=(), inset=0.0):
        self.name, self.H, (self.tw, self.th) = name, hm, size
        self.hi = hi = inv3(hm)                                # projector px -> texture px
        shape = [tuple(p) for p in outline]
        if inset:
            cx = sum(p[0] for p in shape) / len(shape); cy = sum(p[1] for p in shape) / len(shape)
            if len(shape) <= 8:                                # a polygon: move each side in
                shape = _inset_polygon(shape, inset)
            else:                                              # a curve: shrink along its normals
                shape = [(x - nx * inset, y - ny * inset) for (x, y), (nx, ny) in zip(shape, _normals(shape, cx, cy))]
        self.shape = shape
        xs = [p[0] for p in shape]; ys = [p[1] for p in shape]
        self.ox = max(0, int(min(xs)) - 1); self.oy = max(0, int(min(ys)) - 1)
        self.bw = max(1, min(W, int(max(xs)) + 2) - self.ox)
        self.bh = max(1, min(H, int(max(ys)) + 2) - self.oy)
        ox, oy = self.ox, self.oy
        d = hi[2][0] * ox + hi[2][1] * oy + hi[2][2]
        self.coef = (hi[0][0] / d, hi[0][1] / d, (hi[0][0] * ox + hi[0][1] * oy + hi[0][2]) / d,
                     hi[1][0] / d, hi[1][1] / d, (hi[1][0] * ox + hi[1][1] * oy + hi[1][2]) / d,
                     hi[2][0] / d, hi[2][1] / d)
        m = Image.new("L", (self.bw * 3, self.bh * 3), 0); dr = ImageDraw.Draw(m)
        dr.polygon([((x - ox) * 3, (y - oy) * 3) for x, y in shape], fill=255)
        for c in cut:
            dr.polygon([((x - ox) * 3, (y - oy) * 3) for x, y in c], fill=0)
        self.mask = m.resize((self.bw, self.bh), Image.LANCZOS)

    def new(self, colour=(0, 0, 0)):
        return Image.new("RGB", (self.tw, self.th), colour)

    def onto(self, frame, tex):
        """Warps an RGB texture onto the surface."""
        placed = tex.transform((self.bw, self.bh), Image.Transform.PERSPECTIVE, self.coef,
                               Image.Resampling.BILINEAR)
        frame.paste(placed, (self.ox, self.oy), self.mask)

    def over(self, frame, rgba):
        """Lays an RGBA texture (things in front: a sleigh, snow, sparks) over what is there."""
        placed = rgba.transform((self.bw, self.bh), Image.Transform.PERSPECTIVE, self.coef,
                                Image.Resampling.BILINEAR)
        a = ImageChops.multiply(placed.getchannel("A"), self.mask)
        frame.paste(placed.convert("RGB"), (self.ox, self.oy), a)

    def proj(self, x, y):
        """Texture px -> projector px."""
        return apply_h(self.H, x, y)

    def tex(self, x, y):
        """Projector px -> texture px."""
        return apply_h(self.hi, x, y)


def _normals(poly, cx, cy):
    n = len(poly); out = []
    for i in range(n):
        a, b = poly[i - 1], poly[(i + 1) % n]
        tx, ty = b[0] - a[0], b[1] - a[1]; L = math.hypot(tx, ty) or 1.0
        nx, ny = ty / L, -tx / L
        if (poly[i][0] - cx) * nx + (poly[i][1] - cy) * ny < 0:
            nx, ny = -nx, -ny
        out.append((nx, ny))
    return out


def _inset_polygon(poly, d):
    """Every side of a convex polygon moved d px towards the middle."""
    n = len(poly); cx = sum(p[0] for p in poly) / n; cy = sum(p[1] for p in poly) / n
    lines = []
    for i in range(n):
        a, b = poly[i], poly[(i + 1) % n]; L = math.dist(a, b) or 1.0
        dx, dy = (b[0] - a[0]) / L, (b[1] - a[1]) / L; nx, ny = dy, -dx
        if (cx - a[0]) * nx + (cy - a[1]) * ny < 0:
            nx, ny = -nx, -ny
        lines.append(((a[0] + nx * d, a[1] + ny * d), (dx, dy)))
    out = []
    for i in range(n):
        (x1, y1), (ax, ay) = lines[i - 1]; (x2, y2), (bx, by) = lines[i]
        den = ax * by - ay * bx
        if abs(den) < 1e-9:
            out.append((x2, y2)); continue
        t = ((x2 - x1) * by - (y2 - y1) * bx) / den
        out.append((x1 + ax * t, y1 + ay * t))
    return out


def load_faces(path):
    """faces.json (from the fitting step) as {name: Face}, {name: Face} of camera views, features."""
    import json
    g = json.load(open(path))
    faces = {k: Face(k, f["H"], f["size"], f["outline"], inset=f.get("inset", 0.0)) for k, f in g["faces"].items()}
    views = {k: Face(k + " view", f["H"], g["canvas"]["size"], f["outline"], inset=f.get("inset", 0.0))
             for k, f in g["views"].items()}
    return faces, views, g["feat"], g["canvas"]


# ---------- light ----------
_glow = {}


def glow(r, colour):
    """A soft round light (RGB on black) of radius r, cached."""
    r = max(2, int(r)); key = (r, colour)
    if key not in _glow:
        n = 2 * r + 1; im = Image.new("L", (n, n), 0); px = im.load()
        for y in range(n):
            for x in range(n):
                d = math.hypot(x - r, y - r) / r
                if d < 1:
                    px[x, y] = int(255 * (1 - d) ** 2)
        _glow[key] = Image.merge("RGB", [im.point(lambda v, c=c: v * c // 255) for c in colour])
    return _glow[key]


def add(im, sprite, cx, cy, k=1.0):
    """Adds a light sprite (RGB on black) centred at (cx, cy): light on light gets brighter."""
    if k <= 0.01:
        return
    w, h = sprite.size; x0, y0 = int(cx - w / 2), int(cy - h / 2)
    box = (max(0, x0), max(0, y0), min(im.width, x0 + w), min(im.height, y0 + h))
    if box[2] <= box[0] or box[3] <= box[1]:
        return
    s = sprite.crop((box[0] - x0, box[1] - y0, box[2] - x0, box[3] - y0))
    if k < 0.99:
        s = s.point(lambda v: int(v * k))
    im.paste(ImageChops.add(im.crop(box), s), box)


def put(im, sprite, cx, by, flip=False, sx=1.0, sy=1.0):
    """Pastes an RGBA sprite with its bottom centre at (cx, by), mirrored and squashed if asked."""
    if flip:
        sprite = sprite.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if abs(sx - 1) > 0.01 or abs(sy - 1) > 0.01:
        sprite = sprite.resize((max(1, int(sprite.width * sx)), max(1, int(sprite.height * sy))),
                               Image.Resampling.BILINEAR)
    im.paste(sprite, (int(cx - sprite.width / 2), int(by - sprite.height)), sprite)


def star_points(cx, cy, r, rot=-math.pi / 2, inner=0.42, n=5):
    return [(cx + (r if k % 2 == 0 else r * inner) * math.cos(rot + k * math.pi / n),
             cy + (r if k % 2 == 0 else r * inner) * math.sin(rot + k * math.pi / n)) for k in range(2 * n)]


def sparkle(d, x, y, r, colour):
    """A four-point twinkle, 3 px thick so it survives the projector."""
    w = max(3, int(r / 3))
    d.line([x - r, y, x + r, y], fill=colour, width=w)
    d.line([x, y - r, x, y + r], fill=colour, width=w)


def text(d, xy, s, font, fill, anchor="mm", shadow=None):
    if shadow:
        d.text((xy[0] + 3, xy[1] + 3), s, font=font, fill=shadow, anchor=anchor)
    d.text(xy, s, font=font, fill=fill, anchor=anchor)


def font(size, name="georgiab.ttf"):
    from PIL import ImageFont
    for p in ("C:/Windows/Fonts/" + name, "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"):
        if os.path.exists(p):
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


# ---------- writing the film (the skill's recipe) ----------
def write_film(path, seconds, draw, start=0.0):
    ff = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
                           "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-c:v", "libx264",
                           "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p",
                           "-g", str(FPS), "-bf", "0", path], stdin=subprocess.PIPE)
    for i in range(round(seconds * FPS)):
        ff.stdin.write(draw(start + i / FPS).convert("RGB").tobytes())
    ff.stdin.close()
    if ff.wait():
        raise SystemExit("ffmpeg failed")


def write_parts(path, seconds, draw, part=5.0, only=None):
    """Parts of `part` seconds beside `path`, skipping finished ones; `only` = (i, n) renders
    every n-th part starting at i, so several processes can share the work. Joins when all exist."""
    folder = os.path.splitext(path)[0] + ".parts"
    os.makedirs(folder, exist_ok=True)
    names, t = [], 0.0
    while t < seconds - 1e-9:
        name = os.path.join(folder, f"{len(names):04d}.mp4")
        mine = only is None or len(names) % only[1] == only[0]
        if mine and not os.path.exists(name):
            tmp = name + f".{os.getpid()}.tmp.mp4"
            write_film(tmp, min(part, seconds - t), draw, start=t)
            os.replace(tmp, name)
        names.append(name); t += part
    if all(os.path.exists(n) for n in names):
        with open(os.path.join(folder, "list.txt"), "w", encoding="utf-8") as f:
            f.writelines(f"file '{os.path.abspath(n)}'\n" for n in names)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i",
                        os.path.join(folder, "list.txt"), "-c", "copy", path], check=True)
        return True
    return False
```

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
