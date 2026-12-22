---
id: night-the-clock-does-not-wake-a-sleeper
title: The end of the night does not light up a room that is asleep
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Light and people.** All of this changes how bright the room is at night: built, tested and read by a second agent before it lands, never written first (docs/plans/untested/README.md). `crates/lumap-core/src/night.rs` and `crates/lumap-session/src/state/ambient_night.rs` were held by the first crew on 2026-12-22: ask before editing them.

**What is true today.** In `tick_night_mode` (ambient_night.rs:421-423) `allow_sleep` needs `appearance.is_active() || in_bed_zone`. When the schedule ends (7:00 by default) that turns false, so a sleeping room with nobody placed in a bed zone wakes to full light over `WAKE_FADE_SECS`, 2 seconds.

**What a person meets.** They are asleep, and at 7:00 the wall comes on.

**The line.** Keep a room that is already asleep asleep: `(appearance.is_active() || in_bed_zone || already_asleep)`, with `rt.asleep` read first (it lives in the night store, so read it with `with_night` before the closure). The other wakings stay as they are: movement, a touch of the controls, a show, a non-bed zone, *Wake room*. This only ever makes the room darker than today.

**Not decided: what the morning does.** This to-do keeps a sleeping room dark until someone moves; night-a-restart-does-not-wake-the-room says *Asleep until 7:00* and eases the morning in over a minute. Both cannot hold, and they change the same lines. Nothing in owner-decisions-2026-12-22 settles it (D6 is about a crash or a lost projector, not the morning). The lead decides it once, for both, under the owner's word there ("anything that needs my decision that you can logically do for me, just make the decision"), and the owner can overturn it. The one who builds this does not decide it. The other change is already written and waits to land (blackout-held-through-a-computer-restart says so), so read what it does to the morning first: if it is decided that the morning eases in, this to-do is done by that one and goes.

What the decision has to weigh, all read in the code:
- With no camera only a touch, *Wake room* or a show wakes the room, so it stays dark into the day.
- A sleeping room is quiet at any hour (`quiet_state` in state/quiet.rs, docs/ambient/room-switch.md), so notices, flashes and sounds would be held into the day too.
- Sleep lies over Last Light as over everything else, and Last Light waits while the room is asleep (`asleep` in lumap-sources last_light_src.rs). A person who set *Wake me* or the dock's *Sunrise Wake* asked for light in the morning and would get none.

**Done looks like** (if it is decided that the room stays asleep). A session test puts the room to sleep on the schedule, ticks past the end hour with nobody moving, and finds it still asleep with the sleep fade at 1; then somebody moves and it wakes as today. A room that was awake at the end hour is as it is today.

**Do not flip the defaults.** `schedule_enabled: false` (night.rs:72) and `sleep_after_minutes: 0` (night.rs:77) must stay. A show file with no `[night_mode]` table loads `Default`, and default settings are left out when saving, so flipping them would make old shows start dimming and sleeping by themselves.

## Docs & ADRs to update

- `docs/ambient/day-parts.md`: what happens in the morning.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
