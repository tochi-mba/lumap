# showtools.py

The geometry helpers the fitting steps use. Standard library, Pillow and `ffmpeg` on the path; no
numpy. Copy the block into the run folder once per run and import it from your own small scripts:

```bash
python -c "import re,pathlib,sys; md=pathlib.Path('.claude/skills/lumap-show/references/showtools.md').read_text(encoding='utf-8'); pathlib.Path(sys.argv[1]).write_text(re.search(r'\`\`\`python\n(.*?)\`\`\`', md, re.S).group(1), encoding='utf-8')" $RUN/showtools.py
```

| Name | What it does |
| --- | --- |
| `ScanMap(folder)` | Loads a scan folder (`scan.toml`, `cam2proj.png`). `.reading(x, y)` is one camera pixel's decoded projector point or `None`; `.readings(poly)` the pairs inside a camera polygon; `.local(x, y, r, keep)` a plane fit to nearby readings, for points on curved things and rims. About 2 s at 1280x720. |
| `face_h(map, cam_poly)` | Camera to projector homography of one flat face, from the readings well inside it, outliers dropped. Returns `(H, pairs, rms)`; rms under ~1 projector px means a flat face. |
| `apply_h(H, x, y)`, `inv3(H)` | Use and invert a homography. |
| `gray(path)` | Sub-pixel sampler over a photo (pixel `i` spans `i..i+1`). |
| `snap_side(at, a, b)`, `snap_polygon(at, rough)` | Moves rough sides onto the photo's real edges and rebuilds corners from neighbouring lines, with a report per side (rms, samples). |
| `snap_rim(at, centre, rx, ry, angle)`, `fit_ellipse(pts)` | Rim points snapped radially; robust ellipse fit `(centre, a, b, angle, rms)`. Repeat snap and fit two or three times, feeding each fit back in. |
| `ellipse_points`, `ellipse_quad`, `circle_mask` | Outline points; the quad along the ellipse's axes in lumap corner order; the circle window mask in surface space. |
| `order_quad(pts)` | Orders four points top-left, top-right, bottom-right, bottom-left. |
| `outline_png`, `grey_png` | Projector-sized pattern PNGs for the closed-loop check. |
| `line_offsets(lit, grey, cam_poly)` | Per side, where the projected outline landed relative to the object's edge, in camera px (positive = outward). |
| `to_norm(pts)`, `toml_points(name, pts)` | Projector px to the show file's 0..1 numbers, and TOML for them. |

Tested on synthetic shapes (straight edges within 0.5 px, ellipses within 0.1 px after two
rounds, outline offsets within 0.15 px) and on a real 1280x720 scan of the rig.

