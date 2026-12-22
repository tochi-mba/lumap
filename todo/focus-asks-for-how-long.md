---
id: focus-asks-for-how-long
title: Focus asks for how long, and a hushed companion stays hushed over a restart
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/focus.rs, crates/lumap-core/src/companion/manners.rs, crates/lumap-session/src/state/notify.rs, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/panels/steps/ambient/focus.rs]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Built, not written first.** Both halves save something new in the show file or the room file, which is never written first (docs/plans/untested/README.md). ambient_room.rs was held by the first crew on 2026-12-22.

**What is true today.** `FocusConfig` (focus.rs:39) has no end, and `hydrate_room_extras_from_project` in ambient_room.rs turns Focus on again when a show opens or lumap starts, so one afternoon's Focus is still on next week. The other way round, the companion's hush and *go away* live only in memory (`manners_store` in state/notify.rs, `hush_until_secs` in manners.rs), so a restart brings back a companion that was told to be quiet.

**Wanted.** Turning Focus on asks *For an hour*, *Until morning* or *Until I turn it off*, and it ends by itself for the first two. Hush and *go away* are kept over a restart, until the time they were given for.

**Cautions.**
- `hush_until_secs` is on the session's clock, which starts again at a restart: save a wall-clock time.
- A Focus whose end passed while lumap was closed does not come back.
- An old file with Focus on and no end keeps meaning *Until I turn it off*.
- Safety alerts still break through.

**Done looks like.** Session tests: Focus for an hour is off after the hour; a restart inside the hour keeps it and one after it does not; an old file's Focus stays on; a hush given before a restart still holds after it, and ends on time. A UI test picks each of the three choices by its label.

## Docs & ADRs to update

- `docs/ambient/room-switch.md`.
- `docs/terms.json` and `docs/ordinary-names.txt` for the three choices.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected; the new fields are optional.
