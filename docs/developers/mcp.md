---
updated: 2026-12-15
related: [companion.md, ../reference/cli.md]
---
# MCP

Let an AI app use lumap's tools.

**MCP.** `lumap mcp-companion --remote 127.0.0.1:8080 --profile show` gives an MCP client the
companion tools (`--profile companion`, the default), plus the queries and every live-safe
command as `lumap_<command>` tools (`show`), or every command an MCP client may run
(`studio`). The tools and their inputs come from lumap's own command list, and each call
runs through the same checks as the editor; `lumap_preview` says what one would change first,
changing nothing. Over HTTP, `POST /api/companion/mcp?profile=show`.
