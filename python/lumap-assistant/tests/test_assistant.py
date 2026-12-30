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
from lumap_assistant.transport import (
    HttpTransport,
    LabTransportError,
    StdioTransport,
    session_path,
)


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

    def test_http_transport_enforces_loopback_url_without_credentials(self):
        for bad_url in [
            "http://example.com:7414",
            "file:///etc/passwd",
            "http://user:pass@127.0.0.1:7414",
        ]:
            with self.subTest(url=bad_url):
                with self.assertRaises(LabTransportError) as ctx:
                    HttpTransport(url=bad_url, token="tok")
                self.assertEqual(ctx.exception.status, 0)

        for ok_url in ["http://127.0.0.1:7414", "http://localhost:7414"]:
            with self.subTest(url=ok_url):
                tr = HttpTransport(url=ok_url + "/", token="tok")
                self.assertEqual(tr.url, ok_url)

        with tempfile.TemporaryDirectory() as tmp:
            sess = Path(tmp) / "session.json"
            sess.write_text(
                json.dumps({"url": "http://example.com:7414", "token": "tok"}),
                encoding="utf-8",
            )
            with self.assertRaises(LabTransportError) as ctx:
                HttpTransport(session_file=sess)
            self.assertEqual(ctx.exception.status, 0)

    def test_serve_stdio_handles_malformed_and_non_object_json(self):
        in_buf = io.StringIO(
            "\n".join(
                [
                    "{not json",
                    "[1, 2]",
                    json.dumps({"jsonrpc": "2.0", "id": 7, "method": "initialize"}),
                ]
            )
            + "\n"
        )
        out_buf = io.StringIO()
        serve_stdio(None, stdin=in_buf, stdout=out_buf)
        replies = [json.loads(line) for line in out_buf.getvalue().splitlines()]
        self.assertEqual(len(replies), 3)
        self.assertEqual(replies[0]["error"]["code"], -32700)
        self.assertEqual(replies[0]["error"]["message"], "Parse error")
        self.assertEqual(replies[1]["error"]["code"], -32600)
        self.assertEqual(replies[1]["error"]["message"], "Invalid Request")
        self.assertEqual(replies[2]["id"], 7)
        self.assertEqual(replies[2]["result"]["serverInfo"]["name"], "lumap-assistant")

    def test_transport_rejects_invalid_paths_and_glare_route(self):
        self.assertEqual(OPS["glare_check"].path, "/lab/glare_check")
        tr = HttpTransport(url="http://127.0.0.1:7414", token="tok")
        for bad_path in [
            "@evil.com/lab/state",
            "//evil.com/lab/state",
            "/lab/state\r\nX-Evil: 1",
            "/lab/state bad",
        ]:
            with self.subTest(path=bad_path):
                with self.assertRaises(LabTransportError) as ctx:
                    tr.request("GET", bad_path)
                self.assertEqual(ctx.exception.status, 0)

    def test_mcp_validates_arguments_and_missing_session_returns_jsonrpc_error(self):
        bad_args = handle_rpc(
            {
                "jsonrpc": "2.0",
                "id": 10,
                "method": "tools/call",
                "params": {"name": "fit_polygon", "arguments": ["not-a-dict"]},
            },
            None,
        )
        self.assertTrue(bad_args["result"]["isError"])
        self.assertIn("object", bad_args["result"]["content"][0]["text"])

        bad_params = handle_rpc(
            {"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": ["bad"]},
            None,
        )
        self.assertEqual(bad_params["error"]["code"], -32602)

        bad_types = handle_rpc(
            {
                "jsonrpc": "2.0",
                "id": 12,
                "method": "tools/call",
                "params": {"name": "fit_polygon", "arguments": {"points": 123}},
            },
            None,
        )
        self.assertTrue(bad_types["result"]["isError"])

        with tempfile.TemporaryDirectory() as tmp:
            old_local = os.environ.get("LOCALAPPDATA")
            old_xdg = os.environ.get("XDG_DATA_HOME")
            try:
                os.environ["LOCALAPPDATA"] = tmp
                os.environ.pop("XDG_DATA_HOME", None)
                in_buf = io.StringIO(
                    json.dumps(
                        {
                            "jsonrpc": "2.0",
                            "id": 13,
                            "method": "tools/call",
                            "params": {"name": "state", "arguments": {}},
                        }
                    )
                    + "\n"
                )
                out_buf = io.StringIO()
                serve_stdio(None, stdin=in_buf, stdout=out_buf)
                reply = json.loads(out_buf.getvalue().splitlines()[0])
                self.assertEqual(reply["id"], 13)
                self.assertEqual(reply["error"]["code"], -32000)
                self.assertIn("session.json", reply["error"]["message"])
            finally:
                if old_local is not None:
                    os.environ["LOCALAPPDATA"] = old_local
                else:
                    os.environ.pop("LOCALAPPDATA", None)
                if old_xdg is not None:
                    os.environ["XDG_DATA_HOME"] = old_xdg
                else:
                    os.environ.pop("XDG_DATA_HOME", None)


if __name__ == "__main__":
    unittest.main()
