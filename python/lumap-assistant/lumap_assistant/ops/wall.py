"""Operations that use the wall: scans, close-ups, the checks and test patterns. The lab lets
one of them light the wall at a time, so they take ``Lab.wall`` and run one after another even
when a plan has them side by side."""

from __future__ import annotations

from typing import Any

from weftai import BaseModel, FieldSpec, collection
from weftai.schema.spec import (
    any_schema,
    array_schema,
    enum_schema,
    integer_schema,
    number_schema,
    tuple_schema,
)

from lumap_assistant.lab import Lab, LabError, find_surface, projector_size
from lumap_assistant.ops.common import (
    ANY,
    act_route,
    ask,
    drop_none,
    flag,
    get,
    number,
    obj,
    op,
    points,
    route,
    text,
)

PROJECTOR = text("projector (output) id")


class OutlineCheck(BaseModel):
    """One outline measured against the object's real edge."""

    projector: str
    surface: str | None = None
    points: list[list[float]]
    ok: bool = True
    median: float | None = None
    worst: float | None = None
    seen: float | None = None
    over_exposed: float | None = None
    on_frame: float | None = None
    corrected: list[list[float]] | None = None
    error: str | None = None


def _check_label(c: OutlineCheck) -> str:
    name = c.surface or f"outline of {len(c.points)} points"
    if not c.ok:
        return f"{name}: {c.error or 'not seen'}"
    median = "?" if c.median is None else f"{c.median:.1f}"
    worst = "?" if c.worst is None else f"{c.worst:.1f}"
    return f"{name}: median {median} px, worst {worst} px off the edge"


OutlineChecks = collection(
    "outlineChecks",
    OutlineCheck,
    label=_check_label,
    key=lambda c: c.surface or ",".join(f"{x:.0f}:{y:.0f}" for x, y in c.points[:2]),
    description="Outlines drawn on the wall and measured against the object's edge in camera px; "
    "`corrected` is each outline put right, in projector px.",
    fields=lambda _ctx: [
        FieldSpec("surface", lambda c: c.surface),
        FieldSpec("projector", lambda c: c.projector),
        FieldSpec("ok", lambda c: c.ok),
        FieldSpec("median", lambda c: c.median, description="camera px off the edge, median"),
        FieldSpec("worst", lambda c: c.worst, description="camera px off the edge, worst"),
        FieldSpec("seen", lambda c: c.seen, description="share of the line the camera saw"),
        FieldSpec("over_exposed", lambda c: c.over_exposed),
        FieldSpec("on_frame", lambda c: c.on_frame),
    ],
)


async def _scan(run: Any) -> Any:
    lab: Lab = run.ctx
    async with lab.wall:
        return await lab.post("/lab/scan", drop_none({"projector": get(run, "projector")}))


async def _realign(run: Any) -> Any:
    lab: Lab = run.ctx
    async with lab.wall:
        return await lab.post("/lab/realign", {})


async def _closeup(run: Any) -> Any:
    lab: Lab = run.ctx
    body = drop_none({
        "projector": run.input["projector"],
        "box": list(run.input["box"]),
        "finest": get(run, "finest"),
        "slow": get(run, "slow"),
        "level": get(run, "level"),
        "low": get(run, "low"),
    })
    async with lab.wall:
        return await lab.post("/lab/closeup", body)


def _to_px(norm: list[list[float]], size: tuple[int, int]) -> list[list[float]]:
    return [[x * size[0], y * size[1]] for x, y in norm]


async def _outline(run: Any) -> Any:
    lab: Lab = run.ctx
    projector = run.input["projector"]
    state = await lab.state()
    size = projector_size(state, projector)
    asked: list[tuple[str | None, list[list[float]]]] = []
    for sid in get(run, "surfaces", []):
        surface = find_surface(state, sid)
        if surface.get("projector") != projector:
            raise LabError(f"surface {sid!r} is on {surface.get('projector')!r}, not {projector!r}")
        asked.append((sid, _to_px(surface.get("points", []), size)))
    for outline in get(run, "outlines", []):
        asked.append((None, [list(p) for p in outline]))
    if not asked:
        raise LabError("name surfaces, or give outlines in projector px")
    body: dict[str, Any] = {"projector": projector}
    if get(run, "step") is not None:
        body["step"] = run.input["step"]
    if len(asked) == 1:
        body["points"] = asked[0][1]
    else:
        body["outlines"] = [pts for _, pts in asked]
    async with lab.wall:
        answer = await lab.post("/lab/outline_check", body)
    answers = answer.get("outlines") if len(asked) > 1 else [answer]
    checks = []
    for (sid, pts), one in zip(asked, answers or [], strict=False):
        checks.append(OutlineCheck(
            projector=projector,
            surface=sid,
            points=pts,
            ok=one.get("ok", True),
            median=one.get("median"),
            worst=one.get("worst"),
            seen=one.get("seen"),
            over_exposed=one.get("over_exposed"),
            on_frame=one.get("on_frame"),
            corrected=one.get("corrected"),
            error=one.get("error"),
        ))
    return checks


