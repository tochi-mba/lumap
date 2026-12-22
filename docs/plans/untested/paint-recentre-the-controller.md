# paint-recentre-the-controller

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code.

The to-do asked for a button on the controller. It was there: a stick pressed in puts the aim in the
middle, while painting too. So no press was added. What was wrong was the line it drew on the way.

## Files changed

- `crates/lumap-core/src/pad_pointer.rs`: a pointer counts how often it was put back in the middle, and
  its spot carries the count.
- `crates/lumap-session/src/state/pad_pointer_state.rs`: paint lifts the pen when that count has moved
  on; `recentre_controllers` for the button; `paints_with_controller`.
- `crates/lumap-app/src/editor/panels/steps/room.rs`: *Recentre* under the controller's paint controls,
  and the hint.
- `crates/lumap-app/src/editor/live_gamepad.rs`, one line: controllers are read in Design too when the
  show has controller paint. Before, a trigger did nothing there.
- `CHANGELOG.md`, `docs/rig/controllers.md`, `tryout/controller-gyro-radial-menu-and-grab.md`. Site docs
  not regenerated: run `cargo xtask docs`. The line in `whats-new/0-16.md` came with the second reading.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/a_recentred_aim_starts_a_new_line|a_show_paints_with_a_controller/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/recentre_on_the_paint_panel/)'`
- Neighbours: `cargo nextest run -p lumap-core --all-features -E 'test(/pad_pointer/)'`,
  `cargo nextest run -p lumap-session --all-features -E 'test(/pointer_state|lamp_placing|spatial_grab/)'` and
  `cargo nextest run -p lumap-app --all-features -E 'test(/room_fx|lamp_placing|a11y/)'`

## To check by hand in the app

- The hint and the button at the narrowest inspector.
- Design, with a show that has controller paint opened straight there: the trigger draws.

## To check on the real rig

- Step 2 of the try-out sheet `controller-gyro-radial-menu-and-grab`: a stick pressed in while the
  trigger is held, then the button.

## Least sure of

- The one line in `live_gamepad.rs` has no test of its own: only what it asks (`paints_with_controller`)
  has. Tests keep the real controllers off (`keep_awake`). With it, controllers light up and answer
  in Design in such a show, as they do on the other pages.
- `L3` and `R3` are free otherwise: no rule can name them, no game, grab or default menu key uses them.
  Only somebody who sets a wall menu's button to `L3` or `R3` themselves gets both, as before.
- The aim still moves by one frame's turn on the press itself, so a fast swing starts a hair off.
- The button moves every controller's aim, also one that somebody else is drawing with.

## Left on the to-do

The mark in the middle of the wall (projector output), *Controller* greyed out in Design until a
controller was read elsewhere, and a lamp that shares its number with a player. Both of the last
two were read in the code, not tried.

## Second reading

2026-12-22, by an agent that did not write it. Read against the source; nothing was built or run except
`rustfmt --check` (edition 2021) on the five Rust files and `todo.py check`, both clean.

**Verdict: ready to build.** Nothing here is of the never-written-first class: no light on people, no
Blackout or live key, no show file, undo or saving, no network door. No line has to go.

**1. Controllers read in Design.** The new line only widens *when* `sync_gamepad` takes the hub's
controllers. Nothing behind it asks which page is open: `set_pads`, `tick_rule_edges` and `tick_ambient`
(which moves the grab, the wall menu and the gyro's sound) run the same everywhere. Once read, a press can:

- draw with every controller paint in the show (either trigger); recentre its own aim (`L3`, `R3`);
- wall menu, only when switched on, and paused in a show or a game: open, choose, snooze and dismiss
  pins, move, show and hide pieces, save the atmosphere, wind down. Some of that edits the show, mostly with
  an undo step (a widget's own action goes straight to the show, `execute_widget_control_action`);
- wall buttons, under the same switch and pause: any rule action, so a cue, **Blackout**, a big moment, a
  setting, a webhook;
- grab and move, off unless switched on, and blocked in a show or a game: moves a piece (one undo step);
- rules on a button or a shake: any rule action, Blackout and a big moment too. Not new even in Design: a
  show with such a rule already had its controllers read there (`rules_need_gamepad`);
- games: join, play, restart, carry on. Not new either: a running game is read on every page;
- lamps: triggers pulse the room effects, light bars and buzzes work. A lamp being placed was read
  on every page before;
- `SHARE` held: talk to the companion, under the companion's own microphone gates;
- count as somebody in the room (presence), and as a hand at the controls (a Set up tool stays up).

Recording has no button. The one way there is a rule or a wall button whose setting is `/record/start`,
which the rules panel does not offer; it is so on every page, and is now
`todo/rules-do-not-start-a-recording.md`.

So a press in Design can do **nothing it could not already do** in Rig, Ambient, Interactive and Perform. What
is new is that the wall menu, wall buttons, grab and push-to-talk answer while somebody edits in Design, only in
a show with controller paint. Home stays as it was. Without the line the panel's own trigger, button and
hint do nothing in a show opened straight in Design, so it should stay.

**2. No line.** Both ways go through `PadPointer::recenter`, which moves the count with the spot, and both
travel in one `PadSpot`, so paint's own thread cannot see one without the other, nor miss a press between two
frames. `Canvas::pen(None)` ends the stroke and keeps it; the next point starts a new one. A stick held in counts
once (`prev_center`). Each controller has a canvas and a count of its own: a stick press leaves the other
player's line alone. The button ends every line and joins none; whoever still holds a trigger goes on from the middle.
With the trigger held, a dot in the middle is where the next line starts.

**3. Struct literals.** `PadSpot`: `for_pad` and `PadPointerBank::step` in `pad_pointer.rs`, `pad_paint_spots` in
`pad_pointer_state.rs`. `PadPointerView`: `controller_pointers`, the only one. `PadPointer`: its `Default`. All
set `recentred`; no other crate or test builds one, and none takes one apart.

**4. The button.** Named *Recentre*, a real button with text. The lamp's *Recentre* is drawn in a room effect's
controls or on the controllers' cards, never in the paint's. With no controller that can point it is not drawn, and the reason
stands there in its place; the hint above still names it (small, left). In a live show it works like *Degrees across
wall* and *Clear the paint* beside it: no edit, no undo step.

**5. Tests.** `a_recentred_aim_...` fails without the pen being lifted: the way back is 73 px of a picture whose
jump limit is 183 px, so a line would be drawn through the point it finds empty. The panel test clicks the real button in
the real app and fails without it; its stick half passes on the old code too, as the to-do says. `a_show_paints_...`
fails without its function. Not covered: two people drawing at once, and the line in `live_gamepad.rs`. Both are
`todo/paint-recentre-tests-two-players-and-design.md`.

**Fixed here.** The guide names the four brushes as `Brush::label` does (it only said *Brush*). A line under
`## New in 0.16.1` in `docs/reference/whats-new/0-16.md`; other branches add that heading too, so expect a small merge there.
*Crisp pen* is out of `docs/ordinary-names.txt`: nothing says it any more. `site/` is still to be made with `cargo xtask docs`.
