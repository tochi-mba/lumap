# Batch 2: merge notes for the proving lane

Branch `integrate`, from `bb2517df`. **Nothing here was built, checked by cargo or run in Rust.** What
ran after the last merge: `todo.py check` (well formed, 524 tasks), `check_site.py` (passed), the site and
remote page tests (`node --test`: 284 pass, 0 fail), the Python site tests (39, `OK`), and
`rustfmt --check` on the Rust files of every merge (clean, after `be7d00a8`).

No source file is over 1000 lines. Those with no room left: `state/command_bus.rs` 1000 (allowed: the gate
refuses more than 1000), `lumap-session/src/room.rs` 999, `editor/panels/mod.rs` 999,
`web/sync_tests.rs` 997, `state/ambient.rs` 996, `web/mod.rs` 995, `lumap-sources/src/source_set.rs` 993.

**Read number 9 first**: it is the one merge where Rust conflicted, and two lines in it are the merger's own.

## 1. site-says-how-to-get-past-smartscreen: `597d2869`

- Conflicts: none. Silent clashes: none (no Rust).
- Least sure of: nothing in the merge. The generated pages are stale: regenerate with `cargo xtask docs`.
- Run: `cargo xtask docs`, commit what it makes, `cargo xtask check-docs`, `cargo xtask check-site-docs`.

## 2. remote-links-that-do-not-bite: `4e1d2288`

- Conflicts: `CHANGELOG.md` only (two lines added at one place: both kept).
- Silent clashes: none. It shares no file but the changelog with the others.
- Least sure of: nothing in the merge.
- The plan warns of an uncommitted 22 to 23 change of `web/tests.rs` in the main checkout: keep 23.
- Run, in this order:
  - `cargo check -p lumap-control --all-features --all-targets`
  - `cargo nextest run -p lumap-control -E 'test(/no_get_runs|only_a_post/)'`
  - `cargo nextest run -p lumap-control --all-features`
  - `cargo clippy -p lumap-control --all-features --all-targets -- -D warnings`
  - `node --test tests/remote/*.test.mjs`, `cargo xtask docs`, `cargo xtask file-lengths`

## 3. osc-blackout-first-and-says-no: `98bc881e`

- Conflicts: `CHANGELOG.md` (all lines kept). `todo/osc-blackout-first-and-says-no.md`: the branch rewrote
  the to-do to what is left, the shared branch pointed "keys kept across restarts" at
  `secrets-leave-the-show-file-and-the-rules-panel`. The rewrite is kept, the pointer moved onto its
  item 6 (it was item 5 before), and the lead's note is kept with that number beside it.
- Silent clashes: none with 1 and 2.
- Least sure of: nothing in the merge.
- Run:
  - `cargo check -p lumap-control -p lumap-session -p lumap-app --all-features --tests`
  - `cargo nextest run -p lumap-session -p lumap-control --all-features --no-fail-fast -E 'test(/osc|flood|refus|game_s|owner_only|seek|controller_that|datagram|server_/)'`
  - `cargo nextest run -p lumap-app --all-features -E 'test(/osc|every_address|the_reader_finds|control_section|reference/)'`
  - `cargo xtask reference`, `cargo xtask docs`
  - `cargo clippy -p lumap-session -p lumap-control -p lumap-app --all-features --all-targets -- -D warnings`

## 4. make-the-show-gives-back-what-it-took: `3a3eb516`

- Conflicts: `CHANGELOG.md` only (all lines kept).
- Shared with 3 and merged by git, each read: `consent_keep.rs` (3 opens `say_instead` to `state`, 4 adds a
  line to `for_the_file`), `editor_ops.rs` (3 moves `poll_osc` out, 4 adds a line to `show_busy`),
  `mod.rs` (a module each; the field `taken` is in the one literal that builds an `Editor`).
- Read together: `/cue/stop` over OSC reaches `cue_stop`, so it gives the surfaces back too. `run_osc`
  empties the status line while a message runs; `cue_stop` and `give_back_surfaces` write nothing there.
  A stop runs before faders still waiting, which then land on surfaces already given back: the
  person's value stays, as it should.
- Found and fixed: `mod show_gives_back;` was not where rustfmt wants it (it came so from the branch).
  Commit `be7d00a8`, one line moved.
- Least sure of: the two-second rise sends each value to the feedback address every frame. A controller
  that echoes values back some frames late would send an older one, which counts as set by the person
  and stops the rise part way. Read, not seen; no test covers it.