async def _projector_check(run: Any) -> Any:
    lab: Lab = run.ctx
    async with lab.wall:
        return await lab.post("/lab/projector_check", {"projector": run.input["projector"]})


async def _pattern(run: Any) -> Any:
    lab: Lab = run.ctx
    pattern = dict(run.input["pattern"])
    async with lab.wall:
        return await lab.act({"do": "show_pattern", "projector": run.input["projector"], "pattern": pattern})


# The checks and patterns light the wall but change nothing in the show: they never ask.
LOOKS_ONLY = {"destructive": False, "idempotent": True}


def operations() -> list[Any]:
    return [
        op("scan.run", "Scan the room with structured light: every projector, or one. Minutes; the wall flashes.",
           obj({"projector": text("scan only this projector").optional()}), ANY, _scan,
           routes=[route("POST", "/lab/scan")], effects="write", approval=ask,
           annotations={"destructive": True, "idempotent": False}),
        op("scan.realign", "Re-align the scans to where the camera stands now (the drift check, then the shift).",
           obj({}), ANY, _realign, routes=[route("POST", "/lab/realign")], effects="write", approval=ask,
           annotations={"destructive": False, "idempotent": True}),
        op("scan.closeup", "Scan one box of a projector again close-up and read it into the room scan. About a minute; "
           "slow for an area daylight washes out.",
           obj({"projector": PROJECTOR,
                "box": tuple_schema(*[number_schema()] * 4).describe("[x, y, w, h] in projector px"),
                "finest": integer_schema().describe("finest stripe, projector px (default 4; 2 is finer)").optional(),
                "slow": flag("read a washed-out area: full-brightness stripes, 7-frame medians").optional(),
                "level": number("grey level of the stripes, 0-255").optional(),
                "low": number("dark level of the stripes, 0-255").optional()}),
           ANY, _closeup, routes=[route("POST", "/lab/closeup")], effects="write", approval=ask,
           annotations={"destructive": False, "idempotent": True},
           examples=[{"input": {"projector": "wall", "box": [600, 300, 240, 180]}}]),
        op("check.outline", "Draw outlines on the wall and measure each against the object's real edge (camera px); "
           "each answer's corrected outline feeds surfaces.applyCorrection.",
           obj({"projector": PROJECTOR,
                "surfaces": array_schema(text("surface id")).describe("check these surfaces' corners").optional(),
                "outlines": array_schema(points("outline")).describe("outlines in projector px").optional(),
                "step": enum_schema("darker", "brighter", "either").describe(
                    "darker: the object is brighter than what is behind it").optional()}),
           OutlineChecks, _outline, routes=[route("GET", "/lab/state"), route("POST", "/lab/outline_check")],
           effects="write", approval="never", annotations=LOOKS_ONLY,
           examples=[{"input": {"projector": "wall", "surfaces": ["box"]}}]),
        op("check.projector", "Whether a projector's light still lands where its scan saw it (knocked, re-zoomed).",
           obj({"projector": PROJECTOR}), ANY, _projector_check, routes=[route("POST", "/lab/projector_check")],
           effects="write", approval="never", annotations=LOOKS_ONLY),
        op("wall.pattern", "Put a full-screen test pattern on a projector: solid, grid, checker, png, or clear.",
           obj({"projector": PROJECTOR,
                "pattern": any_schema().describe(
                    '{"kind": "solid", "rgb": [r, g, b]}, {"kind": "grid"}, {"kind": "checker", "size": 64}, '
                    '{"kind": "png", "path": "..."} or {"kind": "clear"}')}),
           ANY, _pattern, routes=[act_route("show_pattern")], effects="write", approval="never",
           annotations=LOOKS_ONLY,
           examples=[{"input": {"projector": "wall", "pattern": {"kind": "checker", "size": 64}}}]),
    ]
