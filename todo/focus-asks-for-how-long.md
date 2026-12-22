---
id: focus-asks-for-how-long
title: Focus asks for how long, and ends by itself
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/focus.rs, crates/lumap-session/src/state/notify.rs, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/panels/steps/ambient/focus.rs]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Built, not written first.** It saves something new in the show file and the room file, which is never written first (docs/plans/untested/README.md). ambient_room.rs was held by the first crew on 2026-12-22.

**What is true today.** `FocusConfig` (focus.rs:39) has no end, and `hydrate_room_extras_from_project` in ambient_room.rs turns Focus on again when a show opens or lumap starts, so one afternoon's Focus is still on next week.

**Wanted.** Turning Focus on asks *For an hour*, *Until morning* or *Until I turn it off*, and it ends by itself for the first two. The companion's hush is a task of its own: companion-hush-kept-over-a-restart.

**Cautions.**
- Save the end as a wall-clock time with its date: the session's clock starts again at a restart. *Until morning* needs one hour that is said on screen; the end of the quiet hours (`quiet_hours().to`) is there already.
- A Focus whose end passed while lumap was closed does not come back.
- An old file with Focus on and no end keeps meaning *Until I turn it off*.
- Safety alerts still break through.

**Done looks like.** Session tests: Focus for an hour is off after the hour; a restart inside the hour keeps it and one after it does not; an old file's Focus stays on. A UI test picks each of the three choices by its label.

## Docs & ADRs to update

- `docs/ambient/room-switch.md`.
- `docs/terms.json` and `docs/ordinary-names.txt` for the three choices.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected; the new fields are optional.
