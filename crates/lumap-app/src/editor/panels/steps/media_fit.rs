//! The surface inspector's Picture shape section: Automatic, Stretch, Fill or Whole picture as
//! four small pictures, the point Fill keeps in view on a thumbnail of the content, and one press
//! that gives every photo in the show the same choice.

use super::super::super::Editor;
use super::super::param_menu::param_menu;
use super::super::PanelState;
use crate::theme::{LINE, MUTED, PANEL, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::project::fit::FOCUS;
use lumap_core::project::{Fit, FitMode, Surface};
use lumap_session::state::media_fit::is_photo_or_film;

/// The section's heading.
pub const TITLE: &str = "Picture shape";
/// First choice: lets lumap pick what suits the picture.
pub const AUTOMATIC: &str = "Automatic";
/// The thumbnail with the point on it.
pub const POINT: &str = "Point to keep in view";
/// Puts the point back.
pub const POINT_RESET: &str = "Reset the point";
/// One choice for the whole show.
pub const ALL_LIKE_THIS: &str = "Fit all photos like this";

const SHARED: &str = "This surface shows its share of one picture that runs across several \
    surfaces, so it has no shape of its own to choose.";
const LIVE: &str = "The show is running. Leave show mode to change this here; a cue or a \
    controller still can.";
const AUTOMATIC_HINT: &str = "Let lumap choose what suits the picture. Tall scenes fit \
    themselves without stretching; photos and films fill; cameras and screens stay whole.";

/// A choice's label.
#[must_use]
pub fn label(mode: FitMode) -> &'static str {
    match mode {
        FitMode::Stretch => "Stretch",
        FitMode::Fill => "Fill",
        FitMode::Whole => "Whole picture",
    }
}

fn hint(mode: FitMode) -> &'static str {
    match mode {
        FitMode::Stretch => "Pull the picture to the surface's shape. Faces get wider or thinner.",
        FitMode::Fill => {
            "Cover the surface and keep the picture's shape. What hangs over is cut off."
        }
        FitMode::Whole => {
            "Show all of the picture in its own shape. The rest of the surface is black, or clear \
             when Blend is not Normal. Beside a see-through picture nothing is hidden."
        }
    }
}

/// The Picture shape section.
pub(super) fn picture_shape(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &Surface,
) {
    crate::theme::section_header(ui, TITLE);
    let Some(kind) = editor
        .project
        .source(&surface.source)
        .map(|s| s.kind.clone())
    else {
        note(ui, "Put something on this surface first.");
        return;
    };
    if Fit::is_not_for(&kind) {
        note(
            ui,
            "This is drawn for the exact place it is on, so it has no shape to choose: moved, it \
             would miss the hands and the things it follows.",
        );
        return;
    }
    let shared = surface.source_quad.is_some();
    let fit = surface.fit;
    let why = if shared { SHARED } else { LIVE };
    ui.add_enabled_ui(!shared && !editor.show_mode, |ui| {
        ui.horizontal_wrapped(|ui| {
            let auto_on = !fit.chosen && fit.toward_next <= 0.0;
            if automatic_choice(ui, auto_on).clicked() {
                // A click on the point may still be open: this is a step of its own.
                editor.commit();
                editor.set_fit(id, Fit::for_content(&kind));
                editor.commit();
            }
            for mode in FitMode::ALL {
                let on = fit.chosen && fit.mode == mode && fit.toward_next <= 0.0;
                let r = choice(ui, mode, on);
                param_menu(
                    &r,
                    editor,
                    &format!("/surface/{id}/fit"),
                    Some((0.0, 2.0)),
                    |v| format!("{v:.2}"),
                );
                if r.clicked() {
                    let to = Fit {
                        mode,
                        toward_next: 0.0,
                        chosen: true,
                        ..fit
                    };
                    // A click on the point may still be open: this is a step of its own.
                    editor.commit();
                    editor.set_fit(id, to);
                    editor.commit();
                }
            }
        });
    })
    .response
    .on_disabled_hover_text(why);
    if shared || editor.show_mode {
        note(ui, why);
        return;
    }
    if fit.toward_next > 0.0 {
        note(
            ui,
            "A cue or a controller has left it part of the way between two choices. Press one to \
             go there.",
        );
    } else if Fit::for_content(&kind).is_stretch() {
        note(
            ui,
            "lumap draws most of its own content at the surface's shape, so the choices can look \
             the same here. Tall scenes keep their shape under Automatic.",
        );
    }
    if fit.mode == FitMode::Fill {
        point_to_keep(ui, editor, state, id, surface);
    }
    if is_photo_or_film(&kind) {
        fit_all(ui, editor, id);
    }
}

