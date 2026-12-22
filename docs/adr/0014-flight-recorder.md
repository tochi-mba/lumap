# 0014: The Flight Recorder: One Event Format, a Heartbeat, and a Verdict

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `missed-pictures-counted` / branch `todo/flight-recorder`

## Context

"lumap failed, check the logs" could not be answered from the logs. Two real cases:

1. The window froze about a minute after a companion message. The last log line was at 03:21:24,
   Windows recorded an application hang at 03:22:50, and there was no panic and no dump. Nothing
   said which part of the frame stood still or what any thread was waiting for.
2. Seven builds ran beside lumap and starved it of processor. The log had frame rates, but nothing
   about the rest of the machine, so a slow lumap and a starved lumap looked the same.

The text log was free prose with no fixed fields, written through a buffered file that a kill
could leave seconds behind, and pruned by age so the run that crashed could be pushed out by the
runs after it. Constraints: the frame loop may not block or do file I/O, `#![forbid(unsafe_code)]`
holds everywhere, platform code stays in its three modules, and nothing may leave the computer.

## Decision

1. **Events are `log` lines with key-values.** The `log` crate's `kv` feature carries them; a
   line with an `event` key is that event, any other line is event `log`. The names live in one
   list, `lumap_core::flight::EVENTS`, in the lowest crate so every crate can emit them without
   depending on the app. No `tracing`: the existing `log::` call sites (about 290 lines) keep working and gain the
   fixed fields for free.
2. **Two files a run** (`crates/lumap-app/src/logging/`): the text file as before, and
   `lumap-<run>.jsonl` with fixed fields `t, run, ms, frame, level, part, thread, event, msg`
   followed by the event's values. A run id is `YYYYMMDD-HHMMSS-<pid>` in UTC.
3. **A bounded queue and a writer thread** (`logging/queue.rs`): `sync_channel(4096)`,
   `try_send`, a dropped line is counted and reported as `log.dropped` before the next line.
   The writer flushes on every warning or error and at least once a second. `run.panic`,
   `run.hang`, `run.hang_ended`, `run.restarting` and `run.ended` are written and flushed by the
   thread that says them, since the writer may never run again.
4. **A marker tells a death from an ending** (`logging/runs.rs`): `lumap-<run>.running` is held
   with a file lock while the run lives and removed by `run.ended`. A marker nobody holds is a
   run that died: the next run renames it `.died` and logs `run.previous_ended_unclean`. Liveness
   is the lock, not the pid, so a second lumap is never called dead. Pruning keeps 20 runs and,
   apart from them, up to 10 that died.
5. **A heartbeat a second from its own thread** (`editor/flight.rs`, `lumap-session/src/flight.rs`):
   frames, median and slowest frame, the worst `pace::Part`, missed pictures per projector,
   lumap's and the machine's processor use and memory (`sysinfo`, MIT, `system` feature only),
   the content thread's backlog and dropped log lines. Because it is not the frame thread, it
   keeps writing through a hang and records the part that is stuck.
6. **Missed pictures** (`lumap-session/src/missed.rs`): `round(gap / refresh) - 1` per projector
   window, with the display's real refresh rate. The show screen says "Smooth" or the count and
   what is heavy.
7. **A hang is an event** (`lumap-session/src/watchdog.rs`): after 2 s without a frame the
   existing heartbeat watchdog thread writes `run.hang` with the part under way and what every
   registered thread last said it was doing (`lumap_core::flight::thread`, a registry of
   `&'static str`). A wait marked `ForAPerson` is not a hang. `Watchdog::guard` and `recover.rs`
   are unchanged in what they do.
8. **One reader** (`logging/why.rs`, pure): JSON lines in, a `Verdict` out, as text and as JSON,
   with a `cannot_tell` list. `lumap logs why|list|report`, `GET /lab/why` and Help, Save a report
   all call it.
9. **A report is a folder** with both files, the verdict and the settings, scrubbed
   (`logging/report.rs`): home folder and user names, media file names, tokens, keys and the
   settings' secrets and file lists are removed. No zip crate is in the workspace and a folder
   can be read before it is sent.
10. **`cargo xtask check-prints`** refuses `println!`/`eprintln!`/`dbg!` in production code
    outside an allow-list (the command line, the log's own stderr mirror, the build script).

A run's log is capped (2026-12-21). Each run keeps a head that stops growing at its share (how the run
started) and a tail of two numbered parts that roll (its newest hours); the middle is dropped and a
`log.middle_dropped` line says how much and between which times. Files are only appended to, a roll is one
delete and one create on the writer thread, and the reader stitches head and parts, so a crash at any
moment leaves a readable log. A run holds at most 32 MB and all runs together 256 MB; a run still going and
the ten newest runs that died are never removed for size.

## Alternatives Considered

- **`tracing` with spans.** Richer, but a second logging vocabulary beside the existing `log::` sites, a
  larger dependency tree, and per-span overhead on the frame thread. The `pace::Part` marks
  already give the span information the verdict needs.
- **Stack dumps of other threads on a hang.** Needs unsafe code or OS debug APIs; both are ruled
  out. The registry of what each thread is doing names the wait in the cases seen so far.
- **wgpu timestamp queries for time on the graphics card.** Left out at first: they need a device feature
  the render paths do not request, and a readback per frame; the risk to the pixel tests was not
  worth it in this change. The heartbeat's `waiting_ms` in `/lab/state` was the only hint.
  Added 2026-12-22 for the projectors' composite pass alone (`lumap-render/src/gpu_timing.rs`):
  the feature is asked for only where the adapter has it, the copy is a submission of its own so
  the picture never depends on it, the result is taken two frames later and never waited for, and
  a card without it writes `gpu_ms_known: false`. It understates what the card did: the colour and
  edge blend pass, the previews and the editor's own window are not in it, and a `frame.slow` line
  carries the time of a picture drawn before the slow one.
- **A zip file for the report.** Would add a compression crate for one feature.
- **Liveness by pid.** Pids are reused and a platform-neutral "is this pid alive" needs platform
  code; a file lock is held by the process and released by the system when it dies.

## Consequences

- Every new log line of note should carry an `event` from the list, and `docs/developers/logs.md`
  must list it (a test checks the page against the list).
- Privacy is a standing invariant: lines carry file names, numbers and ids, never full paths,
  song titles, camera names or tokens. The report scrub is a second net, not the rule.
- The frame thread pays one atomic add and a few arithmetic operations a frame, plus one bounded
  `try_send` per line it logs; no file I/O except in the panic path.
- Threads that can wait on the outside world should register in `lumap_core::flight::thread`.
  The web server and the jukebox do not yet (their files are at the length limit).
- The JSON file has no size cap; a run of many days grows by about 150 bytes a second.
