#!/usr/bin/env python3
"""Drive a running ``lumap --lab`` using only the Python standard library."""

import argparse
import datetime as dt
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
from urllib.parse import urlparse
import urllib.request


def session_path():
    if os.environ.get("LOCALAPPDATA"):
        base = Path(os.environ["LOCALAPPDATA"])
    elif os.environ.get("XDG_DATA_HOME"):
        base = Path(os.environ["XDG_DATA_HOME"])
    else:
        base = Path.home() / ".local" / "share"
    return base / "lumap" / "lab" / "session.json"


DEFAULT_CLIENT = "lab.py"


def client_name(explicit=None):
    """The name shown on the editor's Lab pill (sent as ``X-Lumap-Lab-Client``)."""
    name = explicit or os.environ.get("LUMAP_LAB_CLIENT") or DEFAULT_CLIENT
    cleaned = "".join(c for c in name if c == " " or (c.isascii() and c.isprintable()))
    return cleaned.strip()[:32] or DEFAULT_CLIENT


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Refuse HTTP redirects so lab tokens never leave the validated loopback host."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


_OPENER = urllib.request.build_opener(
    urllib.request.ProxyHandler({}),
    _NoRedirectHandler(),
)


def _validate_path(path):
    if (
        not isinstance(path, str)
        or not path.startswith("/")
        or path.startswith("//")
        or any(ch.isspace() for ch in path)
    ):
        raise SystemExit(
            f"Refusing invalid lab path {path!r} (must start with a single '/' and contain no whitespace)"
        )
    return path


class Lab:
    def __init__(self, client=None):
        self.client = client_name(client)
        path = session_path()
        try:
            session = json.loads(path.read_text(encoding="utf-8"))
            url = session["url"].rstrip("/")
            token = session["token"]
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
            raise SystemExit(f"Cannot read {path}; start lumap --lab first: {error}")
        parsed = urlparse(url)
        if parsed.username is not None or parsed.password is not None:
            raise SystemExit(f"Refusing lab URL with embedded credentials in {path}")
        if parsed.scheme != "http" or parsed.hostname not in ("127.0.0.1", "localhost"):
            raise SystemExit(
                f"Refusing non-loopback lab URL in {path}: {url!r} "
                "(expected http://127.0.0.1 or http://localhost)"
            )
        if not isinstance(token, str) or not token:
            raise SystemExit(f"Invalid lab session token in {path}; start lumap --lab first.")
        self.url = url
        self.token = token

    def request(self, path, body=None):
        path = _validate_path(path)
        data = None if body is None else json.dumps(body).encode("utf-8")
        request = urllib.request.Request(
            self.url + path,
            data=data,
            headers={
                "X-Lumap-Lab": self.token,
                "X-Lumap-Lab-Client": self.client,
                "Content-Type": "application/json",
            },
        )
        try:
            with _OPENER.open(request, timeout=920) as response:
                self.framing = response.headers.get("X-Lumap-Framing")
                return response.read(), response.headers.get_content_type()
        except urllib.error.HTTPError as error:
            with error:
                detail = error.read().decode("utf-8", "replace")
            raise SystemExit(f"lab answered {error.code}: {detail}")
        except urllib.error.URLError as error:
            raise SystemExit(
                f"cannot reach the lab at {self.url}: {error.reason}; is lumap --lab running?"
            )
        except (ConnectionError, TimeoutError) as error:
            raise SystemExit(f"lost the lab at {self.url}: {error}")


def save(body, mime, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    if mime == "application/json":
        value = json.loads(body)
        destination.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    else:
        destination.write_bytes(body)
    print(destination)


def command_snap(lab, args):
    query = f"?settle_ms={args.settle_ms}&frames={args.frames}"
    body, mime = lab.request("/lab/camera.png" + query)
    save(body, mime, Path(args.output))
    # How far the camera's framing is from each scan's, in camera pixels.
    if getattr(lab, "framing", None):
        print("framing:", lab.framing, file=sys.stderr)


def command_act(lab, args):
    body, _ = lab.request("/lab/act", read_json_arg(args.json))
    print(json.dumps(json.loads(body), indent=2))


def read_json_arg(text):
    if text.startswith("@"):
        text = Path(text[1:]).read_text(encoding="utf-8")
    return json.loads(text)


def command_post(lab, args):
    body, mime = lab.request(args.path, read_json_arg(args.json))
    if mime == "application/json":
        print(json.dumps(json.loads(body), indent=2))
    else:
        sys.stdout.buffer.write(body)


def command_get(lab, args):
    body, mime = lab.request(args.path)
    if args.output:
        save(body, mime, Path(args.output))
    elif mime == "application/json":
        print(json.dumps(json.loads(body), indent=2))
    else:
        sys.stdout.buffer.write(body)


def command_experiment(lab, args):
    stamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    safe_name = re.sub(r"[^A-Za-z0-9._-]+", "-", args.name).strip(".-") or "experiment"
    run = Path(args.output) / f"{stamp}-{safe_name}"
    run.mkdir(parents=True, exist_ok=True)
    metrics = {"experiment": safe_name, "started": dt.datetime.now().isoformat()}
    for path, name in [
        ("/lab/state", "state.json"),
        ("/lab/camera.json", "camera.json"),
        ("/lab/camera.png?settle_ms=300&frames=3", "camera.png"),
        ("/lab/ui.png", "ui.png"),
    ]:
        body, mime = lab.request(path)
        save(body, mime, run / name)
        if mime == "application/json":
            metrics[name[:-5]] = json.loads(body)
    metrics["finished"] = dt.datetime.now().isoformat()
    (run / "metrics.json").write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")
    (run / "report.md").write_text(
        f"# Lab experiment: {args.name}\n\n"
        f"Run: `{stamp}`\n\n"
        "## Observations\n\n- Add findings after reviewing camera.png and ui.png.\n",
        encoding="utf-8",
    )
    print(run)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        help="name shown on the editor's Lab pill (default $LUMAP_LAB_CLIENT or lab.py)",
    )
    sub = parser.add_subparsers(dest="command", required=True)
    snap = sub.add_parser("snap", help="save a settled median camera image")
    snap.add_argument("output", nargs="?", default="camera.png")
    snap.add_argument("--settle-ms", type=int, default=300)
    snap.add_argument("--frames", type=int, default=3)
    snap.set_defaults(run=command_snap)
    act = sub.add_parser("act", help="send an action array as JSON or @file")
    act.add_argument("json")
    act.set_defaults(run=command_act)
    post = sub.add_parser("post", help="POST a JSON body (or @file) to any endpoint")
    post.add_argument("path")
    post.add_argument("json")
    post.set_defaults(run=command_post)
    get = sub.add_parser("get", help="read any GET endpoint")
    get.add_argument("path")
    get.add_argument("--output", "-o")
    get.set_defaults(run=command_get)
    experiment = sub.add_parser("experiment", help="capture a reviewable named run")
    experiment.add_argument("name")
    experiment.add_argument("--output", default="lab-runs")
    experiment.set_defaults(run=command_experiment)
    args = parser.parse_args()
    args.run(Lab(args.client), args)


if __name__ == "__main__":
    main()
