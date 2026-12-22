# app-big-moment-is-in-the-command-list

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code.

## Files changed

- `crates/lumap-session/src/state/big_moment.rs`: `every_moment_refused`, the refusal taken out of
  `call_every_moment` so that the list can show it before a press. The words and the rule are the same.
- `crates/lumap-app/src/editor/panels/steps/room/moment.rs`: `every_refused`, that refusal or *It is
  happening now*; `watch` takes the context instead of the `Ui`.
- `crates/lumap-app/src/editor/panels/command_palette.rs`: the line *Big moment now* with its key `E`. It
  calls `press_moment(None, now)`, as the key does. A reason too long for its row takes a second line.
- `CHANGELOG.md`, `docs/design/room-effects.md`, `docs/reference/whats-new/0-16.md`. Site docs not
  regenerated: run `cargo xtask docs`.

`docs/reference/shortcuts.md` is made from the app's key list, which has `E` already, so it is unchanged.

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(ctrl_k_finds_the_big_moment)'`

- `ctrl_k_finds_the_big_moment_and_fires_it_or_says_why_not`: opens Ctrl+K, types "moment", presses Enter,
  with nothing on the wall, in Blackout, when it can, and while it already happens.

`cargo nextest run -p lumap-session --all-features -E 'test(a_press_nobody_would_see_says_why)'`

- `a_press_nobody_would_see_says_why`: three asserts added, none changed.

Neighbours: `cargo nextest run -p lumap-app --all-features -E 'test(/palette|ctrl_k|room_fx|shortcut|a11y|library_press/)'`

## To check by hand in the app

- Ctrl+K, "moment", with no room effect on a wall: the reason can be read whole beside the name and the key,
  in a small window (800 x 500) too.
- The same with *Tesla arcs* on a wall: Enter closes the list and the wall does it once.

## To check on the real rig

- *Tesla arcs* fired from Ctrl+K and then at once with `E`: one moment, not two.

## Least sure of

- How a reason of two lines looks in its row (`Label::wrap` in a right-to-left row). Not looked at.
- That "moment" puts this line first. No tile's text was found with the word earlier, but the person's own
  content can have it: a photo called "moment" may stand above.

## Left on the to-do

Nothing in the code. Ctrl+K does not open in a live show today, and this does not change that: it is for
`keys-that-act-in-a-live-show` to decide. `E` works live.

The flash limit is not touched: the line goes through `press_moment`, with its 3 seconds for one effect and
its turns between effects. The one limiter at the output (D7) is other work.
