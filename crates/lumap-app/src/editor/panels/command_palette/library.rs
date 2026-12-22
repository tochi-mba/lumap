//! Everything the Library holds, found by its name.

use super::{CanvasState, CommandItem, CommandOp, DesignTab, Editor, PanelState, Workspace};
use crate::editor::panels::steps::bundled_library::bundled_loops;
use crate::editor::panels::steps::content::{is_on, Tile};
use crate::editor::panels::steps::library_list::{everything, put_found};
use lumap_session::state::dropped::{Place, Several};
use std::path::PathBuf;

/// One line for every tile and film of the Library, once something is typed: before that the
/// list is the commands, which they would bury.
pub(super) fn items(
    editor: &Editor,
    canvas: &CanvasState,
    state: &PanelState,
    items: &mut Vec<CommandItem>,
) {
    let query = state.palette.query.trim();
    if query.is_empty() {
        return;
    }
    let live = editor
        .show_mode
        .then(|| "Leave show mode to put this on the wall".to_string());
    for found in everything(editor, state.show_made, query) {
        let hint = if is_on(editor, canvas, &state.library, &found.tile) {
            "on now"
        } else {
            "put it on"
        };
        let why_not = live.clone().or(found.why_not.map(String::from));
        items.push(
            CommandItem::new(
                found.sort,
                found.name,
                found.about,
                CommandOp::PutTile(found.tile),
            )
            .with_hint(hint)
            .disabled_when(why_not),
        );
    }
    for film in bundled_loops("") {
        items.push(
            CommandItem::new(
                "Film",
                film.title,
                format!("loop {}", film.blurb),
                CommandOp::PutLoop(film.path),
            )
            .with_hint("put it on")
            .disabled_when(live.clone()),
        );
    }
}

/// Puts `tile` on and shows the Library, where its settings and the way to take it off are.
pub(super) fn put_tile(
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    tile: Tile,
) {
    state.workspace = Workspace::Design;
    state.design_tab = DesignTab::Library;
    put_found(editor, canvas, &mut state.library, tile);
}

/// Puts a film that comes with lumap where its button in the Library would.
pub(super) fn put_loop(editor: &mut Editor, path: PathBuf) {
    editor.put_files(&[path], &Place::Selected, Several::OneAfterAnother);
}
