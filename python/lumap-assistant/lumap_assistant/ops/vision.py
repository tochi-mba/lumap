"""Camera pixels to the projector, and rough outlines onto the real edges in the camera's view:
the two routes that let a model's rough "the bowl is about here" become a surface."""

from __future__ import annotations

from typing import Any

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
    })
    return await lab.post("/lab/vision/snap", body)


def operations() -> list[Any]:
    return [
        op("vision.toProjector", "Camera px to normalised projector coordinates through the projector's scan; "
           "a point on a hole is an error naming the nearest reading.",
           obj({"projector": text("projector id"), "points": points("points in camera px")}),
           ANY, _to_projector, routes=[route("POST", "/lab/vision/to_projector")]),
        op("vision.snap", "Snap a rough outline in camera px to the real edges in the scan's photo; "
           "answers the points and an rms.",
           obj({"projector": text("projector id"), "points": points("a rough closed outline in camera px"),
                "reach": number("how far a point may move, camera px").optional()}),
           ANY, _snap, routes=[route("POST", "/lab/vision/snap")]),
    ]
