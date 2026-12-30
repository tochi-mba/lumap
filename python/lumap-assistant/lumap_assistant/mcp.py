"""Stdio JSON-RPC 2.0 MCP server exposing `lumap-assistant` operations."""

from __future__ import annotations

import json
import sys
from typing import Any, TextIO

from . import __version__
from .ops import OPS, dispatch
from .transport import HttpTransport, LabTransportError


def handle_rpc(msg: dict[str, Any], transport: Any) -> dict[str, Any] | None:
    """Process one parsed JSON-RPC 2.0 request and return a response dict (or None for notify)."""
    req_id = msg.get("id")
    method = msg.get("method", "")
    params = msg.get("params") or {}

    if method == "notifications/initialized" or (req_id is None and method.startswith("notifications/")):
        return None

    if method == "initialize":
        return {
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": "2024-11-05",
                "serverInfo": {"name": "lumap-assistant", "version": __version__},
                "capabilities": {"tools": {}},
            },
        }

    if method == "tools/list":
        return {
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": [
                    {
                        "name": op.name,
                        "description": op.description,
                        "inputSchema": op.input_schema,
                    }
                    for op in OPS.values()
                ]
            },
        }

    if method == "tools/call":
        name = str(params.get("name", ""))
        args = params.get("arguments") or {}
        try:
            data = dispatch(name, args, transport)
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{"type": "text", "text": json.dumps(data)}],
                    "isError": False,
                },
            }
        except (ValueError, KeyError, LabTransportError) as exc:
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{"type": "text", "text": str(exc)}],
                    "isError": True,
                },
            }

    return {
        "jsonrpc": "2.0",
        "id": req_id,
        "error": {"code": -32601, "message": f"Method not found: {method}"},
    }


def serve_stdio(
    transport: Any | None = None,
    stdin: TextIO | None = None,
    stdout: TextIO | None = None,
) -> None:
    """Serve newline-delimited JSON-RPC 2.0 MCP messages until EOF."""
    in_stream = stdin or sys.stdin
    out_stream = stdout or sys.stdout
    active_transport = transport
    for raw in in_stream:
        line = raw.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            out_stream.write(
                json.dumps(
                    {
                        "jsonrpc": "2.0",
                        "id": None,
                        "error": {"code": -32700, "message": "Parse error"},
                    }
                )
                + "\n"
            )
            out_stream.flush()
            continue
        if not isinstance(msg, dict):
            out_stream.write(
                json.dumps(
                    {
                        "jsonrpc": "2.0",
                        "id": None,
                        "error": {"code": -32600, "message": "Invalid Request"},
                    }
                )
                + "\n"
            )
            out_stream.flush()
            continue
        if active_transport is None and msg.get("method") == "tools/call":
            op_name = (msg.get("params") or {}).get("name", "")
            if op_name in OPS and not OPS[op_name].local:
                active_transport = HttpTransport()
        reply = handle_rpc(msg, active_transport)
        if reply is not None:
            out_stream.write(json.dumps(reply) + "\n")
            out_stream.flush()
