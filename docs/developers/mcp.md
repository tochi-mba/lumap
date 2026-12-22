---
updated: 2026-12-21
related: [companion.md, ../reference/cli.md]
---
# MCP

Let an AI app use lumap's tools.

**MCP.** `lumap mcp-companion --remote 127.0.0.1:8080 --profile show` gives an MCP client the
companion tools (`--profile companion`, the default), plus the queries and every live-safe
command as `lumap_<command>` tools (`show`), or every command an MCP client may run
(`studio`). The tools and their inputs come from lumap's own command list, and each call
runs through the same checks as the editor; `lumap_preview` says what one would change first,
changing nothing. Over HTTP, `POST /api/companion/mcp`.

**Keys.** Each profile has a key of its own, and what an AI may do is the key it holds, not
what it asks for. The studio's Connect AI tab copies the set-up with the key of the profile
chosen under *What the AI may do*. A `?profile=` (or `--profile`) may ask for a narrower
profile than the key allows; asking for a wider one is refused with `403`. The key opens the
MCP endpoint and no other route, and the phone remote's own tokens (the full one included)
do not open the MCP endpoint. Stopping the remote makes new keys, so copy the set-up again.

**Recording.** No key starts a recording: the camera films the people in the room, so only a person
starts one. Setting `/record/start`, `/record/toggle` or `/record/active` on comes back as an error
(`isError`) that says so, also while a recording runs. `/record/stop` always works.
