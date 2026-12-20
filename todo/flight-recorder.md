---
id: flight-recorder
title: A flight recorder: one log format, where every frame's time went, and one command that says why lumap failed
status: open
priority: 1
area: perf
files: [crates/lumap-app/src/logging.rs, crates/lumap-session/src/pace.rs, crates/lumap-session/src/watchdog.rs, crates/lumap-app/src/editor/mod.rs, docs/developers/lab.md]
depends: []
added: 2026-12-20
---
Asked for by the owner on 2026-12-20: 'my lumap failed, check the logs' must be enough to see what happened, what caused a crash and what ate the processing.

Today: a text log per run with a panic hook (logging.rs), a line when a frame is stuck for 5 s, frame parts in pace.rs, GET /lab/logs. Missing: lines a program can read, a record of speed, anything left behind by a hang or a kill, the machine's own load.

Wanted, in this order. 1. One event format: a JSON line per event beside the text file (time, run id, frame, level, part, event name from one list, key-values), flushed on every warning and every second, written by a thread through a bounded queue that counts what it drops; a 'running' marker removed on a clean exit, so the next start says the last run ended without closing and keeps its files. 2. A heartbeat every second: frame time (middle, slowest, worst part by name), missed pictures per projector, lumap's processor and memory, the whole machine's processor load, queue depths; a slow frame writes one rate-limited line with its parts and the three dearest sources. 3. The watchdog writes which part a stuck frame was in and what every thread was doing. 4. 'lumap logs why' and GET /lab/why read the last run and say how it ended (clean, panic, hang, killed), its last 60 s, the slowest parts and sources, the load at the end and the first error; Save a report zips the same. 5. eprintln outside the CLI is refused by an xtask check.

Rules: never blocks the frame loop, under 0.1 ms a frame, nothing leaves the computer. Done when: a test run that panics, one that hangs and one that is killed each give the right verdict from 'lumap logs why'; a heavy source is named in a slow-frame line; docs/developers/logs.md says how to read it and docs/adr has the decision.

## Docs & ADRs to update

- docs/developers/logs.md (new, in docs/nav.json) and docs/developers/lab.md for GET /lab/why.
- docs/help troubleshooting: what to send when lumap failed.
- docs/adr/NNNN-flight-recorder.md.
- docs/terms.json and docs/ordinary-names.txt for new labels; CHANGELOG.md and What's new.
