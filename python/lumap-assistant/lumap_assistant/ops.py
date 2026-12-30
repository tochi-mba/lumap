"""Typed lumap-assistant operations catalog (`OPS`), schema export, and dispatch."""

from __future__ import annotations

import base64
from dataclasses import dataclass
from typing import Any

from . import __version__
from .fit import fit_polygon, fit_quad, reprojection_error, sample_correspondence


@dataclass(frozen=True)
class OpSpec:
    name: str
    description: str
    method: str | None
    path: str | None
    input_schema: dict[str, Any]
    local: bool = False


OPS: dict[str, OpSpec] = {
    "state": OpSpec(
        name="state",
        description="Read full lumap /lab/state JSON (outputs, surfaces, content, cues, ambient, companion).",
        method="GET",
        path="/lab/state",
        input_schema={"type": "object", "properties": {}},
    ),
    "act": OpSpec(
        name="act",
        description="Execute one or more /lab/act actions inside lumap.",
        method="POST",
        path="/lab/act",
        input_schema={
            "type": "object",
            "properties": {"actions": {"type": "array", "items": {"type": "object"}}},
            "required": ["actions"],
        },
    ),
    "camera_snap": OpSpec(
        name="camera_snap",
        description="Capture a settled camera PNG frame from the room camera (returned as base64).",
        method="GET",
        path="/lab/camera.png",
        input_schema={
            "type": "object",
            "properties": {
                "settle_ms": {"type": "integer", "minimum": 0},
                "frames": {"type": "integer", "minimum": 1},
            },
        },
    ),
    "camera_json": OpSpec(
        name="camera_json",
        description="Read camera availability, resolution, lag, and framing metadata.",
        method="GET",
        path="/lab/camera.json",
        input_schema={"type": "object", "properties": {}},
    ),
    "scan": OpSpec(
        name="scan",
        description="Start a structured-light room scan across ready projectors.",
        method="POST",
        path="/lab/scan",
        input_schema={
            "type": "object",
            "properties": {
                "careful": {"type": "boolean"},
                "closeups": {"type": "boolean"},
            },
        },
    ),
    "preview": OpSpec(
        name="preview",
        description="Display a temporary PNG on a projector for N seconds (queued FIFO).",
        method="POST",
        path="/lab/preview",
        input_schema={
            "type": "object",
            "properties": {
                "projector": {"type": "string"},
                "png": {"type": "string"},
                "seconds": {"type": "number", "minimum": 0.1},
            },
            "required": ["png"],
        },
    ),
    "ambient_lint": OpSpec(
        name="ambient_lint",
        description="Inspect a rendered ambient frame (or surface) for readability/glare defects.",
        method="POST",
        path="/lab/ambient/lint",
        input_schema={
            "type": "object",
            "properties": {"png": {"type": "string"}, "surface": {"type": "string"}},
        },
    ),
    "glare_check": OpSpec(
        name="glare_check",
        description="Measure projector glare/hotspot brightness on camera surfaces.",
        method="POST",
        path="/lab/glare_check",
        input_schema={
            "type": "object",
            "properties": {"projector": {"type": "string"}},
        },
    ),
    "vision_to_projector": OpSpec(
        name="vision_to_projector",
        description="Project camera pixel coordinates [u, v] into projector pixel space.",
        method="POST",
        path="/lab/vision/to_projector",
        input_schema={
            "type": "object",
            "properties": {
                "projector": {"type": "string"},
                "points": {"type": "array", "items": {"type": "array"}},
            },
            "required": ["points"],
        },
    ),
    "vision_snap": OpSpec(
        name="vision_snap",
        description="Snap a camera-space contour outline onto real scanned room edges.",
        method="POST",
        path="/lab/vision/snap",
        input_schema={
            "type": "object",
            "properties": {
                "projector": {"type": "string"},
                "points": {"type": "array", "items": {"type": "array"}},
            },
            "required": ["points"],
        },
    ),
    "fit_polygon": OpSpec(
        name="fit_polygon",
        description="Local pure-Python contour simplification (RDP + CCW) and quad fit.",
        method=None,
        path=None,
        local=True,
        input_schema={
            "type": "object",
            "properties": {
                "points": {"type": "array", "items": {"type": "array"}},
                "epsilon": {"type": "number", "minimum": 0.0},
                "quad": {"type": "boolean"},
                "grid": {"type": "array"},
                "cam_xy": {"type": "array"},
                "target": {"type": "array"},
            },
            "required": ["points"],
        },
    ),
}


def describe_json() -> dict[str, Any]:
    """Return the machine-readable schema catalog committed in `ops.json`."""
    return {
        "package": "lumap-assistant",
        "version": __version__,
        "protocol": "lumap.ops.v1",
        "operations": [
            {
                "name": op.name,
                "description": op.description,
                "transport": "local" if op.local else f"{op.method} {op.path}",
                "input_schema": op.input_schema,
            }
            for op in OPS.values()
        ],
    }


def dispatch(name: str, args: dict[str, Any] | None, transport: Any) -> Any:
    """Invoke operation `name` locally (`fit_polygon`) or over `transport`."""
    if name not in OPS:
        raise ValueError(f"Unknown lumap-assistant op {name!r}")
    spec = OPS[name]
    params = dict(args or {})

    if spec.local:
        pts = params["points"]
        if params.get("quad"):
            fitted = fit_quad(pts)
        else:
            fitted = fit_polygon(pts, epsilon=float(params.get("epsilon", 0.01)))
        result: dict[str, Any] = {"points": fitted}
        if "grid" in params and "cam_xy" in params:
            result["projector_xy"] = sample_correspondence(params["grid"], params["cam_xy"])
        if "target" in params and len(params["target"]) == len(pts):
            result["rms_error"] = reprojection_error(pts, params["target"])
        return result

    if spec.method is None or spec.path is None:
        raise ValueError(f"Operation {name!r} is missing HTTP method or path")
    if name == "act":
        payload: Any = params["actions"]
        out = transport.request(spec.method, spec.path, payload)
    elif name == "camera_snap":
        qs = []
        if "settle_ms" in params:
            qs.append(f"settle_ms={int(params['settle_ms'])}")
        if "frames" in params:
            qs.append(f"frames={int(params['frames'])}")
        query = ("?" + "&".join(qs)) if qs else ""
        out = transport.request(spec.method, spec.path + query)
    elif spec.method == "GET":
        out = transport.request(spec.method, spec.path)
    else:
        out = transport.request(spec.method, spec.path, params)

    if isinstance(out, bytes):
        return {"png_base64": base64.b64encode(out).decode("ascii"), "bytes": len(out)}
    return out
