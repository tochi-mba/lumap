//! A tile of the Library let go on the canvas: on the surface under the pointer, or on a new
//! surface made there, the way a file from a folder is ([`crate::editor::file_drop`]).

use super::content::{apply_tile, put_kind, tile_kind, Tile, NO_PROJECTOR};
use super::library_list::name_of;
use crate::editor::canvas::CanvasState;
use crate::editor::file_drop::{light_place, on_canvas};
use crate::editor::ghost_overlay::Destination;
use crate::editor::panels::looks;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, Stroke};
use lumap_core::behind_door::sides::NOWHERE;
use lumap_core::geom::Vec2;
use lumap_core::looks::LOOKS;
use lumap_session::state::dropped::{Place, LIVE};
use std::time::Instant;

/// Why `tile` cannot go to `place`, and what to do instead; `None` when it can.
fn refusal(editor: &Editor, tile: &Tile, place: &Place) -> Option<&'static str> {
    if editor.show_mode {
        return Some(LIVE);
    }
    if editor.project.outputs.is_empty() {
        return Some(NO_PROJECTOR);
    }
    match (place, tile) {
        (Place::Selected, _) => {
            Some("Nothing is there. Let go on a surface, or on a projector's picture.")
        }
        (_, Tile::FineGrid) => {
            Some("This grid covers the whole projector. Press it in the Library instead.")
        }
        (Place::Between { .. }, _) if editor.scan_pattern.is_some() => {
            Some("The picture is hidden while a test or a scan is on the wall. End that first.")
        }
        (Place::Between { .. }, Tile::HiddenStrip) => {
            Some("This light goes behind something you mapped. Let go on a surface.")
        }
        (Place::Between { .. }, Tile::SnowDome) => {
            Some("The dome goes round something you mapped. Let go on a surface.")
        }
        (Place::Between { .. }, Tile::Screen) => {
            Some("Let go on a surface, then choose the screen or window.")
        }
        _ => None,
    }
}

/// While `tile` is over the canvas at `pos`: lights up where it would go and says it beside the
/// pointer. When it is let go, puts it there, or says why not.
pub(super) fn over_canvas(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &CanvasState,
    tile: &Tile,
    pos: egui::Pos2,
) {
    let Some(area) = canvas.area.filter(|area| area.contains(pos)) else {
        return;
    };
    let place = on_canvas(editor, canvas, Some(area), pos);
    let refused = refusal(editor, tile, &place);
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .with_clip_rect(area);
    let says = if let Some(why) = refused {
        why.to_string()
    } else {
        light_place(editor, canvas, &painter, &place);
        if canvas.is_room() {
            painter.circle_stroke(pos, 16.0, Stroke::new(3.0, crate::theme::SIGNAL));
        }
        editor.would_go(&place)
    };
    Destination::caption(&painter, pos - egui::vec2(0.0, 28.0), &says);
    if !ctx.input(|i| i.pointer.any_released())
        || egui::DragAndDrop::take_payload::<Tile>(ctx).is_none()
    {
        return;
    }
    if let Some(why) = refused {
        editor.problem(why);
        return;
    }
    match place {
        Place::Surface(id) => {
            if *tile == Tile::Screen {
                editor.open_screen_picker(vec![id.clone()], None, None);
            } else {
                apply_tile(editor, tile, &id);
            }
            editor.selection = Selection::Surface { id, mask: None };
            editor.extra_selected.clear();
        }
        Place::Between { output, at } => put_on_new(editor, tile, &output, at),
        Place::Selected => {}
    }
}

/// Puts `tile` on a new surface around `at` on projector `output`, as one undo step.
fn put_on_new(editor: &mut Editor, tile: &Tile, output: &str, at: Vec2) {
    let name = name_of(tile);
    let label = format!("{name} on a new surface");
    let id = name.to_lowercase().replace(' ', "-");
    let place = (output, at);
    let made = match tile {
        Tile::Look(i) => {
            let Some(look) = LOOKS.get(*i) else {
                return;
            };
            let reach = looks::reach(editor);
            let made = editor
                .put_on_new_surface(label, &id, place, |p, sid| looks::lay(look, p, sid, &reach));
            if made.is_none() {
                // Only the light round a door can find no place on a surface that is there.
                editor.problem(NOWHERE);
            }
            made
        }
        Tile::Source(source) => editor.put_on_new_surface(label, source, place, |p, sid| {
            p.source(source).is_some() && p.put_on(sid, source)
        }),
        _ => {
            let Some(kind) = tile_kind(editor, tile, "") else {
                return;
            };
            editor.put_on_new_surface(label, &id, place, |p, sid| {
                // A widget is laid out for the shape of its surface.
                let kind = match tile {
                    Tile::Widget(preset) => preset.source_kind(p, sid),
                    _ => kind,
                };
                put_kind(p, tile, sid, kind);
                true
            })
        }
    };
    let Some(made) = made else {
        return;
    };
    editor.yield_stage_for_content(&name);
    if *tile == Tile::BorrowColour {
        // What keeps the ring down is said on its card.
        let _ = editor.show_ring(false, Instant::now());
    }
    let hidden = editor.why_not_on_the_wall(&made).unwrap_or_default();
    let said = format!("{name} is on a new surface, {made}. Drag its corners to fit. {hidden}");
    editor.status = said.trim_end().to_string();
}
