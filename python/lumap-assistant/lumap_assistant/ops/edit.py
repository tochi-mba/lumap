"""Operations that change the show: surfaces, levels, the camera's re-alignment, looks, the made
show, cues and songs. Every one is an editor action (``POST /lab/act``), undoable in the editor,
and waits for the person unless asking is turned off."""

from __future__ import annotations

from typing import Any

from weftai import ref
from weftai.schema.spec import array_schema, tuple_schema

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
    point,
    points,
    route,
    text,
)
from lumap_assistant.ops.wall import OutlineChecks

UNDOABLE = {"destructive": False, "idempotent": True}
ADDS = {"destructive": False, "idempotent": False}
SURFACE = text("surface id")


def _action(do: str, fields: dict[str, Any]):
    """A handler that sends one action built from the step's input."""

    async def run(step: Any) -> Any:
        body = {"do": do}
        for key, default in fields.items():
            found = get(step, key, default)
            if found is not None:
                body[key] = _plain(found)
        return await step.ctx.act(body)

    return run


def _plain(value: Any) -> Any:
    if isinstance(value, dict):
        return {k: _plain(v) for k, v in value.items()}
    if isinstance(value, list | tuple):
        return [_plain(v) for v in value]
    return value


def _norm(pts: list[list[float]], size: tuple[int, int]) -> list[list[float]]:
    return [[round(x / size[0], 6), round(y / size[1], 6)] for x, y in pts]


async def _apply_correction(run: Any) -> Any:
    """Each checked surface's corners set to the check's corrected outline."""
    lab: Lab = run.ctx
    checks = run.input["check"]
    largest = float(get(run, "max_move", 40.0))
    state = await lab.state()
    applied, skipped = [], []
    for check in checks.items:
        name = check.surface or "an outline"
        if check.surface is None:
            skipped.append(f"{name}: not a surface (check surfaces by name to correct them)")
            continue
        if not check.ok or not check.corrected:
            skipped.append(f"{name}: {check.error or 'no corrected outline'}")
            continue
        surface = find_surface(state, check.surface)
        if len(check.corrected) != 4 or len(surface.get("points", [])) != 4:
            skipped.append(f"{name}: only four-corner surfaces are corrected here")
            continue
        move = max(abs(a - b) for p, q in zip(check.points, check.corrected, strict=True)
                   for a, b in zip(p, q, strict=True))
        if move > largest:
            skipped.append(f"{name}: a corner would move {move:.0f} projector px (more than {largest:.0f})")
            continue
        size = projector_size(state, check.projector)
        corners = _norm(check.corrected, size)
        await lab.act({"do": "set_corners", "surface": check.surface, "corners": corners})
        applied.append({"surface": check.surface, "corners": corners, "moved_px": round(move, 2)})
    for line in skipped:
        run.notice(f"skipped {line}")
    if not applied and skipped:
        raise LabError("nothing applied: " + "; ".join(skipped))
    return {"applied": applied, "skipped": skipped}


async def _from_outline(run: Any) -> Any:
    lab: Lab = run.ctx
    body = drop_none({
        "do": "outline_surface",
        "projector": run.input["projector"],
        "points": _plain(run.input["points"]),
        "name": get(run, "name"),
        "guard": get(run, "guard"),
    })
    if get(run, "pixels", False):
        size = projector_size(await lab.state(), body["projector"])
        body["points"] = _norm(body["points"], size)
    return await lab.act(body)


