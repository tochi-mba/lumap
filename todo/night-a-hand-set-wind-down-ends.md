---
id: night-a-hand-set-wind-down-ends
title: A wind-down switched on by hand ends in the morning
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/night.rs, crates/lumap-session/src/state/ambient_night.rs, crates/lumap-session/src/state/ambient_room.rs]
depends: [night-the-clock-does-not-wake-a-sleeper]
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Light and people.** All of this changes how bright the room is at night: built, tested and read by a second agent before it lands, never written first (docs/plans/untested/README.md). `crates/lumap-core/src/night.rs` and `crates/lumap-session/src/state/ambient_night.rs` were held by the first crew on 2026-12-22: ask before editing them.

**What is true today.** `if self.enabled { return 1.0; }` (night.rs:165): a wind-down switched on by hand has no end. The room file keeps it, so the room is still amber the next day and after a restart; a test at the end of ambient_room.rs (line 725) asserts that it is kept.

**Where the change goes.** In `tick_night_mode`, before ambient_night.rs:400: keep the last hour in `NightRuntime`, and when `enabled` is on and the hour steps forward past `end_hour`, set `project.night_mode.enabled = false`, set `remote_dirty` and call `keep_room_ambient()`, so a restart does not bring it back. ambient_room.rs was held by the first crew too on 2026-12-22.

**Cautions.**
- Do not go by the hour `tick_night_mode` is given: `tick_ambient` (state/ambient.rs:356, 436) passes the hour held for a look at another part of the day (`hold_hour`) before the clock's, so looking at noon would end the wind-down and save it. Go by `known_hour()`, which never holds one, and do nothing while it is `None`.
- Changing night.rs:165 alone cannot do it: `schedule_mix` is told the hour, not when the switch was turned on.
- Ending it makes the wall brighter. The ceiling would go from 55 % to 100 % (the default settings) in one frame, so it needs a fade over `ramp_minutes`, never a jump.
- Not through `edit_night_mode`: that adds an undo step and calls the tick again.
- Ignore a large step of the hour (a computer that slept, a changed clock).
- It waits for night-the-clock-does-not-wake-a-sleeper: without that, the end would wake a sleeping room here too.

**Open question.** A restart that spans the morning, or a computer asleep over it (the large step above), is missed unless the time it was switched on is saved. That is a new optional field in the show file and the room file: built, never written first. Decide whether to save it or to accept the miss.

**Done looks like.** Session tests: switched on at 22:00 it is still on at 3:00, and off after the end hour; the ceiling rises over the ramp with no step larger than the schedule's own; undo is untouched; the room file no longer holds it. The restart test at ambient_room.rs:725 still passes for a restart in the same evening. An hour held past the end hour changes nothing.

**UI/UX.** The hover on *Evening wind-down* says it ends in the morning, and at what hour.

**Do not flip the defaults.** `schedule_enabled: false` (night.rs:72) and `sleep_after_minutes: 0` (night.rs:77) must stay. A show file with no `[night_mode]` table loads `Default`, and default settings are left out when saving, so flipping them would make old shows start dimming and sleeping by themselves.

## Docs & ADRs to update

- `docs/ambient/day-parts.md` and `docs/ambient/room-switch.md`: when it ends.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: only if the switch-on time is saved.
