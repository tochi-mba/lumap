---
id: party-now
title: Party now: pick your songs or whatever is playing, and lumap does the rest
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/panels/golive.rs]
depends: [wall-says-what-and-why, looks-on-the-beat]
added: 2026-12-15
---
The plan: Party now.

What: a button on the welcome page and in Perform. It asks one thing, where the music comes from:
**my songs** or **whatever is playing on this laptop**. Why: the show maker is the best thing in
lumap and takes ten clicks to reach. How: open the last mapped show or room; songs: `make_show` as
long as the music; other apps: turn on the outside-music switch that exists and make a 30 minute
show that starts again when it ends; open the windows; start the phone remote; show its code on
the wall for 20 seconds; run only the checks that stop a party (projector there, sound there,
files there), fix what can be fixed, then go live. Files: `panels/start.rs`,
`steps/soundtrack.rs`, `frame_actions.rs`, `panels/golive.rs`, `lumap-core/src/autoshow/`. Needs:
`wall-says-what-and-why` for the line; a looping show. Risk and fallback: listening takes long:
start with the first look at once and fade into the made show. Done when: a UI test goes from the
welcome page to a running made show in 3 clicks. Size: medium. Value 5. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
