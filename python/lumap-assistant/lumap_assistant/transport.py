"""How the operations reach lumap's lab: HTTP to ``lumap --lab``, or JSON lines over stdio.

Both answer ``request(method, path, body) -> (status, body)`` where ``body`` is the parsed JSON
for a JSON answer, the PNG's bytes for a picture, and ``{"error": text}`` for a refusal. Every
JSON answer has camera device names taken out before it is returned: a device name can be a
person's ("Tochi's iPhone"), and nothing from here may reach a model with one in it.
"""

from __future__ import annotations

import base64
import itertools
import json
import os
import sys
import threading
import urllib.error
import urllib.request
from pathlib import Path
from typing import IO, Any, Protocol

Answer = tuple[int, Any]

# Keys under a camera block that can carry a device's own name.
_NAME_KEYS = ("name", "device", "chosen", "label")


class Transport(Protocol):
    """One way to send a lab request and get its answer."""

    def request(self, method: str, path: str, body: Any = None) -> Answer: ...


def session_path() -> Path:
    """Where ``lumap --lab`` writes its URL and token (the same place ``scripts/lab/lab.py``
    reads)."""
    if os.environ.get("LOCALAPPDATA"):
        base = Path(os.environ["LOCALAPPDATA"])
    elif os.environ.get("XDG_DATA_HOME"):
        base = Path(os.environ["XDG_DATA_HOME"])
    else:
        base = Path.home() / ".local" / "share"
    return base / "lumap" / "lab" / "session.json"


class LabUnavailable(RuntimeError):
    """The lab is not running, or its session file cannot be read."""


def scrub(value: Any, *, in_camera: bool = False) -> Any:
    """``value`` with every camera device name removed.

    Inside a ``camera`` block (and its ``devices`` and ``status``) the keys that can hold a
    device's name are dropped; elsewhere everything is kept. The lab already calls cameras by
    alias, so this is a second lock on the same door.
    """
    if isinstance(value, dict):
        out = {}
        for key, item in value.items():
            if in_camera and key in _NAME_KEYS:
                continue
            camera = in_camera or key in ("camera", "devices") or key.startswith("camera_")
            # camera_moved and camera_busy say nothing about the device's name: keep them whole.
            if key in ("camera_moved", "camera_busy"):
                camera = False
            out[key] = scrub(item, in_camera=camera)
        return out
    if isinstance(value, list):
        return [scrub(item, in_camera=in_camera) for item in value]
    return value


def _decode(status: int, mime: str, raw: bytes) -> Answer:
    if mime == "image/png":
        return status, raw
    text = raw.decode("utf-8", "replace")
    if mime == "application/json" or text[:1] in "{[":
        try:
            body = json.loads(text)
        except ValueError:
            body = {"error": text}
    else:
        body = {"error": text} if status >= 400 else {"text": text}
    if status >= 400 and not isinstance(body, dict):
        body = {"error": body}
    if status >= 400 and isinstance(body, dict) and "error" not in body:
        body = {"error": text}
    return status, scrub(body)


class Http:
    """``lumap --lab`` over HTTP on 127.0.0.1, with the token from its session file."""

    def __init__(self, url: str | None = None, token: str | None = None, timeout: float = 920):
        if url is None or token is None:
            path = session_path()
            try:
                session = json.loads(path.read_text(encoding="utf-8"))
            except (OSError, ValueError) as error:
                raise LabUnavailable(f"Cannot read {path}; start lumap --lab first: {error}") from error
            url = url or session["url"]
            token = token or session["token"]
        self.url = url.rstrip("/")
        self.token = token
        self.timeout = timeout
        # The camera's framing against each scan, from the last photo's X-Lumap-Framing.
        self.framing: Any = None

    def request(self, method: str, path: str, body: Any = None) -> Answer:
        data = None if body is None else json.dumps(body).encode("utf-8")
        req = urllib.request.Request(
            self.url + path,
            data=data,
            method=method,
            headers={"X-Lumap-Lab": self.token, "Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as response:
                framing = response.headers.get("X-Lumap-Framing")
                if framing:
                    try:
                        self.framing = json.loads(framing)
                    except ValueError:
                        self.framing = framing
                return _decode(response.status, response.headers.get_content_type(), response.read())
        except urllib.error.HTTPError as error:
            return _decode(error.code, error.headers.get_content_type(), error.read())
        except urllib.error.URLError as error:
            raise LabUnavailable(f"lumap --lab is not answering at {self.url}: {error.reason}") from error


class Stdio:
    """The lab inside the app: one JSON object per line each way.

    Sent: ``{"id": 7, "method": "POST", "path": "/lab/closeup", "body": {...}}``. Answered:
    ``{"id": 7, "status": 200, "body": ...}``, where a picture's body is
    ``{"png": "<base64>"}`` (a bare base64 string is taken too). Lines that answer another id
    are kept for whoever asked for it, so requests from several threads may be in flight.
    """

    def __init__(self, reader: IO[str] | None = None, writer: IO[str] | None = None):
        self.reader = reader if reader is not None else sys.stdin
        self.writer = writer if writer is not None else sys.stdout
        self._ids = itertools.count(1)
        self._lock = threading.Lock()
        self._read_lock = threading.Lock()
        self._waiting: dict[int, dict] = {}

    def request(self, method: str, path: str, body: Any = None) -> Answer:
        ident = next(self._ids)
        line = json.dumps({"id": ident, "method": method, "path": path, "body": body})
        with self._lock:
            self.writer.write(line + "\n")
            self.writer.flush()
        reply = self._await(ident)
        status = int(reply.get("status", 500))
        answer = reply.get("body")
        if isinstance(answer, dict) and set(answer) == {"png"}:
            return status, base64.b64decode(answer["png"])
        if isinstance(answer, str) and reply.get("png"):
            return status, base64.b64decode(answer)
        if status >= 400 and not isinstance(answer, dict):
            answer = {"error": answer}
        return status, scrub(answer)

    def _await(self, ident: int) -> dict:
        while True:
            with self._read_lock:
                if ident in self._waiting:
                    return self._waiting.pop(ident)
                line = self.reader.readline()
                if not line:
                    raise LabUnavailable("the app closed the assistant's input")
                line = line.strip()
                if not line:
                    continue
                try:
                    reply = json.loads(line)
                except ValueError:
                    continue
                if reply.get("id") == ident:
                    return reply
                if isinstance(reply.get("id"), int):
                    self._waiting[reply["id"]] = reply
