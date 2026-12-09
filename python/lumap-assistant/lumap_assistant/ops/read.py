"""Operations that only look: the show's state, projectors and surfaces as collections, the
scan's findings, the camera and what a projector shows."""

from __future__ import annotations

import io
from typing import Any

from weftai import BaseModel, FieldSpec, collection, standard_operations
from weftai.schema.spec import integer_schema, number_schema, tuple_schema

from lumap_assistant.lab import Lab, LabError
from lumap_assistant.ops.common import ANY, flag, get, number, obj, op, route, text

# ---------- collections ----------


class Projector(BaseModel):
    id: str
    width: int
    height: int
    enabled: bool = True
    window_open: bool = False
    scanned: bool = False
    coverage: float | None = None
    valid_fraction: float | None = None
    found: int | None = None
    troubles: list[str] = []


class Surface(BaseModel):
    id: str
    projector: str
    content: str | None = None
    visible: bool = True
    locked: bool = False
    corners: int = 4
    points: list[list[float]] = []
    seen: bool = False
    sharp: bool | None = None
    sharpest_px: int | None = None
    dark: bool | None = None
    black: float | None = None
    lift: float | None = None
    readings: int | None = None
    say: str | None = None


Projectors = collection(
    "projectors",
    Projector,
    label=lambda p: f"{p.id} ({p.width}x{p.height}"
    + (f", scanned, {p.coverage:.0%} covered" if p.scanned and p.coverage is not None else ", no scan")
    + ")",
    key=lambda p: p.id,
    description="The show's projectors (outputs) and what their scans found.",
    fields=lambda _ctx: [
        FieldSpec("id", lambda p: p.id),
        FieldSpec("scanned", lambda p: p.scanned, description="has a scan"),
        FieldSpec("coverage", lambda p: p.coverage, description="share of its picture the camera read"),
        FieldSpec("valid_fraction", lambda p: p.valid_fraction),
        FieldSpec("window_open", lambda p: p.window_open),
        FieldSpec("found", lambda p: p.found, description="surfaces the scan found"),
        FieldSpec("troubles", lambda p: len(p.troubles), description="how many scan troubles"),
    ],
)


def _surface_label(s: Surface) -> str:
    if not s.seen:
        return f"{s.id} on {s.projector} (not seen by a scan)"
    words = "sharp" if s.sharp else f"soft ({s.sharpest_px or '?'} px)"
    if s.dark:
        words += ", dark"
    return f"{s.id} on {s.projector}: {words}"


Surfaces = collection(
    "surfaces",
    Surface,
    label=_surface_label,
    key=lambda s: s.id,
    description="The show's surfaces, with what their projector's scan says about each.",
    fields=lambda _ctx: [
        FieldSpec("id", lambda s: s.id),
        FieldSpec("projector", lambda s: s.projector),
        FieldSpec("content", lambda s: s.content),
        FieldSpec("visible", lambda s: s.visible),
        FieldSpec("locked", lambda s: s.locked),
        FieldSpec("seen", lambda s: s.seen, description="its projector has a scan that saw it"),
        FieldSpec("sharp", lambda s: s.sharp, description="8 px stripes or finer read: text reads"),
        FieldSpec("sharpest_px", lambda s: s.sharpest_px, description="finest stripe width that read"),
        FieldSpec("dark", lambda s: s.dark, description="stays dark with the projector black"),
        FieldSpec("black", lambda s: s.black, description="brightness 0-255 with the projector black"),
        FieldSpec("lift", lambda s: s.lift, description="how much the projector's white brightens it"),
        FieldSpec("readings", lambda s: s.readings, description="stripe widths that read on it (0-5)"),
        FieldSpec("say", lambda s: s.say, description="plain words for a soft surface"),
    ],
)


