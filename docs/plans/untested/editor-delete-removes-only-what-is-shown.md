# editor-delete-removes-only-what-is-shown: Delete takes what is shown as selected, a projector asks first

Dangerous kind (it loses work): needs a second reader, then build and test before it lands.

## Every way in, and what decides what goes

| Way in | Before | Now |
|---|---|---|
| Delete / Backspace key (`shortcuts.rs`) | the added surfaces first, whatever was picked after them; any workspace; each key repeat again | `delete_key.rs`: only in Rig and Design, only what the last frame showed, one press once |
| *Delete <surface>* in the inspector | that surface and every added one | that surface |
| *Delete this surface* (list, canvas and room menus) | that surface | the same; the rest of the selection stays |
| *Delete selected* (batch card) | every added surface, other projectors' too | those on the projector on show; the hover line names them |
| *Delete cut-out*, *Delete this shape* | the added surfaces, if there were any (the first) | that cut-out |
| *Remove from the show* | the added surfaces, if there were any | that content |
| *Delete projector*, *Delete this projector* | the added surfaces, if there were any; at once | asks, then that projector |
| the lab's `delete` | as the key; a source with surfaces added took the surfaces | the thing named; a selected projector puts the question up and deletes nothing |

The phone, OSC and the command bus have no way to delete a surface, a projector or content.
*Remove from show* in the Library's tile menu has its own edit, named by the tile; it is unchanged.
Keys in a projector's own window do not delete.

## Files changed
`lumap-session/src/state/`: `delete.rs` (new, `delete_selection` moved out of `objects.rs`), `delete_tests.rs` (new), `mod.rs`, `objects.rs`, `reconcile.rs`, `selection.rs`, `session.rs`.
`lumap-app/src/editor/`: `delete_key.rs` (new), `panels/delete_projector.rs` (new), `shortcuts.rs` (three small hunks and one line), `frame.rs`, `canvas.rs`, `handles.rs`, `mod.rs`, `lab/editor_ops.rs`, `panels/{mod,dialogs,inspectors,widgets}.rs`, `panels/steps/{map_actions,map_inspector,mask_pin_menu,outliner,rig_menus,setup,surface_masks}.rs`, `ui_tests/`.
`docs/design/canvas.md`, `docs/reference/shortcuts.md` (by hand, to match `widgets.rs`), `CHANGELOG.md`.
`site/docs` must be regenerated: `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)
`cargo nextest run -p lumap-session --all-features -E 'test(/state::delete::tests/)'`: Escape lets go of every surface; added surfaces do not go with a cut-out, content or a projector; the tidy rule; status lines and one Undo (a nudge still open stays); the selected cut-out stays the selected one; the window opens again on Undo only; a projector during a show; three points.
`cargo nextest run -p lumap-app --all-features -E 'test(/ui_tests::delete_tests/)'`: eight tests, one a promise, through the keys and the buttons.
Changed because the behaviour was the fault: `core_tests` and `rig_menu_tests` now answer the question before the projector is gone.
Also run: `test(/delete_extra_tests|delete_typed_tests|state::tests|reconcile|mask_pin_menu|map_tests|every_control|shortcut_tests|live_keys|lab/)` and the shortcut-page check.

## To check by hand in the app
Shift-click two surfaces, Escape, Delete: nothing goes. Select a cut-out and hold Delete: only the cut-out goes. Delete a projector from Rig: the question, *Keep it* is what Enter does.

## To check on the real rig
Delete a projector whose window is open on its display, press Ctrl+Z: the window is back on the same display, full screen.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- In Ambient, Interactive and Perform a surface can still be shown as selected (the chip, the canvas). Delete there takes nothing and says where it works: a cue or an ambient piece is in hand there too, and the old selection from Design was what went.
- "Shown" does not know about scrolling: a row scrolled out of the list, or a surface zoomed off the canvas, counts as shown.
- `delete_key::pressed` reads `raw.events` for the repeat flag; egui 0.37 fills it in before it keeps `raw`.
- A window a Set up tool or a try-out had opened for a while also opens again on Undo.
- Closing every window between the delete and the Undo does not cancel the window that comes back.
- The question reuses `ActiveModal::DeleteRoom` to keep the hunk in `shortcuts.rs` small.

## Left on the to-do
Nothing but the proof. Backspace still deletes, by the lead's note.

## Second reading 2026-12-22

Read only: nothing was built or run.

Checked: one press deletes once (egui marks repeats before it keeps `raw`); a text field with the
keyboard keeps Delete and Backspace; during a show neither the key nor the question deletes, and a
question that is up when the show starts goes away; Undo is refused during a show, so no window comes
back then; Undo of a projector restores the whole show, cues with it; Enter and Escape keep the
projector. The hunks in `shortcuts.rs` for the hand merge: `active_modal`, Escape on `DeleteRoom`, the
delete block of `handle_design_shortcuts` and the `delete` line of `read_keys`.

Fixed: the question now says that an open window closes and its wall goes dark.

Not decided by reading: whether the Undo reopens the window on the same display (rig); whether a
surface scrolled out of the list should count as shown. The primary surface counts as shown when the
inspector names it, also when it is on another projector.

For the lane, first: `cargo nextest run -p lumap-session --all-features -E 'test(/state::delete::tests/)'`,
then `cargo nextest run -p lumap-app --all-features -E 'test(/delete_tests|core_tests|rig_menu_tests|live_keys/)'`.
Most likely to fail: `delete_key::pressed` (`raw.events`), the borrows in `handles.rs` around the
selected cut-out, and the new line's test in `delete_tests.rs`, which opens a window that is not real.

## Last reading 2026-12-22

**READY.** Read only: nothing was built or run.

The question says "Its window is open now. It closes, and its wall goes dark." when the projector is in
`open_outputs`, and nothing of it otherwise; the test looks for both.

A projector cannot be deleted while a show is live. `delete_projector` and `ask_to_delete_projector` refuse
with "Not during a show. Leave show mode first."; the question goes away by itself if the show starts
while it is up; the Delete key is not read during a show (`handle_shortcuts` returns before
`handle_design_shortcuts`); the lab's `delete` never answers the question. In Perform without a
show, the key deletes nothing and says where it works.

`raw.events` holds the repeat flags egui 0.37 worked out: `InputState::begin_pass` writes them into the
events before it keeps them as `raw`.

Nothing changed here.
