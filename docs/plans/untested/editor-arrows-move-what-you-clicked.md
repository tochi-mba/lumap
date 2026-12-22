# The arrow keys move the surface you clicked (editor-arrows-move-what-you-clicked, part 1)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs not regenerated.

`shortcuts.rs` needs no change for this: the arrows are read in `handles.rs`.

## Files changed

- `crates/lumap-app/src/editor/handles.rs`: with no corner or side chosen, an arrow moves all of the
  chosen surface (or its cut-out). Choosing another surface lets go of the last one's corner. The arrows
  do nothing in a live show, or while a menu or a dialog is open.
- `crates/lumap-core/src/project/beside.rs` (new), `project/mod.rs`: `beside_the_others`, 24 pixels down
  and right until no surface has exactly that shape. Used by `duplicate_surface`.
- `crates/lumap-session/src/state/objects.rs`, `selection.rs`: *+ surface* uses it too, lets go of other
  chosen surfaces, and adding and duplicating say "Added ... Ctrl+Z takes it back."
- `panels/status_bar.rs`, `panels/widgets.rs`: the hint and the cheat sheet's row.
- `CHANGELOG.md`, `docs/design/corner-pin.md`, `canvas.md`, `surfaces.md`, `docs/reference/shortcuts.md`
  (its row written by hand to match the generator), `docs/reference/whats-new/0-16.md`.

## Tests written

- `cargo nextest run -p lumap-core --all-features -E 'test(/project::beside::tests/)'`: three tests.
- `cargo nextest run -p lumap-app --all-features -E 'test(/nudge_tests/)'`: six tests: click and nudge in
  one undo step, several at once, a new surface, a duplicate, a cut-out, and a field, a menu and a live show.
- Neighbours:
  `cargo nextest run -p lumap-app --all-features -E 'test(/handles::|handle_drag|keyboard_tests|canvas_tests|map_tests|core_tests|journey|live_keys|missing|act_tests/)'`
  and `cargo nextest run -p lumap-core -p lumap-session --all-features`
- `cargo xtask docs`, then `cargo xtask check-docs` and `cargo xtask check-site-docs`.

## To check by hand in the app

- Choose a surface in the list, press an arrow with the pointer still over the list.
- Click a slider or a button beside the canvas, then an arrow: does the surface move when you meant the slider?
- Drag a corner, choose another surface, press an arrow: all of the second one moves.

## To check on the real rig

- With *Edit on the wall*, click a surface in the projector's window and press an arrow there: one pixel, once.
- Go live and press the arrows: nothing moves. `B` works as before.

## Least sure of

- Nothing was compiled. egui's `Popup::is_any_open` and `Memory::top_modal_layer` were read in 0.37.0.
- Settings, Help and other plain windows were not checked for being modal: over one that is not, the
  arrows still move the chosen surface.
- The arrows work in every workspace that shows the canvas, as they did after a drag. No unfocused use of
  the arrows was found elsewhere.
- Undo: quick presses on several surfaces made one step each before, because nothing remembered that all
  were held; now they make one. The undo code itself is not touched. A reviewer should look at this.
- The lab and the command bus, when they add a surface without corners, get the 24 pixels too.

## Left on the to-do

Ctrl+C and Ctrl+V (they need `shortcuts.rs`), rename in the tree, undo labels in words, zoom buttons.