def operations() -> list[Any]:
    return [
        op("surfaces.fromOutline", "Add a surface for an object's outline (any shape): a quad over its box that "
           "shows only inside the outline, pulled in off depth steps by `guard` projector px.",
           obj({"projector": text("projector id"),
                "points": points("the outline, normalised 0..1 output coordinates (or projector px with pixels)"),
                "pixels": flag("points are in projector px").optional(),
                "name": text("the new surface's id, such as bowl").optional(),
                "guard": number("projector px to pull in along depth steps (default 4, 0 for none)").optional()}),
           ANY, _from_outline, routes=[route("GET", "/lab/state"), act_route("outline_surface")],
           effects="write", approval=ask, annotations=ADDS),
        op("surfaces.setCorners", "Move a four-corner surface's corners (normalised 0..1; TL, TR, BR, BL).",
           obj({"surface": SURFACE,
                "corners": tuple_schema(*[tuple_schema(*[number("")] * 2)] * 4).describe(
                    "[[x, y], [x, y], [x, y], [x, y]] top-left, top-right, bottom-right, bottom-left")}),
           ANY, _action("set_corners", {"surface": None, "corners": None}), routes=[act_route("set_corners")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("surfaces.applyCorrection", "Set each checked surface's corners to its check.outline correction "
           "(four-corner surfaces; a corner moving more than max_move projector px is skipped).",
           obj({"check": ref(OutlineChecks, description='"$step" of a check.outline result, or "$step[2]"'),
                "max_move": number("largest corner move allowed, projector px (default 40)").optional()}),
           ANY, _apply_correction, routes=[route("GET", "/lab/state"), act_route("set_corners")],
           effects="write", approval=ask, annotations=UNDOABLE,
           examples=[{"input": {"check": "$check"}, "note": "after a check.outline step named check"}]),
        op("surfaces.square", "Make a four-corner surface's picture a true rectangle on the face it lies on.",
           obj({"surface": SURFACE, "checker": flag("also put a checkerboard on it").optional()}),
           ANY, _action("square_surface", {"surface": None, "checker": None}), routes=[act_route("square_surface")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("surfaces.pin", "Put a named pin on a four-corner surface at an output point (0..1); the same name moves it.",
           obj({"surface": SURFACE, "name": text("pin name, such as nose"), "at": point("[x, y] in 0..1")}),
           ANY, _action("pin", {"surface": None, "name": None, "at": None}), routes=[act_route("pin")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("surfaces.straightScreen", "Add (or clear) the straight screen: one surface over a projector's whole "
           "flat wall, squared to it.",
           obj({"projector": text("projector id"), "clear": flag("take it away instead").optional()}),
           ANY, _action("straight_screen", {"projector": None, "clear": None}), routes=[act_route("straight_screen")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("levels.balance", "Set each surface's level from the scan so pale surfaces do not outshine dark ones.",
           obj({}), ANY, _action("balance_levels", {}), routes=[act_route("balance_levels")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("camera.follow", "Shift every scan by the camera's move (camera.drift's dx, dy) so they fit it again.",
           obj({"dx": number("camera px"), "dy": number("camera px")}),
           ANY, _action("follow_camera", {"dx": None, "dy": None}), routes=[act_route("follow_camera")],
           effects="write", approval=ask, annotations={"destructive": False, "idempotent": False}),
        op("looks.apply", "Apply a look to one surface, or to every surface.",
           obj({"look": text("look name"), "surface": text("one surface; every surface when left out").optional()}),
           ANY, _action("apply_look", {"look": None, "surface": None}), routes=[act_route("apply_look")],
           effects="write", approval=ask, annotations=UNDOABLE),
        op("show.make", "Make the show from the mapped surfaces and the music: looks, scenes and a cue list.",
           obj({"minutes": number("a set length; as long as the music otherwise").optional()}),
           ANY, _action("make_show", {"minutes": None}), routes=[act_route("make_show")],
           effects="write", approval=ask, annotations={"destructive": True, "idempotent": False}),
        op("cues.store", "Store what is on the wall now as a cue.",
           obj({"name": text("cue name"), "fade": number("fade in seconds")}),
           ANY, _action("store_cue", {"name": None, "fade": None}), routes=[act_route("store_cue")],
           effects="write", approval=ask, annotations=ADDS),
        op("songs.add", "Add audio files to the show's music.",
           obj({"paths": array_schema(text("an audio file's path")).min(1)}),
           ANY, _action("add_songs", {"paths": None}), routes=[act_route("add_songs")],
           effects="write", approval=ask, annotations=ADDS),
    ]
