# xtask-finds-code-nothing-calls

Written 2026-12-22 by reading. Nothing here was compiled or run. The command exists;
`cargo xtask ci` and the workflows do not call it.

## Files changed

- `xtask/src/uncalled.rs` (new): `cargo xtask check-uncalled`. Its module docs say what counts as a
  use, what it misses and what it may name wrongly.
- `xtask/src/uncalled_tests.rs` (new).
- `xtask/src/main.rs`: the module line, one match arm, the usage text.
- `xtask/src/prints.rs` (`production_lines`) and `xtask/src/docs_labels.rs` (`cooked`,
  `skip_char_literal`): `pub(crate)`, so they are used instead of written again. Nothing else in
  them changed.
- `CHANGELOG.md`, and the to-do, rewritten to what is left.

## Tests written

`cargo nextest run -p xtask -E 'test(/uncalled/)'`

- `a_used_item_passes_and_an_unused_and_a_test_only_one_are_named_with_their_lines`
- `a_tree_without_crates_has_nothing_to_name`
- `every_kind_of_item_is_looked_at_and_what_is_not_public_is_left_to_the_compiler`
- `offering_a_name_again_or_importing_it_is_not_a_use`
- `a_field_a_comment_a_plain_string_and_a_second_declaration_are_not_uses`
- `a_type_that_only_its_own_impl_names_is_unused_and_the_trait_it_has_is_used`
- `what_is_used_in_a_way_that_is_easy_to_miss_is_left_alone`
- `quotes_and_braces_in_literals_do_not_hide_the_code_after_them`
- `a_file_only_tests_declare_is_test_code_and_so_is_what_it_declares`
- `a_trait_whose_impl_names_its_type_on_the_next_line_is_used` (second reading)
- `a_field_and_a_variant_only_tests_have_do_not_hide_the_code_after_their_type` (second reading)
- `code_that_is_also_built_for_others_than_tests_is_a_caller` (second reading)
- `an_example_a_build_script_and_xtask_are_callers_and_are_not_looked_at`

Because two gate files were touched (visibility only), also the rest of xtask:
`cargo nextest run -p xtask`, and `cargo clippy -p xtask --all-targets -- -D warnings`.

Then the command itself, which should fail with a list: `cargo xtask check-uncalled`.

## To check by hand in the app

Nothing: it is not in the app.

## To check on the real rig

Nothing.

## Least sure of

- **How many it names today: about 500** (507 at commit `5e42214`): about 450 functions, 35 types
  and 20 constants, of 12,732 public items. By crate: sources 163, session 133, core 95, vision 66,
  control 28, render 17, app 5. The number is from a throwaway Python copy of the same rules, not
  from the Rust, so it cannot be known until the command runs: where the two differ in a small rule
  (how a string or a macro is read) the count moves, and other branches add and remove items. It is
  more than the review's 356; how that review counted is not written down.
- Whether all of those are truly uncalled. Every other line that holds a named word was printed and
  most were read: they were imports, fields, strings and Unity or Godot code in strings, and none was
  a call. Nobody opened the items one by one. About 55 are fakes for tests.
- The five in lumap-app (`ghost_overlay.rs`, `theme/primitives.rs`) already carry an
  `allow(dead_code)`: the compiler names the rest of that crate itself, because it is a program.
- Where a compiler may disagree: `strip_suffix(&['b'])` on a `&[char]`;
  `KINDS.iter().chain(&["mod"])` with `strip_suffix(kind)` on a `&&str`; the borrows of `modules`
  in `test_files`.
- Clippy's pedantic lints on `code` (length, the inner `match`) and `test_files`.
- `production_lines` counts braces. It is given text with literals and comments already taken out,
  so a brace in a string cannot mislead it. A `#[cfg(test)]` on a struct field makes it skip too
  much; there are four today, handled since the second reading (below).
- `#[cfg(any(test, feature = "test-sandbox"))]` counts as production (`room_stage`).
- Time: about 1,800 files; the Python copy took under ten seconds. Not measured in Rust.

## Left on the to-do

Wiring it into `ci()` with the list of allowed items and their reasons, built and reviewed, then
that list a crate at a time. The to-do says how.

## Second reading

2026-12-22, by a reader who did not write it. Nothing was compiled or run with cargo. Checked by
reading, by `rustfmt --check`, and with a new Python copy of the rules, made from the Rust text,
that ran over the tree and over the tests' own small trees. It says how the rules behave, not
that the Rust compiles.

**The writer's three doubts, against the standard library's source.** All are accepted.

- `[char]::strip_suffix(&['b'])`: it takes `&P` where `P: SlicePattern<Item = T>`, which
  `[T; N]` has.
- `KINDS.iter().chain(&["mod"])`: both sides give `&&'static str`, and `&&str` is a `Pattern`
  with a reverse searcher, so `strip_suffix(kind)` is too.
- `test_files`: `modules` holds `&String` borrowed from `files`; `tests` holds clones.

`code()` is 65 lines (the limit is the default 100). `main.rs`: the module line, the match arm and
the usage text sit cleanly beside `shelf` and `shelf_film`; `ci()` and the workflows are untouched.
`prints.rs` and `docs_labels.rs`: visibility only. `production_lines` takes out `#[cfg(test)]`
items and nothing else: comments, strings and test files are handled in `uncalled.rs`.

**Fixed.**

- `uncalled.rs`, `without_test_fields`: a `#[cfg(test)]` on a field made `production_lines` skip
  the rest of the struct and the whole `impl` after it, so what that `impl` calls would be called
  unused. There are four such fields (`features/prepared.rs`, `steps/try_hand.rs`), about 90 lines
  that were not read. No name on today's list came from it.
- `uncalled.rs`, `own_type`: `impl Paper` with `for Sheet` on the next line took the trait for the
  type, and could name a used trait. No such line in the tree today.
- `uncalled.rs`, module docs: what `cfg(any(test, ...))` counts as.
- `uncalled_tests.rs`: three tests; the folder is removed before anything is asserted; the literals
  test has one lone `'"'`, without which it passed with char literals unhandled.

**False accusations looked for on today's tree.** 507 of 12,734 public items are named.

- serde: no named item stands in any serde string (`default`, `with`, `skip_serializing_if`,
  `deserialize_with`). Such strings are kept as names, over several lines too.
- Methods of std traits, trait methods and `main` are not `pub`, so they are never looked at.
- Re-exports: another crate that uses the item writes its name, or the `as` in the `pub use` counts.
- Every other line of production code that holds a named word was printed and sorted by a script.
  All were fields, imports, or the item's own `impl`; none was a call. The writer's claim holds.
- `room_stage` (`test-sandbox`): its examples are callers and none of its items is named. Counting
  it as production is right.

**Does each test fail without its rule?** In the Python copy, 24 rules were taken out one at a
time, and each time a test that names the rule failed. `a_tree_without_crates_has_nothing_to_name`
only guards against an error on a missing folder.

**For the lead.**

- About 70 of the 507 are fakes and test doors: 52 in `fake.rs`, `fakes.rs`, `actioncam_fake.rs` and
  `testroom`, 16 more by name (`Fake...`, `..._for_test`). No other check knows such files; they go by
  `is_test_only_rs` and `#[cfg(test)]`. Do not make them test files there: what they call would
  then be named. Either list them with a reason, or let this check skip items declared in them.
- The `CHANGELOG.md` line stays: earlier developer commands have one, and it says that the gate does
  not run this. Take it out if you want the changelog to hold only what the gate runs.

Verdict: `ready for the lane`.