- Run:
  - `cargo check -p lumap-session -p lumap-app --all-features --tests`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/show_gives_back/) | test(making_a_show_listens)'`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/music|new_show|party|undo|rule_tries|cue|versions|consent|beat/)'`
  - `cargo nextest run -p lumap-app --all-features -E 'test(/proof|music_tests|perform|mapping/)'`

## 5. a-show-that-will-not-open-says-so: `f0e64225`

- Conflicts: none.
- Shared with 3 and 4 and merged by git, each read: `lumap-app` `frame.rs` (3 in
  `poll_osc_and_game_dev`, 5 in the `StartPageCtx` literal), `frame_actions.rs` (4 in saved and exported
  spots, 5 one line higher up), `state/mod.rs` (the new fields of 4 and 5 are all in the struct and in its
  one literal), `docs/reference/troubleshooting.md` (different sections).
- Read together: every write of 5 still goes through `for_the_file`, so 4's own levels reach the show's
  file, the autosave and the versions. The editors 5 opens are new ones, so they hold nothing of a made
  show. `put_opened` calls `adopt_services`, which carries 3's count of refusals along.
- Least sure of: see 9.
- Run:
  - `cargo check -p lumap-core -p lumap-session -p lumap-app --all-features --tests`
  - `cargo nextest run -p lumap-core --all-features -E 'test(/private_parts|malformed/)'`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/newer_file|two_windows|versions|private_here/)'`
  - `cargo nextest run -p lumap-app --all-features -E 'test(/not_opened_tests|opening::tests|autosave_tests|newer_file_tests|startup_tests|start_page_tests|core_tests|versions_tests|shortcut_tests|playlist/)'`
  - `cargo nextest run -p lumap-app --all-features -E 'binary(cli_versions) + binary(cli)'`
  - `cargo xtask docs`, then clippy for the three crates

## 6. roomfx-tesla-arcs-stop-flickering: `a71a3745`

- Conflicts: none. Silent clashes: none; it shares only `CHANGELOG.md` with the others.
- `crates/lumap-session/src/room.rs` is at 999 of 1000 lines. The `real_dt` lines are as the branch has them.
- With `roomfx-clocks-and-raw-masks` (first batch, read merged with `prove` at `042cb252`): `real_dt` comes
  out once in the struct, once in its default and once in the literal in `light_fx.rs`; `real_step` and
  `people_step` both stay.
- Least sure of: that same pairing, as it only exists once the lane merges both.
- Run:
  - `cargo check -p lumap-vision -p lumap-session --all-features --all-targets`
  - `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/light_fx|moments_tests|big_moment|signals/)'`
  - `cargo clippy -p lumap-vision -p lumap-session --all-features --all-targets -- -D warnings`, `cargo xtask docs`
  - `cargo test --release -p lumap-vision arcs_frame_time -- --ignored --nocapture`

## 7. release-needs-a-person: `86554b4a`

- Conflicts: `CHANGELOG.md` only (all lines kept). Silent clashes: none (no Rust).
- `python3 -m unittest discover -s tests/site -p "test_*.py"` after the merge: `Ran 39 tests in 2.842s`,
  last line `OK`. `ci.yml` and `release.yml` load as YAML. Nothing ran on GitHub.
- Least sure of: nothing in the merge. What the owner has to do on GitHub first is in its plan.
- Run: that same command.

## 8. looks-sharp-and-unstretched: `b9b8bbed`

- Conflicts: `CHANGELOG.md` only (all lines kept). Silent clashes: none; it shares no other file.
- **Pictures only the lane can make again** (none was touched here):
  - golden: `tests/golden/looks.main.png`, its Edge chase tile and nothing else
  - `docs/images/looks/edge-chase.png` (`render_look_previews` writes every look: commit only this one)
  - `docs/images/welcome.png` and its copy `site/images/welcome.png` (`render_doc_screenshots` writes many:
    commit only these)
- Least sure of: nothing in the merge.
- Run:
  - `cargo check -p lumap-sources --tests && cargo clippy -p lumap-sources --tests -- -D warnings`
  - `cargo test -p lumap-sources generator:: && cargo test -p lumap-sources shape::`
  - `cargo test -p lumap-app a_look_preview_takes_the_shape`
  - `cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`: refuse the change
    if *NeonSubway, fitted to a 16:9 wall* is over 8 ms or more than 4 ms over plain *NeonSubway*, or *the
    glow alone* is over 1 ms
  - `WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 cargo test -p lumap-render --test golden`: expect only
    `software_matches_goldens` to fail, only `looks.main`, only the Edge chase tile; anything else: stop
  - `UPDATE_GOLDENS=1 cargo test -p lumap-render --test golden software_matches_goldens`, look, commit
  - `cargo test -p lumap-render --test parity_all_content`
  - `cargo test -p lumap-sources -- --ignored render_look_previews`,
    `cargo test -p lumap-app -- --ignored render_doc_screenshots`, `cargo xtask docs`

