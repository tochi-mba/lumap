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
