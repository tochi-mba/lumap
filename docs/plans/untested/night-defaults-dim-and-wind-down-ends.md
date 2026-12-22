# The sign-in words on Keep the room running, and a mended paragraph

Written, not built or run. No brightness changes here: those parts became to-dos.

## Files changed

- `crates/lumap-app/src/editor/panels/settings.rs`: the note under *Keep the room running* says the
  room comes back once somebody has signed in.
- `crates/lumap-app/src/editor/ui_tests/startup_tests.rs`: the test below.
- `docs/ambient/notifications.md`: two versions of one paragraph had been left one after the other;
  they are one again. `cargo xtask docs` has to be run for the site.
- `todo/`: the parent to-do points at its pieces, and nine new ones (the ninth from the second reading).

## Tests written

- `ticking_start_with_windows_puts_this_show_on_the_list_and_unticking_takes_it_off`: one more
  assertion, that the note names the sign-in.
  `cargo nextest run -p lumap-app ticking_start_with_windows_puts_this_show_on_the_list_and_unticking_takes_it_off`

## To check by hand in the app

- Menu, Settings, *Keep the room running* on a saved show: the note reads well and wraps.

## To check on the real rig

Nothing.

## Least sure of

- That the whole note is one label in the accessibility tree, as "Save the show first" is in the
  test beside it.
- That the note is still laid out when the settings window is short enough to scroll.

## Left on the to-do

Nothing: it is split, and the parent lists the pieces.

## Changelog line

The note under *Keep the room running* now says that somebody has to sign in to Windows before the room comes back.

## Second reading

Read, not built.

- The sentence: `system` is a `&'static str` and every branch gives a `String`. The section is drawn only
  where `StartWithComputer::system` gives a name, which is Windows alone, so Linux and macOS never show it.
  rustfmt is clean.
- The assertion: the note is one `ui.label`, so one node, and the words stand nowhere else in the settings.
  It fails without the change.
- The names check needs no line: the note is a whole sentence, longer than a name can be.
- The paragraph in `docs/ambient/notifications.md` holds against `feed.rs` (2 s, 4 s, 8 s, then missing after
  three stops), `notices.rs` (200 and 1000 characters) and `state/notify.rs`.
- The defaults: a missing `[night_mode]` loads `Default` (project/mod.rs:298) and a default one is not saved
  (`is_empty`), so flipping them would change old shows. That holds.
- Fixed in the to-dos: an hour held for a look does reach `tick_night_mode` (state/ambient.rs:356, 436), so
  the end of a hand-set wind-down must go by `known_hour()`; the one question could make Last Light brighter;
  *go away* has no end time; the dock's to-do lacked `web/dock.rs`; the companion's hush is a to-do of its own.
- Not decided, and written on both to-dos: whether a sleeping room lights by itself in the morning.
  `night-the-clock-does-not-wake-a-sleeper` now waits for `night-a-restart-does-not-wake-the-room`.
- Not confirmed: what the other crew's written change for the restart does in the morning; it is on no
  branch here.
- Watch: run `cargo xtask docs` and commit the site with it, before `check-site-docs`.

Verdict: ready for the lane