## 9. autosave-failing-does-not-retry-every-frame: `b5de64d5`

Merged by commit, `cb29932d`. `7e555b53` (a playlist's rounds) is not in.

Conflicts:

- `CHANGELOG.md`, `todo/files-written-off-the-draw-thread.md`: both sides kept.
- `state/keep.rs`, `write_kept`: 9 took the function apart, 5 had one condition in the old body. 9's shape
  is kept, and 5's condition is now in `put_live_into_autosaves`: the autosave that was opened in place of
  a broken show is passed over, beside the show **and** in `safety-copies`.
- `state/session.rs`, `give_up_autosaves`: 5's rule first (nothing is deleted while the show's file does not
  open), then 9's `own_copies`.
- `state/versions.rs`, `write_show`: 5's condition (`must_be_kept`) with 9's `save_at_once` and `save_words`.

Silent clashes, found by reading and changed in the merge:

- `write_show`: a file that does not open is saved through `keep_around` during a show too (5), where 9's
  patient `save` would have held the picture for up to 750 ms. That closure now tries once in a show.
- `hold_opened_autosave`: 5 read the autosave again, as `autosave_adopted` held only its mark. 9 keeps the
  text read before it was opened, so that text is now taken over. Read again, work another window
  wrote in between would have counted as what was opened, and a save would have deleted it.

Silent clashes, read and left as they are:

- **An autosave opened from `safety-copies` leaves new edits nowhere to go while the show's folder fails.**
  9 lets the card of 5 offer the copy in `safety-copies` when a drive or share is gone. That copy is then
  held (5), so `keep_in_own_folder` refuses to write over it, and beside the show nothing can be written. No
  work is overwritten, and the notice says at once that the work "is not kept anywhere" and to use Save As.
  But 9 promises a copy in that case. Neither plan names it, and no test covers it. For the lead to decide.
- When the opened autosave is beside the show and the folder will not let it move, the edits now go to
  `safety-copies`; 5's sentence (`OPENED_HELD`) comes only when all 20 set-aside names are taken, which is
  what 5's test sets up.
- *Quit without saving* while the show's folder is away keeps the copies, as the file does not load (5). The
  table in 9's plan says nothing is offered after it. The careful side was kept.

Every function both changed was read whole after the merge: `write_and_adopt`, `give_up_autosaves`,
`make_way_for_autosave`, `recover`, `write_kept`, `write_show`; and `hold_opened_autosave`,
`drop_opened_autosave`, `drop_autosave`, `write_autosave`, `write_safety_copy`, `keep_in_own_folder`,
`recoverable` with them. The new fields of 4, 5 and 9 are all in the one literal that builds an `Editor`.

Least sure of: `write_show` (the `said` closure used in two places, once inside another closure), and the
first point left above. No test covers the opened copy in `safety-copies`, nor the single try in a show for a
file that does not open.

- Run:
  - `cargo clippy -p lumap-core -p lumap-sources -p lumap-session --all-features --all-targets -- -D warnings`
  - `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/safety_copy|autosave|two_windows|save_as|keep|private_here|takes|unused|versions/)'`
  - `cargo nextest run -p lumap-core --all-features -E 'test(/project::save/)'`
  - `cargo nextest run -p lumap-sources --all-features -E 'test(/sharing_violation/)'`
  - `cargo clippy -p lumap-app --all-targets -- -D warnings`, its `autosave_tests`, then `cargo xtask docs`
  - `cargo nextest run -p lumap-session --all-features -E 'test(/safety_copy|keep_tests|private_here/)'`, as
    root and as an ordinary user
  - then all of 5's commands again: the two are one change now

## When this meets the first batch

A trial `git merge-tree` of this branch (at `b5de64d5`) with `prove` (at `042cb252`) conflicts in
`CHANGELOG.md` alone: keep every line of both. Git merges these by itself: `room/light_fx.rs` and
`room_fx/light_kit.rs` (read, see 6), and `CONTRIBUTING.md`, `docs/ambient/after-a-restart.md`,
`docs/design/looks.md`, `docs/design/room-effects.md`, `docs/interactive/phone-remote.md`,
`docs/perform/control.md`, `docs/reference/troubleshooting.md` and `site/index.html` (not read merged).
`docs-dead-labels-and-the-list-that-excuses-them` is in that batch and makes `check-docs` stricter, and
these pages were written before it: run `check-docs` after merging both.

