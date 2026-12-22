---
id: night-the-clock-does-not-wake-a-sleeper
title: The end of the night does not light up a room that is asleep
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs]
depends: []
added: 2026-12-22
---
Split out of night-defaults-dim-and-wind-down-ends on 2026-12-22; checked against the code at 8f95c5cd by reading, nothing was run.

**Light and people.** All of this changes how bright the room is at night: built, tested and read by a second agent before it lands, never written first (docs/plans/untested/README.md). `crates/lumap-core/src/night.rs` and `crates/lumap-session/src/state/ambient_night.rs` were held by the first crew on 2026-12-22: ask before editing them.

**What is true today.** In `tick_night_mode` (ambient_night.rs:421-423) `allow_sleep` needs `appearance.is_active() || in_bed_zone`. When the schedule ends (7:00 by default) that turns false, so a sleeping room with nobody placed in a bed zone wakes to full light over `WAKE_FADE_SECS`, 2 seconds.

**What a person meets.** They are asleep, and at 7:00 the wall comes on.

**The line.** Keep a room that is already asleep asleep: `(appearance.is_active() || in_bed_zone || already_asleep)`, with `rt.asleep` read first (it lives in the night store, so read it with `with_night` before the closure). The other wakings stay as they are: movement, a touch of the controls, a show, a non-bed zone, *Wake room*. This only ever makes the room darker than today.

**Open question.** The room then stays dark into the day until someone moves or touches a control, and with no camera only a touch or *Wake room* wakes it. night-a-restart-does-not-wake-the-room wants instead that the morning eases in over a minute, and that movement in the night does not wake the wall. The two touch the same lines: settle the morning once, for both, before building either.

**Done looks like.** A session test puts the room to sleep on the schedule, ticks past the end hour with nobody moving, and finds it still asleep with the sleep fade at 1; then somebody moves and it wakes as today. A room that was awake at the end hour is as it is today.

**Do not flip the defaults.** `schedule_enabled: false` (night.rs:72) and `sleep_after_minutes: 0` (night.rs:77) must stay. A show file with no `[night_mode]` table loads `Default`, and default settings are left out when saving, so flipping them would make old shows start dimming and sleeping by themselves.

## Docs & ADRs to update

- `docs/ambient/day-parts.md`: what happens in the morning.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
