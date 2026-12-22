# Batch 3: merge notes for the proving lane

Branch `integrate-3`, from `00122e82` (the end of batch 2). Five changes; the batch is closed. **Nothing here
was built, checked by cargo or run in Rust.** What ran after the last merge: `todo.py check` (well formed,
533 tasks), `check_site.py` (passed), the site and remote page tests (`node --test`: 284 pass, 0 fail), the
Python site tests (39, `OK`), and `rustfmt --check` on the 58 Rust files the merges touch (clean).

No source file is over 1000 lines. The longest the merges touch: `editor/frame_actions.rs` 984,
`lumap-control/src/mcp.rs` 973, `lumap-core/src/project/mod.rs` 969, `state/control.rs` 964.

**Read number 3 first**: it is the one merge where Rust conflicted, and one line in it is the merger's own.

## First, right after merging the pull request's tip: a hand edit in `shortcuts.rs`

The lead's Escape fix is not in this branch. It comes with the pull request's next push. **Git may not conflict,
and what it makes is wrong all the same**: an early `return` in the lead's older text drops a Space or F10 pressed
in the same frame. So after that merge open `crates/lumap-app/src/editor/shortcuts.rs`, `handle_shortcuts`, and
make it read so, whatever git made. (If the edit is forgotten, the test named below fails at its GO.)

- `let mut k = ctx.input_mut(|i| read_keys(i, typing, game_active, sheet));` (`mut`, and the fourth argument
  `sheet` from this batch);
- no `is_any_open` block inside `if k.escape {`;
- between `restore_focus` and `match active_modal`:

```rust
        if sheet {
            // Nothing behind a sheet answers a key: Delete, Space, R and M are for the sheet or
            // for nobody.
            return;
        }
        if k.escape && egui::Popup::is_any_open(ctx) {
            // An open menu or list is on top of everything else. `read_keys` took the key, so
            // egui never sees it and would leave the menu open. Only the Escape is used up: a B,
            // Space or F10 of the same frame still counts.
            egui::Popup::close_all(ctx);
            k.escape = false;
        }
        if k.escape {
            if panels::dialogs::help_topics::is_sheet_open(ctx) {
                panels::dialogs::help_topics::close_sheet(ctx);
                restore_focus(ctx);
                return;
            }
            // ... unchanged from here
```

The lead says their side now reads `let mut k = ...;` and, before `if k.escape {`,
`if k.escape && egui::Popup::is_any_open(ctx) { egui::Popup::close_all(ctx); k.escape = false; }` with no
`return`. That is the same as the text above, so what is left to check is `sheet` as the fourth argument, that
`if sheet { return; }` comes before the popup block, and that the block is there once. The test is
`an_escape_that_closes_a_menu_takes_no_other_key_of_its_frame_with_it`.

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

## 3. blackout-always-works (with the Escape and `C` half of keys-dead-c-and-sheets-that-eat-escape): `76aecbe6`

- The branch carries only its own eight commits. **Never-written-first class** (Blackout, live keys): the plan asks
  for a build, the tests and a second agent's review before it lands. Its readings were by reading only.
- Conflicts, each resolved with both plans read:
  - `CHANGELOG.md`, `todo/keys-that-act-in-a-live-show.md`: all lines and notes kept.
  - `editor/mod.rs`: batch 2's change 5 moved `first_show` to `opening.rs`; this branch changed one word in it.
    The old function stays out. **The merger's own line:** `opening.rs`, `first_show`, the `new_show` arm now makes
    `Project::new_show()` (was `Project::default()`), which is what this branch did at the old place.
  - `editor/shortcuts.rs`, the start page's keys: this branch's text (`if self.panels.home && !live`, GO under a
    dialog before it), with change 5's `&& self.not_opened.take().is_none()` put into its Escape line.
  - `ui_tests/newer_file_tests.rs`: change 5's two tests and this branch's one, all kept.
- Read together: `could_not_save` opens the *file is left as it is* sheet in the same `panels.newer_file`, so the
  new rule for sheets covers it too. `open_autosave_of` and `open_earlier_of` keep `Project::default()`: what they
  open brings its own guard.
- Least sure of: a show started from outside while the card about a file that did not open is up. The start page
  stays set under the live show, so the card is there again afterwards. By reading; no test.
- Most likely not to compile: `blackout_key.rs` (the closure in `heed` changes `heard` and reads `now`; the tests'
  `run_ui`), `heed` inside the window closure in `outputs.rs`, `consume_press` (the pattern inside `retain`), the
  closures given to `darkens_with_focus_on`.
- Run, in this order:
  - `cargo check -p lumap-app --all-features --all-targets`
  - `WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/blackout_key|live_safety|sheet_keys|scan_again|live_space_b|shortcut|projector_window|hold_the_keys|holds_the_keys|film_kit|wall_sim|not_opened|newer_file/)'`
  - the long command under "Tests written" in `blackout-always-works.md`
  - `cargo clippy -p lumap-app -p lumap-core -p lumap-session --all-features --all-targets -- -D warnings`
  - `cargo xtask docs`

## 4. keyboard-to-the-companion-says-who-typed and companion-picture-ends-by-itself: `43f8c457`

