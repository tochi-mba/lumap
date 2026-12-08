"""The two transports, and the camera name never getting through either."""

from __future__ import annotations

import base64
import io
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
from conftest import png

from lumap_assistant.transport import Http, LabUnavailable, Stdio, scrub, session_path

NAMED = {
    "camera": {"chosen": "Tochi's iPhone", "devices": [{"name": "Tochi's iPhone", "id": "camera 1"}],
               "status": {"state": "on", "name": "Tochi's iPhone", "size": [1280, 720]}},
    "camera_moved": {"projector": "left", "dx": 2, "dy": 0, "say": "moved"},
    "surfaces": [{"id": "box", "name": "kept: not a camera"}],
}


def test_scrub_takes_out_every_camera_name_and_nothing_else():
    clean = scrub(NAMED)
    assert "Tochi" not in json.dumps(clean)
    assert clean["camera"] == {"devices": [{"id": "camera 1"}], "status": {"state": "on", "size": [1280, 720]}}
    assert clean["camera_moved"] == NAMED["camera_moved"]
    assert clean["surfaces"] == NAMED["surfaces"]


def test_session_path_follows_localappdata(monkeypatch, tmp_path):
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    assert session_path() == tmp_path / "lumap" / "lab" / "session.json"


def test_http_without_a_session_says_start_the_lab(monkeypatch, tmp_path):
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    with pytest.raises(LabUnavailable, match="start lumap --lab"):
        Http()


class _Handler(BaseHTTPRequestHandler):
    seen: list = []

    def log_message(self, *args):  # quiet
        pass

    def _send(self, status, mime, body, framing=None):
        self.send_response(status)
        self.send_header("Content-Type", mime)
        if framing:
            self.send_header("X-Lumap-Framing", framing)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        _Handler.seen.append(("GET", self.path, self.headers.get("X-Lumap-Lab"), None))
        if self.path == "/lab/state":
            self._send(200, "application/json", json.dumps(NAMED).encode())
        elif self.path.startswith("/lab/camera.png"):
            self._send(200, "image/png", png(), framing='{"left": {"dx": 0.5, "dy": 0, "moved": 0.5}}')
        else:
            self._send(404, "text/plain", b"no lab endpoint " + self.path.encode())

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"null")
        _Handler.seen.append(("POST", self.path, self.headers.get("X-Lumap-Lab"), body))
        self._send(409, "application/json", json.dumps({"error": "the wall is busy"}).encode())


@pytest.fixture
def server(monkeypatch, tmp_path):
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), _Handler)
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    folder = tmp_path / "lumap" / "lab"
    folder.mkdir(parents=True)
    (folder / "session.json").write_text(json.dumps(
        {"url": f"http://127.0.0.1:{httpd.server_port}/", "token": "secret-token"}), encoding="utf-8")
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    _Handler.seen = []
    yield httpd
    httpd.shutdown()


def test_http_reads_the_session_and_sends_the_token(server):
    lab = Http()
    status, state = lab.request("GET", "/lab/state")
    assert status == 200
    assert "Tochi" not in json.dumps(state)
    assert _Handler.seen[0] == ("GET", "/lab/state", "secret-token", None)


def test_http_pictures_are_bytes_with_their_framing(server):
    lab = Http()
    status, picture = lab.request("GET", "/lab/camera.png?settle_ms=300&frames=3")
    assert status == 200 and picture[:8] == b"\x89PNG\r\n\x1a\n"
    assert lab.framing == {"left": {"dx": 0.5, "dy": 0, "moved": 0.5}}


def test_http_refusals_carry_the_labs_reason(server):
    lab = Http()
    assert lab.request("POST", "/lab/closeup", {"projector": "left"}) == (409, {"error": "the wall is busy"})
    assert _Handler.seen[-1][3] == {"projector": "left"}
    status, answer = lab.request("GET", "/lab/nope")
    assert status == 404 and answer == {"error": "no lab endpoint /lab/nope"}


def test_http_when_the_lab_is_gone():
    lab = Http(url="http://127.0.0.1:9", token="t", timeout=2)
    with pytest.raises(LabUnavailable, match="not answering"):
        lab.request("GET", "/lab/state")


def test_stdio_sends_one_line_and_reads_its_answer():
    replies = io.StringIO(
        "\n"
        "not json\n"
        + json.dumps({"id": 1, "status": 200, "body": NAMED}) + "\n"
    )
    out = io.StringIO()
    status, body = Stdio(replies, out).request("POST", "/lab/act", [{"do": "save"}])
    assert status == 200 and "Tochi" not in json.dumps(body)
    assert json.loads(out.getvalue()) == {"id": 1, "method": "POST", "path": "/lab/act", "body": [{"do": "save"}]}


def test_stdio_pictures_are_base64():
    picture = png()
    replies = io.StringIO(json.dumps({"id": 1, "status": 200,
                                      "body": {"png": base64.b64encode(picture).decode()}}) + "\n")
    assert Stdio(replies, io.StringIO()).request("GET", "/lab/camera.png") == (200, picture)


def test_stdio_keeps_an_answer_for_another_request():
    replies = io.StringIO(
        json.dumps({"id": 2, "status": 200, "body": {"second": True}}) + "\n"
        + json.dumps({"id": 1, "status": 404, "body": "no lab endpoint /lab/x"}) + "\n"
    )
    stdio = Stdio(replies, io.StringIO())
    stdio._ids = iter([1, 2])
    assert stdio.request("GET", "/lab/x") == (404, {"error": "no lab endpoint /lab/x"})
    assert stdio.request("GET", "/lab/state") == (200, {"second": True})


def test_stdio_when_the_app_closes_the_pipe():
    with pytest.raises(LabUnavailable):
        Stdio(io.StringIO(""), io.StringIO()).request("GET", "/lab/state")
