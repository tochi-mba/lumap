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
  `the_canvas_has_a_name_and_tab_goes_from_it_to_the_handles`,
  `tab_stops_at_the_canvas_before_it_chooses_a_corner` (second reading)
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

## Second reading

2026-12-22, by an agent that did not write it. Read against egui 0.37.0, egui_kittest 0.37.0 and
the callers. Nothing was compiled or run; `rustfmt --check` on the changed Rust files is clean.

**Verdict: ready to build.**

Fixed:

- `editor/canvas.rs`: a Tab coming from the button before the canvas gave it the keyboard and, in
  the same frame, was taken again by `tab_to_next`, which chose the first corner. The ring never
  stood round the canvas, against what `docs/design/canvas.md` says. The frame in which the canvas
  gains the keyboard no longer counts as `Here`. The writer's test gave the focus directly and
  could not see it; `tab_stops_at_the_canvas_before_it_chooses_a_corner` presses the real key, and
  then `B`, to show that Blackout's key works once a corner is chosen.

Checked:

- **Output windows.** `handles::interact` has two callers, `canvas.rs` and `outputs.rs`, and
  `Keyboard::Here` is set in `canvas.rs` only; each window has a `HandleState` of its own, never
  copied. Without `Here`, `Free` is the old `keys_free == true` and `Elsewhere` the old `false`
  (the default too), so every branch of `tab_to_next` is as before.
- **No ring on a projector.** Output windows are viewports of their own (`from_hash_of`), and both
  hooks of the plugin give up unless the viewport is `ROOT`. Only where egui embeds a window in
  the editor's (no native child windows) is there one viewport, and then it is on the laptop.
- **Menu key.** egui works through the pointer events of a frame in order: the press takes the
  widget hit at the new position (last frame's rectangles), the release finds the button down, not
  moved and 0 s old, so it is a click; `secondary_clicked` and `Popup::context_menu` follow. The
  hook runs before the input is read. winit's `ContextMenu` key arrives as `Key::Menu`.
- **Keys.** `shortcuts.rs` has no `Key::Menu` and no Alt+arrow. `move_keys` is not called on a
  locked card, which is every card in a show. egui moves the focus with plain arrows only, so
  Alt+arrows leave it on the cue. The canvas's Tab filter lets Escape through, is set only while a
  corner can be chosen, and not in a show. Choosing a corner gives the keyboard up.
- **Undo.** The move is `Editor::move_cue`, one `edit_named("Reorder cue")`, as from the menu.
- **Colour.** The ring is `TEXT`; no colour was added.
- **`storyboard.rs`.** Three places, each a line or two; the import is split over lines, which may
  meet the other crew's import in a merge.
- **`docs/reference/shortcuts.md`.** The generator is `editor/docs_reference.rs`, not xtask. Its
  rules, repeated in a script over `SHORTCUTS`, give the tables of the page byte for byte.

Doubts, none of which stops a build:

- Any focused control, the canvas included, keeps `B` and the other plain keys from acting
  (`shortcuts.rs`, `typing`). That is older than this change, but the ring and the menu key invite
  people to leave a button focused in a show. Worth a to-do of its own.
- The menu key's row in the live keys test is pressed with nothing focused, so it does not show
  that a menu opened in a show offers no edit. By reading, it opens what a right-click there does.
- `theme/focus.rs`, `focused`: before a pass egui answers with the rectangle of the pass before
  the last, so a menu key pressed while a list scrolls can land beside the widget.
- Widgets with a focus line of their own (`panels/mod.rs:928`, `output_pill.rs:497`,
  `first_light/pick.rs:256` and others) now have two. Look at them when the pictures are redone.

Not of the never-written-first kind: it touches the canvas's keys, not Blackout, the live keys or
what an output window draws. The lane should still run `live_keys` and `handle_drag` with it.
