---
id: room-clock-never-stops
title: The room's clock never stops: after a start with Windows, a preview, a sleep or a clock change
status: open
priority: 1
area: ambient
files: [crates/lumap-sources/src/live_input/startup.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-session/src/startup_plan.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-session/src/state/game.rs, crates/lumap-session/src/state/rules_watch.rs, crates/lumap-app/src/main.rs, crates/lumap-sources/src/live_input/localtime.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs, crates/lumap-core/src/rules/watch.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list. The first fix is one line:
apply_restore_plan must not set ambient_hour. Ship that at once, then the rest.

What is wrong: **"Keep the room running" stops the room's clock for good. Seen in code.**
- What the user meets: they tick *Keep the room running (start with Windows)*. From then on the
  room stays in the part of the day the computer started in. No sunset, no evening scene, no
  "Friday 9 pm", no Sunlit loft night. The clock drawn on the wall still shows the right time, so
  nothing looks broken.
- Evidence: the start-up command carries `--start-up` (`sources/live_input/startup.rs:45`).
  `app/editor/mod.rs:302-306` then calls `apply_restore_plan`, which sets `editor.ambient_hour =
  Some(plan.ambient_hour)` (`session/startup_plan.rs:50`). That field is the *Preview an hour*
  test override. `tick_ambient` (`state/ambient.rs:245`) and `local_hour` (`state/game.rs:623`)
  both prefer it to the real clock, and the rules' clock, day parts and sun all read `local_hour`
  (`state/rules_watch.rs:75`). Nothing outside a test sets it back to `None`; only unticking
  *Preview an hour* does. A relaunch after a freeze is spared (`app/main.rs:249` drops the
  start-up flag then), so only a fresh start of the computer is hit.
- It is probably also the wrong hour: it is read in `LumapApp::new`, about a second before the
  helper has said the time zone, and until then the offset is zero, so UTC
  (`live_input/localtime.rs:84-112`). Timing, so suspected.
- The test that exists (`startup_plan.rs:94`) asserts the fault.
- Fix: delete the line and the field from the plan. Test: start up at 14:00 with a fake clock,
  move the clock to 21:00, the Evening piece is on the wall and the Sunset rule has fired.

What is wrong: ***Preview an hour* runs the real automations. Seen in code.**
- Dragging that slider from 12 to 21 moves `local_hour`, so the rules see a new minute, new parts
  of the day and a sunset, and fire for real: cues, blackout, the lamp (`state/rules_watch.rs:75`,
  `app/editor/panels/steps/ambient_sections.rs:142-163`). Left ticked, it is this task again.
- Fix: the preview hour is used only to draw, on the screen, and never by rules.

What is wrong: **Every start can fire a false sunset or sunrise. Seen in code.**
- The time zone is unknown for the first second or so and counts as zero. The watchers take that
  as their first reading if a frame runs before the answer comes, then the hour jumps by the whole
  offset and they report a change of part, and of sun if it crosses it (`localtime.rs:84-112`,
  `rules_watch.rs:75-103`). Someone five hours behind UTC who starts lumap at 14:00 gets
  "Sunrise". No effect where the offset is zero.
- Fix: the offset is "not known yet" until answered, and the watchers wait.

What is wrong: **Time rules are lost or run twice. Seen in code.**
- `ClockWatch::tick` (`core/rules/watch.rs:67`) reports only the minute it is now. A minute passed
  while asleep, stalled or skipped by the spring clock change never fires. The autumn hour fires
  twice. The offset is asked again once an hour (`localtime.rs:17`), so on the night of a change
  lumap can be an hour wrong for up to an hour. After a sleep only the part of the day it wakes in
  is reported. A rule is an instant, so lumap started after sunset never gets its sunset scene.

The plan: One room clock.

**What:** One part of lumap knows the time for the scene, the rules, the lamp and the sun, and
cannot be stopped by a preview or a restart.
**Why the user would notice:** Evening comes every evening, after a restart, a sleep or a clock
change.
**How:** A pure `RoomClock` in core. In: UTC seconds, the offset (or "not known yet") and the next
offset change. Out: the local day and minute, and the list of local minutes passed since the last
tick. While the offset is unknown it gives nothing and everyone waits. A minute skipped in spring
is given once, right after the jump; a repeated one in autumn is given the first time only (keep
the last day and minute each rule ran). A gap of up to 24 h is listed, and
`automations-that-end-and-catch-up` decides what to do with it. The Windows helper prints the
offset and the next change together, so it need be asked only once a day and after a wake. Preview
becomes `preview_hour`, read only when drawing the editor's picture. Delete `ambient_hour` from
`RestorePlan`.
**Files:** new `core/room_clock.rs`; `core/rules/watch.rs`; `session/startup_plan.rs`;
`session/state/{ambient,game,rules_watch}.rs`; `sources/live_input/localtime.rs`;
`ambient_sections.rs`.
**Needs:** Nothing.
**Risk and fallback:** If the helper never answers, say "lumap does not know the local time" and
use the last offset kept on disk.
**Done when:** Tests with a fake clock: a start at 14:00 reaches Evening; both clock changes fire
a 02:30 rule once; a five hour offset arriving late fires nothing; scrubbing the preview fires
nothing. Visible: the panel shows the right part of the day after a restart.
**Size:** medium. **Value:** 5. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
