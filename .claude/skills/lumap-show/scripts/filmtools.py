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
