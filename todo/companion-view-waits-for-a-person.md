---
id: companion-view-waits-for-a-person
title: The companion's camera view leaves lumap only once a person has asked for it
status: open
priority: 2
area: ai
files: [crates/lumap-session/src/state/companion_view.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. maybe_publish_companion_view (companion_view.rs about 559-606) renders the live camera into /api/companion/view.png up to twice a second whenever the remote is on, the companion and its vision are on, the mode is LiveCamera, allow_camera_view is on and any client polled within 15 s; the MCP companion profile hands it on (lumap-control mcp.rs about 240). Nothing waits for a person to speak. Since 2026-12-21 a sent file cannot switch it on (this computer must agree), but an SDK or MCP client that polls gets the picture without anyone talking. Decided (D12, owned by friends-are-here-cannot-be-ended-by-a-program: a program is not a person): the picture waits for a person's spoken or typed ask; a client that only polls gets nothing.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `maybe_publish_companion_view` is in
`crates/lumap-session/src/state/companion_view.rs` (about line 566); the route
`/api/companion/view.png` is served from `crates/lumap-control/src/web/mod.rs` (about lines
176 and 549); `allow_camera_view` is set through the lab in
`crates/lumap-control/src/lab/actions.rs` and `crates/lumap-app/src/editor/lab/act.rs`; the
MCP side is `crates/lumap-control/src/mcp.rs`; the tick a person sees is on the companion's
vision section, `crates/lumap-app/src/editor/panels/steps/companion_vision.rs`.

Blocked on the owner's answer to one question: does the tick "the companion may see the
camera" mean (a) any connected companion program may fetch the picture whenever it likes,
or (b) a picture leaves only after a person spoke or typed to the companion, for a short
while? Recommended: (b), 30 s after each ask, because (a) is a camera feed for any program
that holds the link.

Done looks like (for b):
- A test polls `/api/companion/view.png` with a valid companion token and nobody having
  asked: no picture. After a typed ask through the real route: a picture for 30 s, then
  none.
- The MCP tool that hands the picture on behaves the same; one test through MCP.
- With the camera turned off, no picture in any case.
- A UI test reads the tick's words and the "last sent" line.

UI/UX:
- The tick's words say exactly what happens: "The companion may look through the camera
  when you ask it something. The picture goes to the program you connected (for example
  Claude)." Under it, while on: "Last sent: 21:40, after 'what is on the shelf?'" or "Not
  sent yet today".
- When a picture is sent, the camera pill shows it for a moment in words ("Sent one
  picture to the companion"). Never silently.
- For developers: the route answers with a clear refusal and the reason ("no one has asked
  in the last 30 s"), documented in `docs/developers/companion.md`, so a client does not
  poll for ever.
- If the owner chooses (a): change nothing in code, and change the tick's words so they
  say that a connected program can look at any time.
- Nothing on the wall. Same in a show.
- Docs: `docs/rig/camera.md`, `docs/developers/companion.md`, `docs/developers/mcp.md`;
  CHANGELOG under Security. A reviewer reads it.

Size: one change once the answer is in.

Left after the change written 2026-12-22 (docs/plans/untested/companion-view-waits-for-a-person.md
has what was written: the 30 s rule in the session, its tests, the words under the tick):
- The answer without a picture says why ("no one has asked in the last 30 s"), on the route
  (`companion_view_response`, crates/lumap-control/src/web/companion.rs) and in the MCP tool
  (`call_read_tool`, crates/lumap-control/src/mcp.rs).
- The server itself stops serving a camera picture at the end of the 30 s, not only when the
  next frame withdraws it.
- "Last sent" under the tick, and the camera pill saying when a picture was sent.
- The lab's own `/lab/companion/view.png` still draws the camera with nobody asking
  (crates/lumap-app/src/editor/lab/images/mod.rs, about line 704): decide whether the rule
  holds there.

## Docs & ADRs to update

- docs/rig/camera.md; docs/developers/companion.md; CHANGELOG.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D12 decided: the camera view leaves lumap only after a person asked by voice or by typing; a polling SDK or MCP client is a program and does not count.

Note (2026-12-22, crew4-companion-view-waits-for-a-person): Written 2026-12-22, not built or run: see docs/plans/untested/companion-view-waits-for-a-person.md
