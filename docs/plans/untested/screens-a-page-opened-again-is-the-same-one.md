# screens-a-page-opened-again-is-the-same-one

Written 2026-12-22, not built or run (only `rustfmt --check`). A page opened where an earlier
page's screen was uses that source again, once no surface shows it any more.

## Files changed

- `crates/lumap-session/src/state/window_remote/pages.rs`: `Pages::was_on` (screen -> show and
  surfaces, in memory only), `Editor::earlier_page`, and `step_opening` / `page_is_on` use them.
- `crates/lumap-session/src/state/screens.rs`: the body of `put_screen_on_surfaces` is now
  `put_screen_over` with one more argument, the source to use again. The public function passes
  `None`, so the picker does what it did.
- `crates/lumap-session/src/state/window_remote/tests.rs`: two tests and three helpers of the rig.
- `docs/design/screens.md`, `CHANGELOG.md`.

Whether a page is opened, and who is asked, is not touched: this runs after the window is there.

## Tests written

`WGPU_BACKEND=vulkan cargo nextest run -p lumap-session --all-features -E 'test(/window_remote::tests::/)'`

- `a_page_opened_again_on_its_surface_uses_its_earlier_screen_as_it_was_set`: `open_page_here`, a
  name and settings by hand, other content on the surface, `open_page_here` again: one screen
  listed, set as before, and one undo gives the project as it was and closes the page. Without the
  change there are two screens.
- `a_page_never_takes_a_screen_that_a_surface_still_shows`: pages opened straight over each other
  use two screens in turn (without the change the third makes a third), and a screen that another
  surface shows is not taken.

Also: `cargo clippy -p lumap-session --all-features --all-targets -- -D warnings`, and the neighbours
`-E 'test(/state::screens/)'`.

## To check by hand in the app

On Windows: open a page on a surface, rename it, put a picture on the surface (the page closes),
open another page there. The content list has one screen, with your name. Undo: the picture is back
and the browser window closes.

## To check on the real rig

The same, looking at the wall: the new page shows, and not a last picture of the old one.

## Least sure of

- Whether the reused source shows the old page's last picture for a moment. A source nothing shows
  is detached by `tick_screens` and goes black when it is next polled, but `reset_for_new_attachment`
  itself does not clear the picture (**Choose again** is the same). The old picture was on this very
  surface before.
- (Second reading: there was a line here that cues naming the source would show the new page. A cue
  cannot choose what a surface shows, and an entry anything else in the show uses is now left alone.)
- The second test puts three pages over each other and trusts the fake browser and window list with
  windows 21 to 24, all of process 5.

## Left on the to-do

- The to-do says the list grows after closing a page. It does not after **Take off** or Undo: both
  remove the source. It grows when other content or another page is put on the surface.
- A page opened straight over one that is still on uses a second entry, and the two then take
  turns. Using the one that is showing would leave Undo with nothing to go back to (the show would
  not have changed), so the page would stay open.
- After lumap is started again it no longer knows which surface an unused screen was on, so
  entries left in a saved show stay until they are deleted.

## Second reading

2026-12-22, by an agent that did not write the change. Read against the source; nothing was built
or run but `rustfmt --check` and `scripts/todo.py check`.

**Verdict: ready for the lane**, with the additions below, and only if the lane runs the two undo
tests named under "Commands" before it lands.

Fixed:

- `window_remote/pages.rs`, `earlier_page` and the new `show_names`: the change looked only at
  surfaces. Pictures that take turns, a room view, an ambient piece or layer, a follower, a cue
  value, a rule and a MIDI or camera mapping can also name a source, so a page could have come up
  on another wall inside "one after another". An entry that anything names is now left alone:
  `Project::source_in_use`, then whether `Project::forget_id` changes more than the list.
- `window_remote/tests.rs`: `a_page_never_takes_a_screen_that_the_show_still_names` (turns, a cue).
- `screens.rs`: the comment on `put_screen_over` says the same.
- `docs/design/screens.md`, `CHANGELOG.md`: one sentence each. They promised it for every page
  opened again and named a rate, which nothing in the app sets.
- `todo/screens-no-page-left-open-after-closing.md`: point (4) left out the page a person stopped.
- This sheet: the line about cues.
- New to-do: `screens-take-off-goes-back-to-what-was-there-last`.

Checked by reading:

- **Undo.** Before and now it is one `edit_named`: the show is cloned, changed and recorded whole as
  one `Snapshot`. One Undo puts back the entry (name, program, rate, pointer) and what the surface
  showed, with its fit. There is always a step, since the surface did not show the entry before.
  The address was never kept. A pointer moved live after the page came on stays, by the rule in
  `undo_live.rs`, as for every source. Redo leaves the entry waiting, as before the change.
- **Another show.** `was_on` holds `session_id`, which every `Editor` gets anew from a counter, so
  New and Open never match. Save As keeps the editor, and the memory is still right.
- **An id used again after a delete.** Another page writes `was_on` anew. A window from the picker
  writes `page = false` in `remember_shared`, so `shared_here(..).page` refuses it. The two
  exceptions (the lab shared it, or `this-computer.toml` could not be written) also need the
  screen to be off every surface; not worth code.
- **Consent.** `open_page_here`, `start_page`, `may_open_on` and the question are not in the diff.
  A yes to work a window is held to its window and program, not only to the entry, so an old one
  does not reach the new page; phones' pictures are thrown away when the window changes.
- Names, types, borrows, visibility, argument count (7 of the 8 `clippy.toml` allows), file lengths.

Does each test fail without the change?

- `a_page_opened_again_...`: yes, the second page would get another id.
- `a_page_never_takes_a_screen_that_a_surface_still_shows`: yes, at the third page.
- `a_page_never_takes_a_screen_that_the_show_still_names`: passes without the whole change, and
  fails without `show_names` (only the surfaces looked at): the page would get `first` back.

Not decided by reading:

- **Take off** on a page that uses its earlier entry deletes that entry, with the name given by
  hand. Before, it deleted the new entry and the named one stayed. Undo brings it back.
- An entry that was covered by itself stays covered for the next page, which then comes up black
  until it is uncovered. The safe way round, but new.
- The last picture of the old page, as the writer says.

Commands:

- `WGPU_BACKEND=vulkan cargo nextest run -p lumap-session --all-features -E 'test(/window_remote::tests::/) | test(/state::screens/) | test(/undo_live/) | test(/reconcile/)'`
- The undo tests: `a_page_opened_again_on_its_surface_uses_its_earlier_screen_as_it_was_set` and
  `undo_another_show_and_lumap_closing_each_close_the_page_too`, both in the first filter.
- `cargo clippy -p lumap-session --all-features --all-targets -- -D warnings`
- `cargo xtask docs`, then commit `site/docs/design/screens.html` and `site/docs/search.json`: the
  guide changed and its pages were not made again.
