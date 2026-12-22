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

## Second reading

Read 2026-12-22 by someone who did not write it, against the source and egui 0.37.0. Nothing was built or run
except `rustfmt --check` (edition 2021) on the eight changed Rust files, which is clean, and `todo.py check`.

**Verdict: ready to build.** It changes how undo steps are grouped, so the tests above must pass before it lands.

What was checked:

1. **When the arrows do nothing.** Live: `nudge` takes no arrow while `editor.show_mode`, and the locked
   message is held back the same way. Keyboard elsewhere: `arrows` returns nothing on
   `egui_wants_keyboard_input()`, true when any widget has focus, not only a field. Menu or dialog:
   `Popup::is_any_open` and `Memory::top_modal_layer`. A built-in game: `canvas.rs` does not call `interact`
   then, and `edit_on_wall_active` is false. **Settings and Keyboard shortcuts are plain windows, not modal, so
   the arrows do move a surface behind them.** The topic help sheet is modal. Filed:
   `arrows-move-a-surface-behind-settings`.
2. **Blackout.** `arrows` only looks at the four arrow keys and consumes nothing. `shortcuts.rs` and the `B` of
   `outputs.rs` are untouched. A nudge gives nothing the keyboard focus, so `B` is still heard.
3. **Undo.** `lumap-core/src/undo.rs`, `ShiftSurfaces` and `translate_selected_surfaces` are unchanged. Before,
   no handle was held after a press on several surfaces, so `flush_expired_nudge` closed the step on the next
   frame; now `Handle::All` is held and presses within 600 ms join. The joined step keeps the first "before" of
   every surface, so one Ctrl+Z restores all. A locked surface is skipped and never in the step. If the first
   chosen one is locked nothing moves at all, as before.
4. **24 pixels.** `beside_the_others` has two callers, `Project::duplicate_surface` and `add_surface_named`
   without corners. Loading, migrating and rendering never call it: an older show looks the same. Corners a
   program sends are kept exactly. A program that adds without corners and assumes a full picture is surprised
   when a full-picture surface is there already, hidden ones included; corners read back are the true ones.
5. **`beside.rs`** is pure. It does not keep a surface inside the picture: a full-picture one sticks out by 24
   pixels right and below, by design. It aims to keep the middle inside, and does up to 22 equal full-picture
   surfaces on a 1080-line projector; the 23rd step puts the middle 1 % above the top, still reachable. On a
   picture under 48 pixels high one step can do that. Tests cover staying, stepping and turning back; not
   covered are a projector that does not exist and the unreachable last fallback, both inside covered lines.
6. **`shortcuts.md`.** Followed `shortcuts_page` by hand: `Arrows / Tab` gives two backticked keys, the
   multiplication sign becomes `x`, front matter is kept. The row is what the generator will write. The site's
   HTML and `search.json` are stale until `cargo xtask docs`.
7. **UI tests.** Real pointer and keys, though two choose surfaces and one adds a cut-out through the editor.
   Five fail without the change. The sixth (field, menu, live) passes on the old code: it guards the new
   behaviour, and fails if the menu check or the live check is taken out. No test opens a modal dialog, and
   none has a locked surface among several.
8. The heading in `0-16.md` is exactly `## New in 0.16.1`.

Fixed: `docs/developers/lab.md` says where `add_surface` without corners lands.

Doubts:

- `nudge_tests.rs`, first two tests: `undo_len() == 1` needs the presses within 600 ms of real time each
  (`handles.rs`, `NUDGE_COALESCE_WINDOW`). A very slow machine could split the step.
- `nudge_tests.rs`, the third test clicks 3 points inside the picture's bottom right corner: if anything floats
  there, it fails for that and not for the change.
- `objects.rs`: a surface added live by a program says "Ctrl+Z takes it back", but undo is off while live.
- Clicking a slider or checkbox does not give it the keyboard in egui, so the next arrow moves the surface. To
  try by hand, as listed above.
