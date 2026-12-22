# companion-you-choose-when-it-talks

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/companion_tell_ui.rs`: *When it talks*, a combo box above
  the *Quiet for an hour* row, calling `set_companion_talk_policy`.
- `crates/lumap-session/src/state/notify.rs`: `remark_on_timers_done` (988 lines now).
- `crates/lumap-session/src/state/room_audio.rs`: one line, the call when wall-note timers ring
  (999 lines now: nothing more fits).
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
