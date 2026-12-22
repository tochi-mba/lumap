//! The page to pick something beautiful on: six pictures, where it plays, and the button that
//! keeps it.

use super::room::{Room, Scene};
use super::words::{Words, ELSEWHERE};
use super::{inside, playing, quiet, tips, trouble, Asked, Run, View};
use crate::editor::canvas::CanvasState;
use crate::editor::panels::steps::room_previews;
use crate::editor::panels::steps::setup::display_name;
use crate::editor::Editor;
use crate::theme::{self, LINE, MUTED, PANEL, SIGNAL, TEXT};
use eframe::egui::{self, Align, CornerRadius, Layout, Pos2, Rect, Stroke, Ui, Vec2};
use lumap_core::looks;
use lumap_session::first_light::wear::{self, Piece, Thing};
use lumap_session::first_light::{Page, Press};

/// What the whole wall is called beside the things on it.
pub const WHOLE_WALL: &str = "The whole wall";
/// The space between two pictures.
const GAP: f32 = 12.0;
/// The height of a picture's name.
const NAME: f32 = 30.0;
/// Two rows of pictures lower than this become one.
const LOW_TILE: f32 = 76.0;
/// The most a row of six is high while the practice wall has the room above it.
const SMALL_TILE: f32 = 112.0;
/// The size the pictures are drawn at, in pixels.
const DRAWN: (u32, u32) = (352, 198);
/// The moment of each look its picture shows, in seconds.
const MOMENT: f64 = 6.0;

/// Draws the page.
#[allow(clippy::too_many_arguments)]
pub fn page(
    ui: &mut Ui,
    rect: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    run: &mut Run,
    view: &View<'_>,
    words: &Words,
    asked: &mut Vec<Asked>,
) {
    let (above, button) = rect.split_top_bottom_at_y(rect.bottom() - 62.0);
    let low = rect.height() < super::LOW;
    let head = inside(ui, above, Layout::top_down(Align::Center), |ui| {
        super::says(ui, words, low);
        let why = run.machine.trouble().or(run.said.as_deref());
        if let Some(why) = why {
            trouble(ui, why);
        }
        beside(ui, run, view, asked);
        chips(ui, editor, run, asked);
        ui.min_rect().bottom()
    });
    let left = Rect::from_min_max(
        Pos2::new(above.left(), head + GAP),
        Pos2::new(above.right(), above.bottom().max(head + GAP + LOW_TILE)),
    );
    if run.machine.help() {
        inside(ui, left, Layout::top_down(Align::Center), |ui| {
            super::scroll(ui, "first-light-pick-help", |ui| tips(ui, Page::Pick));
        });
    } else if run.machine.practice() {
        let tiles = SMALL_TILE.min(left.height() * 0.45).max(LOW_TILE);
        let (picture, row) = left.split_top_bottom_at_y(left.bottom() - tiles);
        let picture = picture.with_max_y(picture.bottom() - GAP);
        let room = Room::within(picture);
        room.paint(&ui.painter_at(picture), Scene::Picture);
        playing(ui, room.picture(), editor, canvas, run, view);
        pictures(ui, row, run, asked);
    } else {
        pictures(ui, left, run, asked);
    }
    inside(ui, button, Layout::top_down(Align::Center), |ui| {
        ui.add_space(8.0);
        if let Some((text, ask)) = &words.main {
            let r = theme::primary_button_large(ui, text);
            run.focus(&r, text);
            if r.clicked() {
                asked.push(ask.clone());
            }
        }
    });
}

