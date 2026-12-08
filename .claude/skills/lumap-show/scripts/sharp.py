"""sharp.py: where the projector is in focus, and where a picture keeps its contrast by day.

Reads the stripe photos of slowscan.py (photos/ls) and the camera outline of each object, and
prints for each: how much of their contrast 8, 16 and 32 px stripes keep against 64 px stripes
(1.0 sharp, under 0.7 soft, under 0.3 gone), the finest detail that will read there, and the level of the
object with the projector black (low = dark even in daylight: contrast to spare).

  python sharp.py faces.json [photos/ls]       faces.json: {"faces": {name: {"cam": [[x, y], ...]}}}
  python sharp.py --box NAME X0 Y0 X1 Y1 [...]  camera rectangles instead of a file

White minus black is no use as the yardstick in daylight: a phone darkens its whole picture
when the projector goes white. Coarse stripes have the same mean brightness as fine ones."""
import json, sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

args = sys.argv[1:]
regions = {}
if args and args[0] == "--box":
    while args and args[0] == "--box":
        x0, y0, x1, y1 = map(float, args[2:6])
        regions[args[1]] = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        args = args[6:]
else:
    faces = json.load(open(args[0]))
    regions = {k: [tuple(p) for p in v["cam"]] for k, v in faces.get("faces", faces).items()}
    args = args[1:]
folder = args[0] if args else "photos/ls"
L = lambda n: Image.open(f"{folder}/{n}.png").convert("L")
BITS = (3, 4, 5, 6)                      # stripes 8, 16, 32, 64 projector px wide
diff = {b: [ImageChops.difference(L(f"{a}{b}+"), L(f"{a}{b}-")) for a in "xy"] for b in BITS}
black = L("_black")
print(f"{'object':12s}  8px  16px  32px   finest detail   black level")
for name, poly in regions.items():
    m = Image.new("L", black.size, 0)
    ImageDraw.Draw(m).polygon(poly, fill=255)
    m = m.filter(ImageFilter.MinFilter(5))
    c = {b: sum(ImageStat.Stat(d, m).mean[0] for d in diff[b]) / 2 for b in BITS}
    keep = [c[b] / max(c[6], 1e-6) for b in (3, 4, 5)]
    finest = next((px for px, k in zip((8, 16, 32), keep) if k >= 0.7), 64)
    say = {8: "sharp: text and thin lines", 16: "soft: nothing under 16 px", 32: "blurred: bold shapes only",
           64: "out of focus: washes of colour only"}[finest]
    print(f"{name:12s} {keep[0]:4.2f}  {keep[1]:4.2f}  {keep[2]:4.2f}   {say:36s} {ImageStat.Stat(black, m).mean[0]:5.0f}")
