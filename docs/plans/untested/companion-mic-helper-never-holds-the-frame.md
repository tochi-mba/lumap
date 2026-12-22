# The companion's microphone helper can never hold the picture

Written 2026-12-22, not built or run. **It touches the frame loop, Blackout's freedom to answer and
the microphone: it needs a second reader and a built, passing test run before it lands.**

Starting the helper, writing to it and waiting for it to be gone moved from the frame loop to a
thread of its own, as `lumap-sources/src/voice/windows.rs` does for speech (queue, bell, `Ender`,
patience of 20 s, rest). It differs in one way, asked for by the to-do: a helper that stopped
answering is not started again by itself; the person is told how to turn it on again.

## Files changed

- `crates/lumap-session/src/state/companion_mic/helper.rs`: new; `SystemMicStt`, its thread and the
  process, moved out of `companion_mic.rs`.
- `crates/lumap-session/src/state/companion_mic/helper_tests.rs`: new.
- `crates/lumap-session/src/state/companion_mic.rs`: the old blocking code is gone; the frame puts
  the helper's fault on the status line and on the card, and switching the microphone off clears it.
- `crates/lumap-core/src/companion/privacy.rs`: `MicSttBridge::take_fault`, with a default.
- `crates/lumap-app/src/editor/ui_tests/companion_studio_tests.rs`: a test through the app's frame.
- `docs/interactive/companion.md`, `docs/reference/troubleshooting.md` (run `cargo xtask docs`).

## Tests written

`cargo nextest run -p lumap-session companion_mic`

- `a_helper_that_never_reads_holds_no_frame_and_blackout_still_answers`
- `a_helper_that_never_starts_holds_no_frame_and_blackout_still_answers`
- `a_helper_that_cannot_be_ended_holds_no_frame_and_is_said`
- `a_full_queue_drops_its_oldest_lines_and_keeps_the_newest`
- `a_helper_that_goes_by_itself_is_heard_out_and_is_not_called_stuck`
- `a_real_process_that_never_reads_is_ended_from_another_thread` (a real pipe and a real kill)
- `stand_in_process`: not a test of its own; the process the one above starts.

`cargo nextest run -p lumap-app b_still_blacks_out_while_the_microphone_helper_is_stuck`

## To check by hand in the app

- With `LUMAP_STT_CMD` set to a program that prints a line a second: *Listen through microphone*,
  hold Talk, mute, unmute. It starts, and it is gone from the task list at once when muted.

## To check on the real rig

- On Windows, that muting ends the helper and that the microphone's sign goes out at once.
- The freeze itself (`freeze-after-telling-the-companion`): this is one possible cause, not a
  proven one. It only counts where a helper is installed; lumap ships none today.

## Least sure of

- That killing a process on Windows returns at once, as the speech helper's `Ender` assumes.
- A program that starts another one (a shell script in `LUMAP_STT_CMD`): only the first is killed,
  as before. The other may keep the pipe and the microphone, and lumap cannot tell.
- Closing lumap in the moment the helper is being started can leave it running until it notices
  that its input has closed. Before, lumap waited for it.
- A pipe holds many lines, so a helper that stopped reading is only noticed once the pipe is full.
  Until then nothing waits for it.
- A cue show that pauses the companion also counts as off and on again, so a helper that was
  given up on is tried once more afterwards.

## Left on the to-do

Nothing written is missing. The to-do stays open until this is built, tested and reviewed. No line is
needed in `companion_view.rs`, `companion_tell.rs` or `frame.rs`. Seen and left alone: *Dismiss* on
the card's microphone error clears only the snapshot, and the next frame puts the error back.

## Changelog line

The companion's microphone helper can no longer hold up the picture: it starts, listens and stops in the background, and if it stops answering the status line says so and how to turn the microphone on again.
