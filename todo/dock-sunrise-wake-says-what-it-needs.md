---
id: dock-sunrise-wake-says-what-it-needs
title: Sunrise Wake on the bedside dock says when it can do nothing
status: open
priority: 3
area: remote
files: [crates/lumap-session/src/state/bedside_dock.rs, crates/lumap-control/src/web/dock.rs, crates/lumap-control/assets/remote-dock.js]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**What is true today.** `set_dock_sunrise_wake` (bedside_dock.rs:182) only writes Last Light's `wake_me`. Only the Last Light piece reads it, so with no Last Light piece in the room the phone shows a wake time that never lights anything.

**What a person meets.** They set 6:45 in bed and wake in the dark.

**Wanted.** With no Last Light piece the dock says so in plain words beside the time (for example *Needs the Last Light piece on a wall*), and does not look set. It adds no piece by itself. `last_light_on_the_wall()` (lumap-session last_light_room.rs:31) already tells; `DockSnapshot` (lumap-control web/dock.rs) needs the field that carries it. All of lumap-control was held by the first crew on 2026-12-22.

**Done looks like.** A session test reads the dock's snapshot with and without the piece; a page test (`node --test`) finds the words.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`.
- `CHANGELOG.md`.
