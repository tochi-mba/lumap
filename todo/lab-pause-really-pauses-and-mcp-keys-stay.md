---
id: lab-pause-really-pauses-and-mcp-keys-stay
title: Lab and MCP: End and Revoke for each connected assistant, and a paused companion route says so
status: open
priority: 1
area: lab
files: [crates/lumap-session/src/state/outside.rs, crates/lumap-app/src/editor/lab/pause.rs, crates/lumap-app/src/editor/panels/lab_pill.rs, crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/mcp_route.rs]
depends: []
added: 2026-12-22
---
Done already (2026-12-22): *Pause other programs* on the pill stops a lab list before its next
step, answers 423 with where it stopped, and ends the lab's scans, checks, previews and
recordings; an outside AI over MCP or the companion API is refused while paused; the pill shows
an outside AI at work and is on the lock bar of a live show; only a person can press Resume. The
switch is `Editor::outside_paused` (state/outside.rs), the lab's half is editor/lab/pause.rs.

What is left. The first three need crates/lumap-control/src/web/, which another crew held.

1. Revoke. An MCP key can only be cut off by stopping the phone remote, which cuts off every
   phone too. Give each profile's key (web/auth.rs, `mcp_tokens`) a revoke that makes it refused
   at once and makes a new one for the next copied set-up. Where keys live, and the key in argv
   and in a URL, are secrets-leave-the-show-file-and-the-rules-panel: not here.
2. The list on the pill: which assistants are connected (the lab's client, and each MCP key used
   lately), what each may do in words, and *Revoke* beside each. The app cannot tell today which
   key a request used, nor that a program which only looks is connected: the pill appears at its
   first change. The server has to report both.
3. The HTTP companion routes answer 200 for a request the pause then drops, and so do the
   companion MCP tools while Companion Mode is off, because the pause is published inside the
   companion's own state (`paused_at_editor`). Give `RemoteState` a field of its own and answer
   423 (HTTP) or an error (MCP) from it.
4. *End* on the pill: closes the lab (its waiting requests answered) and revokes the MCP keys, so
   nothing can go on until the person starts it again. Needs 1.
5. lumap's own buttons that go through the lab (*Show me how it looks*, the glare check, *Look
   closer*, a proof sheet's fix; editor/live_gamepad.rs) are held and stopped by the pause too,
   as they were before. They are the person's, so they should go on; the mark that says so must
   be one no HTTP client can send.

UI/UX: one pill, this one (one-door-for-assistants uses it). Done: a revoked key is refused over
the real socket while the other keys and the phones go on; the list names a program that only
looks; End closes the lab's port; a person's proof sheet runs while other programs are paused.

## Docs & ADRs to update

- User documentation pages: `docs/developers/mcp.md`, `docs/developers/lab.md`,
  `docs/developers/companion.md` (its *Paused* paragraph says the HTTP routes answer 200),
  `docs/interactive/co-pilot.md`; then `cargo xtask docs`.
- UI copy, glossary & validation: `docs/terms.json` if a new word appears.
- Architecture Decision Record: none expected.
- `CHANGELOG.md`: a line for Revoke and End.
