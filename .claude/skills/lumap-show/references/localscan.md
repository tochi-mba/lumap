# localscan.py: a close-up scan of one object

The room scan reads stripe-band centres good to about 2.4 projector px over the whole room, and
it has holes: bright objects saturate the camera, dark ones return nothing, small ones get a
handful of readings. When an object matters and the room scan is thin on it (a small bowl, a
vase, a glossy lamp, a picture frame, anything curved), scan just that object again: dim stripes
over a box of projector pixels around it, each pattern and its inverse, decoded per camera pixel.
Twelve pairs take about 4 minutes on the phone camera (8 s settle a photo) and give a reading
for most camera pixels on the object, at the level you choose.

Copy it into the run folder:

```bash
python -c "import re,pathlib,sys; md=pathlib.Path('.claude/skills/lumap-show/references/localscan.md').read_text(encoding='utf-8'); pathlib.Path(sys.argv[1]).write_text(re.search(r'\`\`\`python\n(.*?)\`\`\`', md, re.S).group(1), encoding='utf-8')" $RUN/localscan.py
```

## Use

1. Pick the box in projector px: the object's rough projector position (from the room scan,
   `ScanMap.reading` near its centre, or `photo.png`) with a margin of a third of its size each
   side. Pick the camera box: the object's crop in camera px, with the same margin.
2. Pick the levels from a photo, not by guessing. The phone exposes for the whole picture: with
   the room dark around a lit box it turned its gain up until a white bowl clipped at 252 of 255
   under stripes of level 150, and 85 % of the bowl read the same under a pattern and its inverse,
   so nothing decoded. So keep the rest of the picture at a steady grey (`--surround`, 40 by
   default, the same grey as the closed-loop check), photograph that plain grey, and read the
   object's median brightness `g` there. The object then reads about `g * level / surround`
   (the projector's gamma and the camera's cancel roughly): choose `--level` so that is about
   210, and `--low` (the dark stripes) a quarter of it. A white bowl at 173 under grey 40 gave
   level 50, low 12; a dark object may want 255. The finest bit: 2 (4 px stripes) is the most a
   1280x720 phone camera resolves at about 3 projector px per camera px; 1 gives noise.
3. Make the patterns, then show and photograph each one, on the Show step (4):

   ```bash
   cd $RUN && python localscan.py make --box 480 840 256 256 --level 150 --out art/ls
   for n in $(python localscan.py names art/ls); do
     python $LAB act '[{"do":"show_pattern","projector":"wall","pattern":{"kind":"png","path":"'$RUN/art/ls/$n.png'"}}]' >/dev/null
     for try in 1 2 3; do       # a spinner or a black frame still slips through now and then
       python $LAB snap $RUN/photos/ls/$n.png --settle-ms 8000 --frames 3 >/dev/null
       python localscan.py ok photos/ls/$n.png && break
     done
   done
   python $LAB act '[{"do":"show_pattern","projector":"wall","pattern":{"kind":"clear"}}]'
   python localscan.py decode art/ls photos/ls --cam-box 560 420 760 540 --out ls_pairs.json
   ```

   (`LAB=C:/.../scripts/lab/lab.py`, `mkdir -p $RUN/photos/ls` first.) Run the loop in the
   background; check the first photo is the room before waiting for the rest. `ok` fails a photo
   whose mean brightness is under 3 or more than a quarter away from the median of the photos
   already in its folder: on the rig, 2 of 24 photos taken with an 8 s settle were still the
   phone's spinner (means 1.4 and 8.5 against 17).
4. `decode` prints how many camera px decoded and how many stayed undecided. Undecided pixels
   are where pattern and inverse differ by less than `--min-diff` (6 grey levels): off the box,
   black, or too dim. A decode under about a third of the object's pixels means the level is
   wrong or the box missed it: look at one photo pair.
5. Use the pairs like the room scan's readings: `fit_poly_map` over the pairs on the object for a
   curved thing, `fit_h` for a flat face, or the pairs themselves near a point. Restrict them to
   the object's camera outline first (`inside(poly, x, y)`), or the wall behind pulls the fit.

