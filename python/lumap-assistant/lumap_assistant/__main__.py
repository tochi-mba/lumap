"""``python -m lumap_assistant``: describe the operations, serve them over MCP, or run a plan
against ``lumap --lab``."""

from __future__ import annotations

import argparse
import asyncio
import json
import sys
from pathlib import Path
from typing import Any

from lumap_assistant import __version__

OPS_JSON = Path(__file__).resolve().parent.parent / "ops.json"


def describe_json() -> str:
    from lumap_assistant.ops import describe

    return json.dumps(describe(), indent=2, ensure_ascii=False) + "\n"


def command_describe(args: argparse.Namespace) -> int:
    from lumap_assistant.ops import registry

    if not args.json:
        print(registry().describe())
        return 0
    text = describe_json()
    target = Path(args.output) if args.output else OPS_JSON
    if args.check:
        current = target.read_text(encoding="utf-8") if target.exists() else ""
        if current.replace("\r\n", "\n") != text:
            print(f"{target} is stale: run python -m lumap_assistant describe --json", file=sys.stderr)
            return 1
        print(f"{target} is current")
        return 0
    if args.output == "-":
        sys.stdout.write(text)
    else:
        target.write_text(text, encoding="utf-8", newline="\n")
        print(target)
    return 0


def command_mcp(args: argparse.Namespace) -> int:
    from lumap_assistant.mcp import serve

    return serve(ask=args.ask)


def _ask_person(pending: list[dict[str, Any]]) -> dict[str, str]:
    answers = {}
    for request in pending:
        note = f" ({request['note']})" if request.get("note") else ""
        print(f"\n{request['stepId']}: {request['operation']}{note}")
        print(json.dumps(request.get("input"), indent=2))
        reply = input("Approve? [y/N] ").strip().lower()
        answers[request["id"]] = "approve" if reply in ("y", "yes") else "decline"
    return answers


async def run_plan(plan: Any, lab: Any, *, interactive: bool, pictures: Path | None) -> int:
    from lumap_assistant.ops import runtime

    rt = runtime()
    options = {"ctx": lab, "session": {"id": "cli"}}
    result = await rt.execute(plan, options)
    while result.get("pending") and interactive:
        print(result["text"])
        answers = _ask_person(result["pending"])
        result = await rt.execute({"rerun": result["pending"][0]["stepId"], "steps": []},
                                  {**options, "decisions": answers})
    print(result["text"])
    for picture in lab.take_attachments():
        if pictures is None:
            print(f"[picture {picture.step}/{picture.name} {picture.size[0]}x{picture.size[1]}; "
                  "--pictures DIR keeps it]")
            continue
        pictures.mkdir(parents=True, exist_ok=True)
        path = pictures / f"{picture.step}-{picture.name}"
        path.write_bytes(picture.png)
        print(f"[picture saved: {path}]")
    return 0 if result["ok"] else 1


def command_run(args: argparse.Namespace) -> int:
    from lumap_assistant.lab import Lab
    from lumap_assistant.transport import Http

    text = sys.stdin.read() if args.plan == "-" else Path(args.plan).read_text(encoding="utf-8")
    plan = json.loads(text)
    lab = Lab(Http(), ask_before_changes=not args.yes)
    return asyncio.run(run_plan(plan, lab, interactive=not args.yes and sys.stdin.isatty(),
                                pictures=Path(args.pictures) if args.pictures else None))


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="python -m lumap_assistant", description=__doc__)
    p.add_argument("--version", action="version", version=f"lumap-assistant {__version__}")
    sub = p.add_subparsers(dest="command", required=True)
    d = sub.add_parser("describe", help="list the operations (--json: write ops.json)")
    d.add_argument("--json", action="store_true", help="write the operations as JSON to ops.json")
    d.add_argument("--output", "-o", help="where to write (default: the package's ops.json; - for stdout)")
    d.add_argument("--check", action="store_true", help="fail when ops.json is not what --json writes")
    d.set_defaults(run=command_describe)
    m = sub.add_parser("mcp", help="serve the operations over MCP on stdio, against lumap --lab")
    m.add_argument("--ask", action="store_true", help="changes wait for weftai approval (MCP cannot answer it)")
    m.set_defaults(run=command_mcp)
    r = sub.add_parser("run", help="run a weftai plan (JSON file, or - for stdin) against lumap --lab")
    r.add_argument("plan")
    r.add_argument("--yes", action="store_true", help="approve every change without asking")
    r.add_argument("--pictures", help="folder for the pictures the plan takes")
    r.set_defaults(run=command_run)
    return p


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")  # the descriptions have dashes and quotes
    args = parser().parse_args(argv)
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
