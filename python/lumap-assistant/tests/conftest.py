"""A fake lab built from a recorded ``/lab/state`` (the demo show with a scan of ``left``) and
pictures made here, answering every route the operations use the way ``docs/lab.md`` says."""

from __future__ import annotations

import asyncio
import copy
import io
import json
import threading
import time
from pathlib import Path
from typing import Any

import pytest
from PIL import Image

from lumap_assistant.lab import Lab
from lumap_assistant.transport import scrub

FIXTURES = Path(__file__).parent / "fixtures"


def png(size: tuple[int, int] = (64, 36), colour: tuple[int, int, int] = (40, 40, 40)) -> bytes:
    out = io.BytesIO()
    Image.new("RGB", size, colour).save(out, "PNG")
    return out.getvalue()


WALL_ROUTES = ("/lab/scan", "/lab/realign", "/lab/closeup", "/lab/outline_check", "/lab/projector_check")


class FakeLab:
    """A transport that answers like ``lumap --lab`` and remembers every request."""

    def __init__(self, wall_seconds: float = 0.0):
        self.state = json.loads((FIXTURES / "state.json").read_text(encoding="utf-8"))
        self.requests: list[tuple[str, str, Any]] = []
        self.actions: list[dict[str, Any]] = []
        self.wall_seconds = wall_seconds
        self.on_wall = 0
        self.most_on_wall = 0
        self.refuse: dict[str, str] = {}
        self._lock = threading.Lock()

    # --- the transport ---
    def request(self, method: str, path: str, body: Any = None) -> tuple[int, Any]:
        self.requests.append((method, path, copy.deepcopy(body)))
        if method == "POST" and path.split("?")[0] in WALL_ROUTES:
            return self._on_wall(method, path, body)
        status, answer = self._answer(method, path, body)
        return status, answer if isinstance(answer, bytes) else scrub(answer)

    def _on_wall(self, method: str, path: str, body: Any) -> tuple[int, Any]:
        with self._lock:
            self.on_wall += 1
            self.most_on_wall = max(self.most_on_wall, self.on_wall)
        try:
            time.sleep(self.wall_seconds)
            return self._answer(method, path, body)
        finally:
            with self._lock:
                self.on_wall -= 1

    def paths(self) -> list[str]:
        return [p for _, p, _ in self.requests]

    def _projector(self, pid: str) -> dict[str, Any] | None:
        return next((p for p in self.state["projectors"] if p["id"] == pid), None)

    def _answer(self, method: str, path: str, body: Any) -> tuple[int, Any]:
        bare = path.split("?")[0]
        parts = bare.strip("/").split("/")
        if bare in self.refuse:
            return 409, {"error": self.refuse[bare]}
        if method == "GET":
            if bare == "/lab/state":
                return 200, copy.deepcopy(self.state)
            if bare == "/lab/camera.png":
                return 200, png((128, 72), (90, 90, 90))
            if bare == "/lab/camera/drift":
                return 200, {"left": {"dx": 1.5, "dy": -0.5, "moved": 1.6, "score": 0.9, "sure": True}}
            if parts[:2] == ["lab", "projector"] and parts[2].endswith(".png"):
                pid = parts[2][:-4]
                return (200, png((96, 54))) if self._projector(pid) else (404, {"error": f"no projector {pid}"})
            if parts[:2] == ["lab", "scan"] and len(parts) == 4:
                pid = parts[2]
                p = self._projector(pid)
                if p is None or not p.get("scan"):
                    return 404, {"error": f"{pid} has no scan."}
                return 200, png((128, 72), (120, 110, 100))
            if parts[:2] == ["lab", "found"]:
                return 200, {"projector": parts[2], "surfaces": [
                    {"name": "Flat face", "depth_step": 0.4, "stretch": 1.1, "shallow": False}]}
            return 404, {"error": f"no lab endpoint {bare}"}
        if bare == "/lab/act":
            return 200, {"results": [self._act(a) for a in body]}
        if bare == "/lab/scan":
            return 200, {"ok": True, "scanned": [body.get("projector", "left")], "warnings": []}
        if bare == "/lab/realign":
            return 200, {"ok": True, "left": {"dx": 1.5, "dy": -0.5}}
        if bare == "/lab/closeup":
            return 200, {"ok": True, "read": 18234, "band_px": 4}
        if bare == "/lab/projector_check":
            return 200, {"moved": False, "overlap": 0.97, "dx": 0.3, "dy": 0.1, "say": "It has not moved."}
        if bare == "/lab/outline_check":
            return 200, self._outline(body)
        if bare == "/lab/vision/to_projector":
            pts = body["points"]
            return 200, {"points": [[x / 128, y / 72] for x, y in pts], "pixels": [[x * 15, y * 15] for x, y in pts]}
        if bare == "/lab/vision/snap":
            pts = body["points"]
            return 200, {"points": [[x + 1, y] for x, y in pts], "rms": 1.0, "moved": 1.0, "found": 0.95}
        return 404, {"error": f"no lab endpoint {bare}"}

    @staticmethod
    def _check_one(pts: list[list[float]]) -> dict[str, Any]:
        # The object's real edge is 2 projector px right of where the outline was drawn.
        return {"ok": True, "median": 1.4, "worst": 2.1, "seen": 0.96, "over_exposed": 0.0, "on_frame": 0.0,
                "corrected": [[x + 2.0, y] for x, y in pts]}

    def _outline(self, body: dict[str, Any]) -> dict[str, Any]:
        if "outlines" in body:
            return {"outlines": [self._check_one(o) for o in body["outlines"]], "sets": 1}
        return self._check_one(body["points"])

    def _act(self, action: dict[str, Any]) -> dict[str, Any]:
        self.actions.append(action)
        do = action.get("do")
        surfaces = {s["id"]: s for s in self.state["surfaces"]}
        if "surface" in action and action["surface"] not in surfaces:
            return {"do": do, "ok": False, "error": f"no surface {action['surface']}"}
        if do == "set_corners":
            surfaces[action["surface"]]["points"] = action["corners"]
            return {"do": do, "ok": True}
        if do == "outline_surface":
            return {"do": do, "ok": True, "result": {"surface": action.get("name", "outline-1"), "guarded": [0]}}
        if do == "balance_levels":
            return {"do": do, "ok": True, "result": {"wall-left": {"brightness": 140, "level": 0.6}}}
        if do == "apply_look" and action["look"] != "ocean":
            return {"do": do, "ok": False, "error": f"no look {action['look']}"}
        return {"do": do, "ok": True}


@pytest.fixture
def fake() -> FakeLab:
    return FakeLab()


@pytest.fixture
def lab(fake: FakeLab) -> Lab:
    return Lab(fake, ask_before_changes=False)


def run_steps(lab: Lab, steps: list[dict[str, Any]], **extra: Any) -> Any:
    """Runs a plan with every lumap operation and returns weftai's result."""
    from weftai.testing import create_test_runtime

    from lumap_assistant.ops import LIMITS, registry

    test = create_test_runtime(registry(), lab, {"limits": LIMITS})
    return asyncio.run(test.run_steps(steps, extra or None)), test