/// What can be done about something that came between: another folder when it could not be
/// saved, and the projector that came while this went on without one.
fn beside(ui: &mut Ui, run: &Run, view: &View<'_>, asked: &mut Vec<Asked>) {
    if run.machine.trouble().is_some() {
        ui.add_space(6.0);
        if quiet(ui, ELSEWHERE).clicked() {
            asked.push(Asked::Press(Press::SaveElsewhere));
        }
    }
    if !run.machine.practice() {
        return;
    }
    for name in run.machine.free() {
        let called = view
            .monitor(name)
            .map_or_else(|| name.clone(), display_name);
        ui.add_space(6.0);
        if quiet(ui, &format!("Light up {called}")).clicked() {
            asked.push(Asked::Press(Press::Display(name.clone())));
        }
    }
}

/// Where it plays: the whole wall, or one thing the camera found on it.
fn chips(ui: &mut Ui, editor: &Editor, run: &Run, asked: &mut Vec<Asked>) {
    let things = if run.machine.known() {
        wear::things(editor)
    } else {
        Vec::new()
    };
    if things.is_empty() {
        return;
    }
    ui.add_space(10.0);
    // A row is as wide as it was the frame before, so it can stand in the middle.
    let id = ui.scope_id().with("first-light-where");
    let was: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let lead = ((ui.available_width() - was) * 0.5).max(0.0);
    let gap = ui.spacing().item_spacing.x;
    let mut width = 0.0;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(lead);
        let whole = std::iter::once((WHOLE_WALL.to_string(), None));
        let each = things.into_iter().map(|t| (t.name.clone(), Some(t)));
        for (name, thing) in whole.chain(each) {
            let on = same_place(run.machine.on(), thing.as_ref());
            let r = theme::choice(ui, on, name.as_str());
            width += r.rect.width() + gap;
            if r.clicked() && !on {
                asked.push(Asked::Press(Press::On(thing)));
            }
        }
    });
    if (width - was).abs() > 1.0 {
        ui.data_mut(|d| d.insert_temp(id, width));
        ui.ctx().request_repaint();
    }
}

/// Whether two places are one: a thing keeps its place when its name changes.
fn same_place(a: Option<&Thing>, b: Option<&Thing>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.projector == b.projector && a.index == b.index,
        _ => false,
    }
}

/// How many pictures stand beside each other in `place`, and the size of one.
fn grid(place: Vec2) -> (usize, Vec2) {
    let two_rows = (place.y - GAP) * 0.5;
    let columns = if two_rows < LOW_TILE { 6 } else { 3 };
    let rows = 6 / columns;
    let across = (place.x - GAP * (columns - 1) as f32) / columns as f32;
    let high = (place.y - GAP * (rows - 1) as f32) / rows as f32;
    let width = across.min(330.0);
    let height = high.min((width * 9.0 / 16.0) + NAME);
    (columns, Vec2::new(width, height))
}

fn pictures(ui: &Ui, place: Rect, run: &mut Run, asked: &mut Vec<Asked>) {
    let (columns, size) = grid(place.size());
    let rows = 6 / columns;
    let step = size + Vec2::splat(GAP);
    let whole = Vec2::new(step.x * columns as f32, step.y * rows as f32) - Vec2::splat(GAP);
    let from = place.center() - whole * 0.5;
    // One picture is drawn a frame: the page is there at once and fills in.
    let mut may_draw = true;
    for (i, piece) in run.machine.pieces().into_iter().enumerate() {
        let at = Vec2::new(step.x * (i % columns) as f32, step.y * (i / columns) as f32);
        let on = run.machine.playing() == i;
        let tile = Rect::from_min_size(from + at, size);
        let picture = match piece {
            Piece::Look(name) => look_picture(ui.ctx(), run, name, &mut may_draw),
            Piece::Room(_) => None,
        };
        if tile_button(ui, tile, piece, on, picture.as_ref()).clicked() {
            asked.push(Asked::Press(Press::Play(i)));
        }
    }
}

