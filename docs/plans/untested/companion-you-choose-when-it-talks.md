# companion-you-choose-when-it-talks

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/companion_tell_ui.rs`: *When it talks*, a combo box above
  the *Quiet for an hour* row, calling `set_companion_talk_policy`.
- `crates/lumap-session/src/state/notify.rs`: `remark_on_timers_done` (992 lines now).
- `crates/lumap-session/src/state/room_loops.rs`: `timers_about_to_ring`, how many ring at this tick.
- `crates/lumap-session/src/state/room_time.rs`: asks that before the room's sounds are ticked, and
  has the companion say it after. `room_audio.rs` is not touched.
- `crates/lumap-session/src/state/notify_tests.rs`, `crates/lumap-app/src/editor/ui_tests/companion_tests.rs`: tests.
- `docs/interactive/companion.md`: "When it talks". The lane runs `cargo xtask docs`.
- `tryout/companion-turn-offline-words-and-voice.md`: a step, and where it stands.
- `todo/companion-you-choose-when-it-talks.md`: rewritten to what is left.

One line is needed in `docs/ordinary-names.txt`, which the first crew holds. Without it
`cargo xtask check-site-docs` stops on a name nobody explains. Between "When ambient turns off" and
"When morning starts":

```text
When it talks
```

## Tests written

- `a_timer_rings_whatever_is_chosen_and_is_spoken_of_only_now_and_then`,
  `a_timer_is_not_spoken_of_in_a_hush_or_over_an_answer`:
  `cargo nextest run -p lumap-session timers_done_tests`
  (the hush test guards the new remark; it passes without the change, where nothing is ever said)
- `when_it_talks_is_picked_on_the_card_and_obeyed_at_once`:
  `cargo nextest run -p lumap-app when_it_talks_is_picked`

## To check by hand in the app

- Interactive, AI Companion on: *When it talks* is above *Quiet for an hour* and says *Only when I
  talk to it*.
- Pick *Now and then*, type `timer 1 min`: after a minute it rings and the companion says "Your timer
  is done."
- Pick *Never speaks* in the middle of a long answer: the voice stops at once.

## To check on the real rig

- That the voice and the bowl are both understood when they start together.
- That the box is never on the wall, only the bubble.

## Least sure of

- The UI test: that `Role::ComboBox` with the label finds the box (the *Style pack* test does the
  same), and that the fake voice is still speaking after the frames it takes to pick from the list.
- That one bowl is one channel in the headless mixer after one block.
- The card is one row longer: the UI tests that click below the talk box may need to scroll more.
  `a_companion_dead_zones_menu_renames_and_deletes_it` is the one its neighbour change named.
- `can_speak_first` does not know quiet hours or the *Quiet for an hour* button; the new remark asks
  `companion_voice_silenced` for them. Another caller of `companion_speak_first` must do so too.
- A program that uses `companion_say` still speaks under *Only when I talk to it*, since lumap cannot
  tell an answer from a remark there. The guide says so.

## Left on the to-do

- Never written first, so not written: keeping the choice for the next start (`settings.rs`), and
  setting it from the owner's phone (a link's rights; `crates/lumap-control` is held too).
- Held: in `adopt_services` (`crates/lumap-session/src/state/control.rs`), beside the other things
  carried from the old show:
  `self.set_companion_talk_policy(old.companion_manners().talk_policy);`
  Until then opening another show goes back to *Only when I talk to it*.

## Changelog line

The AI Companion card has *When it talks*: only when you talk to it, now and then (it also tells you when a wall note's timer is done), or never aloud.

## Second reading

Read 2026-12-22 by someone who did not write it. Read, not built or run.

**Fixed.**

- The line in `room_audio.rs`, which another crew holds, is gone: that file is as it was. The same
  count is asked from `room_loops.rs` (a child module, so it sees which timers have rung) and
  `room_time.rs` (the only caller of `tick_piece_and_widget_audio`).
- The remark could be spoken in show mode (a list run by hand has no follow-on, so
  `show_running` is false), over a camera recording, and over a person talking to the companion.
  It now also asks `show_mode`, `recording` and the `Listening` turn. A new test,
  `a_timer_is_not_spoken_of_live_over_a_recording_or_over_a_person`, holds these.
- The hover text and the guide say so.

**What keeps the remark silent, and where.** In `remark_on_timers_done`: companion off, a bubble up,
an answer awaited, a question open, a person talking to it, show mode, a recording. In
`companion_voice_silenced`: Focus when it mutes the voice, quiet hours and a sleeping room, *Quiet
for an hour*, the companion's own focus mode, a hush, *Go away*, *Never speaks*. In
`can_speak_first`: Blackout, hidden, hushed, the choice itself, night, Focus, a running list or
song, a game, twice an hour.

**Judged.**

- The remark is not in the to-do, but without it *Now and then* is a choice that does nothing. It is
  one fixed sentence that never reads the note out. Kept.
- Show mode is a strict gate: a room left live on its ambient scene hears only the ring. If that is
  too quiet, `self.a_show_plays()` in place of `self.show_mode` lets it speak there. The lead decides.
- With Focus on but its *mute the voice* off, it speaks: the person chose that.
- A program can set a timer and so cause the sentence (now on the to-do). It already can with
  `companion_say`, which the guide says.
- *Never speaks* takes no safety message away: only the companion uses this voice; its questions
  and errors stay in the bubble, on the card and on the status line.
- The `adopt_services` line is right (it copies the value, and stopping the new editor's voice is
  harmless). Until it lands, "Kept until you open another show or close lumap." is true.
- Names: only `When it talks` is missing from `docs/ordinary-names.txt`; the three choices are there.

**The tests.** The UI test and `a_timer_rings_whatever_is_chosen...` fail without the change. In
`a_timer_is_not_spoken_of_in_a_hush_or_over_an_answer` nothing fails without it, but the second case
(*Quiet for an hour*) fails without its gate. In the new test, show mode, recording and listening
fail without theirs; Blackout was already held. `FakeOut`'s clock stands still, so the fake
sentence never ends by itself and *Never speaks* is what stops it.

**For the lane to watch.** `timers_about_to_ring` in `room_loops.rs` (reads the parent's private
`fired_pins`); the coercion of the four closures in the new test; the pointer click on a choice in
the open list; card tests that click without the `click` helper, now one row lower.
`a_companion_dead_zones_menu_renames_and_deletes_it` uses `click`, which scrolls, and then a handle
on the canvas, so the row should not reach it.

Verdict: ready for the lane, with doubts (show mode is gated strictly; the names line must land with it)
