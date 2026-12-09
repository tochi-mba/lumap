"""What every operation module shares: schema shorthands, the approval rule, and the table of
which lab route each operation uses (written to ``ops.json`` for the Rust parity test)."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

from weftai import ApprovalCheck, Operation, OperationAnnotations, define_operation, value
from weftai.schema.spec import (
    any_schema,
    array_schema,
    boolean_schema,
    number_schema,
    object_schema,
    string_schema,
    tuple_schema,
)

from lumap_assistant.lab import Lab

ROUTES: dict[str, list[dict[str, str]]] = {}
"""Operation name -> the lab requests it makes: ``method``, ``path`` (a ``<name>`` part is a
projector or surface id) and, for ``/lab/act``, the action's ``do``."""

ANY = value(any_schema(), description="the lab's answer, as JSON")


def text(description: str) -> Any:
    return string_schema().describe(description)


def number(description: str) -> Any:
    return number_schema().describe(description)


def flag(description: str) -> Any:
    return boolean_schema().describe(description)


def point(description: str) -> Any:
    return tuple_schema(number_schema(), number_schema()).describe(description)


def points(description: str) -> Any:
    return array_schema(tuple_schema(number_schema(), number_schema())).min(2).describe(description)


def obj(shape: dict[str, Any]) -> Any:
    return object_schema(shape)


def ask(check: ApprovalCheck) -> bool:
    """A change waits for the person unless the host turned asking off."""
    ctx = check["ctx"]
    return bool(getattr(ctx, "ask_before_changes", True))


def route(method: str, path: str, do: str | None = None) -> dict[str, str]:
    found = {"method": method, "path": path}
    if do is not None:
        found["do"] = do
    return found


def act_route(do: str) -> dict[str, str]:
    return route("POST", "/lab/act", do)


def op(
    name: str,
    description: str,
    input_schema: Any,
    output: Any,
    run: Callable[..., Any],
    *,
    routes: list[dict[str, str]],
    effects: str = "read",
    approval: Any = None,
    annotations: OperationAnnotations | None = None,
    examples: list[dict[str, Any]] | None = None,
) -> Operation[Lab]:
    """``define_operation`` plus the route table. Every lumap operation is local to the
    machine (``openWorld`` false)."""
    spec: dict[str, Any] = {
        "name": name,
        "description": description,
        "input": input_schema,
        "output": output,
        "run": run,
        "effects": effects,
        "annotations": {"openWorld": False, **(annotations or {})},
    }
    if approval is not None:
        spec["approval"] = approval
    if examples:
        spec["examples"] = examples
    ROUTES[name] = routes
    return define_operation(spec)  # type: ignore[arg-type]


def get(run: Any, key: str, default: Any = None) -> Any:
    """An optional input, absent or null alike."""
    found = run.input.get(key) if hasattr(run.input, "get") else None
    return default if found is None else found


def drop_none(body: dict[str, Any]) -> dict[str, Any]:
    return {k: v for k, v in body.items() if v is not None}