**Bright objects lose the fine stripes.** On a white box, a white lamp and a pale carton the
4 px and 8 px stripes were unreadable (the camera blooms on white): a decode that insisted on
the finest bit kept 2,356 readings of a possible 15,000. `decode` prints the readings by the
finest stripe each pixel could read; when most stop at 16 px, decode again with `--coarse 4`
(keep readings that got down to bit 4, 16 px bands): 15,422 readings. Their band centres scatter
about 7 projector px rms, which is quantisation, not error, and a plane or homography fit
over thousands of them is good to a pixel. Don't use coarse readings one at a time (near a
point, or to find an edge).

`make` gives each axis its own top bit from the box's width and height (`--bits 10 2` by
default: up to 1024 px, down to 4 px), so a wide, low box takes no photos of stripes taller
than itself. One box can cover several objects standing together (a box, a lamp and a carton
on a table: one 20-photo run), as long as the level suits the brightest of them.

Readings from this are band centres too (`2 ** bit` px wide at the finest bit), so expect about
1 to 2 projector px of scatter; the fit averages it out over hundreds of pairs.

```python
"""A close-up Gray-code scan of one object: dim stripes over a box of projector pixels, each
pattern and its inverse, decoded per camera pixel into (camera px, projector px) pairs.

  python localscan.py make --box X Y W H [--level 60] [--low 15] [--surround 40] [--bits 10 2]
                           [--size 1920 1080] --out DIR
  python localscan.py names DIR
  python localscan.py ok PHOTO          exit 1 if PHOTO looks like a spinner or a black frame
  python localscan.py decode DIR PHOTOS --cam-box X0 Y0 X1 Y1 [--min-diff 6] --out PAIRS.json

make writes DIR/<name>.png for every pattern and DIR/localscan.json (the box and bits); names
prints the pattern names in order (photograph each as PHOTOS/<name>.png); decode writes a JSON
list of [[cam x, cam y], [proj x, proj y]] for each camera pixel inside the camera box that
decoded on both axes."""
import argparse, glob, json, os, sys
from PIL import Image, ImageStat


def gray_code(i):
    return i ^ (i >> 1)


def from_gray(g):
    v = 0
    while g:
        v ^= g; g >>= 1
    return v


def names(bits):
    """Pattern names in order. bits: {"x": [top, finest], "y": [top, finest]} (each axis has its
    own top bit, so a wide, short box takes no photos of stripes taller than itself)."""
    return [f"{a}{b}{s}" for a in "xy" for b in range(bits[a][0], bits[a][1] - 1, -1) for s in "+-"]


def pattern(cfg, axis, bit, inverse):
    W, H = cfg["size"]; x0, y0, w, h = cfg["box"]
    im = Image.new("L", (W, H), cfg["surround"])
    im.paste(cfg["low"], (max(0, x0), max(0, y0), min(W, x0 + w), min(H, y0 + h)))
    span = w if axis == "x" else h
    for v in range(span):
        on = ((gray_code(v) >> bit) & 1) ^ inverse
        if not on:
            continue
        if axis == "x" and 0 <= x0 + v < W:
            im.paste(cfg["level"], (x0 + v, max(0, y0), x0 + v + 1, min(H, y0 + h)))
        elif axis == "y" and 0 <= y0 + v < H:
            im.paste(cfg["level"], (max(0, x0), y0 + v, min(W, x0 + w), y0 + v + 1))
    return im.convert("RGB")


def make(a):
    os.makedirs(a.out, exist_ok=True)
    bits = {"x": [min(a.bits[0], (a.box[2] - 1).bit_length() - 1), a.bits[1]],
            "y": [min(a.bits[0], (a.box[3] - 1).bit_length() - 1), a.bits[1]]}
    cfg = {"box": a.box, "bits": bits, "level": a.level, "low": a.low, "surround": a.surround,
           "size": a.size}
    for n in names(bits):
        pattern(cfg, n[0], int(n[1:-1]), n[-1] == "-").save(os.path.join(a.out, n + ".png"))
    json.dump(cfg, open(os.path.join(a.out, "localscan.json"), "w"))
    print(" ".join(names(bits)))


def mean(path):
    return ImageStat.Stat(Image.open(path).convert("L")).mean[0]


def ok(path):
    """A photo is the room if it is not black and its brightness is near the folder's others."""
    m = mean(path)
    others = sorted(mean(p) for p in glob.glob(os.path.join(os.path.dirname(path) or ".", "*.png"))
                    if os.path.abspath(p) != os.path.abspath(path))
    ref = others[len(others) // 2] if others else None
    good = m >= 3 and (ref is None or abs(m - ref) <= 0.25 * ref)
    print(f"{os.path.basename(path)} mean {m:.1f}" + (f" (others {ref:.1f})" if ref else "")
          + ("" if good else "  RETAKE"))
    return good


def decode(a):
    cfg = json.load(open(os.path.join(a.dir, "localscan.json")))
    bits, (bx, by) = cfg["bits"], cfg["box"][:2]
    x0, y0, x1, y1 = a.cam_box
    img = {n: Image.open(os.path.join(a.photos, n + ".png")).convert("L").crop((x0, y0, x1, y1)).load()
           for n in names(cfg["bits"])}
    pairs, weak, fine = [], 0, {}
    for cy in range(y1 - y0):
        for cx in range(x1 - x0):
            got = {}
            for axis in "xy":
                hi, lo = bits[axis]
                g, last = 0, None
                for b in range(hi, lo - 1, -1):
                    d = img[f"{axis}{b}+"][cx, cy] - img[f"{axis}{b}-"][cx, cy]
                    if abs(d) < a.min_diff:
                        break
                    g |= (d > 0) << b; last = b
                # the bits above hi are 0 inside the box; below the last stripe the camera could
                # read, the band's centre. A reading that stopped above --coarse is dropped.
                if last is not None and last <= max(lo, a.coarse):
                    got[axis] = (from_gray(g) & ~((1 << last) - 1)) + (1 << last) / 2
                    fine[last] = fine.get(last, 0) + 1
            if len(got) < 2:
                weak += 1
                continue
            pairs.append([[x0 + cx + 0.5, y0 + cy + 0.5], [bx + got["x"], by + got["y"]]])
    json.dump(pairs, open(a.out, "w"))
    print("decoded", len(pairs), "camera px; undecided", weak, "; readings by finest stripe read:",
          " ".join(f"{1 << b}px:{n}" for b, n in sorted(fine.items())))


if __name__ == "__main__":
    p = argparse.ArgumentParser(); sub = p.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("make")
    m.add_argument("--box", type=int, nargs=4, required=True)
    m.add_argument("--level", type=int, default=60)
    m.add_argument("--low", type=int, default=15)
    m.add_argument("--surround", type=int, default=40)
    m.add_argument("--bits", type=int, nargs=2, default=[10, 2])
    m.add_argument("--size", type=int, nargs=2, default=[1920, 1080])
    m.add_argument("--out", required=True)
    n = sub.add_parser("names"); n.add_argument("dir")
    o = sub.add_parser("ok"); o.add_argument("photo")
    d = sub.add_parser("decode")
    d.add_argument("dir"); d.add_argument("photos")
    d.add_argument("--cam-box", type=int, nargs=4, required=True)
    d.add_argument("--min-diff", type=int, default=6)
    d.add_argument("--coarse", type=int, default=0,
                   help="keep readings that only got down to this bit (4 = 16 px bands)")
    d.add_argument("--out", required=True)
    a = p.parse_args()
    if a.cmd == "make":
        make(a)
    elif a.cmd == "names":
        print(" ".join(names(json.load(open(os.path.join(a.dir, "localscan.json")))["bits"])))
    elif a.cmd == "ok":
        sys.exit(0 if ok(a.photo) else 1)
    else:
        decode(a)
```
