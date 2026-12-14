---
id: companion-ambient-voice-commands
title: Let the companion's AI change the ambient scene through the companion API (remove the clock, put a globe on surface 2 or a nickname), no camera needed
status: open
priority: 1
area: ambient
files: [crates/lumap-core/src/command/mod.rs, crates/lumap-core/src/command/meta.rs, crates/lumap-core/src/command/catalog.rs, crates/lumap-session/src/state/companion_mic.rs, crates/lumap-session/src/assistant_bus.rs, crates/lumap-session/src/state/ambient_studio.rs]
depends: []
added: 2026-12-14
---
The user wants the AI behind their companion to customise the ambient view on request: "I don't like the clock", "put a globe on the wall in front", "put the globe on surface 2", or a surface's nickname. It does NOT have to be voice: the request reaches the AI however the user talks to it (its own chat, a script, an MCP client), and the AI acts through the companion system (`lumap.companion.v1`: the HTTP API on the phone remote server, the MCP `companion` profile, the exported SDK, `/lab/act`). It must work with NO camera.

What the companion system does today (checked 2026-12-14):
- It is on the ambient screen already: `stage_state` suppresses the companion only for blackout, scan, beacon, arcade and a running show (`pause_during_show`), not for `WallOwner::Ambient`.
- An agent can read `GET /api/companion` (position, mood, the surface ids on its projector, safe spots, dead zones), `/api/companion/zones` (per-surface legibility, room features), `/api/companion/view.png` (a simulated picture of the wall that needs no camera, or the live camera when allowed) and `/api/companion/events`; and act with `move`, `say`, `card`, `mood`, `avatar`, `dead_zones`, `vision`, `surfaces`. MCP `companion` profile: `companion_state`, `companion_zones`, `companion_view`, `companion_events`, `companion_move`, `companion_say`, `companion_card`, `companion_mood`.
- It cannot see or change the ambient scene: the snapshot lists surface ids only (no names, positions or what is on them) and no ambient pieces; the only ambient route is `POST /api/ambient/style_pack`; the command bus has only show / hide / enable ambient. The Lab API can (`ambient_put`, `ambient_remove`, `ambient_clear` in `lab/ambient.rs`, content by `source`, `look` or `content: {kind: ...}`) but only under `lumap --lab`, and it takes exact ids.

Changes:
1. Ambient in the companion system. `GET /api/companion/ambient`: the pieces (id, surface, what it shows in plain words such as "clock", zone, visible, drawn now), the surfaces of the room (id, name, nicknames, number, where it sits on its projector, size), and what can be put up (widgets, looks, 3D illusions such as the globe, soundscapes). `POST /api/companion/ambient` with `put` (content + where), `remove` (by piece id, by what it shows, or by surface), `replace`, `move`, `show` / `hide`. The same as MCP tools in the `companion` profile, in the exported SDK (`companion_protocol.json`, the Python and Node clients, README), in `/lab/act`'s companion action, and in `docs/companion.md`. Each change is one undo step through the ambient studio's edit path, is kept in the room file, and is refused while a show has the room. A permission in the companion card (beside *allow camera view*) says whether the AI may change the ambient scene.
2. Command-bus commands for the same (with meta, catalogue example, dry run, show-mode policy), so the native Co-Pilot and the MCP `show` / `studio` profiles get them too.
3. Naming a place without a camera: an optional list of nicknames per surface (serde default, no schema bump; editable in the surface inspector), and a resolver that takes an id, a name, a nickname, "surface 2" (the number the API lists), or a simple position from where surfaces sit on the projector ("left", "top", "in front" = the largest, most central). With a scan it may also use the scan's named features. An unclear place is answered with the candidates, never guessed.
4. The globe (and the other 3D illusions) can be an ambient piece's content.
5. Optional, after the above: a "Tell the companion" box in the companion card (and transcripts from the mic helper, when one is set) are published as `user_message` events on `/api/companion/events`, so an outside AI can be told things from lumap itself; with no outside AI and Co-Pilot set up, the native Co-Pilot answers them. The companion says what it did in a bubble.

Done looks like: tests with no camera and no network: an agent calling the API (and the MCP tool) removes the clock by saying what it shows, in one undo step; puts a globe on "surface 2" and on a nicknamed surface; gets the candidates back for an unclear place; is refused while a show runs and when the permission is off; the ambient listing names every surface and piece; the SDK export carries the new calls; the companion is active while only the ambient scene is on the wall.
