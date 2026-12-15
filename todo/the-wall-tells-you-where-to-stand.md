---
id: the-wall-tells-you-where-to-stand
title: The wall itself shows where to hold the camera
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/scan/session_tick.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: [one-more-look-only-when-it-helps]
added: 2026-12-15
---
The plan: The wall tells you.

**What:** while lumap waits for a look, the instructions are on the wall, in light, in large
letters.
**Why you would notice:** you are looking at the wall anyway, holding the phone. Nobody walks back
to the laptop.
**How:** a band in the tag picture shows one message at a time: an arrow with "One more step
left", "Hold still", a ring that fills for one second, "Got it. Thank you." The tags say where the
phone is, twice a second. Five messages only: left or right, closer, hold still, point at the
wall, got it. Say it aloud too when the companion's voice is on. Nothing to press anywhere.
**Files:** new `lumap-session/src/scan/wall_words.rs`; `session_tick.rs`,
`lumap-app/src/editor/panels/scan/done.rs`.
**Needs:** `tags-while-you-carry-the-camera`.
**Risk and fallback:** a Wi-Fi phone is late, so arrows can lag: fill the ring only on fresh
pictures, and show "Wait..." when the newest is over 1.5 s old.
**Done when:** a test with a fake camera moving along a path gets each message once, in order, and
the view is taken with no click. On the wall: someone who has never seen lumap does it without
help.
**Size:** medium. **Value** 4. **Sure** 4.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.
