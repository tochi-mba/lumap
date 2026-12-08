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