/// The one press for every other photo, and why it is greyed out when it is.
fn fit_all(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let others = editor.photos_fitted_otherwise(id).len();
    let why = if editor.other_photos(id).next().is_none() {
        "There is no other unlocked photo or film on a surface of its own."
    } else {
        "Every other unlocked photo and film on a surface of its own already has this choice."
    };
    let r = ui
        .add_enabled(others > 0, egui::Button::new(ALL_LIKE_THIS))
        .on_hover_text(
            "Every other unlocked photo and film on a surface of its own gets this choice, as \
             one undo step. Each keeps its own point.",
        )
        .on_disabled_hover_text(why);
    if r.clicked() {
        editor.commit();
        let n = editor.fit_photos_like(id);
        editor.status = match n {
            1 => "1 other photo or film now has this shape. Undo puts it back.".into(),
            n => format!("{n} other photos and films now have this shape. Undo puts them back."),
        };
    }
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}

/// The Automatic choice: a balanced picture with soft sides inside the little surface.
fn automatic_choice(ui: &mut egui::Ui, on: bool) -> egui::Response {
    choice_card(ui, AUTOMATIC, AUTOMATIC_HINT, on, paint_automatic)
}

/// One choice: a drawing of a face on a wide surface, and its name under it.
fn choice(ui: &mut egui::Ui, mode: FitMode, on: bool) -> egui::Response {
    choice_card(ui, label(mode), hint(mode), on, |ui, wall| {
        paint_wall(ui, wall, mode);
    })
}

fn choice_card(
    ui: &mut egui::Ui,
    text: &str,
    tooltip: &str,
    on: bool,
    draw: impl FnOnce(&egui::Ui, Rect),
) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(84.0, 66.0), Sense::click());
    let enabled = ui.is_enabled();
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, text));
    if ui.is_rect_visible(rect) {
        let (fill, line) = if on {
            (SIGNAL.linear_multiply(0.14), SIGNAL)
        } else if r.hovered() || r.has_focus() {
            (RAISED, MUTED)
        } else {
            (PANEL, LINE)
        };
        let p = ui.painter();
        p.rect(
            rect,
            4.0,
            fill,
            Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        let wall = Rect::from_center_size(rect.center() - Vec2::new(0.0, 9.0), WALL);
        draw(ui, wall);
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 5.0),
            egui::Align2::CENTER_BOTTOM,
            text,
            egui::FontId::proportional(11.0),
            if enabled { TEXT } else { MUTED },
        );
    }
    r.on_hover_text(tooltip)
}

fn paint_automatic(ui: &egui::Ui, wall: Rect) {
    let p = ui.painter().with_clip_rect(wall.intersect(ui.clip_rect()));
    p.rect_filled(wall, 0.0, Color32::BLACK);
    p.rect_filled(wall, 0.0, MUTED.linear_multiply(0.32));
    let photo = photo_on(wall, FitMode::Whole);
    p.rect_filled(photo, 0.0, MUTED);
    let at = |x: f32, y: f32| photo.min + photo.size() * Vec2::new(x, y);
    let round = |centre: Pos2, x: f32, y: f32| {
        egui::epaint::EllipseShape::filled(centre, photo.size() * Vec2::new(x, y), TEXT)
    };
    p.add(round(at(0.5, 1.0), 0.34, 0.28));
    p.add(round(at(0.5, 0.42), 0.17, 0.22));
    ui.painter()
        .rect_stroke(wall, 0.0, Stroke::new(1.0, LINE), egui::StrokeKind::Outside);
}

/// The little surface each choice is drawn on: twice as wide as it is tall.
const WALL: Vec2 = Vec2 { x: 68.0, y: 34.0 };

/// Where a square photo falls on the little surface.
fn photo_on(wall: Rect, mode: FitMode) -> Rect {
    match mode {
        FitMode::Stretch => wall,
        FitMode::Fill => {
            let size = Vec2::splat(wall.width());
            let over = (size.y - wall.height()) * FOCUS.y as f32;
            Rect::from_min_size(wall.min - Vec2::new(0.0, over), size)
        }
        FitMode::Whole => Rect::from_center_size(wall.center(), Vec2::splat(wall.height())),
    }
}

fn paint_wall(ui: &egui::Ui, wall: Rect, mode: FitMode) {
    let p = ui.painter().with_clip_rect(wall.intersect(ui.clip_rect()));
    p.rect_filled(wall, 0.0, Color32::BLACK);
    let photo = photo_on(wall, mode);
    p.rect_filled(photo, 0.0, MUTED);
    let at = |x: f32, y: f32| photo.min + photo.size() * Vec2::new(x, y);
    let round = |centre: Pos2, x: f32, y: f32| {
        egui::epaint::EllipseShape::filled(centre, photo.size() * Vec2::new(x, y), TEXT)
    };
    p.add(round(at(0.5, 1.0), 0.34, 0.28));
    p.add(round(at(0.5, 0.42), 0.17, 0.22));
    ui.painter()
        .rect_stroke(wall, 0.0, Stroke::new(1.0, LINE), egui::StrokeKind::Outside);
}

