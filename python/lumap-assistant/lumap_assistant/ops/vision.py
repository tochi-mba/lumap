"""Camera pixels to the projector, and rough outlines onto the real edges in the camera's view:
the two routes that let a model's rough "the bowl is about here" become a surface."""

from __future__ import annotations

from typing import Any

from weftai.schema.spec import enum_schema

from lumap_assistant.lab import Lab
from lumap_assistant.ops.common import ANY, drop_none, get, number, obj, op, points, route, text


async def _to_projector(run: Any) -> Any:
    lab: Lab = run.ctx
    body = {"projector": run.input["projector"], "points": [list(p) for p in run.input["points"]]}
    return await lab.post("/lab/vision/to_projector", body)


async def _snap(run: Any) -> Any:
    lab: Lab = run.ctx
    body = drop_none({
        "projector": run.input["projector"],
        "points": [list(p) for p in run.input["points"]],
        "reach": get(run, "reach"),
        "step": get(run, "step"),
        "photo": get(run, "photo"),
    })
    return await lab.post("/lab/vision/snap", body)


def operations() -> list[Any]:
    return [
        op("vision.toProjector", "Camera px to normalised projector coordinates through the projector's scan; "
           "answers `points` (0..1) and `pixels`; an unread point is an error naming the nearest reading.",
           obj({"projector": text("projector id"), "points": points("points in camera px")}),
           ANY, _to_projector, routes=[route("POST", "/lab/vision/to_projector")]),
        op("vision.snap", "Snap a rough outline in camera px to the real edges in the scan's photo; "
           "answers a point every 4 px, rms, moved and the share found.",
           obj({"projector": text("projector id"), "points": points("a rough closed outline in camera px"),
                "reach": number("how far the edge is looked for, 1 to 12 camera px (default 6)").optional(),
                "step": enum_schema("either", "darker", "brighter").describe(
                    "darker: brightness falls leaving the object").optional(),
                "photo": enum_schema("white").describe("snap in the scan's white photo").optional()}),
           ANY, _snap, routes=[route("POST", "/lab/vision/snap")]),
    ]
