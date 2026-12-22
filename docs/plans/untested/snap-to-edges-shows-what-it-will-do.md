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
- The card's line goes once an edit is recorded, the undo list is emptied, or the surface's shape changes.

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

## Second reading

2026-12-22, by a reader who did not write it. Read against the source; not built, not run.

Undo: the edit, its name and its one step are the old lines, unmoved. The checks run in the old order with the
old words in `foresee_snap(&self)`, which cannot change the show, the history or the unsaved mark. The preview
holds `&Editor` and keeps its answer in egui's memory for this run only. `last_snap` is private, is on the
editor and not on the project, so no file holds it. It is set after the edit, by a press alone.

When the card's line goes: undo (the shape differs), any later edit, a scan adopted through an edit, the surface
deleted, another surface selected (asked by id), and another show (a new `Editor`). Redo of the snap brings it
back, which is true again.

The projector: the drawing uses the canvas's own `Ui` painter, called from `canvas::show` only, outside show
mode only. Output windows and the stage take their picture from the project, which the preview does not touch.

The edited test is not weaker: it still finds the plain greyed name before a scan, and now also the two names
with the result. The name is unique in the menu; a test has to give the whole of it.

Fixed:

- The kept answer held a `Weak` to the scan for the rest of the run. `ScanStore::relocate` needs
  `Arc::get_mut`, which a `Weak` refuses, so the next save that moves scans would have loaded that scan again.
  Now it keeps the scan's address, and only while the button is drawn in frame after frame.
- The card's line compared the count of undo steps alone, which stands still when the history is full. It
  compares `History::recorded` too.
- The party's change to the show made from the songs empties the history inside the same editor: the line is
  dropped there (`state/new_show/party.rs`, one line).

For the lane to watch:

- The first `drawn == 0` in `snap_to_edges_is_drawn_before_the_press...`: the mouse rests where the menu opened.
  If the long menu is pushed up to fit the window, an item may be under it. If that is *Snap to edges*, hover
  `COPY` before that check.
- `by` in `a_press_is_foreseen...`: worked by hand the sides go 10.0, 4.9, 6.5 and 10.6 px, inside 2 to 12 but
  near the top of it.
- `cargo xtask docs`: `docs/design/whole-room.md` changed, its page under `site/` did not.
- Names check: no line to add to or delete from `docs/ordinary-names.txt`.

Not settled:

- Cost. Opening the menu reads every camera pixel once, fits the plane (300 tries on at most 2500 readings) and
  smooths the part of both photos round the surface, on the window's thread. A press did that before; now every
  right-click on a four-corner surface with a scan does. Time it on a full-size scan, with projectors open.
- A surface made to draw the whole room while its menu is open keeps the old forecast until the menu closes. The
  press checks again and refuses.
- *Look closer* puts in a better scan without an edit, so the card's line stays, "Already on the edges" too. It
  tells what the last press found; the forecast in the menu is worked out anew.
- No test covers the full-history or the party case.

Verdict: ready for the lane, with doubts (the cost of opening the menu on a full-size scan is not measured)
