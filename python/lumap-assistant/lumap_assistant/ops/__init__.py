"""lumap's lab as weftai operations, named ``collection.verb``."""

from __future__ import annotations

from typing import Any

from weftai import Registry, RuntimeLimits, create_registry, create_runtime

from lumap_assistant.ops import edit, read, vision, wall
from lumap_assistant.ops.common import ROUTES

# A scan takes minutes and a slow close-up several; a plan may hold a few of them.
LIMITS: RuntimeLimits = {
    "maxSteps": 40,
    "stepTimeoutMs": 20 * 60 * 1000,
    "planTimeoutMs": 90 * 60 * 1000,
    "maxParallel": 4,
}


def operations() -> list[Any]:
    return [*read.operations(), *wall.operations(), *edit.operations(), *vision.operations()]


def registry() -> Registry[Any]:
    return create_registry({"operations": operations()})


def runtime(reg: Registry[Any] | None = None, **options: Any) -> Any:
    """A runtime over every lumap operation with limits fit for the wall."""
    return create_runtime({"registry": reg or registry(), "limits": LIMITS, **options})


def describe() -> dict[str, Any]:
    """Every operation as data: what ``ops.json`` holds and the Rust parity test reads."""
    out = []
    for operation in operations():
        approval = operation.approval
        out.append({
            "name": operation.name,
            "description": operation.description,
            "effects": operation.effects,
            "approval": approval if approval in (None, "always", "never") else "ask",
            "annotations": dict(operation.annotations),
            "routes": ROUTES.get(operation.name, []),  # [] for the standard operations: no lab request
        })
    return {"package": "lumap-assistant", "operations": sorted(out, key=lambda o: o["name"])}


__all__ = ["LIMITS", "describe", "operations", "registry", "runtime"]
