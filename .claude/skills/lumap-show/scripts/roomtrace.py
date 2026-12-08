"""The whole room as one camera-view canvas: anything drawn where the camera sees it lands there.

A lattice (one node per 8 px projector cell) holds the camera point that cell lights, from the
close-up scan's readings. `warp(canvas)` carries a camera-view picture to the projector with one
mesh transform; cells with no reading, and cells across a jump in depth, stay dark."""
import json, os
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
BOX = (0, 0, 1280, 720)            # the camera area the canvas covers: set it in roomtrace.json
if os.path.exists(os.path.join(HERE, "roomtrace.json")):   # {"box": [x0, y0, x1, y1]}
    BOX = tuple(json.load(open(os.path.join(HERE, "roomtrace.json")))["box"])
K = 3                              # canvas pixels per camera pixel
SIZE = ((BOX[2] - BOX[0]) * K, (BOX[3] - BOX[1]) * K)
CELL, GW, GH = 8, 240, 135


def build():
    pairs = json.load(open(os.path.join(HERE, "ls_pairs.json")))
    cells = {}
    for c, p in pairs:
        if p[0] % 8 == 4 and p[1] % 8 == 4:                    # read down to the 8 px stripe
            cells.setdefault((int(p[0]) // 8, int(p[1]) // 8), []).append(c)
    med = lambda v: sorted(v)[len(v) // 2]
    lat = {k: (med([c[0] for c in v]), med([c[1] for c in v])) for k, v in cells.items() if len(v) >= 3}
    for _ in range(2):                                         # close pinholes
        add = {}
        for gx in range(GW):
            for gy in range(GH):
                if (gx, gy) in lat:
                    continue
                nb = [lat[q] for q in ((gx - 1, gy), (gx + 1, gy), (gx, gy - 1), (gx, gy + 1)) if q in lat]
                if len(nb) >= 3 and max(abs(a[0] - b[0]) + abs(a[1] - b[1]) for a in nb for b in nb) < 16:
                    add[(gx, gy)] = (sum(a[0] for a in nb) / len(nb), sum(a[1] for a in nb) / len(nb))
        lat.update(add)
    json.dump([[k[0], k[1], v[0], v[1]] for k, v in lat.items()], open(os.path.join(HERE, "lattice.json"), "w"))
    return lat


def lattice():
    p = os.path.join(HERE, "lattice.json")
    if not os.path.exists(p):
        return build()
    return {(a, b): (x, y) for a, b, x, y in json.load(open(p))}


def mesh(lat, jump=7.0):
    out = []
    for (gx, gy), nw in lat.items():
        sw, se, ne = lat.get((gx, gy + 1)), lat.get((gx + 1, gy + 1)), lat.get((gx + 1, gy))
        if not (sw and se and ne):
            continue
        quad = (nw, sw, se, ne)
        if max(abs(a[0] - b[0]) + abs(a[1] - b[1]) for a in quad for b in quad) > 2 * jump:
            continue                                           # a jump in depth: no light across it
        src = []
        for x, y in quad:
            src += [(x - BOX[0]) * K, (y - BOX[1]) * K]
        out.append(((gx * 8 + 4, gy * 8 + 4, gx * 8 + 12, gy * 8 + 12), tuple(src)))
    return out


_mesh = None


def warp(canvas):
    """A camera-view canvas (SIZE) as a projector frame (1920x1080)."""
    global _mesh
    if _mesh is None:
        _mesh = mesh(lattice())
    return canvas.transform((1920, 1080), Image.Transform.MESH, _mesh, Image.Resampling.BILINEAR)


def to_canvas(x, y):
    return (x - BOX[0]) * K, (y - BOX[1]) * K


if __name__ == "__main__":
    lat = build(); m = mesh(lat)
    print("lattice nodes", len(lat), "of", GW * GH, "mesh cells", len(m))
