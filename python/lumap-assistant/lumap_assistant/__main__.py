"""CLI entry point for `python -m lumap_assistant`."""

from __future__ import annotations

import argparse
import json
import sys
from typing import Sequence

from . import __version__
from .mcp import serve_stdio
from .ops import OPS, describe_json, dispatch
from .transport import HttpTransport


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="lumap-assistant",
        description="Operations, fitting helpers, and MCP server for lumap",
    )
    parser.add_argument(
        "--version",
        action="version",
        version=f"lumap-assistant {__version__}",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    desc = sub.add_parser("describe", help="print operations catalog and schemas")
    desc.add_argument("--json", action="store_true", help="emit JSON matching ops.json")

    sub.add_parser("ops", help="list operation names")

    call = sub.add_parser("call", help="invoke one operation")
    call.add_argument("op", choices=sorted(OPS.keys()))
    call.add_argument("--args", default="{}", help="JSON argument object")

    sub.add_parser("mcp", help="run stdio JSON-RPC 2.0 MCP server")

    args = parser.parse_args(list(argv) if argv is not None else None)

    if args.command == "describe":
        if args.json:
            print(json.dumps(describe_json(), indent=2))
        else:
            for op in OPS.values():
                kind = "local" if op.local else f"{op.method} {op.path}"
                print(f"{op.name:20s} [{kind}] {op.description}")
        return 0

    if args.command == "ops":
        for name in OPS:
            print(name)
        return 0

    if args.command == "call":
        payload = json.loads(args.args)
        transport = None if OPS[args.op].local else HttpTransport()
        res = dispatch(args.op, payload, transport)
        print(json.dumps(res, indent=2))
        return 0

    if args.command == "mcp":
        serve_stdio()
        return 0

    return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