def projectors_of(state: dict[str, Any]) -> list[Projector]:
    out = []
    for p in state.get("projectors", []):
        scan = p.get("scan") or {}
        scanned = "coverage" in scan
        w, h = p.get("size", [1920, 1080])
        out.append(
            Projector(
                id=p["id"],
                width=w,
                height=h,
                enabled=p.get("enabled", True),
                window_open=p.get("window_open", False),
                scanned=scanned,
                coverage=scan.get("coverage"),
                valid_fraction=scan.get("valid_fraction"),
                found=scan.get("found"),
                troubles=[t.get("text", t.get("kind", "")) for t in scan.get("troubles", [])],
            )
        )
    return out


def surfaces_of(state: dict[str, Any]) -> list[Surface]:
    out = []
    for s in state.get("surfaces", []):
        seen = s.get("seen") or {}
        kept = seen.get("kept") or {}
        out.append(
            Surface(
                id=s["id"],
                projector=s.get("projector", ""),
                content=s.get("content"),
                visible=s.get("visible", True),
                locked=s.get("locked", False),
                corners=len(s.get("points", [])),
                points=s.get("points", []),
                seen=bool(seen),
                sharp=seen.get("sharp"),
                sharpest_px=seen.get("sharpest_px"),
                dark=seen.get("dark"),
                black=seen.get("black"),
                lift=seen.get("lift"),
                readings=sum(1 for v in kept.values() if v is not None) if seen else None,
                say=seen.get("say"),
            )
        )
    return out


# ---------- handlers ----------


async def _show_state(run: Any) -> Any:
    state = await run.ctx.state()
    if get(run, "brief", True):
        state.pop("pace", None)
    return state


async def _projectors(run: Any) -> Any:
    return projectors_of(await run.ctx.state())


async def _surfaces(run: Any) -> Any:
    found = surfaces_of(await run.ctx.state())
    projector = get(run, "projector")
    if projector is not None:
        found = [s for s in found if s.projector == projector]
    return found


async def _scan_report(run: Any) -> Any:
    projector = run.input["projector"]
    state = await run.ctx.state()
    entry = next((p for p in state.get("projectors", []) if p.get("id") == projector), None)
    if entry is None:
        raise LabError(f"no projector {projector!r}")
    return {
        "projector": projector,
        "scan": entry.get("scan"),
        "scan_running": state.get("scan_running"),
        "scan_outcome": state.get("scan_outcome"),
        "scan_story": state.get("scan_story"),
        "camera_moved": state.get("camera_moved"),
    }


async def _scan_found(run: Any) -> Any:
    return await run.ctx.get(f"/lab/found/{run.input['projector']}")


async def _drift(run: Any) -> Any:
    return await run.ctx.get("/lab/camera/drift")


async def _photo(run: Any) -> Any:
    lab: Lab = run.ctx
    settle = int(get(run, "settle_ms", 300))
    frames = int(get(run, "frames", 3))
    png = await lab.picture(f"/lab/camera.png?settle_ms={settle}&frames={frames}")
    kept = lab.attach(run.step.id, "camera.png", png)
    framing = getattr(lab.transport, "framing", None)
    return {"picture": kept.name, "size": list(kept.size), "framing": framing}


async def _crop(run: Any) -> Any:
    from PIL import Image

    lab: Lab = run.ctx
    x, y, w, h = (float(v) for v in run.input["box"])
    scale = float(get(run, "scale", 3))
    if w <= 0 or h <= 0 or not 1 <= scale <= 8:
        raise LabError("box needs a positive width and height, and scale 1 to 8")
    projector = get(run, "projector")
    path = f"/lab/scan/{projector}/photo.png" if projector else "/lab/camera.png?settle_ms=300&frames=3"
    png = await lab.picture(path)
    with Image.open(io.BytesIO(png)) as image:
        box = (int(x), int(y), int(x + w + 0.999), int(y + h + 0.999))
        cut = image.convert("RGB").crop(box)
        cut = cut.resize((max(1, round(cut.width * scale)), max(1, round(cut.height * scale))),
                         Image.Resampling.LANCZOS)
        out = io.BytesIO()
        cut.save(out, "PNG")
    kept = lab.attach(run.step.id, "crop.png", out.getvalue())
    return {"picture": kept.name, "box": [x, y, w, h], "scale": scale, "size": list(kept.size),
            "from": "the scan's photo" if projector else "a fresh camera photo"}


