# watchdog-names-every-hang: a hang between frames, in the event loop or behind a helper is named

## Files changed
- `crates/lumap-session/src/watchdog.rs`: `Heartbeat::wakes`, `rests_until`, `standing_still`; `BETWEEN_FRAMES`, `place`; `Watchdog::hang` uses them. `Watchdog::spawn` is gone: its one user, the 5 s line, is now a second `Watchdog::hang`.
- `crates/lumap-app/src/editor/event_loop.rs`: each callback of the event loop says what it does, and leaves when the next frame is due.
- `crates/lumap-app/src/editor/flight.rs`: the 2 s line, the 5 s line and the heartbeat's `stuck_part` say "between frames".
- `crates/lumap-app/src/editor/frame.rs`: the companion's microphone is a part of its own.
- `crates/lumap-app/src/logging/why.rs`: `lumap logs` words a hang between frames.
- `crates/lumap-sources/src/voice/{windows,speakers}.rs`, `audio/sink_pump.rs`, `live_input/gamepad/mod.rs`, `crates/lumap-session/src/assistant_native.rs`: the voice, the sound mixer, the controller commands and the Co-Pilot enter themselves in the list of threads.
- `docs/developers/logs.md`, `docs/adr/0014-flight-recorder.md`, `CHANGELOG.md`. The pages in `site/docs` need `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)
`cargo nextest run -p lumap-session --all-features -E 'test(/watchdog|co_pilot_while/)'`
- `a_frame_that_was_due_and_never_came_is_told_as_a_hang_between_frames`: before, an empty part was never a hang.
- `work_of_the_event_loop_is_named_when_it_hangs_but_starts_nothing_again`, `where_it_stood_still_reads_as_a_sentence`: new calls.
- `a_hang_names_the_co_pilot_while_claude_holds_its_answer`: before, it was not in the list.
- `watchdog_fires_once_per_stall_and_recovers` and `watchdog_drops_immediately_even_on_long_limits` now go through `hang`; what they assert is the same.

`cargo nextest run -p lumap-sources --all-features -E 'test(/a_hang_names/)'`
- The voice, the mixer and the controller commands, each held by a helper that does not answer: before, none was in the list.

`cargo nextest run -p lumap-app --all-features -E 'test(/a_loop_that_waits_for_a_person|freeze_log|frame_owed|hang_between_frames|hangs_and_is_then_killed|its_answer_and_its_spending|companion/)'`
- `a_second_with_a_frame_owed_is_not_thinned_like_an_app_at_rest`: before, thinned to one in ten.
- The others: the wording, and which control flow owes a frame.

## To check by hand in the app
- Leave the editor alone for ten minutes with nothing live: `lumap logs why` names no hang.
- Let the laptop sleep and wake it: no hang.
- Windows: hold the title bar, or open the window's own menu (Alt+Space), for 5 s. A line may say "between frames". That is true (no frame came), but note whether it does.

## To check on the real rig
- A night's show: no "between frames" line while pictures were coming.

## Least sure of
- eframe 0.37 sets `ControlFlow::Wait` or `WaitUntil` after every callback (`check_redraw_requests` in its `native/run.rs`). All of "between frames" rests on it. Read in the source, not seen running.
- A hang while no frame is due (`Wait`) cannot be told from rest: an idle editor stuck inside the system's own code is still silent until something is due.
- macOS App Nap may delay the timer of a hidden window by more than 2 s: that would be a false line there. No restart follows from it.
- The guard that restarts a stuck live show is unchanged on purpose: it acts only on a part of a frame. A live show that hangs between frames, or in an event, is written and not restarted.
- The heartbeat has `stuck_part` after 1 s, without the second check: one line after a sleep may have it.
- The 5 s line is now also held back while a system file box is waited for, like the 2 s one.

## Left on the to-do
- (a) Decided here: no offer to restart outside a show. An app that hangs cannot say what is unsaved, and lumap's autosave comes back at the next start. If the owner wants the offer, it needs a design of its own.
- The notice at the next start: there is none today; `lumap logs` says it.
- The microphone helper's own reading threads (`state/companion_mic.rs`, held by the companion's crew) are not in the list of threads. Its calls on the frame are named by the part *the companion's microphone*.
- The web server: `flight-register-web-and-jukebox`.

## Second reading 2026-12-22
Read, not built or run.

Checked:
- The frame thread takes three short locks (`Doing`, the trail, a thread's slot). Each is copied out and let go before anything is formatted or written; a poisoned one is taken over; names are `&'static str`, so nothing is allocated. The watchdog cannot hold up a frame.
- Times are subtracted saturating. A stall is told once and its end once, whatever its length, a held title bar included.
- eframe 0.37 `check_redraw_requests` ends every callback with `Wait` or `WaitUntil`; a redraw that does not come is due after 250 ms, and a hidden or minimised window is drawn directly. So "due" is right on both.
- `Watchdog::guard` is unchanged and acts on a part of a frame only. All callers of `Watchdog::spawn` are gone. Every added text is a fixed string: no path, name or words of a person. None is drawn anywhere.
- A thread's entry leaves the list when the thread ends, and the list never decides that something hangs.

Fixed:
- A computer that slept in the middle of a frame was still written as an hour's hang (only "between frames" waited for a second look). Now every hang needs two looks in a row (`HangWatch::look`, with a test), so the 2 s line comes at 2.5 to 3 s.
- Closing lumap could be written as "between frames": it is a part of its own, "closing lumap".
- The mixer's time counted from the start of the song; it is now that of the write under way.
- Three assertions had an upper bound on real time (25 ms and 500 ms); they are measured against the test's own clock. The drop test's bound is 5 s instead of 200 ms, still under the 7.5 s between two looks.

Not decided by reading: whether macOS App Nap writes a false line for a hidden window; the heartbeat's `stuck_part` may still have one line after a sleep.

For the lane, first: `cargo clippy -p lumap-session -p lumap-sources -p lumap-app --all-targets --all-features -- -D warnings`, then the three commands above with `a_computer_that_slept|heartbeat_measures` added to the first. Most likely to fail to compile: `event_loop.rs` (`rests` with winit's `control_flow`), `assistant_native.rs` (`doing` lent to `approve`), `sink_pump.rs` (`doing` inside `get_or_insert_with`).
