"""lq.py: the lab, asked safely. Run it from the repository root or from a run folder under it
(a copy in the run folder can also be imported: `import lq; lq.act([...])`).

Every answer is printed with the cameras' device names replaced by "camera 1", "camera 2", ...
(a device name can hold a person's name and must never reach the terminal, a commit or a report).
Use this instead of `lab.py get /lab/state`, `/lab/camera.json` and `/lab/logs`.

  python lq.py ping
  python lq.py state [key ...]          the whole state, or only these top-level keys
  python lq.py cam                      /lab/camera.json
  python lq.py logs [lines]             warnings and errors of the app
  python lq.py act '<json list>'        POST /lab/act (also: act @file.json)
  python lq.py get /lab/...  [out]      any GET; a picture needs `out`
  python lq.py snap out.png [settle_ms] [frames]   a camera photo, with its mean brightness
  python lq.py click "Label"            click a button of the editor (dialogs, "Scan anyway")
  python lq.py camera N                 choose camera N (as `cam` numbers them)
  python lq.py scan [projector]         scan and wait; clicks "Scan anyway" once if the framing
                                        check objects, and makes lab-runs/SCANNING meanwhile
  python lq.py wait-made                wait for add_songs / make_show to finish
"""
import json, os, sys, time, pathlib, threading

# The repository root: the nearest folder above here (or above the current one) with scripts/lab.
ROOT = next((p for p in [pathlib.Path.cwd(), *pathlib.Path.cwd().parents, *pathlib.Path(__file__).resolve().parents]
             if (p / "scripts" / "lab" / "lab.py").exists()), pathlib.Path.cwd())
sys.path.insert(0, str(ROOT / "scripts" / "lab"))
import lab as _lab  # noqa: E402

L = _lab.Lab()
MARK = ROOT / "lab-runs" / "SCANNING"


def raw(path, body=None):
    return L.request(path, body)


def names():
    try:
        cam = json.loads(raw("/lab/camera.json")[0])
    except SystemExit:
        return []
    found = []

    def walk(o, key=""):
        if isinstance(o, dict):
            for k, v in o.items():
                walk(v, k)
        elif isinstance(o, list):
            for v in o:
                walk(v, key)
        elif isinstance(o, str) and key in ("name", "device", "chosen", "devices") and len(o) > 2:
            if o not in found:
                found.append(o)

    walk(cam.get("devices", []), "devices")
    walk(cam)
    return found


NAMES = None


def safe(text):
    global NAMES
    if NAMES is None:
        NAMES = names()
    for i, n in sorted(enumerate(NAMES), key=lambda p: -len(p[1])):
        text = text.replace(n, f"camera {i + 1}").replace(json.dumps(n)[1:-1], f"camera {i + 1}")
    return text


def show(value):
    print(safe(json.dumps(value, indent=1) if not isinstance(value, str) else value))


def get_json(path):
    return json.loads(raw(path)[0])


def act(actions):
    return json.loads(raw("/lab/act", actions)[0])


def mean(path):
    from PIL import Image, ImageStat
    return ImageStat.Stat(Image.open(path).convert("L")).mean[0]


def main(a):
    cmd = a[0] if a else "ping"
    if cmd == "ping":
        show(get_json("/lab/ping"))
    elif cmd == "state":
        s = get_json("/lab/state")
        show({k: s.get(k) for k in a[1:]} if len(a) > 1 else s)
    elif cmd == "cam":
        show(get_json("/lab/camera.json"))
    elif cmd == "logs":
        n = a[1] if len(a) > 1 else "200"
        show(raw(f"/lab/logs?lines={n}&level=warn")[0].decode("utf-8", "replace"))
    elif cmd == "act":
        text = a[1]
        if text.startswith("@"):
            text = pathlib.Path(text[1:]).read_text(encoding="utf-8")
        answer = act(json.loads(text))
        show(answer)
        bad = [r for r in answer.get("results", answer if isinstance(answer, list) else []) if isinstance(r, dict) and r.get("ok") is False]
        if bad:
            sys.exit(1)
    elif cmd == "get":
        body, mime = raw(a[1])
        if len(a) > 2:
            pathlib.Path(a[2]).parent.mkdir(parents=True, exist_ok=True)
            pathlib.Path(a[2]).write_bytes(body)
            print(a[2])
        elif mime == "application/json":
            show(json.loads(body))
        else:
            sys.exit("that is a picture: give a file to write it to")
    elif cmd == "snap":
        settle = a[2] if len(a) > 2 else "8000"
        frames = a[3] if len(a) > 3 else "5"
        body, _ = raw(f"/lab/camera.png?settle_ms={settle}&frames={frames}")
        pathlib.Path(a[1]).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(a[1]).write_bytes(body)
        m = mean(a[1])
        print(f"{a[1]}  mean brightness {m:.1f}" + ("  (BLACK or a spinner: settle longer, or light the projector)" if m < 3 else ""))
    elif cmd == "click":
        # ONE object per request, never a list.
        show(json.loads(raw("/lab/ui", {"kind": "click", "label": a[1]})[0]))
    elif cmd == "camera":
        global NAMES
        NAMES = names()
        show(act([{"do": "camera", "device": NAMES[int(a[1]) - 1]}]))
    elif cmd == "scan":
        body = {"projector": a[1]} if len(a) > 1 else {}
        MARK.parent.mkdir(exist_ok=True)
        MARK.write_text("a scan is running: no builds, no renders, no camera\n")
        try:
            result = {}

            def post():
                try:
                    result["answer"] = json.loads(raw("/lab/scan", body)[0])
                except SystemExit as e:
                    result["answer"] = {"ok": False, "error": str(e)}

            t = threading.Thread(target=post, daemon=True)
            t.start()
            clicked = False
            while t.is_alive():
                time.sleep(5)
                s = get_json("/lab/state")
                story = safe(json.dumps(s.get("scan")))[:160]
                print("scan:", story, flush=True)
                if "Adjust" in story and not clicked:
                    # The framing check objects (often a dark doorway inside the picture).
                    time.sleep(20)
                    if "Adjust" in json.dumps(get_json("/lab/state").get("scan")):
                        show(json.loads(raw("/lab/ui", {"kind": "click", "label": "Scan anyway"})[0]))
                        clicked = True
            answer = result.get("answer", {})
            if answer.get("ok") is False and answer.get("adjust"):
                print("framing check:", safe(json.dumps(answer["adjust"])))
            # The scan is over when the state has a scan for the projector and no scan runs.
            for _ in range(240):
                s = get_json("/lab/state")
                story = json.dumps(s.get("scan"))
                if s.get("scan") in (None, "null"):
                    break
                if "Done" in story or "Failed" in story:
                    # The sheet stays up with its result until it is closed.
                    print("scan ended:", safe(story)[:400], flush=True)
                    raw("/lab/ui", {"kind": "click", "label": "Close"})
                    break
                time.sleep(5)
            show({p["id"]: p.get("scan") for p in get_json("/lab/state")["projectors"]})
            show(act([{"do": "save"}]))
        finally:
            MARK.unlink(missing_ok=True)
    elif cmd == "wait-made":
        for _ in range(360):
            m = get_json("/lab/state")["music"]
            if m.get("making") is None:
                show(m)
                return
            print("making:", m["making"], flush=True)
            time.sleep(5)
        sys.exit("still making after 30 minutes")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