## The whole batch, in order

1. `cargo check -p lumap-core -p lumap-vision -p lumap-sources -p lumap-render -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets`
2. `cargo nextest run -p lumap-core --all-features -E 'test(/private_parts|malformed|project::save/)'`
3. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/safety_copy|autosave|two_windows|save_as|keep|private_here|takes|unused|versions|newer_file/)'`, as root and as an ordinary user
4. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/osc|flood|refus|game_s|owner_only|seek|controller_that|datagram|server_/)'`
5. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/show_gives_back|making_a_show_listens|music|new_show|party|undo|rule_tries|cue|consent|beat/)'`
6. `cargo nextest run -p lumap-session --all-features --no-fail-fast -E 'test(/light_fx|moments_tests|big_moment|signals/)'`
7. `cargo nextest run -p lumap-control --all-features --no-fail-fast`
8. `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`
9. `cargo nextest run -p lumap-sources --all-features --no-fail-fast -E 'test(/generator::|shape::|sharing_violation/)'`
10. `cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/not_opened_tests|opening::tests|autosave_tests|newer_file_tests|startup_tests|start_page_tests|core_tests|versions_tests|shortcut_tests|playlist/)'`
11. `cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/osc|every_address|the_reader_finds|control_section|reference|proof|music_tests|perform|mapping|a_look_preview_takes_the_shape/)'`
12. `cargo nextest run -p lumap-app --all-features -E 'binary(cli_versions) + binary(cli)'`
13. `cargo clippy -p lumap-core -p lumap-vision -p lumap-sources -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`
14. `cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs` (the limits are in 8)
15. `cargo test --release -p lumap-vision arcs_frame_time -- --ignored --nocapture`
16. `WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 cargo test -p lumap-render --test golden`, then, if only the Edge chase tile differs, `UPDATE_GOLDENS=1 cargo test -p lumap-render --test golden software_matches_goldens`, then `cargo test -p lumap-render --test parity_all_content`
17. `cargo test -p lumap-sources -- --ignored render_look_previews`, `cargo test -p lumap-app -- --ignored render_doc_screenshots`; commit only the three pictures named in 8
18. `cargo xtask reference`, then `cargo xtask docs`; commit what they write
19. `cargo xtask check-docs`, `cargo xtask check-site-docs`, `cargo xtask file-lengths`
20. `python3 -m unittest discover -s tests/site -p "test_*.py"`, `node --test tests/site/*.test.mjs tests/remote/*.test.mjs`
21. `cargo xtask ci`

## The merge's reading 2026-12-22

By somebody who did not make the merge. Read, not built and not run. First merged, without conflicts:
`3268a298` and `3d8d947e` (the last readings of 4 and 5). Then `b5de64d5` was read: the three resolutions,
each function they touch whole, and the callers in `lumap-app` (`could_not_save`, `perform_without_saving`,
`handle_close_request`, `open_autosave_of`). The lines change 9 adds and removes were compared by script
with those the merge adds and removes, in six files of `state/`: no line of either side was lost, so
nothing was restored. No Rust was changed.

Changed: one sentence of `docs/reference/troubleshooting.md`. It said *Quit without saving* always deletes the
autosave; it is kept while the show's own file does not open. `cargo xtask docs` rebuilds the site.

**a. `write_show`: sound.** The single try is reached only in a show and only for a file that does not open;
a healthy or held file takes the branch above it, also with one try. No save is skipped without a word:

- no copy could be kept: the save does not run, and Ctrl+S saves the show under a new name beside the show
  opened last (`save_live`); the lab and *Put it back* get the refusal as words;
- the copy is kept and the one try fails: the error is shown, the show stays unsaved, the broken file and its
  copy both stay, and the next Save makes no second copy.

**b. `put_live_into_autosaves`: right in both places.** Passing over the opened autosave leaves its bytes as they
are; it deletes nothing. What was changed live then goes into this editor's own autosave when there is one, else it
is in memory only: the show counts as unsaved, and "what was changed live was not saved" is said.

**c. `hold_opened_autosave`: right.** `recover` reads the text before it opens the file, so what another window
writes later differs, and `drop_opened_autosave` leaves it. A text that could not be read is never deleted.
`give_up_autosaves` returns before `own_copies` is asked. All deletes of a save come after `write_show`
returned, so after the file was flushed and renamed.

