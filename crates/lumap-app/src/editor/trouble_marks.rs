//! How the computer's own screen says that content cannot be shown: the checker on its tile and
//! in its preview, a frame with the reason over its surface on the canvas, and a line in the
//! status bars. None of it is ever in a scene, so none of it can reach a projector: the wall
//! keeps the last picture, or shows nothing (see [`lumap_session::state::content_trouble`]).

use super::handles::Mapping;
use super::Editor;
use crate::theme::{INK, WARNING};
use eframe::egui::{self, RichText};
use lumap_sources::Frame;
use std::sync::{Arc, OnceLock};

/// How soon the editor draws again while content cannot be shown: its file is looked for when
/// a frame is drawn, and nothing else may ask for one.
pub const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

/// The most names a status line gives before it counts the rest.
const NAMES: usize = 2;

/// The checker that stands for content that cannot be shown, one frame for all of it.
fn sign() -> Arc<Frame> {
    static SIGN: OnceLock<Arc<Frame>> = OnceLock::new();
    Arc::clone(SIGN.get_or_init(|| Arc::new(lumap_sources::missing_frame())))
}

/// What a tile or a preview shows of content `id`: the checker while it cannot be shown, and
/// otherwise its picture, when it has one.
pub fn preview(editor: &Editor, id: &str) -> Option<Arc<Frame>> {
    if editor.trouble_with(id).is_some() {
        return Some(sign());
    }
    editor.sources.frame(id).cloned()
}

/// Outlines the surfaces of projector `output` whose content cannot be shown, with its name and
/// why in the middle.
pub fn on_canvas(painter: &egui::Painter, map: &Mapping, editor: &Editor, output: &str) {
    for s in &editor.project.surfaces {
        if s.output != output || !s.visible {
            continue;
        }
        let Some(trouble) = editor.trouble_with(&s.source) else {
            continue;
        };
        super::handles_draw::draw_wireframe(painter, map, &s.warp, &[], None, WARNING);
        let mut bounds = egui::Rect::NOTHING;
        for p in s.warp.points() {
            bounds.extend_with(map.to_screen(p));
        }
        let words = egui::text::LayoutJob::simple(
            format!("No picture: {}\n{}", trouble.id, trouble.why),
            egui::FontId::proportional(13.0),
            WARNING,
            bounds.width().clamp(140.0, 360.0),
        );
        let words = painter.layout_job(words);
        let rect = egui::Align2::CENTER_CENTER.anchor_size(bounds.center(), words.size());
        painter.rect_filled(rect.expand(4.0), 3.0, INK);
        painter.galley(rect.min, words, WARNING);
    }
}

/// "No picture: clip, photo and 2 more", with the reasons on hover. Nothing while all is well.
/// True when it drew something.
pub fn status(ui: &mut egui::Ui, editor: &Editor) -> bool {
    let trouble = editor.content_trouble();
    if trouble.is_empty() {
        return false;
    }
    let first: Vec<&str> = trouble.iter().take(NAMES).map(|t| t.id.as_str()).collect();
    let first = first.join(", ");
    let text = match trouble.len() {
        n if n > NAMES => format!("No picture: {first} and {} more", n - NAMES),
        _ => format!("No picture: {first}"),
    };
    let why: Vec<String> = trouble
        .iter()
        .map(lumap_session::state::content_trouble::ContentTrouble::said)
        .collect();
    ui.label(RichText::new(text).color(WARNING))
        .on_hover_text(why.join("\n"));
    true
}
