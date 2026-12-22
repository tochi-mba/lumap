# Batch 3: merge notes for the proving lane

Branch `integrate-3`, from `00122e82` (the end of batch 2). **Nothing here was built, checked by cargo or
run in Rust.** What ran after the last merge: `todo.py check` (well formed, 530 tasks), `check_site.py`
(passed) and `rustfmt --check` on the 17 Rust files the two merges touch (clean). No page file came in, so
the page tests were not run.

No file the merges touch is over 1000 lines. The longest: `state/control.rs` 964, `osc_addresses.rs` 935,
`ui_tests/camera_tests.rs` 930.

**Not in this batch: `night-a-restart-does-not-wake-the-room`.** The camera branch was built on top of it
(`b4fab8d5` merges `aa42789c`). See 2.

## 1. osc-on-the-network-asks-who: `af33cfbc`

- Conflicts:
  - `CHANGELOG.md`: all lines kept. The blackout line was on both sides; the branch's is the same line
    with "and a stop or pause drops every GO still waiting" added, so only that one stays.
  - `todo/osc-blackout-first-and-says-no.md`, item 6 and the lead's note: the branch's shorter text is kept.
    Both sides said the same (keys belong to `secrets-leave-the-show-file-and-the-rules-panel`). Dropped with
    the longer text: the details of the keys work (`fresh_token`, "New key" asks first, the same key over two
    starts, a reviewer). They are in batch 2's version of the file (`00122e82`) if that to-do wants them.
- No Rust conflicted. `osc_queue.rs`, `osc_queue_tests.rs` and `control.rs` are the branch's, byte for byte;
  `editor_ops.rs` differs only by batch 2's line in `show_busy`.
- Silent clashes: none found. A stop still reaches `cue_stop`, so it still gives a made show's surfaces back.
- Least sure of: nothing in the merge. Most likely not to compile: `take_for_frame` (the `newest` closure
  borrows `all`, which is moved later), the `frame` and `patch` closures in the last new test, `tagged` in
  `no_spelling_of_a_recording_gets_past_osc`.
- `docs/reference/osc.md` still has the old words for `/record/start`, `toggle` and `active`: regenerate.
- Run, in this order:
  - `cargo check -p lumap-session -p lumap-app --all-features --tests`
  - `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/osc|flood|refus|blackout|queue|seek|recording|stop|pause|controllers_start/)'`
  - `cargo xtask reference`, then `cargo xtask docs`
  - `cargo nextest run -p lumap-app --all-features -E 'test(/osc|every_address|the_reader_finds|control_section|reference/)'`
  - `cargo clippy -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## 2. camera-ir-night-vision-detection-and-role: `23381086`, its own three commits only

- **Merged without the branch's base.** The branch also holds `night-a-restart-does-not-wake-the-room` up to
  `aa42789c`: 38 files, about 2000 lines, which decide when a bedroom wall is dark. That change was not on the
  list for this batch, is three commits behind its own branch (`662a0371`), and its last reading there names two
  things under "Stops it from landing" (the projector window moving under a resting pointer lights the room;
  `/ambient/presence/enabled 0` lights a dark start).
- How: branch `integrate-3-camera-only`, from `d0e8b70a` (the other parent of `b4fab8d5`), with `a5668b69`,
  `08c1a54f` and `23381086` cherry-picked (`6a5230fe`, `e829a01e`, `e507524a`), then merged. Outside
  `CHANGELOG.md` the added and removed lines are the same as in the branch's own diff.
- Conflicts: `CHANGELOG.md` only, once in the cherry-pick (the night change's line left out) and once in the
  merge (all lines kept).
- Does it need the night change? By reading, no: its code uses no name from it, and no `Zone` is built in its
  tests. The to-do has `depends: [night-a-restart-does-not-wake-the-room]`, for work still to do there.
- When the night change comes: `git merge` of its branch adds it whole. The camera commits then exist twice only
  if `worktree-agent-af52bc13df8491e24` itself is merged as well; do not merge that branch.
- Silent clashes with batch 2 and with 1: none found. The one `Wanted` literal in the hub has the new field;
  `Borrow` gains `may_see_no_colour`.
- Least sure of: that it builds without the night change; the branch was only ever read on top of it. Most likely not
  to compile: the `show` closures passed as `&mut show` to `watch_room` in both app tests; the tuple parameter of
  `name_and_status` in `camera_slots.rs`; the imports of `night_vision::tests`.
- Run, in this order:
  - `cargo check -p lumap-sources -p lumap-session -p lumap-app --all-features --tests`
  - `cargo nextest run -p lumap-sources --all-features -E 'test(/night_vision/)'`, then `'test(/camera_hub/)'`
  - `cargo nextest run -p lumap-app --all-features -E 'test(/night_vision|without_colour|place_by_light|borrow_ring/)'`
  - `cargo xtask docs` (three guides and the glossary)
  - `cargo clippy -p lumap-sources -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## The whole batch, in order

1. `cargo check --workspace --all-features --tests`
2. The tests of 1, then of 2.
3. `cargo xtask reference`, `cargo xtask docs`, commit what they make.
4. `cargo xtask ci`
