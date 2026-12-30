---
id: clock-hour-moment-session-wiring
title: Wire clock hour-moment events into session rules, ambient schedule, and big moments
status: open
priority: 2
area: clock
files: [crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-session/src/state/room_time.rs, crates/lumap-session/src/state/big_moment.rs, crates/lumap-session/src/state/mod.rs, crates/lumap-core/src/ambient.rs]
depends: []
added: 2026-12-30
---

**What:** Connect top-of-the-hour (and configured chime/milestone) moments produced by `timepiece/mod.rs` to `room_time.rs` and `big_moment.rs` in `lumap-session` so clocks can trigger ambient chime accents, gentle wall transitions, or scheduled hour-moment cues cleanly without firing duplicates or firing during previews.
**Why the user would notice:** Clock faces look alive, yet crossing the top of the hour currently does not notify the session's `big_moment` coordinator or ambient schedule. Wiring hour moments gives users subtle, optional hourly flourishes (soft light sweep, chime accent, or hour change animation) synchronized across every projector and respecting `preview_hour` / `held_hour`.
**How:**
- Expose a pure hour-boundary edge detector in `timepiece/mod.rs` honoring `ShowHour` and `fixed_clock_secs` (deterministic under `LUMAP_CLOCK_TIME`).
- Poll the hour boundary once per session tick in `room_time.rs`, ignoring jumps caused by `preview_hour` or `held_hour` in `state/mod.rs`.
- Dispatch matched hour moments through `big_moment.rs` with per-hour de-duplication so restarting or pausing across `:00` never double-fires, and keep quiet/sleep hours muted according to `lumap-core/src/ambient.rs`.
**Done when:** Unit tests verify exact single firing on `:59 -> :00` transitions, suppression during `preview_hour` / `held_hour`, quiet-hour muting, and no duplicate fire across multiple ticks inside the same minute.
**Size:** small. **Value:** 3. **Sure:** 4.

## Docs & ADRs to update

- `docs/sources/` clock section -- note optional hour-moment triggers and quiet-hour respect.
- `docs/ambient/` schedule section -- explain how `preview_hour` avoids triggering real hour moments.
