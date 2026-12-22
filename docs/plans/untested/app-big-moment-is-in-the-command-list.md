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

## Second reading

Read 2026-12-22 by a reviewer who did not write it. Not built, not run; `rustfmt --check` passes on the four
code files.

Checked:

- One path. The line runs `press_moment(None, now)`, the very call of the `E` key (`shortcuts.rs:445`), which goes
  on to `call_every_moment`: the 3 seconds (`LASTS`), the turns (`APART`) and the Blackout refusal are decided
  there again at the press, whatever the list showed. A grey line cannot be chosen, by Enter or by click.
- The refusal moved into `every_moment_refused` is the same condition, in the same order, with the same two
  sentences. The list of effects is now read twice at the same `now` with nothing changed between, so `E`, the
  phone, MIDI, OSC, cues and rules behave as before.
- `watch` has three callers, all in `moment.rs`, all pass a context. `CommandOp` has no other exhaustive match.
- No palette test pins a row's height, counts rows or clicks one by position; they set the query and press Enter,
  or look a label up. The palette's own unit test finds items by name.
- "moment" ranks this line first: the word stands at 11 characters, no Library name begins with it, and a photo
  or a cue called "moment" comes at 13 and at 11 (a tie, which "Big" wins by the alphabet).
- `command_palette.rs` is 939 lines; its edits are line-local and leave the Library lines alone.

Fixed: `Duration::from_secs(60)` in the test is `from_mins(1)` (clippy's `duration_suboptimal_units`, an error in CI).

Doubts:

- `shortcuts.rs:432`: while a built-in game runs, `E` does nothing, but this line fires, as the button in the
  effect's controls already does. It passes no wait and no limit; whether it should be refused there is open.
- `command_palette.rs`, the wrapped reason: the row's look with two lines has to be seen, also for the longest
  reasons (*Paint with a controller* without a gyro, *Party now* while a party is on).
- 0-16.md: this change and two others wrote `## New in 0.16.1`, two wrote `## 0.16.1`. One heading at the merge.

It touches the code that decides when bright moments fire, so it is of the light-and-people class: build it and
run every `big_moment` and `room_fx` test before it lands, not after.

Verdict: **ready to build**.