Change 9's loss table through the merged code. The rows not named here hold as written.

- *Closed with Quit without saving*: **broken when the show's folder is away or its file does not open**. The
  copies stay and are offered again. The safe direction, and change 5's rule. In a read-only folder the
  file still opens, so the row holds there.
- *Folder still away at the next start*: better than the row says. Started with the show, lumap now shows the
  card, which offers the copy in `safety-copies`. From inside lumap it is still only a message.
- *Folder fails before the show* and *in the show*: **broken when the open show came from the copy in
  `safety-copies`**: later edits are in memory only. Said at once outside a show; the lead decided to
  leave it for a to-do.

Change 5's cases all hold: a damaged, newer or missing file, a held file, the opened autosave set aside, all 20
names taken, another window's newer work, *Quit without saving*, Save As.

Can wait, for the to-do list (nothing here is new with the merge):

- `versions.rs`, `write_whole`: keeping the copy of a file that does not open is done on the draw thread, also in a
  show, and sleeps up to 150 ms when the new copy is held by another program. Only when a person presses Save
  on such a show. It is change 5's, and missing from change 9's list of what still writes on the draw thread.
- Outside a show, `keep_around` runs `save` twice for a healthy file, so a file that stays held holds the
  window for up to 1.65 s (0.15 looking again, then 0.75 twice). An ambient scene on the wall stands still that long.
- No test covers: the opened copy in `safety-copies` (passed over by `put_live_into_autosaves`, not written over
  by `keep_in_own_folder`), and the failed single try in a show for a file that does not open.
- `todo/autosave-failing-does-not-retry-every-frame.md` still says nobody hears of the copy while the folder is
  away: true now only for a show opened from inside lumap.

Most likely not to compile: `write_show` (`said`, a closure whose argument type is inferred, used in two places);
`put_live_into_autosaves` (`auto` moved into `autosave_adopted` in one arm of a match on a call that borrowed
it); `make_way_for_autosave` (`take().zip(went)` with the nested pattern).

## Lint reading 2026-12-22

Read against the lint gates only, from `bb2517df` to `00122e82`. **No cargo was run**: only `rustfmt --check` on
every changed Rust file, `scripts/todo.py check`, `scripts/check_site.py` and searches of the added lines.

Fixed (no change in what the code does):

- `docs/plans/todo-list-consistency-2026-12-22.md:333`: the one em dash in the tree (`check-em-dashes`).
- `crates/lumap-core/src/project/save.rs:24` (`SAVE_TRIES`), `crates/lumap-session/src/state/session.rs:245`
  (`own_copies`) and `:664` (`make_way_for_autosave`), `crates/lumap-vision/src/room_fx/arcs.rs:227`
  (`HAND_SURE`) and `:417` (`GAP`): the docs of a public item linked to one that is not exported
  (`rustdoc::private_intra_doc_links`). Now plain code.
- `crates/lumap-control/src/web/links_tests.rs:131`: `super::` on a name the glob import has (`unused_qualifications`).
- `crates/lumap-session/src/room/light_fx.rs:297`: `from_secs(3600)` is `from_hours(1)`
  (`clippy::duration_suboptimal_units`).
- `crates/lumap-vision/src/room_fx/arcs_tests.rs:210` to `:212`: `i % n == 0` on a `usize` is `is_multiple_of`
  (`clippy::manual_is_multiple_of`). Probable, not certain: the lint passes over a type it is not sure of.

Left for the lane: no lint was found that needs a real code change. The generated pages (`cargo xtask reference`,
`cargo xtask docs`) were not made again or compared, as that needs a build.

Could not be judged without a compiler:

- `clippy::too_many_lines`: `a_role_link_sets_its_cookie_and_the_server_holds_it_to_the_role`
  (`crates/lumap-control/src/web/sync_tests.rs:313`) counts 100 lines by a script, and 100 is the most allowed.
- `clippy::type_complexity`: the return type of `named` in
  `crates/lumap-app/src/editor/panels/steps/osc_addresses_tests.rs`, about 290 of 300 by hand.
- `clippy::nonminimal_bool`: `!settled && !(ending && ...)` in `crates/lumap-session/src/state/keep.rs:142`. The same
  shape stands in `film_try.rs:247`, so it was left.
- `clippy::explicit_auto_deref`: `&mut **src` in `crates/lumap-sources/src/source_set.rs:284`, the only one in that crate.
- Unused imports and dead code were looked for by name only: a trait import or a name used in another place
  under the same spelling is not caught. What does not compile hides every lint after it.
