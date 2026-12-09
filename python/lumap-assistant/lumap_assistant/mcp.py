"""The lumap MCP server: weftai-mcp's ``run_plan``, ``describe_operations`` and ``get_result``
over every lumap operation, plus ``get_pictures`` for the photos a plan took.

``claude mcp add lumap -- python -m lumap_assistant mcp`` connects it to Claude Code. It talks
to ``lumap --lab`` over HTTP, reading the lab's session file when the first plan runs, so the
server may start before lumap does.
"""

from __future__ import annotations

import asyncio
import base64
import io
from typing import Any

# At module level: the MCP server reads get_pictures' return annotation by name.
from mcp.types import CallToolResult, ImageContent, TextContent, ToolAnnotations

from lumap_assistant import __version__
from lumap_assistant.lab import Attachment, Lab

LONG_EDGE = 1568
"""Pictures are sent no larger than this on their long edge (what a model reads in full)."""


def shrink(png: bytes, long_edge: int = LONG_EDGE) -> bytes:
    from PIL import Image

    with Image.open(io.BytesIO(png)) as image:
        if max(image.size) <= long_edge:
            return png
        scale = long_edge / max(image.size)
        small = image.resize((round(image.width * scale), round(image.height * scale)),
                             Image.Resampling.LANCZOS)
        out = io.BytesIO()
        small.save(out, "PNG")
        return out.getvalue()


class LazyLab:
    """One ``Lab`` for the server's life, made when a plan first needs it."""

    def __init__(self, ask: bool, transport_factory: Any = None):
        self.ask = ask
        self.transport_factory = transport_factory
        self.lab: Lab | None = None

    def __call__(self) -> Lab:
        if self.lab is None:
            if self.transport_factory is None:
                from lumap_assistant.transport import Http

                transport = Http()
            else:
                transport = self.transport_factory()
            self.lab = Lab(transport, ask_before_changes=self.ask)
        return self.lab


def build(ask: bool = False, transport_factory: Any = None) -> Any:
    """The server, not yet connected. ``ask`` keeps weftai's approvals on changes; MCP has no
    way to answer them, so it is off by default and the client's own tool permission is the
    person's yes."""
    from weftai.mcp import create_mcp_server

    from lumap_assistant.ops import runtime

    lazy = LazyLab(ask, transport_factory)
    server = create_mcp_server(runtime(), {"name": "lumap", "version": __version__, "ctx": lazy})
    kept: list[Attachment] = []

    async def get_pictures() -> CallToolResult:
        if lazy.lab is not None:
            kept.extend(lazy.lab.take_attachments())
        if not kept:
            return CallToolResult(content=[TextContent(type="text", text="No pictures taken since the last call.")])
        content: list[Any] = []
        for picture in kept:
            small = await asyncio.to_thread(shrink, picture.png)
            content.append(TextContent(type="text", text=f"{picture.step}: {picture.name} "
                                       f"({picture.size[0]}x{picture.size[1]})"))
            content.append(ImageContent(type="image", data=base64.b64encode(small).decode("ascii"),
                                        mime_type="image/png"))
        kept.clear()
        return CallToolResult(content=content)

    server.server.add_tool(
        get_pictures,
        name="get_pictures",
        description="The pictures the plans took since the last call (camera.photo, camera.crop, "
        "projector.frame, scan.picture), as images.",
        annotations=ToolAnnotations(read_only_hint=True, destructive_hint=False,
                                    idempotent_hint=False, open_world_hint=False),
    )
    return server


def serve(ask: bool = False) -> int:
    asyncio.run(build(ask).connect_stdio())
    return 0
