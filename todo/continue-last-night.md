---
id: continue-last-night
title: Continue last night: one button puts last night's show back on the wall
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/recover.rs, crates/lumap-session/src/resume.rs, crates/lumap-session/src/settings.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/placed_check.rs]
depends: [scan-moves-in-with-the-show, wall-says-what-and-why]
added: 2026-12-15
---
The plan: Continue last night.

What: the welcome page's one bright button: **Put last night's show back on the wall**. Why:
journey 2 becomes one click. How: on close, and every minute, write what `recover.rs`/`resume.rs`
already record for a graphics restart (path, open windows, show mode) plus ambient on or off,
master, the cue and the workspace. The button opens the show, opens those windows if their
displays are there, starts the quiet position check, and shows the result in the line of
`wall-says-what-and-why` until it is dealt with, not for 4 seconds. If the projector is off: "Turn
on the projector. It starts by itself when it appears." Never go live by itself. Files:
`lumap-session/src/{resume,recover,settings}.rs`, `panels/start.rs`, `editor/placed_check.rs`.
Needs: `scan-moves-in-with-the-show` and `wall-says-what-and-why`. Risk and fallback: the display
changed its name: match by size, else ask with a flash on each display. Done when: a test closes
and reopens with fake displays and finds the same windows and scene. Size: medium. Value 5. Sure
4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
