---
id: night-a-restart-does-not-wake-the-room
title: Night: a restart at 3 am leaves a sleeping room asleep, and turning over in bed does not light the wall
status: open
priority: 1
area: ambient
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the room that runs all week), read from the code, not run. Blocker. 'Asleep' lives only in memory (lumap-session state/ambient_night.rs 156) and start_up shows the scene (state/keep.rs 210), so a Windows update or a watchdog restart in the night lights the wall. Motion wakes the wall at night: turning over wakes it in 2 s (ambient_night.rs 411, 457, 17), plus presence's full-brightness Greeting. The morning comes in 2 s, the instant the schedule ends (423), where the docs promise a minute. Overdue countdown pins ring again at every restart, through the quiet hours (state/room_audio.rs 219, 624, 610). Sleep depends on a zone named 'bed' or 'sleep' in English (ambient_night.rs 405). UI/UX: nothing new to learn - the room simply stays dark; in the night card one line 'Asleep until 7:00. Wake it now' and a switch 'Movement wakes the room at night' (off by default, and then only to a dim path light, never the Greeting). Done: asleep and its until-time are kept in settings; a test restarts at 3 am and sees black; a test moves in bed and sees black; the morning eases over a minute; pins that were due in the night wait for the morning; the bed zone is a kind, not a name.

**Not decided: what the morning does** (2026-12-22, by reading). night-the-clock-does-not-wake-a-sleeper changes the same lines (`allow_sleep` and the wake in `tick_night_mode`) and wants the opposite of 'Asleep until 7:00' and 'the morning eases over a minute': a room asleep stays dark after the end hour until somebody moves. Nothing in owner-decisions-2026-12-22 settles it. The lead decides it once, for both, before this one lands; the owner can overturn it. What to weigh is written on the other to-do.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C21): the 2 AM bedside path light of vision-ir-dark-room-presence-and-hands and camera-ir-night-vision-detection-and-role fires only when 'Movement wakes the room at night' is on.
