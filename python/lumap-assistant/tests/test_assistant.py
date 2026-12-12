"""Unit tests for the lumap-assistant Python package, transports, fit helpers, and MCP."""

from __future__ import annotations

from http.server import BaseHTTPRequestHandler, HTTPServer
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest

PKG_ROOT = Path(__file__).resolve().parents[1]
if str(PKG_ROOT) not in sys.path:
    sys.path.insert(0, str(PKG_ROOT))

from lumap_assistant import __version__
from lumap_assistant.fit import (
    ensure_ccw,
    fit_polygon,
    fit_quad,
    polygon_area,
    reprojection_error,
    sample_correspondence,
    snap_point_to_segment,
)
from lumap_assistant.mcp import handle_rpc, serve_stdio
from lumap_assistant.ops import OPS, describe_json, dispatch
from lumap_assistant.transport import HttpTransport, StdioTransport, session_path


class FakeLabServer:
    def __init__(self, reject_first_token: str | None = None):
        self.reject_token = reject_first_token
        self.calls: list[tuple[str, str, str | None]] = []
        outer = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                tok = self.headers.get("X-Lumap-Lab")
                outer.calls.append(("GET", self.path, tok))
                if outer.reject_token and tok == outer.reject_token:
                    body = json.dumps({"error": "expired token"}).encode()
                    self.send_response(401)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                    return
                if self.path.startswith("/lab/camera.png"):
                    body = b"\x89PNG\r\n\x1a\ncam"
                    ctype = "image/png"
                else:
                    body = json.dumps({"show": {"name": "demo"}, "ok": True}).encode()
                    ctype = "application/json"
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_POST(self):
                tok = self.headers.get("X-Lumap-Lab")
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length) if length else b""
                outer.calls.append(("POST", self.path, tok))
                body = json.dumps([{"ok": True, "echo": json.loads(raw or b"null")}]).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, format, *args):
                return

        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    def __enter__(self):
        self.thread.start()
        h, p = self.server.server_address
        self.url = f"http://{h}:{p}"
        return self

    def __exit__(self, *args):
        self.server.shutdown()
        self.server.server_close()


class AssistantTests(unittest.TestCase):
    def test_ops_json_matches_describe_and_cli_version(self):
        committed = json.loads((PKG_ROOT / "ops.json").read_text(encoding="utf-8"))
        self.assertEqual(committed, describe_json())

        env = dict(os.environ, PYTHONPATH=str(PKG_ROOT))
        ver = subprocess.run(
            [sys.executable, "-m", "lumap_assistant", "--version"],
            env=env,
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertIn(__version__, ver.stdout)

        desc = subprocess.run(
            [sys.executable, "-m", "lumap_assistant", "describe", "--json"],
            env=env,
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertEqual(json.loads(desc.stdout), committed)

    def test_fit_geometry_and_correspondence_helpers(self):
        cw = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]
        self.assertLess(polygon_area(cw), 0.0)
        ccw = ensure_ccw(cw)
        self.assertGreater(polygon_area(ccw), 0.0)

        dense = [[0.0, 0.0], [0.5, 0.001], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
        simplified = fit_polygon(dense, epsilon=0.01)
        self.assertEqual(len(simplified), 4)
        self.assertGreater(polygon_area(simplified), 0.9)

        quad = fit_quad([[0.2, 0.3], [0.8, 0.7], [0.5, 0.4]])
        self.assertEqual(quad, [[0.2, 0.3], [0.8, 0.3], [0.8, 0.7], [0.2, 0.7]])

        grid = [
            [[0.0, 0.0], [1.0, 0.0]],
            [[0.0, 1.0], [1.0, 1.0]],
        ]
        px = sample_correspondence(grid, [0.5, 0.5])
        self.assertAlmostEqual(px[0], 0.5)
        self.assertAlmostEqual(px[1], 0.5)
        self.assertLess(reprojection_error([[0.0, 0.0]], [[0.3, 0.4]]) - 0.5, 1e-9)
        self.assertEqual(snap_point_to_segment([0.5, 0.9], [0.0, 0.2], [1.0, 0.2]), [0.5, 0.2])

    def test_http_401_session_refresh_stdio_and_mcp_server(self):
        with tempfile.TemporaryDirectory() as tmp:
            sess = Path(tmp) / "session.json"
            with FakeLabServer(reject_first_token="stale-token") as srv:
                sess.write_text(
                    json.dumps({"url": srv.url, "token": "stale-token"}),
                    encoding="utf-8",
                )
                tr = HttpTransport(session_file=sess)
                # Simulate rotated session file before the first HTTP request hits 401.
                sess.write_text(
                    json.dumps({"url": srv.url, "token": "fresh-token"}),
                    encoding="utf-8",
                )
                state = dispatch("state", {}, tr)
                self.assertTrue(state["ok"])
                self.assertEqual(
                    [c[2] for c in srv.calls[:2]],
                    ["stale-token", "fresh-token"],
                )
                snap = dispatch("camera_snap", {"settle_ms": 50, "frames": 2}, tr)
                self.assertEqual(snap["bytes"], 11)
                acted = dispatch("act", {"actions": [{"do": "wait", "ms": 1}]}, tr)
                self.assertTrue(acted[0]["ok"])

                in_buf = io.StringIO(
                    "\n".join(
                        [
                            json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize"}),
                            json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                            json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
                            json.dumps(
                                {
                                    "jsonrpc": "2.0",
                                    "id": 3,
                                    "method": "tools/call",
                                    "params": {
                                        "name": "fit_polygon",
                                        "arguments": {"points": [[0, 0], [1, 0], [1, 1]], "quad": True},
                                    },
                                }
                            ),
                            json.dumps(
                                {
                                    "jsonrpc": "2.0",
                                    "id": 4,
                                    "method": "tools/call",
                                    "params": {"name": "state", "arguments": {}},
                                }
                            ),
                        ]
                    )
                    + "\n"
                )
                out_buf = io.StringIO()
                serve_stdio(tr, stdin=in_buf, stdout=out_buf)
                replies = [json.loads(line) for line in out_buf.getvalue().splitlines()]
                self.assertEqual(len(replies), 4)
                self.assertEqual(len(replies[1]["result"]["tools"]), len(OPS))
                self.assertFalse(replies[2]["result"]["isError"])
                self.assertIn("points", json.loads(replies[2]["result"]["content"][0]["text"]))
                self.assertTrue(json.loads(replies[3]["result"]["content"][0]["text"])["ok"])

        stdio_out = io.StringIO()
        stdio_in = io.StringIO(json.dumps({"result": {"ping": "pong"}}) + "\n")
        st = StdioTransport(reader=stdio_in, writer=stdio_out)
        self.assertEqual(st.request("GET", "/lab/state")["ping"], "pong")
        self.assertIsNotNone(session_path())
        self.assertEqual(handle_rpc({"id": 9, "method": "unknown"}, None)["error"]["code"], -32601)


if __name__ == "__main__":
    unittest.main()
