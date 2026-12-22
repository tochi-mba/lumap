# A rule's rumble goes through the command bus

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-session/src/state/quiet.rs`: `rule_buzz` replaces `rule_buzz_allowed`. It asks the quiet as
  before, then sends `/game/rumble` with `rule_param` as `Actor::Rule`.
- `crates/lumap-session/src/state/rules.rs`: the rule's Rumble calls it.
- `crates/lumap-session/src/state/control_room_ext.rs`: a wall button's Rumble is sent as `/game/rumble` by
  `Actor::Person`, as that function's other actions are.
- `crates/lumap-session/src/state/quiet_tests.rs`, `spatial_menu_tests.rs`: the tests.
- `docs/ambient/automations.md`: three lines. The site page needs `cargo xtask docs`.
- `todo/`: the two other wishes in the to-do are `picture-drifts-when-left-up` and `one-powershell-helper`.

What the to-do had wrong: quiet hours already held a rule's buzz and counted it (`rule_buzz_allowed`, and the
test `a_toast_a_lamp_and_a_buzz_are_held_too`). Only the command log missed it, and a rumble lumap does not
know was dropped without a word. The line it names in `control_room_ext.rs` is a wall button somebody
presses, not a rule.

## Tests written

- `a_rules_buzz_goes_through_the_command_bus_once_and_not_while_it_is_held` (`quiet_tests.rs`):
  `cargo nextest run -p lumap-session a_rules_buzz_goes_through_the_command_bus`
- `a_wall_buttons_buzz_is_in_the_command_log_and_an_unknown_one_is_refused` (`spatial_menu_tests.rs`):
  `cargo nextest run -p lumap-session a_wall_buttons_buzz_is_in_the_command_log`

Also run what was there: `cargo nextest run -p lumap-session quiet rules notify spatial_menu` and
`cargo nextest run -p lumap-app rumble`.

The tests stop at `game.pending_rumble`, the queue the app sends to the pad from; no fake pad is in them.

## To check by hand in the app

- Automations: a rule with *Rumble*, *Test*: the command log has `set /game/rumble` once, by the rule.
- The same rule with a clip name that does not exist: its line ends with `but Refused /game/rumble`.

## To check on the real rig

- A doorbell rule with *Rumble* buzzes the controller once by day, and not at all in the quiet hours.

## Least sure of

- A rule's buzz now has what every parameter from a rule has: it is the *last command* shown, and it
  starts the ambient scene's "untouched for" time again, so the app draws at its full rate a little
  longer (`idle.rs`).
- A pressed wall button's buzz now counts as a person's touch, as its other actions do, and its press
  fails with a reason when the rumble is unknown. Before, that press said nothing.
- A buzz that a blackout or *Vibration* off keeps away is in the log as done, as `/game/rumble` from OSC is.

## Left on the to-do

Nothing to write. Games (`player_rumble`, `trigger_rumble`) go to the pads without the bus or the quiet, and
were left so: a game being played has the room, so nothing is held then. The bus itself does not hold
`/game/rumble` in quiet hours for OSC or a pressed wall button: neither comes from a rule.

## Changelog line

Fixed: a rule's Rumble is in the command log like everything else a rule does, and a rumble lumap does not know is said in the rule's line instead of being dropped.

## Second reading

Read, not built or run in Rust.

- **As a compiler:** every name, signature, field and visibility the change uses was opened. `ParamValue`
  reaches `quiet_tests.rs` through `use super::*`, since `quiet.rs` now imports it. `/game/` is never an edit,
  so a person's `/game/rumble` goes to `handle_control` while editing too, with no step in Undo. The words the
  tests look for (`set /game/rumble`, `Refused /game/rumble`, `Held once: ...`) are what the source makes.
- **Fixed: a rule's buzz put off the updater.** `handle_control` clears `ambient_on_since`, and its one reader
  is `room_idles` (`idle.rs`): the updater may look and fetch once the scene has stood untouched for ten
  minutes. A rule that buzzes more often than that would have kept it from ever looking, which it did not
  before. `rule_buzz` now puts the time back, and the rule's test asserts it. The note above about the app
  drawing at its full rate is wrong: nothing about the frame rate reads it.
- **Night and sleep:** not touched by a rule's buzz. They count from `person_touched` and `still_since`, and the
  bus calls `note_person` for no rule. So a rule that fires every minute does not keep the room awake.
- **A wall button as `Actor::Person`:** no proof of a person comes of it. It wakes a sleeping room, keeps a Set
  up pattern up (`tool_stage.rs`), and ends a running *Try it*, as the button's other actions do. Approvals
  read `YesFrom`, not the actor, and `/game/rumble` reaches neither recording nor the camera. No rule can
  press a wall button: the callers are the phone and the wall menu.
- **Quiet hours:** the check runs before the bus on the only path a rule's buzz has, with the same two
  conditions, and counts in the same place. No quiet test that was there was edited (one import line changed).
  A wall button never asked the quiet and still does not.
- **Refused or reordered:** no. Setting a value is allowed in show mode, the takeover holds only `/ambient/`,
  and dispatch is at once, in the rule's order. Blackout and *Vibration* off drop the buzz in
  `trigger_rumble`, which answers `true`, so the log says accepted: the same for OSC today, as written above.
- **To-dos:** both new ones are well formed. `widgets-drawn-for-the-wall` already has a slow drift for widgets,
  so `picture-drifts-when-left-up` now says not to move one twice. `one-powershell-helper` duplicates none.
  Added `rules-runtime-is-split`: `rules.rs` is 995 lines and `rules_tests.rs` 991.
- **Not confirmed:** anything in Rust. The lane should watch: `cargo xtask docs` (the guide page changed, so its
  site page is stale until then); the new line in the rule's test, red without the two lines in `rule_buzz`;
  and that no merge adds six lines to `rules.rs`.

Verdict: ready for the lane