/// The content with the part Fill shows bright, and the point it keeps in view: dragged,
/// clicked, or moved with the arrow keys.
fn point_to_keep(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &Surface,
) {
    note(
        ui,
        "Drag the point onto what must stay in view, such as a face.",
    );
    let Some(frame) = editor.sources.frame(&surface.source).cloned() else {
        let why = editor.trouble_with(&surface.source).map(|t| t.said());
        note(
            ui,
            &why.unwrap_or_else(|| {
                "The picture is not here yet. The point can be set when it is.".into()
            }),
        );
        return;
    };
    let (tex, size) = state.thumbs.get(ui.ctx(), &surface.source, &frame);
    let shape = size.0.max(1) as f32 / size.1.max(1) as f32;
    // A margin on the right keeps the point clear of the panel's scrollbar.
    let w = (ui.available_width() - 16.0)
        .clamp(80.0, 240.0)
        .min(200.0 * shape);
    let (rect, r) =
        ui.allocate_exact_size(Vec2::new(w, (w / shape).max(24.0)), Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, POINT));
    let (fit, crop) = (surface.fit, surface.crop);
    let reads = format!(
        "{:.0}% across, {:.0}% down",
        fit.focus.x * 100.0,
        fit.focus.y * 100.0
    );
    r.ctx
        .accesskit_node_builder(r.id, |node| node.set_value(reads.clone()));
    let on_picture = |x: f64, y: f64| rect.min + rect.size() * Vec2::new(x as f32, y as f32);
    ui.painter().image(
        tex,
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    let output = editor.project.output(&surface.output);
    let output = output.map_or((1920, 1080), |o| (o.width, o.height));
    let shown = editor
        .project
        .placed(surface, output, (frame.width, frame.height))
        .crop;
    let bright = Rect::from_min_max(
        on_picture(shown.x, shown.y),
        on_picture(shown.x + shown.w, shown.y + shown.h),
    )
    .intersect(rect);
    super::super::inspectors::paint_left_out(ui, rect, bright);
    let point = on_picture(crop.x + fit.focus.x * crop.w, crop.y + fit.focus.y * crop.h);
    let ring = if r.has_focus() || r.hovered() {
        TEXT
    } else {
        Color32::BLACK
    };
    ui.painter()
        .circle(point, 6.0, SIGNAL, Stroke::new(2.0, ring));

    let mut to = fit.focus;
    let held = r.dragged() || r.clicked();
    if let (true, Some(pos)) = (held, r.interact_pointer_pos()) {
        let across = f64::from((pos.x - rect.min.x) / rect.width());
        let down = f64::from((pos.y - rect.min.y) / rect.height());
        to.x = ((across - crop.x) / crop.w).clamp(0.0, 1.0);
        to.y = ((down - crop.y) / crop.h).clamp(0.0, 1.0);
    }
    // A click stays open, so that the second click of a double one joins its undo step.
    if r.drag_started() || (r.clicked() && !r.double_clicked()) {
        editor.commit();
    }
    let keyed = r.has_focus() && step_with_keys(ui, r.id, &mut to);
    if r.double_clicked() {
        to = FOCUS;
    }
    ui.horizontal_wrapped(|ui| {
        note(ui, &reads);
        if ui
            .add_enabled(fit.focus != FOCUS, egui::Button::new(POINT_RESET).small())
            .on_hover_text("Back to the middle, a little above half way. Double-clicking the picture does the same.")
            .on_disabled_hover_text("The point is where it starts.")
            .clicked()
        {
            to = FOCUS;
            editor.commit();
            editor.set_fit(id, Fit { focus: to, ..fit });
            editor.commit();
        }
    });
    if keyed {
        editor.commit();
    }
    if to != fit.focus {
        editor.set_fit(id, Fit { focus: to, ..fit });
    }
    if r.drag_stopped() || r.double_clicked() || keyed {
        editor.commit();
    }
}

/// Moves the point one hundredth with an arrow key, a tenth with Shift.
fn step_with_keys(ui: &egui::Ui, id: egui::Id, to: &mut lumap_core::geom::Vec2) -> bool {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    let before = *to;
    ui.input(|i| {
        let step = if i.modifiers.shift { 0.1 } else { 0.01 };
        for (key, x, y) in [
            (egui::Key::ArrowLeft, -step, 0.0),
            (egui::Key::ArrowRight, step, 0.0),
            (egui::Key::ArrowUp, 0.0, -step),
            (egui::Key::ArrowDown, 0.0, step),
        ] {
            if i.key_pressed(key) {
                to.x = (to.x + x).clamp(0.0, 1.0);
                to.y = (to.y + y).clamp(0.0, 1.0);
            }
        }
    });
    *to != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_pictures_show_what_each_choice_does_to_a_square_photo() {
        let wall = Rect::from_min_size(Pos2::ZERO, WALL);
        assert_eq!(photo_on(wall, FitMode::Stretch), wall);
        let fill = photo_on(wall, FitMode::Fill);
        assert!((fill.width() - fill.height()).abs() < 1e-3 && fill.contains_rect(wall));
        let whole = photo_on(wall, FitMode::Whole);
        assert!((whole.width() - whole.height()).abs() < 1e-3 && wall.contains_rect(whole));
    }
}
