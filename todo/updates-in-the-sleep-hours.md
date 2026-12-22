---
id: updates-in-the-sleep-hours
title: A room that is always on installs an update in its sleep hours, after asking once
status: open
priority: 3
area: updater
files: [crates/lumap-session/src/update/flow.rs, crates/lumap-app/src/editor/idle.rs]
depends: [night-when-do-you-sleep, night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**The updater: never written first** (docs/plans/untested/README.md). Built, tested and read by a second agent. flow.rs was held by the second crew on 2026-12-22.

**What is true today.** A room that idles does look for an update and fetch it: `editor/idle.rs` says so after 10 minutes of an untouched ambient scene. Only installing waits, on purpose, until show mode is off and every projector window is closed (update/flow.rs, about line 170: `INSTALL_WAITS_FOR_SHOW`, `INSTALL_WAITS_FOR_OUTPUTS`). A room that is always live never reaches that by itself, so somebody has to stop it to update.

**Wanted.** One question, asked once: may lumap update itself while you sleep? With a yes, a fetched and checked update installs in the sleep hours while the room is asleep, and the room comes back by itself.

**Cautions.**
- The rule that installing always asks (CLAUDE.md) changes: the one yes has to be a person's, can be taken back, and is off until given.
- Coming back after an install must not light the wall: it needs night-a-restart-does-not-wake-the-room first.
- Never during a show, a game, a party or a recording. The same checks of host and SHA-256 as today.
- *Keep the room running* starts lumap at sign-in; an installer that restarts the computer would leave the wall dark.

**Done looks like.** Tests of the pure decisions in flow.rs: no yes, no install; a yes installs only while asleep in the sleep hours; somebody moving stops it; a show or a recording stops it. A failed install leaves the old version running.

## Docs & ADRs to update

- `docs/ambient/after-a-restart.md`, and the updates page of the guide.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: yes, as the rule that installing always asks changes.
