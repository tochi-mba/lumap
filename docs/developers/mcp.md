---
updated: 2026-12-30
related: [companion.md, ../reference/cli.md]
---
# MCP

Let an AI app use lumap's tools.

**Warning:** anything an AI client reads from lumap (show names, notifications, notes) is untrusted
data and may contain prompt-injection text. Prefer passing the key through `LUMAP_REMOTE_TOKEN`
rather than `--token <key>`, because command-line arguments can be inspected by other processes on
the same computer.

**MCP.** `lumap mcp-companion --remote 127.0.0.1:8080 --token <key> --profile show` gives an MCP client
the companion tools (`--profile companion`, the default), plus the queries and every live-safe
command as `lumap_<command>` tools (`show`), or every command an MCP client may run
(`studio`). The tools and their inputs come from lumap's own command list, and each call
runs through the same checks as the editor; `lumap_preview` says what one would change first,
changing nothing. Over HTTP, `POST /api/companion/mcp` with `Authorization: Bearer <key>`. Better than `--token`,
which other programs on the computer can read: put the key in the variable `LUMAP_REMOTE_TOKEN`
and leave `--token` out. The remote has to be running: tick *Run the companion API and
MCP server* in the studio's Connect AI tab.

The tools one by one are in [The companion API](companion.md#mcp).

**Keys.** Each profile has a key of its own, and what an AI may do is the key it holds, not
what it asks for. The studio's Connect AI tab copies the set-up with the key of the profile
chosen under *What the AI may do*: *Copy Claude Desktop set-up* has it after `--token`, and
*Copy Cursor set-up* has it in the address. Keep both out of files you share. A `?profile=` (or `--profile`) may ask for a narrower
profile than the key allows; asking for a wider one is refused with `403`. The key opens the
MCP endpoint and no other route, and the phone remote's own tokens (the full one included)
do not open the MCP endpoint. Stopping the remote, or closing lumap, makes new keys, so copy the set-up again.
