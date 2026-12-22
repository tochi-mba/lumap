//! How the computer's own screen says that content cannot be shown: the checker on its tile and
//! in its preview, a mark with the reason over its surface on the canvas, in the Stage view and in
//! the whole room, and a line in the status bars. None of it is ever in a scene, so none of it can
//! reach a projector: the wall keeps the last picture, or shows nothing (see
//! [`lumap_session::state::content_trouble`]).

use super::handles::Mapping;
use super::Editor;
use crate::theme::icons::{paint_icon, Icon};
use crate::theme::{INK, SIGNAL, TEXT, WARNING};
use eframe::egui::{self, vec2, Rect, RichText, Sense, Stroke};
use lumap_core::project::Surface;
use lumap_sources::Frame;
use std::sync::{Arc, OnceLock};

/// How soon the editor draws again while content cannot be shown: its file is looked for when
/// a frame is drawn, and nothing else may ask for one.
pub const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

/// The most names a status line gives before it counts the rest.
const NAMES: usize = 2;

/// Side of a mark's sign, in points.
const SIGN: f32 = 16.0;

/// The narrowest a surface is drawn, in points, for its mark to say why.
const ROOM_FOR_WHY: f32 = 140.0;

/// The narrowest a surface is drawn, in points, for its mark to say "No picture".
const ROOM_FOR_WORDS: f32 = 104.0;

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

/// A mark on the editor's screen: the surface it speaks of, and where it is.
pub struct Mark {
    surface: String,
    at: Rect,
}

/// Outlines the surfaces of projector `output`, whose picture is drawn at `map`, that have
/// content that cannot be shown, and puts a mark on each. `painter` draws only where the picture
/// may be seen.
pub fn on_projector(
    ui: &egui::Ui,
    painter: &egui::Painter,
    map: &Mapping,
    editor: &Editor,
    output: &str,
) -> Vec<Mark> {
    let mut marks = Vec::new();
    for s in &editor.project.surfaces {
        if s.output != output || !s.visible || editor.trouble_with(&s.source).is_none() {
            continue;
        }
        let selected = editor.selected_surfaces().contains(&s.id);
        let colour = if selected { SIGNAL } else { TEXT };
        super::handles_draw::draw_wireframe(painter, map, &s.warp, &[], None, colour);
        let mut bounds = Rect::NOTHING;
        for p in s.warp.points() {
            bounds.extend_with(map.to_screen(p));
        }
        marks.extend(over(ui, painter, editor, s, bounds));
    }
    marks
}

/// The marks of the Stage view, where each projector's picture is drawn at its place in `pictures`.
pub fn on_stage(
    ui: &egui::Ui,
    painter: &egui::Painter,
    editor: &Editor,
    pictures: &[(String, Rect)],
) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (output, rect) in pictures {
        let inside = painter.with_clip_rect(*rect);
        let map = Mapping { rect: *rect };
        marks.extend(on_projector(ui, &inside, &map, editor, output));
    }
    marks
}

/// Puts a mark in the middle of what can be seen of `surface`, which is drawn over `bounds`, when
/// its content cannot be shown. The mark keeps its size however small the surface is drawn: with
/// no room for the reason it says "No picture", and with less it is the sign alone. The reason
/// is always in its name and when the pointer rests on it.
pub fn over(
    ui: &egui::Ui,
    painter: &egui::Painter,
    editor: &Editor,
    surface: &Surface,
    bounds: Rect,
) -> Option<Mark> {
    let trouble = editor.trouble_with(&surface.source)?;
    let bounds = bounds.intersect(painter.clip_rect());
    if !bounds.is_positive() {
        return None;
    }
    let words = match bounds.width() {
        w if w >= ROOM_FOR_WHY => format!("No picture: {}\n{}", trouble.id, trouble.why),
        w if w >= ROOM_FOR_WORDS => "No picture".into(),
        _ => String::new(),
    };
    let gap = if words.is_empty() { 0.0 } else { 6.0 };
    let words = painter.layout_job(egui::text::LayoutJob::simple(
        words,
        egui::FontId::proportional(13.0),
        TEXT,
        (bounds.width().min(360.0) - SIGN - gap).max(SIGN),
    ));
    let size = vec2(SIGN + gap + words.size().x, words.size().y.max(SIGN));
    let inner = egui::Align2::CENTER_CENTER.anchor_size(bounds.center(), size);
    let at = inner.expand(4.0);
    painter.rect_filled(at, 3.0, INK);
    painter.rect_stroke(at, 3.0, Stroke::new(1.0, TEXT), egui::StrokeKind::Inside);
    let sign = Rect::from_min_size(inner.min, vec2(SIGN, SIGN));
    paint_icon(painter, sign, Icon::Warning, TEXT);
    painter.galley(inner.min + vec2(SIGN + gap, 0.0), words, TEXT);

    // It only senses hovering, so a click, a drag and a right-click still reach the view under it.
    let why = trouble.why.trim_end_matches('.');
    let name = format!("{}: no picture, {why}", surface.id);
    let id = ui.make_persistent_id(("trouble-mark", surface.id.as_str()));
    ui.interact(at, id, Sense::hover())
        .on_hover_text(trouble.said())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    Some(Mark {
        surface: surface.id.clone(),
        at,
    })
}

/// Selects the surface whose mark was clicked in the view `view`, so its inspector says why and
/// the Library's row can point it at its file again. A locked one too: this moves nothing. True
/// when a mark was clicked.
pub fn clicked(editor: &mut Editor, marks: &[Mark], view: &egui::Response) -> bool {
    let at = view.interact_pointer_pos().filter(|_| view.clicked());
    let Some(mark) = at.and_then(|at| marks.iter().rev().find(|m| m.at.contains(at))) else {
        return false;
    };
    editor.select_surface(&mark.surface, false);
    true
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
