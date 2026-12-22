# The sign-in words on Keep the room running, and a mended paragraph

Written, not built or run. No brightness changes here: those parts became to-dos.

## Files changed

- `crates/lumap-app/src/editor/panels/settings.rs`: the note under *Keep the room running* says the
  room comes back once somebody has signed in.
- `crates/lumap-app/src/editor/ui_tests/startup_tests.rs`: the test below.
- `docs/ambient/notifications.md`: two versions of one paragraph had been left one after the other;
  they are one again. `cargo xtask docs` has to be run for the site.
- `todo/`: the parent to-do points at its pieces, and eight new ones.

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
