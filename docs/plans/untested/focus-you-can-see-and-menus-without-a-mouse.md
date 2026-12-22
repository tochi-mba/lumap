# focus-you-can-see-and-menus-without-a-mouse

Written 2026-12-22. Not compiled, not run.

## Files changed

- `crates/lumap-app/src/theme/focus.rs` (new): one egui plugin, installed by `theme::apply`. It
  draws the ring round whatever has the keyboard (2 pt, text colour, 2 pt gap) and turns the menu
  key into a right-click in the middle of it. Main window only.
- `crates/lumap-app/src/theme.rs`, `theme/switches.rs`: installs it; the switches' own thin focus
  line goes.
- `crates/lumap-app/src/editor/panels/steps/cue_menu.rs`, `show.rs`, `storyboard.rs`: `Alt+Up` and
  `Alt+Down` on a focused cue, a status line, and *...* on the card.
- `crates/lumap-app/src/editor/canvas.rs`, `handles.rs`: the canvas's name and description; with a
  surface selected and the canvas focused, Tab goes to its handles. `keys_free` became `keyboard`.
- `crates/lumap-app/src/editor/panels/widgets.rs`: the two new rows of the cheat sheet.
- `CHANGELOG.md`, `docs/design/canvas.md`, `docs/perform/cues.md`, `docs/reference/shortcuts.md`
  (its two rows written by hand to match the generator). Site docs not regenerated.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/theme::focus::tests/)'`:
  `every_branded_widget_has_the_same_ring_while_it_has_the_keyboard`,
  `the_menu_key_opens_the_right_click_menu_of_what_has_the_keyboard`
- `cargo nextest run -p lumap-app --all-features -E 'test(/keyboard_tests/)'`:
  `tab_to_delete_for_good_shows_that_it_has_the_keyboard`,
  `alt_down_and_alt_up_move_the_cue_that_has_the_keyboard_in_both_views`,
  `a_cues_menu_opens_from_its_more_button_and_with_the_menu_key`,
  `the_canvas_has_a_name_and_tab_goes_from_it_to_the_handles`
- Three rows added to the live keys (they change nothing in a show):
  `cargo nextest run -p lumap-app --all-features -E 'test(/live_keys/)'`
- Neighbours to run with them:
  `cargo nextest run -p lumap-app --all-features -E 'test(/handle_drag|perform_menu|storyboard|switch_tests|every_control|a11y|shortcut|layout/)'`
- `cargo xtask docs`, then `cargo xtask check-docs` and `cargo xtask check-site-docs`.

The ring is looked for in the shapes the frame drew, not in a rendered picture.

## To check by hand in the app

- Tab through each workspace: the ring is whole at panel edges and in scrolled lists, and easy to
  see on the lime buttons. No picture was looked at.
- The cue list at its narrowest with a long cue name: *...* on the selected cue takes about 30 pt.
- A real menu key (tests send egui's `Key::Menu`).

## To check on the real rig

- With *Edit on the wall* on, no ring ever appears in a projector's window.

## Least sure of

- Nothing was compiled: signatures were read in egui 0.37 and the neighbours.
- That egui counts a pointer move, press and release in one frame as a right-click on a widget
  the pointer was not over before. Its interaction code reads so.
- The menu key leaves egui thinking the pointer is on the widget until the mouse next moves.
- A menu key sent through the lab is probably not turned into a click: the lab adds its events in
  a plugin of its own that runs after this one.
- The names `opening` and `middle` are taken to be unique on the Storyboard, as they are in the
  cue list.
- In a list that runs itself the status keeps saying at what time the cue plays now, instead of
  "Moved ... up".
- With a surface selected, Tab no longer goes past the canvas until `Escape` lets go. The
  description and the guide say so.
- Practice windows of their own (Wall Sim in its window) get no ring.

## Left on the to-do

More buttons on the other menus, Shift+F10 (needs `shortcuts.rs`), the menu key on a chosen
handle, border contrast and the 12 pt floor with their pictures, and the Storyboard's arrow keys,
which do nothing today.
