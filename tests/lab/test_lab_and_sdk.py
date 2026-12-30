#!/usr/bin/env python3
"""Unit tests for scripts/lab/lab.py and the generated Companion SDK clients."""

from http.server import BaseHTTPRequestHandler, HTTPServer
import importlib.util
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import types
import unittest

ROOT = Path(__file__).resolve().parents[2]
LAB_PY = ROOT / "scripts" / "lab" / "lab.py"
SDK_RS = ROOT / "crates" / "lumap-core" / "src" / "companion" / "sdk.rs"


def load_lab_module():
    spec = importlib.util.spec_from_file_location("lumap_lab_cli", LAB_PY)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def extract_sdk_sources(api_base: str):
    src = SDK_RS.read_text(encoding="utf-8")
    py_marker = 'let py = format!(\n        r#"'
    js_marker = 'let js = format!(\n        r#"'
    py_start = src.index(py_marker) + len(py_marker)
    py_end = src.index('"#\n    );', py_start)
    js_start = src.index(js_marker) + len(js_marker)
    js_end = src.index('"#\n    );', js_start)

    def render(template: str) -> str:
        text = template.replace("{PROTOCOL_VERSION}", "lumap.companion.v1")
        text = text.replace("{api_base}", api_base)
        return text.replace("{{", "{").replace("}}", "}")

    return render(src[py_start:py_end]), render(src[js_start:js_end])


def header(headers, name):
    """A request header by name, case-insensitively (urllib capitalizes names)."""
    lowered = {k.lower(): v for k, v in headers.items()}
    return lowered.get(name.lower())


def closed_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class MockServer:
    def __init__(self):
        self.requests = []
        mock = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                mock.requests.append(("GET", self.path, dict(self.headers), b""))
                if self.path.startswith("/lab/camera.png") or self.path == "/lab/ui.png":
                    payload = b"\x89PNG\r\n\x1a\nmockpng"
                    ctype = "image/png"
                elif self.path == "/api/companion/view.png":
                    payload = b"\x89PNG\r\n\x1a\nviewpng"
                    ctype = "image/png"
                elif self.path.startswith("/lab/camera.json"):
                    payload = json.dumps({"ok": True, "camera": "mock"}).encode()
                    ctype = "application/json"
                elif self.path == "/api/companion":
                    payload = json.dumps(
                        {"name": "Lumi", "safe_spots": [{"x": 0.4, "y": 0.5}]}
                    ).encode()
                    ctype = "application/json"
                elif self.path == "/api/companion/zones":
                    payload = json.dumps({"surfaces": ["wall"], "clusters": []}).encode()
                    ctype = "application/json"
                elif self.path.startswith("/api/companion/events"):
                    payload = json.dumps({"seq": 3, "events": []}).encode()
                    ctype = "application/json"
                else:
                    payload = json.dumps({"ok": True, "path": self.path}).encode()
                    ctype = "application/json"
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(payload)))
                if self.path.startswith("/lab/camera.png"):
                    self.send_header("X-Lumap-Framing", "0.2px")
                self.end_headers()
                self.wfile.write(payload)

            def do_POST(self):
                length = int(self.headers.get("Content-Length", "0"))
                body = self.rfile.read(length) if length else b""
                mock.requests.append(("POST", self.path, dict(self.headers), body))
                payload = json.dumps({"ok": True, "path": self.path}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, format, *args):
                return

        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def __enter__(self):
        self.thread.start()
        host, port = self.server.server_address
        self.url = f"http://{host}:{port}"
        return self

    def __exit__(self, exc_type, exc, tb):
        self.server.shutdown()
        self.server.server_close()


