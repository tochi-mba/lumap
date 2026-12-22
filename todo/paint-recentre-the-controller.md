---
id: paint-recentre-the-controller
title: While painting with a controller, one press puts the aim back in the middle
status: open
priority: 3
area: rig
files: [crates/lumap-app/src/editor/live_gamepad.rs, crates/lumap-session/src/state/pad_pointer_state.rs, docs/rig/controllers.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22. Its first part is written (2026-12-22), not built or run: *Recentre* on the paint's controls, no line on the way to the middle, the hint, the guide.

**What was not so.** The controller already had its button: a stick pressed in (`L3` or `R3`) put the aim in the middle, while painting too, and nothing else built in uses either. With the trigger held it drew a line there, unless the jump was over a quarter of the picture's diagonal. There are four brushes (*Neon*, *Ink*, *Sparkle*, *Rainbow*), so *Soft brush* and *Crisp pen* were words only, and are gone from the guide.

**What is left.**

- The wall shows the pointer in the middle for a moment, and no words. It is drawn on the projector, so it is built, tested and reviewed first, never written first; decide whether it shows in a live show.
- *Controller* in *Draw with* stays greyed out in Design until a controller was read once on another page (Rig, Ambient, Interactive or Perform): `sync_gamepad` in `live_gamepad.rs` reads none in Design before the show has controller paint. Read from the code, not tried.
- A lamp or a show remote with no seat is numbered by its place in the list (`update_pad_pointers`), so it can share a number, and so a canvas, with a player. The one at rest then lifts the other's pen on every frame, and the line would come out as dots. Read from the code, not tried.

**Done looks like.** Each of the three with a test that fails without it, the first two through the app.

**UI/UX.** No words on the wall. The phone does not change. Signal and live are the only colours (D8).

## Docs & ADRs to update

- `docs/rig/controllers.md` and the card controller-gyro-radial-menu-and-grab, if the mark on the wall is built. The site's docs are still to be made again from the guide (`cargo xtask docs`).
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5).
- ADR: none expected.

Note (2026-12-22, worktree-agent-a3172c48ce25008b8): Written 2026-12-22, not built or run: see docs/plans/untested/paint-recentre-the-controller.md