async def _frame(run: Any) -> Any:
    lab: Lab = run.ctx
    projector = run.input["projector"]
    png = await lab.picture(f"/lab/projector/{projector}.png")
    kept = lab.attach(run.step.id, f"{projector}.png", png)
    return {"picture": kept.name, "size": list(kept.size)}


async def _scan_picture(run: Any) -> Any:
    lab: Lab = run.ctx
    projector, which = run.input["projector"], run.input["which"]
    if which not in ("photo", "map", "footprint", "steps"):
        raise LabError("which is one of photo, map, footprint, steps")
    png = await lab.picture(f"/lab/scan/{projector}/{which}.png")
    kept = lab.attach(run.step.id, f"{projector}-{which}.png", png)
    return {"picture": kept.name, "size": list(kept.size)}


PROJECTOR = text("projector (output) id, as projectors.find lists them")


def operations() -> list[Any]:
    return [
        op("show.state", "The whole editor state: show, projectors, surfaces, content, cues, music, camera and scan.",
           obj({"brief": flag("leave out the frame-pacing numbers (default true)").optional()}), ANY,
           _show_state, routes=[route("GET", "/lab/state")]),
        op("projectors.find", "Every projector of the show, with its scan's coverage and troubles. Start here.",
           obj({}), Projectors, _projectors, routes=[route("GET", "/lab/state")]),
        op("surfaces.find", "Every surface, with what the scan saw on it: sharp, dark, readings and plain words.",
           obj({"projector": text("only this projector's surfaces").optional()}), Surfaces, _surfaces,
           routes=[route("GET", "/lab/state")]),
        *standard_operations(Projectors),
        *standard_operations(Surfaces),
        op("scan.report", "How a projector's scan went: coverage, readings, troubles, and the scan running now.",
           obj({"projector": PROJECTOR}), ANY, _scan_report, routes=[route("GET", "/lab/state")]),
        op("scan.found", "The surfaces a projector's scan found, with depth steps, stretch and shallow faces.",
           obj({"projector": PROJECTOR}), ANY, _scan_found, routes=[route("GET", "/lab/found/<projector>")]),
        op("scan.picture", "One of a scan's pictures (photo, map, footprint or steps), attached as an image.",
           obj({"projector": PROJECTOR, "which": text("photo, map, footprint or steps")}), ANY,
           _scan_picture, routes=[route("GET", "/lab/scan/<projector>/<which>.png")]),
        op("camera.drift", "How far the camera has moved since each scan (dx, dy, moved in camera px).",
           obj({}), ANY, _drift, routes=[route("GET", "/lab/camera/drift")]),
        op("camera.photo", "A settled photo of the room from the camera, attached as an image, with its framing.",
           obj({"settle_ms": integer_schema().describe("wait before the photo (default 300)").optional(),
                "frames": integer_schema().describe("frames in the median (default 3)").optional()}),
           ANY, _photo, routes=[route("GET", "/lab/camera.png")]),
        op("camera.crop", "A close look at one box of the camera's view (camera px), enlarged 3x, attached.",
           obj({"box": tuple_schema(*[number_schema()] * 4).describe("[x, y, w, h] in camera px"),
                "scale": number("enlargement, 1 to 8 (default 3)").optional(),
                "projector": text("crop that projector's scan photo instead of a fresh one").optional()}),
           ANY, _crop, routes=[route("GET", "/lab/camera.png"), route("GET", "/lab/scan/<projector>/photo.png")],
           examples=[{"input": {"box": [400, 220, 160, 120]}, "note": "the bowl, 3x"}]),
        op("projector.frame", "Exactly what a projector shows now, attached as an image.",
           obj({"projector": PROJECTOR}), ANY, _frame, routes=[route("GET", "/lab/projector/<projector>.png")]),
    ]
