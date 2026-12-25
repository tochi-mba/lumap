//! The places in the room where a clock's, a ticker's or a widget's text reads well, in its
//! settings: each a button that puts the text there.

use super::super::super::canvas::PressPreview;
use super::super::super::Editor;
use super::content_features::SurfaceShown;
use crate::editor::scan::text_bands::TextPlaces;
use eframe::egui::{self, RichText};

/// What the places depend on: the same again means the same places.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    source: String,
    min_height_px: u32,
    /// Each scan's projector and which reading of it this is.
    scans: Vec<(String, usize)>,
    /// The names given to what the scans found.
    given: Vec<Option<String>>,
    surfaces: Vec<SurfaceShown>,
    /// The surface of the ambient piece that shows the text.
    piece_on: Option<String>,
}

impl Asked {
    fn of(editor: &Editor, source: &str, min_height_px: u32) -> Self {
        let scans = editor.scans.ready();
        let given = scans
            .iter()
            .flat_map(|s| (0..s.found.len()).map(move |i| (s, i)))
            .map(|(s, i)| {
                let name = editor.scans.found_name(&s.projector, i);
                name.map(str::to_string)
            })
            .collect();
        let pieces = &editor.project.ambient.pieces;
        Self {
            source: source.to_string(),
            min_height_px,
            scans: scans
                .iter()
                .map(|s| (s.projector.clone(), std::sync::Arc::as_ptr(s) as usize))
                .collect(),
            given,
            surfaces: editor
                .project
                .surfaces
                .iter()
                .map(SurfaceShown::of)
                .collect(),
            piece_on: pieces
                .iter()
                .find(|p| p.source == source)
                .map(|p| p.surface.clone()),
        }
    }
}

/// The places for the text of `source`, looked for again only when the scans or the surfaces
/// changed, and not while a corner is being dragged.
fn places(ui: &egui::Ui, editor: &Editor, source: &str, min_height_px: u32) -> TextPlaces {
    let asked = Asked::of(editor, source, min_height_px);
    if asked.scans.is_empty() {
        return editor.text_places(source, min_height_px);
    }
    let id = egui::Id::NULL.with("lumap-text-places");
    let kept = ui.ctx().data(|d| d.get_temp::<(Asked, TextPlaces)>(id));
    if let Some((before, places)) = kept {
        let dragging = ui.input(|i| i.pointer.any_down()) && before.source == asked.source;
        if before == asked || dragging {
            return places;
        }
    }
    let places = editor.text_places(source, min_height_px);
    ui.ctx()
        .data_mut(|d| d.insert_temp(id, (asked, places.clone())));
    places
}

/// Offers the places in the room where the text of `source`, at least `min_height_px` projector
/// pixels high, reads well. Pointing at one shows it in the picture; a click puts the text there.
/// With none, says why and what helps.
pub(super) fn offer(ui: &mut egui::Ui, editor: &mut Editor, source: &str, min_height_px: u32) {
    let found = places(ui, editor, source, min_height_px);
    ui.add_space(4.0);
    ui.label(RichText::new("Where this text reads well").weak().small());
    if let Some(why) = &found.why_none {
        ui.add(egui::Label::new(RichText::new(why).weak().small()).wrap());
        return;
    }
    let several = editor.project.outputs.len() > 1;
    let mut chosen = None;
    for place in &found.places {
        let mut label = format!("{}: {}", place.name, place.words);
        if several {
            label = format!("{label} (projector {})", place.projector);
        }
        let button = egui::Button::new(RichText::new(&label).small()).truncate();
        let r = ui
            .add_enabled(!editor.show_mode, button)
            .on_hover_text(format!(
                "{label}\nPuts the text here, in front of what is there. One Undo puts it back."
            ))
            .on_disabled_hover_text("Leave show mode to move the text.");
        PressPreview {
            output: place.projector.clone(),
            outline: place.corners.to_vec(),
            words: place.name.clone(),
        }
        .point(&r);
        if r.clicked() {
            chosen = Some(place);
        }
    }
    if let Some(place) = chosen {
        editor.put_text_at(source, place);
    }
}
