"""slowscan.py: a full-brightness stripe scan photographed slowly, for a room in daylight.

The app's scan reads dark and shaded surfaces in daylight and loses pale ones (white paint sits
near the top of the camera's range and the projector adds only a few levels). Each photo here is
the median of 7 frames, and a stripe is told from its inverse by 3 levels, which reads them.

Run from the run folder, with localscan.py and lq.py copied beside it and the editor on Show (4):
  python localscan.py make --box 0 0 1920 1080 --level 255 --low 0 --surround 0 --bits 10 3 --out art/ls
  python slowscan.py                      # 32 photos + white, black, grey into photos/ls (about 8 min)
  python localscan.py decode art/ls photos/ls --cam-box X0 Y0 X1 Y1 --min-diff 3 --coarse 5 --out ls_pairs.json
Nothing else may use the camera or the processor meanwhile (it makes lab-runs/SCANNING)."""
import os, pathlib, subprocess, sys, json
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lq

HERE = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/")
MARK = lq.MARK


def up(pattern):
    lq.act([{"do": "show_pattern", "projector": sys.argv[1] if len(sys.argv) > 1 else "wall", "pattern": pattern}])


def photo(out):
    body = lq.raw("/lab/camera.png?settle_ms=1800&frames=7")[0]
    os.makedirs(os.path.dirname(out), exist_ok=True)
    open(out, "wb").write(body)


names = subprocess.run([sys.executable, "localscan.py", "names", "art/ls"], capture_output=True, text=True).stdout.split()
MARK.write_text("a slow scan is running: no builds, no renders, no camera" + chr(10))
try:
    lq.act([{"do": "step", "step": 4}])
    for n in names:
        out = f"photos/ls/{n}.png"
        if not os.path.exists(out):
            up({"kind": "png", "path": f"{HERE}/art/ls/{n}.png"}); photo(out); print(n, flush=True)
    for name, rgb in (("white", [255, 255, 255]), ("black", [0, 0, 0]), ("grey", [40, 40, 40])):
        up({"kind": "solid", "rgb": rgb}); photo(f"photos/ls/_{name}.png")
    up({"kind": "clear"})
finally:
    MARK.unlink(missing_ok=True)
print("finished")
