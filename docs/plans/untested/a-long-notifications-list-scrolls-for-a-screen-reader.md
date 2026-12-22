# A screen reader reaches any app in a long Notifications list: written, not built or run

Written 2026-12-22 without compiling or running anything. The whole to-do.

What was read first: at the commit this was written on, the list was always drawn in its own
scroll area, also for eight apps or fewer, so the page never moved to any row. The "fixed for
eight or fewer" of the to-do is not on this branch, and with this change it is not needed: if it
turns up in a merge, keep the one scroll area. The ids of the choices did not depend on the
number of rows here; those of the plain labels (safety alert sources, *New*) did.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/notices.rs`: when a row takes an ask to be
  scrolled into view, the list goes to that row and the page goes to where the row will then be,
  in the same frame. Every row has ids of its own, made from the app's key.
- `crates/lumap-app/src/editor/ui_tests/notices_list_tests.rs` (new), one line in `mod.rs`.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. Site docs not regenerated: run
  `cargo xtask docs`.

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(/notices_list_tests/)'`

- `one_ask_brings_any_of_sixty_apps_into_view`: the last, the first and a middle app of sixty, one
  ask each, no filter; then a pointer picks *Words* for it.
- `an_app_keeps_its_ids_while_the_list_is_filtered`: sixty, eleven, one.

To run because their screen changed:
`cargo nextest run -p lumap-app --all-features -E 'test(/notices_tests|ambient_tests|a11y_tests/)'`

## To check by hand in the app

- The list looks as before: rows no further apart, the wheel scrolls the list and then the page.
- With Narrator on and more than ten apps listed, moving through the list keeps the row on screen.

## To check on the real rig

Nothing.

## Least sure of

- The sum in `bring_into_list` follows how egui 0.37 answers a scroll target (it measures by the
  clip rectangle, which is cut by the page's). A newer egui may change that; the first test sees it.
- That a screen reader sends "scroll into view" at all while moving through rows: it is the ask
  this to-do names, and other asks (focus) are not touched.
- An open choice's three options are inside their row, so an ask for one of them also centres the
  row. The menu should follow it.
- That "Program 45" is the only plain label with that text once it is a safety alert source.

## Left on the to-do

Nothing, once the tests pass.

## Second reading

Read 2026-12-22 by an agent that did not write it, against the source of egui 0.37.0, egui_kittest
0.37.0 and accesskit 0.25.2. Nothing was built or run. `rustfmt --check` passes on both Rust files.

**The sum in `bring_into_list` is right.** egui's `Prepared::end` (`containers/scroll_area.rs`) sets a
centred target to `middle - content top - clip height / 2`; the item spacing counts as nothing for
`Align::Center`. The code gives it `rows top + to + clip height / 2`, so the list ends at `to`:

- List off the page: the clip height is negative, in both places, and cancels out.
- List partly clipped: the same, whatever is left of it. `to` itself is worked out from `shown`, the
  whole height of the list, not from what the page leaves of it.
- Everything fits: `most` is 0, so `to` is 0, the list stays and only the page moves.
- `shown.top()` is the offset the rows were drawn with, so `rect` moved by `shown.top() - to` is where
  the row is on the next frame. Both scroll areas take their new offset at the start of that frame.
- It holds while the scroll areas' `content_margin` is zero (egui's default; nothing in lumap sets it).

**An open choice's menu.** The menu has a scroll area of its own that uses the ask up. The event is
gone from the list of events all the same, so the count drops and the row is centred; the menu
follows its button on the next frame.

**Nothing changes for a sighted person.** `max_height(280.0)` stays, `show` is `show_viewport` without
the second argument, and the scope round a row adds no space of its own. Both new scrolls run only
when a row used up an ask.

**Ids.** `key` is the key of the map the list is read from, so no two rows share one. Two apps may
show the same name and still have different keys. The list is drawn in one place.

**The tests** send a real `Event::AccessKitActionRequest` with `ScrollIntoView` for the node, through
`Node::scroll_to_me`, the event a screen reader's ask becomes. Without the change the page does not
move and the click misses, and the plain label's id counts from the top of the list: both should fail.
"Program 45" is the only label with that text: the Focus card has it as a text field's value.

**"Fixed for eight apps or fewer"** is on no branch here, nor on `claude/lumap-todos-1f7576` as fetched
today (c7650de): the only commits that touch `notices.rs` are da7a65c, 84645d7 and this one. If such a
fix turns up, keep this version of `list` and `row`, that is one scroll area for any number of apps,
and drop the branch that draws a few rows straight on the page: with both, a row's parent, and so
its ids, change between eight and nine. Keep that fix's tests; they should pass here.

**Fixed:** the line in `docs/reference/whats-new/0-16.md` moved from "Also new" to its own
`## New in 0.16.1`, before "Everything else". Other branches add the same heading: merge them into one.

**Doubts, none in the way:** several asks in one frame bring only the last into view (as in egui). The
site's pages are not regenerated (`cargo xtask docs`). Narrator itself was not tried.

Not of the never-written-first kind.

Verdict: **ready to build**.