class LabAndSdkTests(unittest.TestCase):
    def test_lab_cli_session_requests_and_experiment(self):
        lab_mod = load_lab_module()
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            old_local = os.environ.get("LOCALAPPDATA")
            old_xdg = os.environ.get("XDG_DATA_HOME")
            try:
                os.environ["LOCALAPPDATA"] = str(tmp_path)
                self.assertEqual(
                    lab_mod.session_path(),
                    tmp_path / "lumap" / "lab" / "session.json",
                )
                os.environ.pop("LOCALAPPDATA", None)
                os.environ["XDG_DATA_HOME"] = str(tmp_path / "xdg")
                self.assertEqual(
                    lab_mod.session_path(),
                    tmp_path / "xdg" / "lumap" / "lab" / "session.json",
                )

                with MockServer() as srv:
                    sess = tmp_path / "xdg" / "lumap" / "lab" / "session.json"
                    sess.parent.mkdir(parents=True, exist_ok=True)
                    sess.write_text(
                        json.dumps({"url": srv.url, "token": "secret-tok"}),
                        encoding="utf-8",
                    )
                    lab = lab_mod.Lab()

                    snap_out = tmp_path / "snap.png"
                    lab_mod.command_snap(
                        lab,
                        types.SimpleNamespace(
                            output=str(snap_out), settle_ms=10, frames=2
                        ),
                    )
                    self.assertTrue(snap_out.read_bytes().startswith(b"\x89PNG"))
                    self.assertEqual(lab.framing, "0.2px")

                    act_file = tmp_path / "act.json"
                    act_file.write_text('[{"do": "wait", "ms": 1}]', encoding="utf-8")
                    lab_mod.command_act(
                        lab, types.SimpleNamespace(json=f"@{act_file}")
                    )

                    get_out = tmp_path / "state.json"
                    lab_mod.command_get(
                        lab, types.SimpleNamespace(path="/lab/state", output=str(get_out))
                    )
                    self.assertTrue(json.loads(get_out.read_text(encoding="utf-8"))["ok"])

                    exp_root = tmp_path / "runs"
                    lab_mod.command_experiment(
                        lab, types.SimpleNamespace(name="smoke", output=str(exp_root))
                    )
                    runs = list(exp_root.glob("*-smoke"))
                    self.assertEqual(len(runs), 1)
                    self.assertTrue((runs[0] / "metrics.json").exists())
                    self.assertTrue((runs[0] / "report.md").exists())
                    self.assertTrue((runs[0] / "camera.png").exists())
                    self.assertTrue((runs[0] / "ui.png").exists())

                    lab_mod.command_post(
                        lab,
                        types.SimpleNamespace(path="/lab/preview", json='{"seconds": 2}'),
                    )
                    method, path, _, body = srv.requests[-1]
                    self.assertEqual((method, path), ("POST", "/lab/preview"))
                    self.assertEqual(json.loads(body), {"seconds": 2})

                    self.assertTrue(
                        all(
                            header(hdr, "X-Lumap-Lab") == "secret-tok"
                            for _, _, hdr, _ in srv.requests
                        )
                    )
                    self.assertTrue(
                        all(
                            header(hdr, "X-Lumap-Lab-Client") == lab.client
                            for _, _, hdr, _ in srv.requests
                        )
                    )
                    named = lab_mod.Lab("Claude")
                    named.request("/lab/state")
                    self.assertEqual(header(srv.requests[-1][2], "X-Lumap-Lab-Client"), "Claude")

                # Nothing listening: a clear message, not a traceback.
                sess.write_text(
                    json.dumps({"url": f"http://127.0.0.1:{closed_port()}", "token": "t"}),
                    encoding="utf-8",
                )
                with self.assertRaises(SystemExit) as stopped:
                    lab_mod.Lab().request("/lab/state")
                self.assertIn("cannot reach the lab", str(stopped.exception))
            finally:
                if old_local is not None:
                    os.environ["LOCALAPPDATA"] = old_local
                else:
                    os.environ.pop("LOCALAPPDATA", None)
                if old_xdg is not None:
                    os.environ["XDG_DATA_HOME"] = old_xdg
                else:
                    os.environ.pop("XDG_DATA_HOME", None)

    def test_lab_client_names_are_clean(self):
        lab_mod = load_lab_module()
        old = os.environ.pop("LUMAP_LAB_CLIENT", None)
        try:
            self.assertEqual(lab_mod.client_name(), "lab.py")
            self.assertEqual(lab_mod.client_name("  "), "lab.py")
            self.assertEqual(lab_mod.client_name("Cl\u00e9aude\nbot"), "Claudebot")
            self.assertEqual(len(lab_mod.client_name("x" * 80)), 32)
            os.environ["LUMAP_LAB_CLIENT"] = "Co-Pilot"
            self.assertEqual(lab_mod.client_name(), "Co-Pilot")
            self.assertEqual(lab_mod.client_name("Claude"), "Claude")
        finally:
            os.environ.pop("LUMAP_LAB_CLIENT", None)
            if old is not None:
                os.environ["LUMAP_LAB_CLIENT"] = old

    def test_lab_rejects_credentials_bad_paths_and_redirects(self):
        lab_mod = load_lab_module()
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            old_local = os.environ.get("LOCALAPPDATA")
            old_xdg = os.environ.get("XDG_DATA_HOME")
            try:
                os.environ["LOCALAPPDATA"] = str(tmp_path)
                os.environ.pop("XDG_DATA_HOME", None)
                sess = tmp_path / "lumap" / "lab" / "session.json"
                sess.parent.mkdir(parents=True, exist_ok=True)

                for bad_url in [
                    "http://user:pass@127.0.0.1:7414",
                    "http://@127.0.0.1:7414",
                ]:
                    sess.write_text(
                        json.dumps({"url": bad_url, "token": "secret"}),
                        encoding="utf-8",
                    )
                    with self.assertRaises(SystemExit) as ctx:
                        lab_mod.Lab()
                    self.assertIn("embedded credentials", str(ctx.exception))

                captured = []

                class RedirectServer:
                    def __enter__(self_inner):
                        class RedirectHandler(BaseHTTPRequestHandler):
                            def do_GET(self_h):
                                captured.append(self_h.headers.get("X-Lumap-Lab"))
                                self_h.send_response(302)
                                self_h.send_header("Location", "http://127.0.0.1:1/leak")
                                self_h.end_headers()

                            def log_message(self_h, format, *args):
                                return

                        self_inner.server = HTTPServer(("127.0.0.1", 0), RedirectHandler)
                        self_inner.thread = threading.Thread(
                            target=self_inner.server.serve_forever, daemon=True
                        )
                        self_inner.thread.start()
                        h, p = self_inner.server.server_address
                        self_inner.url = f"http://{h}:{p}"
                        return self_inner

                    def __exit__(self_inner, *args):
                        self_inner.server.shutdown()
                        self_inner.server.server_close()

                with RedirectServer() as srv:
                    sess.write_text(
                        json.dumps({"url": srv.url, "token": "secret"}),
                        encoding="utf-8",
                    )
                    lab = lab_mod.Lab()
                    for bad_path in [
                        "@evil.com/lab/state",
                        "//evil.com/lab/state",
                        "/lab/state\r\nX-Injected: 1",
                        "/lab/state with space",
                    ]:
                        with self.subTest(path=bad_path):
                            with self.assertRaises(SystemExit) as ctx:
                                lab.request(bad_path)
                            self.assertIn("invalid lab path", str(ctx.exception))

                    with self.assertRaises(SystemExit) as ctx:
                        lab.request("/lab/state")
                    self.assertIn("302", str(ctx.exception))
                    self.assertEqual(captured, ["secret"])
            finally:
                if old_local is not None:
                    os.environ["LOCALAPPDATA"] = old_local
                else:
                    os.environ.pop("LOCALAPPDATA", None)
                if old_xdg is not None:
                    os.environ["XDG_DATA_HOME"] = old_xdg
                else:
                    os.environ.pop("XDG_DATA_HOME", None)

    def test_generated_python_and_js_companion_sdk(self):
        with MockServer() as srv:
            py_src, js_src = extract_sdk_sources(srv.url)
            compile(py_src, "lumap_companion.py", "exec")
            ns = {}
            exec(py_src, ns)
            client = ns["CompanionClient"]()

            self.assertEqual(client.state()["name"], "Lumi")
            self.assertTrue(client.move(0.25, 0.5, surface="wall", instant=True)["ok"])
            self.assertTrue(client.say("hi", mood="happy", duration=2.0, speak=False)["ok"])
            self.assertTrue(client.card("Title", "Body", ["a"], 0.5)["ok"])
            self.assertTrue(client.clear_card()["ok"])
            self.assertTrue(client.mood("thinking")["ok"])
            self.assertTrue(client.set_avatar("avatar.png")["ok"])
            self.assertTrue(client.add_dead_zone("lamp", 0.1, 0.1, 0.2, 0.2)["ok"])
            self.assertIn("surfaces", client.zones())
            self.assertEqual(client.events(2)["seq"], 3)
            self.assertTrue(client.set_vision(overlay=True)["ok"])
            self.assertTrue(client.set_surface_policy(allow=["wall"])["ok"])
            self.assertEqual(client.view_png(), b"\x89PNG\r\n\x1a\nviewpng")

            self.assertIn("export class CompanionClient", js_src)
            self.assertIn("viewPng()", js_src)
            node = shutil.which("node")
            if node:
                res = subprocess.run(
                    [node, "--input-type=module", "--check"],
                    input=js_src,
                    text=True,
                    capture_output=True,
                    check=False,
                )
                self.assertEqual(res.returncode, 0, res.stderr)


if __name__ == "__main__":
    unittest.main()
