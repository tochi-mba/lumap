//! What a Library tile asks of the computer and the room: a camera, hands lumap can follow, a
//! controller with a gyro, music, or more speed than this computer has. It is said on the tile's
//! picture in a few words, and in full on hover and to a screen reader.
//!
//! Everything here is asked of the running editor each time a tile is drawn, so the words go when
//! the camera is plugged in or the look keeps up.

use super::content::{Tile, WidgetPreset};
use super::library_menu::source_to_tile;
use super::room::{hands_missing, NO_GYRO_REASON};
use crate::editor::{pace, Editor};
use eframe::egui;
use lumap_core::project::widget::WidgetKind;
use lumap_core::project::{PaintInput, RoomEffect, SourceKind};

/// One thing a tile asks for.
struct Need {
    /// The words on its picture; `None` for what is only worth a line on hover.
    short: Option<&'static str>,
    /// The whole of it.
    why: String,
}

impl Need {
    fn new(short: &'static str, why: String) -> Self {
        let short = Some(short);
        Self { short, why }
    }
}

/// Why tile `tile` cannot be put on now. Its tile is greyed out while there is a reason.
pub(super) fn why_not(editor: &Editor, tile: &Tile) -> Option<&'static str> {
    (*tile == Tile::Paint(PaintInput::Controller) && !editor.has_gyro_pad())
        .then_some(NO_GYRO_REASON)
}

/// What something that shows nothing without a camera asks for.
fn camera(editor: &Editor) -> Need {
    match &editor.borrow.no_camera {
        Some(why) => Need::new("needs a camera", format!("Needs a camera. {why}")),
        None => Need {
            short: None,
            why: "Uses the camera.".into(),
        },
    }
}

fn of_effect(editor: &Editor, effect: RoomEffect) -> Vec<Need> {
    if !effect.needs_camera() {
        return Vec::new();
    }
    match &editor.borrow.no_camera {
        Some(why) if !effect.lights_only_shadows() => vec![Need::new(
            "no camera",
            format!("Runs without a camera, but takes no notice of people. {why}"),
        )],
        _ => vec![camera(editor)],
    }
}

fn of_paint(editor: &Editor, input: PaintInput) -> Vec<Need> {
    match input {
        PaintInput::Light => vec![camera(editor)],
        PaintInput::Hand => {
            let mut needs: Vec<Need> = hands_missing()
                .map(|why| {
                    let why = format!("Hands cannot be followed here. {why}");
                    Need::new("no hand tracking", why)
                })
                .into_iter()
                .collect();
            // A camera of its own at a desk watches the hands, whatever became of the show's.
            if editor.project.camera.desk_camera().is_none() {
                needs.push(camera(editor));
            }
            needs
        }
        PaintInput::Controller => why_not(editor, &Tile::Paint(input))
            .map(|why| Need::new("needs a gyro", why.into()))
            .into_iter()
            .collect(),
    }
}

/// Said while what the tile puts up is on the wall and too slow, as the status bar says it.
fn slow(editor: &Editor, tile: &Tile) -> Option<Need> {
    let project = &editor.project;
    let is_it = |id: &str| {
        matches!(tile, Tile::Source(own) if own == id)
            || (project.surfaces.iter()).any(|s| {
                s.source == id && source_to_tile(project, &s.id, id).as_ref() == Some(tile)
            })
    };
    let all = editor.sources.slow_looks();
    let found = all.iter().find(|(id, _)| is_it(id))?;
    let (_, why) = pace::slow_words(std::slice::from_ref(found))?;
    Some(Need::new("slow here", format!("Slow here. {why}")))
}

/// Everything `tile` asks for now, what matters most first.
fn needs(editor: &Editor, tile: &Tile) -> Vec<Need> {
    let mut needs = match tile {
        Tile::Room(effect) => of_effect(editor, *effect),
        Tile::Paint(input) => of_paint(editor, *input),
        Tile::Camera => vec![camera(editor)],
        Tile::Widget(WidgetPreset::NowPlaying | WidgetPreset::Widget(WidgetKind::AudioScope)) => {
            let why = "Needs music: it moves with what is playing.";
            vec![Need::new("needs music", why.into())]
        }
        Tile::Source(id) => match editor.project.source(id).map(|s| &s.kind) {
            Some(SourceKind::Room { effect, .. }) => of_effect(editor, *effect),
            Some(SourceKind::Paint { input, .. }) => of_paint(editor, *input),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    needs.extend(slow(editor, tile));
    needs
}

/// Says on the tile drawn as `r` what `tile` asks for.
pub(super) fn mark(ui: &egui::Ui, r: &egui::Response, editor: &Editor, tile: &Tile) {
    let needs = needs(editor, tile);
    if needs.is_empty() {
        return;
    }
    let lines: Vec<&str> = needs.iter().map(|n| n.why.as_str()).collect();
    let words = lines.join("\n");
    r.ctx.accesskit_node_builder(r.id, |node| {
        let all = match node.description() {
            Some(said) => format!("{said}\n{words}"),
            None => words.clone(),
        };
        node.set_description(all);
    });
    if let Some(short) = needs.iter().find_map(|n| n.short) {
        paint(ui, r.rect, tile, short);
    }
    r.clone().on_hover_text(words);
}

/// Writes `short` in the top left corner of the tile's picture, under the tag that says how much
/// of the wall the tile covers when it has one.
fn paint(ui: &egui::Ui, tile_rect: egui::Rect, tile: &Tile, short: &str) {
    if !ui.is_rect_visible(tile_rect) {
        return;
    }
    let tagged = matches!(tile, Tile::LastLight | Tile::BorrowColour | Tile::SnowDome);
    let corner = tile_rect.min + egui::vec2(6.0, if tagged { 23.0 } else { 6.0 });
    let pad = egui::vec2(5.0, 2.0);
    let painter = ui.painter_at(tile_rect);
    let font = egui::FontId::proportional(9.5);
    let mut job = egui::text::LayoutJob::simple_singleline(short.into(), font, crate::theme::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(tile_rect.width() - 12.0 - 2.0 * pad.x);
    let galley = painter.layout_job(job);
    let pill = egui::Rect::from_min_size(corner, galley.size() + pad * 2.0);
    let round = egui::CornerRadius::same(4);
    painter.rect_filled(pill, round, egui::Color32::from_black_alpha(195));
    painter.galley(pill.min + pad, galley, crate::theme::TEXT);
}
