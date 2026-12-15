---
id: automations-that-end-and-catch-up
title: Automations that undo what they did, and are right after a sleep or a restart
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/rules/presets.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-core/src/rules/mod.rs, crates/lumap-core/src/rules/watch.rs, crates/lumap-core/src/rules/trace.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/rules_watch.rs, crates/lumap-app/src/editor/panels/steps/rules_lanes.rs]
depends: [room-clock-never-stops]
added: 2026-12-15
---
First the small fix: the welcome recipe lifts a blackout that a rule set. Today lumap's own two
recipes together leave a black wall for someone who comes home.

What is wrong: **The "nobody home" recipe turns the wall off and nothing turns it on again. Seen
in code.**
- What the user meets: they add *Nobody home 1h -> Blackout* and *Someone comes in -> Welcome*,
  both supplied by lumap. They come home to a black wall.
- Evidence: the first sets blackout (`core/rules/presets.rs:102`). The second only asks for
  ambient and a pet's greeting (:120), and showing ambient never clears a blackout
  (`state/command_bus.rs:359`, `state/stage.rs:198-236`). No supplied recipe clears one. Nothing
  says which rule did it.
- Fix now: make the welcome recipe clear the blackout, and only if a rule set it. Better: this
  task.

The plan: Automations that end, and catch up.

**What:** An automation can be a *while* as well as a *when*, so what it did is undone, and it is
right after a sleep or a restart.
**Why the user would notice:** Home again: the wall wakes. Started after sunset: the evening scene
is up.
**How:** Add `until` to a rule: *while it lasts*, *for N minutes*, *until* another event, or
*never*. The states already exist: sun down, part of the day, room empty, music playing, battery
low, ambient on. When a *while* starts, keep the old values of what it changes; when it ends, put
each back only if nobody has changed it since. At start, after a wake and once the clock is known,
every *while* is worked out from how things are now. Moments (a cue, a toast) missed by less than
10 min run once; older ones are skipped and the trace says so. Keep what is held in the room file.
Fix the supplied recipes: *Nobody home* becomes a *while*. Old rules load as *never*, unchanged.
**Files:** `core/rules/{mod,watch,presets,trace}.rs`; new `core/rules/held.rs`;
`session/state/{rules,rules_watch}.rs`; `rules_lanes.rs`.
**Needs:** `room-clock-never-stops`.
**Risk and fallback:** Two rules holding the same thing: the last to start wins, and the older
value returns when it ends. Test it.
**Done when:** Tests: empty for an hour, then movement, clears only the rule's own blackout; a
start at 22:00 puts up the Sunset scene; a sleep over 21:00 until 21:05 runs Friday 9 pm once.
Visible: the card says "Ends when someone comes in".
**Size:** medium. **Value:** 5. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
