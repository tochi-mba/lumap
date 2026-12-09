"""The context every operation runs with: a transport to the lab, the pictures the operations
took, and the one lock that keeps two things off the wall at once."""

from __future__ import annotations

import asyncio
import io
from dataclasses import dataclass, field
from typing import Any

from lumap_assistant.transport import Transport


class LabError(RuntimeError):
    """The lab refused a request or an action answered ``ok: false``; the text is the lab's own
    reason, which is what the model needs to put it right."""


@dataclass
class Attachment:
    """A picture an operation took, kept beside its text result for the agent loop to send as an
    image block (weftai results are text)."""

    step: str
    name: str
    png: bytes
    size: tuple[int, int]


@dataclass
class Lab:
    """What the operations need: how to reach the lab, and what they leave behind."""

    transport: Transport
    ask_before_changes: bool = True
    """Whether edits and wall writes wait for the person (weftai approvals). The MCP server and
    ``run`` can turn it off; the app's "Ask before each change" sets it."""
    attachments: list[Attachment] = field(default_factory=list)
    _wall: asyncio.Lock | None = None
    _wall_loop: asyncio.AbstractEventLoop | None = None

    @property
    def wall(self) -> asyncio.Lock:
        """Held by every operation that lights the wall: the lab refuses a second one anyway
        (409), and a plan that runs two side by side would only lose one of them."""
        loop = asyncio.get_running_loop()
        if self._wall is None or self._wall_loop is not loop:
            self._wall, self._wall_loop = asyncio.Lock(), loop
        return self._wall

    async def call(self, method: str, path: str, body: Any = None) -> Any:
        """One lab request off the event loop; a refusal raises ``LabError`` with its reason."""
        status, answer = await asyncio.to_thread(self.transport.request, method, path, body)
        if status >= 400:
            reason = answer.get("error") if isinstance(answer, dict) else answer
            raise LabError(f"{method} {path} answered {status}: {reason}")
        return answer

    async def get(self, path: str) -> Any:
        return await self.call("GET", path)

    async def post(self, path: str, body: Any = None) -> Any:
        return await self.call("POST", path, body if body is not None else {})

    async def act(self, action: dict[str, Any]) -> Any:
        """One editor action; its ``result`` (or ``{}``) when it answered ok."""
        answer = await self.post("/lab/act", [action])
        results = answer.get("results", []) if isinstance(answer, dict) else []
        if not results:
            raise LabError(f"{action['do']}: the lab gave no result")
        done = results[0]
        if not done.get("ok"):
            raise LabError(f"{action['do']}: {done.get('error', 'refused')}")
        return done.get("result") or {}

    async def state(self) -> dict[str, Any]:
        return await self.get("/lab/state")

    async def picture(self, path: str) -> bytes:
        answer = await self.get(path)
        if not isinstance(answer, bytes | bytearray):
            raise LabError(f"GET {path} answered JSON where a picture was expected: {answer}")
        return bytes(answer)

    def attach(self, step: str, name: str, png: bytes) -> Attachment:
        """Keeps a picture for the agent loop and says what was kept."""
        from PIL import Image

        with Image.open(io.BytesIO(png)) as image:
            size = image.size
        found = Attachment(step, name, png, size)
        self.attachments.append(found)
        return found

    def take_attachments(self) -> list[Attachment]:
        """The pictures taken since the last call, handed over once."""
        taken, self.attachments = self.attachments, []
        return taken


def projector_size(state: dict[str, Any], projector: str) -> tuple[int, int]:
    for p in state.get("projectors", []):
        if p.get("id") == projector:
            w, h = p.get("size", [1920, 1080])
            return int(w), int(h)
    known = ", ".join(p.get("id", "?") for p in state.get("projectors", [])) or "none"
    raise LabError(f"no projector {projector!r}; the show has {known}")


def find_surface(state: dict[str, Any], surface: str) -> dict[str, Any]:
    for s in state.get("surfaces", []):
        if s.get("id") == surface:
            return s
    known = ", ".join(s.get("id", "?") for s in state.get("surfaces", [])) or "none"
    raise LabError(f"no surface {surface!r}; the show has {known}")
