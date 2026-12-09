"""The command line and the MCP server."""

from __future__ import annotations

import asyncio
import json

from conftest import FakeLab

from lumap_assistant import __version__
from lumap_assistant.__main__ import OPS_JSON, describe_json, main, run_plan
from lumap_assistant.lab import Lab
from lumap_assistant.ops import operations


def test_ops_json_is_what_describe_writes():
    """CI's check: run `python -m lumap_assistant describe --json` after changing an operation."""
    assert OPS_JSON.read_text(encoding="utf-8").replace("\r\n", "\n") == describe_json()
    assert main(["describe", "--json", "--check"]) == 0


def test_describe_check_finds_a_stale_file(tmp_path):
    stale = tmp_path / "ops.json"
    stale.write_text("{}\n", encoding="utf-8")
    assert main(["describe", "--json", "--check", "--output", str(stale)]) == 1
    assert main(["describe", "--json", "--output", str(stale)]) == 0
    assert main(["describe", "--json", "--check", "--output", str(stale)]) == 0


def test_describe_lists_every_operation(capsys):
    assert main(["describe"]) == 0
    text = capsys.readouterr().out
    for o in operations():
        assert f"- {o.name} " in text


def test_version(capsys):
    try:
        main(["--version"])
    except SystemExit as stop:
        assert stop.code == 0
    assert __version__ in capsys.readouterr().out


def test_run_prints_the_text_and_keeps_pictures(tmp_path, capsys):
    fake = FakeLab()
    lab = Lab(fake, ask_before_changes=False)
    plan = {"steps": [{"id": "all", "op": "surfaces.find"}, {"id": "photo", "op": "camera.photo"}]}
    code = asyncio.run(run_plan(plan, lab, interactive=False, pictures=tmp_path / "pics"))
    out = capsys.readouterr().out
    assert code == 0
    assert "all (surfaces): 3 matched" in out
    assert (tmp_path / "pics" / "photo-camera.png").read_bytes()[:4] == b"\x89PNG"


def test_run_fails_on_a_bad_plan(capsys):
    lab = Lab(FakeLab(), ask_before_changes=False)
    code = asyncio.run(run_plan({"steps": [{"id": "x", "op": "nope.find"}]}, lab, interactive=False, pictures=None))
    assert code == 1


def test_the_mcp_server_lists_the_tools_and_runs_plans():
    from lumap_assistant.mcp import build

    fake = FakeLab()
    server = build(transport_factory=lambda: fake)

    async def go():
        tools = {t.name: t for t in await server.server.list_tools()}
        assert set(tools) == {"run_plan", "describe_operations", "get_result", "get_pictures"}
        for o in operations():
            assert o.name in tools["run_plan"].description
        ran = await server.server.call_tool("run_plan", {"steps": [
            {"id": "all", "op": "projectors.find"}, {"id": "photo", "op": "camera.photo"},
            {"id": "fit", "op": "levels.balance"}]})
        text = " ".join(c.text for c in ran.content if c.type == "text")
        assert "all (projectors): 2 matched" in text
        assert {"do": "balance_levels"} in fake.actions, "changes run: the client's own permission is the yes"
        pictures = await server.server.call_tool("get_pictures", {})
        kinds = [c.type for c in pictures.content]
        assert kinds == ["text", "image"]
        empty = await server.server.call_tool("get_pictures", {})
        assert "No pictures" in empty.content[0].text

    asyncio.run(go())


def test_ops_json_names_a_route_for_every_lab_operation():
    described = json.loads(OPS_JSON.read_text(encoding="utf-8"))
    lab_ops = [o for o in described["operations"] if o["routes"]]
    assert len(lab_ops) >= 30
    assert all(o["approval"] in ("ask", "never") for o in described["operations"] if o["effects"] == "write")