/// The picture of the look `name`, drawn once.
fn look_picture(
    ctx: &egui::Context,
    run: &mut Run,
    name: &'static str,
    may_draw: &mut bool,
) -> Option<egui::TextureHandle> {
    if let Some(there) = run.pictures.get(name) {
        return Some(there.clone());
    }
    let look = looks::find(name)?;
    if !std::mem::take(may_draw) {
        ctx.request_repaint();
        return None;
    }
    let (w, h) = DRAWN;
    let at = MOMENT * f64::from(look.speed);
    let frame = lumap_sources::generator::render_sized(look.kind, at, look.color, w, h);
    let size = [frame.width as usize, frame.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &frame.rgba);
    let made = ctx.load_texture(
        format!("first-light-{name}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    run.pictures.insert(name, made.clone());
    Some(made)
}

/// One picture with its name: a press plays it on the wall.
fn tile_button(
    ui: &Ui,
    rect: Rect,
    piece: Piece,
    on: bool,
    picture: Option<&egui::TextureHandle>,
) -> egui::Response {
    let id = ui.scope_id().with(("first-light-piece", piece.name()));
    let r = ui.interact(rect, id, egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, piece.name()));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, PANEL);
    let (image, name) = rect.split_top_bottom_at_y(rect.bottom() - NAME);
    match (piece, picture) {
        (Piece::Room(effect), _) => {
            painter.extend(room_previews::shapes(image.shrink(3.0), effect));
        }
        (Piece::Look(_), Some(texture)) => {
            // Its middle, as wide as the tile: never squeezed.
            let aspect = image.aspect_ratio() / texture.aspect_ratio();
            let part = Vec2::new(aspect.min(1.0), aspect.recip().min(1.0));
            let round = CornerRadius {
                nw: 9,
                ne: 9,
                sw: 0,
                se: 0,
            };
            egui::Image::new(texture)
                .uv(Rect::from_center_size(Pos2::new(0.5, 0.5), part))
                .corner_radius(round)
                .paint_at(ui, image);
        }
        (Piece::Look(_), None) => {}
    }
    named(ui, name, piece.name(), on);
    let edge = if on {
        Stroke::new(2.0, SIGNAL)
    } else if r.hovered() || r.has_focus() {
        Stroke::new(2.0, TEXT)
    } else {
        Stroke::new(1.0, LINE)
    };
    painter.rect_stroke(rect, 10.0, edge, egui::StrokeKind::Inside);
    if r.has_focus() && on {
        painter.rect_stroke(
            rect.shrink(3.0),
            8.0,
            Stroke::new(1.0, TEXT),
            egui::StrokeKind::Inside,
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(piece.name())
}

/// The name under a picture, and that this is the one that plays.
fn named(ui: &Ui, rect: Rect, name: &str, on: bool) {
    let wide = rect.width() > 230.0;
    let size = if wide { 14.0 } else { 12.0 };
    let painter = ui.painter_at(rect.shrink2(Vec2::new(8.0, 0.0)));
    let mut from = rect.left() + 10.0;
    if on {
        painter.circle_filled(Pos2::new(from + 4.0, rect.center().y), 4.0, SIGNAL);
        from += 14.0;
    }
    let font = egui::FontId::proportional(size);
    let at = Pos2::new(from, rect.center().y);
    painter.text(at, egui::Align2::LEFT_CENTER, name, font, TEXT);
    if on && wide {
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "playing",
            egui::FontId::proportional(12.0),
            MUTED,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_pictures_fit_every_window() {
        for (w, h) in [
            (1232.0, 460.0),
            (752.0, 300.0),
            (752.0, 180.0),
            (752.0, 112.0),
            (592.0, 90.0),
        ] {
            let (columns, size) = grid(Vec2::new(w, h));
            let rows = 6 / columns;
            let across = size.x * columns as f32 + GAP * (columns - 1) as f32;
            let down = size.y * rows as f32 + GAP * (rows - 1) as f32;
            assert!(across <= w + 0.1 && down <= h + 0.1, "{w} {h}: {size:?}");
            assert!(size.y > NAME + 20.0, "{w} {h}: {size:?}");
        }
    }
}
