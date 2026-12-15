---
id: companion-knows-this-room
title: The companion stands on the real shelf, keeps off the light switch and off people, and can point
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/room.rs, crates/lumap-core/src/companion/places.rs, crates/lumap-core/src/companion/safe_map.rs, crates/lumap-session/src/state/ambient_ask.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-session/src/assistant_bus.rs]
depends: [ledges-that-lean]
added: 2026-12-15
---
Use the roads and hiding places of todo/creatures-one-mind-roads-and-cover.md: one answer to
'where can something stand in this room' for creatures and companion alike.

What is wrong: **It does not see people, though it looks as if it does.** Seen in code; the last
point suspected. "A person" is the first hand's pinch point or a bright moving spot
(`companion_runtime.rs:68-83`), and the camera works for it only when *Follow* is not Off, which
is the default and stays off in every privacy tier. The room's real presence reading
(`ambient_presence.rs:feed_presence`) is not used. Entering and leaving have no settling time
(:87-104) and share a list of 64 events with the owner's messages, so a flickering hand can push a
message out. *Follow user* moves the bubble **onto** the person. And when it does watch, the spot
finder is given no allowance for lumap's own light unless light-painting is on
(`live_camera.rs:210`, `session/room.rs:951`), so it may follow its own bubble or a moving look.
*Fix:* `companion-somebody-is-in-there` and this task.

The plan: It knows this room.

**What.** It stands on the real shelf, knows the light switch, keeps off people, and can point.
**Why the user would notice.** This is the thing no screen assistant can do.
**How.** (a) `room_surfaces` also lists pins by name, and "keep away from the light switch" adds a
dead zone around that pin, shown and undoable. (b) Resting places: for each scanned ledge, the
widest run where the picture is sharp and the space above is free; the feet go on the edge
(`pet.rs:path_along_ledge` has the geometry). It moves between places by hopping along real edges,
not by sliding across a picture frame. (c) Beside, never on: use the hands and, when asked for,
people's shadows (`vision/shadow`) to find where a body hides the wall, and keep a hand's width
away; face light goes down at once if someone stands in it. Retire *Toward user*. (d) The spot
finder gets lumap's own light as its floor for the companion too, as painting does. (e) Entering
and leaving settle over 1 s and 4 s, and have their own list so they never push out a message. (f)
It points: a thin line of light from its hand to the piece it means, for 2 s, so "which one?" is
answered by looking. (g) `companion_events` and `companion_zones` return events and zones.
**Files.** `core/companion/places.rs`, `safe_map.rs`, `perch.rs` (new),
`session/state/ambient_ask.rs`, `companion_runtime.rs`, `app/editor/live.rs`, `live_camera.rs`,
`assistant_bus.rs`.
**Needs.** A scan with ledges; otherwise it floats in the sharpest place as now.
**Risk and fallback.** A ledge found wrongly: the owner drags it off once and that place is struck
out.
**Done when.** Tests: a pin named "light switch" resolves and is avoided; the feet stay on the
ledge within 3 pixels on the test scan; its own bubble is never taken for a person. Visible: it
sits on the shelf. **Size** large. **Value** 5. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