- The branch carries its own four commits and the phone-links change (`016a1124`), which is in batch 2 already.
- **For the rows:** the picture's promise ("nobody has asked in the last 30 seconds") is fully true only together
  with the fourth crew's `companion-view-waits-for-a-person`. **Both must be in before any release.**
- Conflicts: `CHANGELOG.md` only (all lines kept). `lumap-control/src/web`, `mcp.rs` and the session files it
  touches are the branch's, byte for byte.
- Silent clashes: none found. The phone test of 3 posts to `/api/param` with the token in a header, which this
  change does not touch.
- Least sure of: nothing in the merge. Most likely not to compile: `companion_view_tests.rs` (`wake.attach`),
  `companion.rs` (`&mut slot` of a guard to `drop_ended_view`), `mcp_route.rs` (the new argument),
  `keyboard_companion_tests.rs` (`let InviteOutcome::Granted { .. } = ... else`), the `TrackpadKeyboard` arm in
  `companion_rights.rs`, the guard in `roles.rs`.
- Run, in this order:
  - `cargo check -p lumap-core -p lumap-control -p lumap-session --all-features --tests`
  - `cargo nextest run -p lumap-control --all-features -E 'test(/companion_view_tests/)'`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/keyboard_companion_tests/)'`
  - `cargo nextest run -p lumap-core -E 'test(a_yes_and_a_no_are_whole_answers)'`
  - `cargo nextest run -p lumap-control -p lumap-session --all-features`
  - `cargo nextest run -p lumap-app --all-features -E 'test(live_http_remote_roundtrip)'`
  - `cargo clippy -p lumap-core -p lumap-control -p lumap-session --all-features --all-targets -- -D warnings`
  - `node --test tests/remote/*.test.mjs`, `cargo xtask docs`

## 5. slider-tests-flaky-on-macos: `0aa2cefe`

- **Not second-read**: nobody but its writer has read it. Low danger by the lead's word: a test helper
  (`content_drawn`) that waits for the content thread, and a small fix of the app in `panels/inspectors.rs`.
- The branch carries only its own commit. Conflicts: `CHANGELOG.md` only (all lines kept).
- Silent clashes: none found (`ui_tests/mod.rs` gains a function here and module lines from the others).
- Least sure of: that this is what failed on macOS. The to-do stays open until macOS has shown it.
- Run, in this order:
  - `cargo nextest run -p lumap-app --all-features -E 'test(/slider_tests/)'`
  - `cargo clippy -p lumap-app --all-features --all-targets -- -D warnings`
  - on a macOS runner, on purpose only: the same tests with `--stress-count 50`, on the commit before it too

## The whole batch, in order

1. Merge the pull request's tip, then the hand edit in `shortcuts.rs` at the top of this file.
2. `cargo check --workspace --all-features --all-targets`
3. The tests of 1 to 5, in that order.
4. `cargo xtask reference`, `cargo xtask docs`, commit what they make.
5. `cargo xtask ci`

## Lint reading 2026-12-22

Read against the lint gates only, from `00122e82` to `0d0c6016`. **No cargo was run**: only `rustfmt --check` on
every changed Rust file (clean), `scripts/todo.py check`, `scripts/check_site.py` and searches of the added lines.

Fixed:

- **A compile error of the merge**, `ui_tests/sheet_keys_tests.rs:104`: the test built `newer_file::Ask` as the struct
  it was before batch 2's change 5 made it an enum. Now `Ask::Newer("a part".into())`, the same question. Git saw no
  conflict, as the two are in different files.
- `crates/lumap-app/src/editor/blackout_key.rs:140`: the test module unwraps without the neighbours' allow line
  (`clippy::unwrap_used`).
- `unused_qualifications`, a `super::` the glob import makes needless, in `ui_tests/`: `newer_file_tests.rs:145`,
  `scan_again_tests.rs:265`, `sheet_keys_tests.rs:176`, `takes_scan_tests.rs:226`, `unused_scans_tests.rs:257`,
  `versions_tests.rs:159`.

The three hand resolutions (`opening.rs`, `shortcuts.rs`, `newer_file_tests.rs`) read as sound Rust: every name is in
scope, nothing is unused, `first_show` is only in `opening.rs`, and `Project` is still used in `editor/mod.rs`.

**Not fixed here, as batch 2's `ef01c612` does**: its eleven lint fixes, the em dash in
`docs/plans/todo-list-consistency-2026-12-22.md` among them. This branch fails those gates until that is merged.

Left for the lane: no lint was found that needs a real code change. The generated pages (`cargo xtask reference`,
`cargo xtask docs`) were not made again or compared.

Could not be judged without a compiler:

- `read_keys` in `shortcuts.rs` counts 97 lines by a script, `lock_bar` in `panels/show_mode.rs` 94; 100 is the most
  allowed (`clippy::too_many_lines`). The hand edit at the top of this file is in `handle_shortcuts`, which has its allow.
- The borrows the notes above name: `typed` in `companion_rights.rs` and `roles.rs` (moved in an arm after a look at
  it), `take_for_frame` (`all` moved after `newest`). By reading all three pass.
- Unused imports and dead code were looked for by name only.
