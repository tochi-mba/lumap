"""python crop.py IMAGE X0 Y0 X1 Y1 K OUT [lines.json]: an enlarged crop with rulers in the margins
(camera px), nothing drawn over the picture unless a JSON of {name: [[x,y],[x,y],...]} lines is given."""
import json, sys
from PIL import Image, ImageDraw, ImageFont

src, x0, y0, x1, y1, k, out = sys.argv[1], *map(int, sys.argv[2:7]), sys.argv[7]
im = Image.open(src).convert("RGB").crop((x0, y0, x1, y1)).resize(((x1 - x0) * k, (y1 - y0) * k), Image.LANCZOS)
if len(sys.argv) > 8:
    d = ImageDraw.Draw(im)
    for name, pts in json.load(open(sys.argv[8])).items():
        d.line([((x - x0) * k, (y - y0) * k) for x, y in pts], fill=(255, 40, 40), width=1)
M = 34
c = Image.new("RGB", (im.width + M, im.height + M), (0, 0, 0)); c.paste(im, (M, M)); d = ImageDraw.Draw(c)
try:
    f = ImageFont.truetype("C:/Windows/Fonts/arial.ttf", 13)
except OSError:
    f = ImageFont.load_default()
step = 10 if k >= 3 else 20
for x in range((x0 // step + 1) * step, x1, step):
    X = M + (x - x0) * k; d.line([X, M - 8, X, M], fill=(255, 255, 0)); d.text((X, 2), str(x), font=f, fill=(255, 255, 0), anchor="ma")
    d.line([X, M, X, M + 3], fill=(255, 255, 0))
for y in range((y0 // step + 1) * step, y1, step):
    Y = M + (y - y0) * k; d.line([M - 8, Y, M, Y], fill=(255, 255, 0)); d.text((1, Y), str(y), font=f, fill=(255, 255, 0), anchor="lm")
for x in range((x0 // 5 + 1) * 5, x1, 5):
    X = M + (x - x0) * k; d.line([X, M - 4, X, M], fill=(160, 160, 0))
for y in range((y0 // 5 + 1) * 5, y1, 5):
    Y = M + (y - y0) * k; d.line([M - 4, Y, M, Y], fill=(160, 160, 0))
c.save(out)
