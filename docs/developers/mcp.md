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
do not open the MCP endpoint. The keys stay the same when the remote or lumap restarts: they are
kept in this computer's own settings (`this-computer.toml`, readable by your user only), never in
a show. The copied set-up still holds the key itself, so treat that file as a secret too.

**Revoke a key.** *Revoke key* beside a profile in the Connect AI tab, or on the Lab pill once an
AI app has used it, makes a new key: the old one answers `401` from then on, and what it sent that
had not run is dropped. The other profiles' keys go on. Copy the set-up again for an AI you still
want to let in.

**Pause.** *Pause the lab* on the Lab pill pauses AI apps over MCP too. The pill is in the top bar,
and in a running show, once an AI app has called. While paused, a tool that changes anything
answers `isError` with "Paused at the editor", also one that was waiting; reading and
`lumap_preview` still work (`companion_view` gives the last picture there was), and nothing that was refused runs on *Resume*. A program that uses the
phone remote's own token on the HTTP companion API counts as a phone and is not paused. To stop
phones and their links, press *Stop remote* on the *Phone remote* card (Perform, Control), or
*Remove* beside a phone there. A pause outlives a restart: lumap starts paused until a person
presses *Resume*.
