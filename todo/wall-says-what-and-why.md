---
id: wall-says-what-and-why
title: One line that says what is on the wall, why, what comes next, and the one button that changes it
status: open
priority: 1
area: ui
files: [crates/lumap-session/src/state/stage.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-control/assets/remote.html]
depends: []
added: 2026-12-15
---
Two audits asked for this, one from 'is anything on the wall' and one from 'why is this on the
wall'. It is one pure function and one sentence, in the same place in every workspace, on the live
console and on the phone. Build the first plan, with the reasons, history and 'next' of the
second.

What is wrong: **Nothing says why something is showing. Seen in code.**
- `ModeSwitch { from, to, reason }` is written on each change (`state/stage.rs:240`) and read by
  no screen, only by a test. The *Wall:* pill appears only in windows at least 1180 px wide, and
  never for a show (`panels/output_pill.rs:200`). It gives a name, not a reason. Every built-in
  game is called "Room Breaker". Nothing separates "you asked", "a rule did", "it is Evening" and
  "the room is empty".

The plan: One line that says what is on the wall.

What: a single sentence, always in the same place, in every workspace, on the live console and on
the phone. "On the wall: Campfire on 3 surfaces." / "The wall is black: Master is at 0. **Turn
up**". Why: journey 5 starts with this question and nothing answers it. How:
`lumap-session/src/state/wall_says.rs: wall_says(&Editor, &[MonitorInfo]) -> WallSays { line,
tone, fix }`, a pure function. Order: no window, projector unplugged, not full screen, blackout,
held, Master under 5 %, scan or check running, test pattern over the show, a game, the ambient
scene, a cue, the surfaces' looks. Count how many further reasons there are: "and 1 more". The
projector button, "Wall:" badge, canvas bar, unplugged bar and live health strip all take their
words from it, then the first four fold into it. Fixes reuse the actions that exist. Files: new
`wall_says.rs`, `panels/{output_pill,shell_chrome,status_bar,show_mode}.rs`, `steps/bus.rs`,
`lumap-control/src/web/wire.rs`. Needs: nothing new is measured. Risk and fallback: a wrong line
is worse than none, so a test covers every order; when unsure say only which window is open. Done
when: a table test covers each reason alone and in pairs, and the same words appear on the live
console and the phone. Size: medium. Value 5. Sure 4.

The plan: Why is this on the wall?.

**What:** One line, always in the same place: what is showing, why, what comes next, and how to
change it.
**Why the user would notice:** "Evening scene. Because the sun set at 16:02. Next: Night at
23:00."
**How:** `wall_reason()` returns what, because, since, next and one action. Build it from
`stage_state`, the flow's phase, the override, the part of the day, presence, and who set the
blackout (the command bus already records the actor; keep the rule's name with it). Use the
`last_switch` that is thrown away now. Show it as the first line of Ambient, in the top bar at
every width (shortened, whole on hover), on the phone, and on the live screen. Name the real game.
A short history of the last 20 changes answers "what happened at three?".
**Files:** new `session/state/wall_reason.rs`; `stage.rs`; `command_bus.rs`;
`app/editor/panels/{output_pill,shell_chrome}.rs`; `control/wire.rs` and `assets/remote.html`.
**Needs:** Nothing; better with `room-clock-never-stops` and `automations-that-end-and-catch-up`.
**Risk and fallback:** A wrong reason is worse than none, so every sentence comes from the same
values that choose the picture, and a test walks every owner.
**Done when:** A test that every wall owner and every override gives a sentence with a reason.
Visible: a blackout by a rule says which rule, with *Turn the wall back on*.
**Size:** medium. **Value:** 5. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved. Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
