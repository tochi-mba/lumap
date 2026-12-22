# Snap to edges shows what it will do before it does it

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/canvas_menu/snap_preview.rs` (new): the button that says what a press would
  do, and the drawing on the canvas.
- `crates/lumap-app/src/editor/canvas_menu.rs`: the right-click item uses it; the canvas draws after the menu.
- `crates/lumap-app/src/editor/panels/steps/map_inspector.rs`: the result under *Shape* on the surface's card.
- `crates/lumap-session/src/scan/surface/snapping.rs`: the words before a press (`ahead`, `forecast`), how far
  each side goes (`by`), `tells`.
- `crates/lumap-session/src/state/objects_layout.rs`: `foresee_snap` (the checks and the choice, moved out of
  `snap_surface_to_edges`, which calls it) and `snapped_words`; `state/mod.rs`: one private field.
- `ui_tests/context_menu_tests.rs`, `scan/surface/snapping/tests.rs`, `docs/design/whole-room.md`,
  `tryout/snap-to-edges-on-the-real-wall.md`.

The edit itself, its one undo step and its name are as they were.

## Tests written

`cargo nextest run -p lumap-app snap_to_edges`

- `snap_to_edges_is_drawn_before_the_press_and_the_card_says_what_it_did`
- `snap_to_edges_is_greyed_out_with_the_reason_when_no_edge_is_near`

`cargo nextest run -p lumap-app a_surface_is_snapped_to_edges_from_its_menu` (it was there; the item's name
now carries the result, so it looks for the new names)

`cargo nextest run -p lumap-session snapping`

- `a_press_is_foreseen_without_a_change_and_told_until_the_next_one`
- `the_forecast_names_the_sides_how_far_they_go_and_why_others_stay`

## To check by hand in the app

- Right-click a surface on a scanned projector: the item's name fits the menu, and the menu opens without a
  hitch on a full-size scan (the answer is worked out once, on the window's thread, as a press does it).
- Point at the item: dashed sides, and "stays" or "on its edge" on the others, can be read over the photo.
- Tab to the item: the same drawing shows.

## To check on the real rig

- The try-out sheet `snap-to-edges-on-the-real-wall`: how many sides moved and how many should have. With
  *Edit on the wall* on, nothing of the preview may show on the wall.

## Least sure of

- How long the answer takes on a full-size scan: not measured. It is kept until the surface or its scan
  changes.
- That `Node::focus` in the UI test puts the focus on a menu item (`is_pointed` reads `has_focus`).
- The card's line goes once the count of undo steps or the surface's shape changes. With a full history the
  count stands still, and then only the shape tells.

## Left on the to-do

- The inspector's *Fit to scan* menu: `panels/steps/surface_shape.rs` is another crew's. In `fit_menu`, add a
  parameter `one: Option<&Surface>` (`Some(surface)` from `fit_to_scan` for a single surface, `None` for
  several) and draw each item as

  ```rust
  let r = match one.filter(|_| fit == Fit::SnapToEdges) {
      Some(s) => {
          use crate::editor::canvas_menu::snap_preview;
          snap_preview::button(ui, editor, s, None, (label, hint))
      }
      None => ui.button(label).on_hover_text(hint),
  };
  if r.clicked() {
  ```

  `fit_to_scan_is_one_menu_that_waits_for_a_scan` then has to look for the item by its longer name.
- The whole-room view draws no preview (its picture is the camera's, not the projector's); its menu does say
  the count and the reasons.
- The words after a press are as they were ("Moved 2 sides. Left the top: ..."): they name the sides that
  stayed, and the guide and the try-out sheet quote them. The sides that move are named before the press.

## Changelog line

*Snap to edges* in a surface's right-click menu says how many sides will move and shows them on the canvas before you press, and the surface's card keeps what it did.