```python
"""Geometry for a lumap show: scan map, edge snapping, face homographies, ellipses, outlines.
Standard library + Pillow + ffmpeg on PATH. Camera px = the scan's camera.png; projector px =
the output's pixels; "norm" = projector px / output size (what the show file stores)."""
import array, json, math, os, subprocess
from PIL import Image, ImageDraw, ImageFilter


# ---------- the scan's map: camera pixel -> projector pixel ----------
class ScanMap:
    def __init__(self, folder):
        info = dict(l.split(" = ", 1) for l in open(os.path.join(folder, "scan.toml"), encoding="utf-8").read().splitlines() if " = " in l)
        self.pw, self.ph = json.loads(info["projector_size"])
        self.cw, self.ch = json.loads(info["camera_size"])
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(folder, "cam2proj.png"),
                              "-f", "rawvideo", "-pix_fmt", "rgba64le", "-"],
                             stdout=subprocess.PIPE, check=True).stdout
        a = array.array("H"); a.frombytes(raw)          # little-endian host (Windows, x86 Linux)
        n = self.cw * self.ch
        assert len(a) == 4 * n, "cam2proj.png is not camera-sized"
        sx, sy = self.pw / 65535.0, self.ph / 65535.0
        self.px = array.array("f", (a[4 * i] * sx if a[4 * i + 3] else -1.0 for i in range(n)))
        self.py = array.array("f", (a[4 * i + 1] * sy for i in range(n)))
        self.ok = bytes(1 if a[4 * i + 3] else 0 for i in range(n))

    def reading(self, x, y):
        """The decoded projector pixel at camera pixel (x, y), or None (a hole)."""
        if 0 <= x < self.cw and 0 <= y < self.ch and self.ok[y * self.cw + x]:
            i = y * self.cw + x
            return self.px[i], self.py[i]
        return None

    def readings(self, poly, step=2):
        """(camera point, projector point) pairs for decoded pixels inside a camera polygon."""
        xs, ys = [p[0] for p in poly], [p[1] for p in poly]
        out = []
        for y in range(max(0, int(min(ys))), min(self.ch, int(max(ys)) + 1), step):
            for x in range(max(0, int(min(xs))), min(self.cw, int(max(xs)) + 1), step):
                if inside(poly, x + 0.5, y + 0.5):
                    q = self.reading(x, y)
                    if q:
                        out.append(((x + 0.5, y + 0.5), q))
        return out

    def local(self, x, y, r=8, keep=None):
        """Projector point for camera point (x, y) from a plane fit to readings within r px;
        `keep(cx, cy)` limits it to one object's readings. None when too few."""
        pairs = []
        for j in range(int(y) - r, int(y) + r + 1):
            for i in range(int(x) - r, int(x) + r + 1):
                q = self.reading(i, j)
                if q and (keep is None or keep(i + 0.5, j + 0.5)):
                    pairs.append(((i + 0.5 - x, j + 0.5 - y), q))
        for _ in range(3):
            if len(pairs) < 12:
                return None
            fu = plane([(p[0], p[1], q[0]) for p, q in pairs])
            fv = plane([(p[0], p[1], q[1]) for p, q in pairs])
            res = [math.hypot(fu[0] + fu[1] * p[0] + fu[2] * p[1] - q[0],
                              fv[0] + fv[1] * p[0] + fv[2] * p[1] - q[1]) for p, q in pairs]
            cut = max(2.0, 2.5 * median(res))
            kept = [pq for pq, e in zip(pairs, res) if e <= cut]
            if len(kept) == len(pairs):
                break
            pairs = kept
        return fu[0], fv[0]


def face_h(m, poly, shrink=0.1, rounds=3):
    """Camera -> projector homography for one flat face, fitted to the readings well inside its
    camera polygon (shrunk towards the centre so the neighbours' depth stays out)."""
    cx = sum(p[0] for p in poly) / len(poly); cy = sum(p[1] for p in poly) / len(poly)
    inner = [(cx + (p[0] - cx) * (1 - shrink), cy + (p[1] - cy) * (1 - shrink)) for p in poly]
    pairs = m.readings(inner)
    h, rms = fit_h(pairs), None
    for _ in range(rounds):
        res = [math.dist(apply_h(h, *a), b) for a, b in pairs]
        kept = [p for p, e in zip(pairs, res) if e <= max(2.0, 2.5 * median(res))]
        if len(kept) < 12:
            break
        pairs, h = kept, fit_h(kept)
        rms = math.sqrt(sum(math.dist(apply_h(h, *a), b) ** 2 for a, b in pairs) / len(pairs))
    return h, len(pairs), rms


# ---------- small maths ----------
def median(v):
    s = sorted(v); n = len(s)
    return 0.0 if n == 0 else (s[n // 2] if n % 2 else 0.5 * (s[n // 2 - 1] + s[n // 2]))


def inside(poly, x, y):
    c, n = False, len(poly)
    for i in range(n):
        (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % n]
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            c = not c
    return c


def solve(a, b):
    """Gaussian elimination with partial pivoting; a is n x n, b length n."""
    n = len(b); m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(m[r][c]))
        m[c], m[p] = m[p], m[c]
        if abs(m[c][c]) < 1e-12:
            raise ValueError("singular")
        for r in range(n):
            if r != c:
                f = m[r][c] / m[c][c]
                for k in range(c, n + 1):
                    m[r][k] -= f * m[c][k]
    return [m[i][n] / m[i][i] for i in range(n)]


def lstsq(rows, rhs):
    n = len(rows[0])
    ata = [[sum(r[i] * r[j] for r in rows) for j in range(n)] for i in range(n)]
    atb = [sum(r[i] * y for r, y in zip(rows, rhs)) for i in range(n)]
    return solve(ata, atb)


def plane(pts):
    """z = a + b*x + c*y through (x, y, z) points."""
    return lstsq([(1.0, x, y) for x, y, _ in pts], [z for _, _, z in pts])


def fit_h(pairs):
    """Homography from (src, dst) pairs, least squares with Hartley normalisation."""
    def norm(ps):
        mx = sum(p[0] for p in ps) / len(ps); my = sum(p[1] for p in ps) / len(ps)
        s = math.sqrt(2) / max(1e-9, sum(math.hypot(p[0] - mx, p[1] - my) for p in ps) / len(ps))
        return [[s, 0, -s * mx], [0, s, -s * my], [0, 0, 1]]
    ts, td = norm([a for a, _ in pairs]), norm([b for _, b in pairs])
    rows, rhs = [], []
    for a, b in pairs:
        x, y = apply_h(ts, *a); u, v = apply_h(td, *b)
        rows += [(x, y, 1, 0, 0, 0, -u * x, -u * y), (0, 0, 0, x, y, 1, -v * x, -v * y)]
        rhs += [u, v]
    h = lstsq(rows, rhs)
    hn = [[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]]
    return matmul(inv3(td), matmul(hn, ts))


def apply_h(h, x, y):
    w = h[2][0] * x + h[2][1] * y + h[2][2]
    return ((h[0][0] * x + h[0][1] * y + h[0][2]) / w, (h[1][0] * x + h[1][1] * y + h[1][2]) / w)


def matmul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def inv3(m):
    (a, b, c), (d, e, f), (g, h, i) = m
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    return [[(e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det],
            [(f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det],
            [(d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det]]


# ---------- edges in the camera photo ----------
def gray(path, blur=0.8):
    im = Image.open(path).convert("L").filter(ImageFilter.GaussianBlur(blur))
    w, h = im.size; px = im.tobytes()
    def at(x, y):                      # (x, y) in pixel-edge coordinates: pixel i spans i..i+1
        x = min(max(x - 0.5, 0.0), w - 1.001); y -= 0.5; y = min(max(y, 0.0), h - 1.001)
        ix, iy = int(x), int(y); fx, fy = x - ix, y - iy; i = iy * w + ix
        return (px[i] * (1 - fx) + px[i + 1] * fx) * (1 - fy) + (px[i + w] * (1 - fx) + px[i + w + 1] * fx) * fy
    return at


def edge_offset(at, cx, cy, nx, ny, reach, min_step=6.0, sign=0):
    """Sub-pixel offset along (nx, ny) of the strongest edge within +-reach of (cx, cy)."""
    steps = int(reach * 4); prof = []
    for s in range(-steps, steps + 1):
        o = s / 4.0
        prof.append(at(cx + nx * (o + 1), cy + ny * (o + 1)) - at(cx + nx * (o - 1), cy + ny * (o - 1)))
    score = [g * sign if sign else abs(g) for g in prof]
    k = max(range(len(score)), key=score.__getitem__)
    if score[k] < min_step:
        return None
    o = (k - steps) / 4.0
    if 0 < k < len(score) - 1:                       # parabola through the peak
        l, c, r = score[k - 1], score[k], score[k + 1]
        d = l - 2 * c + r
        if d < 0:
            o += 0.25 * max(-0.5, min(0.5, 0.5 * (l - r) / d))
    return o


def fit_line(pts):
    """Total least squares: (centroid, unit direction)."""
    n = len(pts); mx = sum(p[0] for p in pts) / n; my = sum(p[1] for p in pts) / n
    sxx = sum((p[0] - mx) ** 2 for p in pts); syy = sum((p[1] - my) ** 2 for p in pts)
    sxy = sum((p[0] - mx) * (p[1] - my) for p in pts)
    th = 0.5 * math.atan2(2 * sxy, sxx - syy)
    return (mx, my), (math.cos(th), math.sin(th))


def snap_side(at, a, b, reach=6.0, sign=0):
    """Refines a rough side a->b (camera px) onto the photo's real edge. Returns (line, rms,
    used) or None. Check `used` (samples that found an edge) and rms (< ~0.5 px is good)."""
    L = math.dist(a, b); dx, dy = (b[0] - a[0]) / L, (b[1] - a[1]) / L; nx, ny = dy, -dx
    pts = []
    for k in range(max(8, int(L))):
        t = 0.08 + 0.84 * k / (max(8, int(L)) - 1)
        cx, cy = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
        o = edge_offset(at, cx, cy, nx, ny, reach, sign=sign)
        if o is not None:
            pts.append((cx + nx * o, cy + ny * o))
    if len(pts) < 6:
        return None
    for _ in range(3):                                  # trim the worst and refit
        line = fit_line(pts)
        d = [abs(dist_to_line(line, p)) for p in pts]
        cut = max(0.5, 2.5 * median(d))
        kept = [p for p, e in zip(pts, d) if e <= cut]
        if len(kept) < 6 or len(kept) == len(pts):
            break
        pts = kept
    line = fit_line(pts)
    rms = math.sqrt(sum(dist_to_line(line, p) ** 2 for p in pts) / len(pts))
    return line, rms, len(pts)


def dist_to_line(line, p):
    (mx, my), (dx, dy) = line
    return (p[0] - mx) * dy - (p[1] - my) * dx


def intersect(l1, l2):
    (x1, y1), (d1x, d1y) = l1; (x2, y2), (d2x, d2y) = l2
    den = d1x * d2y - d1y * d2x
    t = ((x2 - x1) * d2y - (y2 - y1) * d2x) / den
    return (x1 + d1x * t, y1 + d1y * t)


def snap_polygon(at, rough, reach=6.0):
    """Snaps every side of a rough camera polygon and rebuilds corners from neighbouring
    lines. Sides that find no edge keep their rough line and are reported."""
    n = len(rough); lines, report = [], []
    for i in range(n):
        a, b = rough[i], rough[(i + 1) % n]
        s = snap_side(at, a, b, reach)
        if s is None:
            lines.append(fit_line([a, b])); report.append((i, "no edge: rough line kept"))
        else:
            lines.append(s[0]); report.append((i, f"rms {s[1]:.2f} px from {s[2]} samples"))
    corners = [intersect(lines[i - 1], lines[i]) for i in range(n)]
    return corners, report


# ---------- round things ----------
def snap_rim(at, centre, rx, ry, angle=0.0, n=96, reach=10.0, sign=0):
    """Rim points of a rough ellipse (camera px), each snapped radially to the real edge."""
    pts = []
    ca, sa = math.cos(angle), math.sin(angle)
    for k in range(n):
        t = math.tau * k / n
        ex, ey = rx * math.cos(t), ry * math.sin(t)
        x, y = centre[0] + ex * ca - ey * sa, centre[1] + ex * sa + ey * ca
        nx, ny = x - centre[0], y - centre[1]; L = math.hypot(nx, ny); nx, ny = nx / L, ny / L
        o = edge_offset(at, x, y, nx, ny, reach, sign=sign)
        if o is not None:
            pts.append((x + nx * o, y + ny * o))
    return pts


def fit_ellipse(pts, rounds=3):
    """Least-squares conic, refit without the worst points. Returns (centre, a, b, angle, rms):
    semi-axes a >= b, angle of the a axis in radians."""
    def conic(ps):
        mx = sum(p[0] for p in ps) / len(ps); my = sum(p[1] for p in ps) / len(ps)
        s = max(1e-9, max(math.hypot(p[0] - mx, p[1] - my) for p in ps))
        rows = [((x - mx) / s * (x - mx) / s, (x - mx) / s * (y - my) / s, (y - my) / s * (y - my) / s,
                 (x - mx) / s, (y - my) / s) for x, y in ps]
        A, B, C, D, E = lstsq(rows, [1.0] * len(rows))
        F = -1.0
        den = B * B - 4 * A * C
        x0 = (2 * C * D - B * E) / den; y0 = (2 * A * E - B * D) / den
        num = 2 * (A * E * E + C * D * D - B * D * E + den * F)
        root = math.sqrt((A - C) ** 2 + B * B)
        a = -math.sqrt(num * (A + C + root)) / den; b = -math.sqrt(num * (A + C - root)) / den
        th = 0.5 * math.atan2(-B, C - A)
        if a < b:
            a, b, th = b, a, th + math.pi / 2
        return (mx + x0 * s, my + y0 * s), a * s, b * s, th
    e = conic(pts)
    for _ in range(rounds):
        d = [ellipse_distance(e, p) for p in pts]
        kept = [p for p, v in zip(pts, d) if v <= max(1.0, 2.5 * median(d))]
        if len(kept) < 8 or len(kept) == len(pts):
            break
        pts = kept; e = conic(pts)
    rms = math.sqrt(sum(ellipse_distance(e, p) ** 2 for p in pts) / len(pts))
    return e[0], e[1], e[2], e[3], rms


def ellipse_distance(e, p):
    """Approximate distance from p to the ellipse (radial)."""
    (cx, cy), a, b, th = e[:4]
    x, y = p[0] - cx, p[1] - cy
    u = x * math.cos(th) + y * math.sin(th); v = -x * math.sin(th) + y * math.cos(th)
    r = math.hypot(u, v); t = math.atan2(v / b, u / a)
    return abs(r - math.hypot(a * math.cos(t), b * math.sin(t)))


def ellipse_points(e, n=64, scale=1.0):
    (cx, cy), a, b, th = e[:4]
    return [(cx + scale * (a * math.cos(t) * math.cos(th) - b * math.sin(t) * math.sin(th)),
             cy + scale * (a * math.cos(t) * math.sin(th) + b * math.sin(t) * math.cos(th)))
            for t in (math.tau * k / n for k in range(n))]


def ellipse_quad(e):
    """The rectangle along the ellipse's axes, as lumap quad corners (TL, TR, BR, BL on screen).
    The ellipse is exactly the circle u,v = 0.5 + 0.5 cos/sin in that quad's surface space."""
    (cx, cy), a, b, th = e[:4]
    ux, uy = a * math.cos(th), a * math.sin(th); vx, vy = -b * math.sin(th), b * math.cos(th)
    pts = [(cx - ux - vx, cy - uy - vy), (cx + ux - vx, cy + uy - vy),
           (cx + ux + vx, cy + uy + vy), (cx - ux + vx, cy - uy + vy)]
    return order_quad(pts)


def order_quad(pts):
    """Orders four points TL, TR, BR, BL (y down) without flipping the surface."""
    c = (sum(p[0] for p in pts) / 4, sum(p[1] for p in pts) / 4)
    ring = sorted(pts, key=lambda p: math.atan2(p[1] - c[1], p[0] - c[0]))   # clockwise on screen
    start = min(range(4), key=lambda i: ring[i][0] + ring[i][1])
    return ring[start:] + ring[:start]


def circle_mask(n=64, inset=0.0):
    """A window mask in surface space: the circle inscribed in the surface."""
    r = 0.5 - inset
    return [(0.5 + r * math.cos(math.tau * k / n), 0.5 + r * math.sin(math.tau * k / n)) for k in range(n)]


# ---------- the closed-loop check ----------
def outline_png(path, polys, size=(1920, 1080), width=4, grey=40, line=255):
    """Projector-sized PNG: every polygon (projector px) as a bright outline on dim grey."""
    im = Image.new("L", size, grey); d = ImageDraw.Draw(im)
    for poly in polys:
        d.line([tuple(p) for p in poly] + [tuple(poly[0])], fill=line, width=width, joint="curve")
    im.convert("RGB").save(path)


def grey_png(path, size=(1920, 1080), grey=40):
    Image.new("RGB", size, (grey, grey, grey)).save(path)


def line_offsets(lit_path, grey_path, cam_poly, reach=12.0):
    """Per side of a face's camera polygon (its snapped object edges): signed distance in camera
    px from the object's edge to where the projected outline actually landed (positive =
    outward), from a photo with the outline up and one of plain grey. (side, offset, samples)."""
    lit, base = gray(lit_path, 1.0), gray(grey_path, 1.0)
    cx = sum(p[0] for p in cam_poly) / len(cam_poly); cy = sum(p[1] for p in cam_poly) / len(cam_poly)
    out = []
    for i in range(len(cam_poly)):
        a, b = cam_poly[i], cam_poly[(i + 1) % len(cam_poly)]
        L = math.dist(a, b); dx, dy = (b[0] - a[0]) / L, (b[1] - a[1]) / L; nx, ny = dy, -dx
        mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        if (mx - cx) * nx + (my - cy) * ny < 0:
            nx, ny = -nx, -ny                                     # outward normal
        offs = []
        for k in range(12):
            t = 0.1 + 0.8 * k / 11
            px, py = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
            prof = [(s / 4, lit(px + nx * s / 4, py + ny * s / 4) - base(px + nx * s / 4, py + ny * s / 4))
                    for s in range(-int(reach * 4), int(reach * 4) + 1)]
            top = max(v for _, v in prof)
            if top < 15:
                continue
            k0 = max(range(len(prof)), key=lambda j: prof[j][1])
            lo = hi = k0                                           # the bright run around the peak
            while lo > 0 and prof[lo - 1][1] > top / 2:
                lo -= 1
            while hi < len(prof) - 1 and prof[hi + 1][1] > top / 2:
                hi += 1
            wsum = sum(prof[j][1] for j in range(lo, hi + 1))
            offs.append(sum(prof[j][0] * prof[j][1] for j in range(lo, hi + 1)) / wsum)
        out.append((i, round(median(offs), 2) if len(offs) >= 4 else None, len(offs)))
    return out


def to_norm(pts, size=(1920, 1080)):
    return [(round(x / size[0], 5), round(y / size[1], 5)) for x, y in pts]


def toml_points(name, pts):
    """TOML for a list of points under an array-of-tables name, e.g. surfaces.warp.corners."""
    return "".join(f"\n[[{name}]]\nx = {x}\ny = {y}\n" for x, y in pts)
```
