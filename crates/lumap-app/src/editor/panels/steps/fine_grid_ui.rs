//! The tile of the *Fine grid from the scan* in the Library's Set up group: held, with the
//! reason and a button that scans, until the projector has a scan the grid can be drawn through.

use super::super::super::canvas::CanvasState;
use super::super::super::Editor;
use super::super::missing::{self, Step, Want};
use super::content::Tile;
use super::content_drop::{draw_scope_tag, grid, ring, TAG_WHOLE_PROJECTOR};
use super::content_previews::tile_response;
use eframe::egui::{self, Stroke};
use lumap_session::scan::fine_grid::{scan_for, NAME};
use lumap_session::state::tool_stage::ToolKind;

/// What the tile says when it is pointed at.
pub(super) const HINT: &str =
    "Lines should look straight on a flat wall. Waves or steps mean: scan again.";
/// Words that find the tile in the Library's search.
pub(super) const FINDS: &str = "set up tool pattern calibration scan straight lines";

/// The Set up tool a tile puts on the wall, for the tiles that do.
pub(super) fn tool_of(tile: &Tile) -> Option<ToolKind> {
    match tile {
        Tile::Pattern(pattern) => Some(ToolKind::Pattern(*pattern)),
        Tile::FineGrid => Some(ToolKind::FineGrid),
        _ => None,
    }
}

/// Draws the tile, for the projector a press of it goes to. True when it was pressed. With
/// `help`, a tile that waits for a scan has the button that starts one under it.
pub(super) fn tile(ui: &mut egui::Ui, editor: &Editor, canvas: &CanvasState, help: bool) -> bool {
    let shown = super::map::current_projector(editor, canvas);
    let projector = super::room::target_projector(editor, shown.as_deref());
    let on = editor
        .tool_up()
        .is_some_and(|up| up.kind == ToolKind::FineGrid);
    let why = projector
        .as_deref()
        .filter(|_| !on)
        .and_then(|p| scan_for(editor, p).err());
    let mut pressed = false;
    // A row of its own: a tile takes its width from the row, also while it is greyed out.
    ui.add_enabled_ui(why.is_none(), |ui| {
        grid(ui, |ui| {
            let (r, _) = tile_response(ui, &Tile::FineGrid, NAME, HINT, |_| None);
            draw_scope_tag(ui, &r, TAG_WHOLE_PROJECTOR);
            crate::theme::says_on(&r, on);
            if on {
                ring(ui, &r);
            }
            pressed = r.clicked();
            if let Some(why) = why {
                // A screen reader has no hover.
                r.ctx
                    .accesskit_node_builder(r.id, |node| node.set_description(why));
                r.on_disabled_hover_text(why);
            }
        });
    });
    if let (true, Some(_), Some(projector)) = (help, why, projector) {
        if !editor.scans.loading(&projector) {
            let has_one =
                editor.scans.get(&projector).is_some() || editor.scans.error(&projector).is_some();
            let step = if has_one {
                Step::ScanAgain(projector)
            } else {
                Step::Scan(projector)
            };
            let wants = vec![Want::Tile(Tile::FineGrid)];
            missing::row(ui, editor, step, "put the fine grid up", wants);
        }
    }
    pressed
}

/// The tile's picture: thin straight lines close together.
pub(super) fn preview(painter: &egui::Painter, img: egui::Rect) {
    const CELL: f32 = 7.0;
    painter.rect_filled(img, 4.0, crate::theme::INK);
    let line = Stroke::new(0.7, crate::theme::MUTED);
    let at = |from: f32, to: f32| {
        let count = ((to - from) / CELL).floor().max(0.0) as usize;
        (0..count).map(move |i| from + CELL * (i as f32 + 0.5))
    };
    for x in at(img.left(), img.right()) {
        painter.vline(x, img.y_range(), line);
    }
    for y in at(img.top(), img.bottom()) {
        painter.hline(img.x_range(), y, line);
    }
}
