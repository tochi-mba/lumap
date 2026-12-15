---
id: controls-phone
title: The phone: "Hold on wall" takes the scene off the wall, and the lit buttons say nothing to a screen reader
status: open
priority: 1
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.js, crates/lumap-control/assets/remote-companion.js, crates/lumap-control/assets/remote.css]
depends: []
added: 2026-12-15
---
Not repeated here: "Stop fade" and done or refused (`remote-taps-land-and-say-so`), what a guest sees
(`remote-guest-page-worth-scanning`). Several remote tasks share these files: one worker for all.

| Where | Now | Should be |
| --- | --- | --- |
| remote.html:112, remote.js:880 | "Hold on wall" sends `/ambient/hold`, which means hold it OFF until released (crates/lumap-core/src/ambient.rs:184; the desk says "Hold it off"). The person who wants to keep the scene makes the room dark | Do this first, alone: "Keep the scene off", then "Let the scene come back" |
| remote.js:621-624 | "Ambient on - dismiss", "Ambient back in 12s" | "Turn the scene off", "Scene comes back in 12 s: now" |
| remote.js:425-452 (projectors and surfaces) | Rows by id; a projector goes off with one tap while Blackout wants a hold | Names; for a projector the same hold as Blackout |
| remote.js:450,625-667, remote-companion.js:24-56 | Lamp modes, effects, moods, ambient chips, On/Off: lit by a class only; `aria-pressed` is on blackout, pause and difficulty alone | One helper `setLit(el, on)` that sets the class and `aria-pressed`, and a tick drawn by CSS; used by all |
| remote-companion.js:134 | "Say" empties the box before lumap has answered | As remote-ask.js:142 does: only when it arrived; else "Not sent, try again" and the words stay |
| remote-companion.js:71 | "Start Game Mode in lumap to steer": that is the switch for outside games | "No game is on. Start one on the computer, in Interactive" |
| remote-companion.js:165 | "Restart game" at one tap | A hold, when there is a score (`controls-games` does the same on the desk) |
| remote.html | "Trigger notice", "Topic", "Presence:", "Style pack" | "Show a message on the wall", "About", "Somebody in the room:", "Style" |
| remote.html:134 | Lamp card with no lamp | Hidden until there is one |

Done when: tests/remote has a test for each row, the first one checking the button's words against the
state it sends, on and off; and every button with a state has `aria-pressed`.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
