//! The page that fits the picture to the wall without a camera: the four corners of the light,
//! dragged on a drawing while the light on the wall follows.

use super::room::{Room, Scene};
use crate::editor::Editor;
use crate::theme::{INK, SIGNAL, TEXT};
use eframe::egui::{self, Rect, Stroke, Ui};
use lumap_core::geom::Vec2;
use lumap_core::warp::{Quad, WarpKind};
use lumap_session::first_light::wear;

/// What each corner is called, in the order a picture keeps them.
pub const CORNERS: [&str; 4] = [
    "Top left corner",
    "Top right corner",
    "Bottom right corner",
    "Bottom left corner",
];
/// The side of what can be grabbed around a corner.
const GRAB: f32 = 44.0;
/// How far an arrow key moves a corner, and with Shift.
const STEP: [f32; 2] = [0.005, 0.03];

/// Draws the room with the light between its corners, and moves the one that is dragged.
pub fn page(ui: &Ui, room: &Room, editor: &mut Editor) {
    let Some(wall) = wear::to_fit(&editor.project) else {
        return;
    };
    let quad = match editor.project.surface(&wall).map(|s| &s.warp) {
        Some(WarpKind::Quad(quad)) => *quad,
        _ => return,
    };
    let corners = quad.corners.map(|c| [c.x as f32, c.y as f32]);
    room.paint(ui.painter(), Scene::Fit(corners));
    let mut to = quad;
    let mut done = false;
    for (i, name) in CORNERS.into_iter().enumerate() {
        let at = room.on_light(corners[i]);
        let place = Rect::from_center_size(at, egui::Vec2::splat(GRAB));
        let id = ui.scope_id().with(("first-light-corner", i));
        let r = ui.interact(place, id, egui::Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if r.clicked() || r.drag_started() {
            r.request_focus();
        }
        let pointer = r.interact_pointer_pos().filter(|_| r.dragged());
        let mut share = pointer.map(|p| room.share(p));
        if r.has_focus() {
            let stepped = step_with_keys(ui, r.id, corners[i]);
            done |= stepped.is_some();
            share = share.or(stepped);
        }
        if let Some([x, y]) = share {
            to.set_corner(i, Vec2::new(f64::from(x), f64::from(y)));
        }
        done |= r.drag_stopped();
        let edge = if r.has_focus() || r.hovered() || r.dragged() {
            Stroke::new(4.0, TEXT)
        } else {
            Stroke::new(3.0, SIGNAL)
        };
        ui.painter().circle(at, 9.0, INK, edge);
        let _ = r
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Drag it, or move it with the arrow keys");
    }
    if to != quad && bulges_out(&to) {
        editor.set_warp(&wall, WarpKind::Quad(to));
    }
    if done {
        editor.commit();
    }
}

/// Where an arrow key moves `share` to: a little on, and more with Shift.
fn step_with_keys(ui: &Ui, id: egui::Id, mut share: [f32; 2]) -> Option<[f32; 2]> {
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
    let mut moved = false;
    ui.input(|i| {
        let step = STEP[usize::from(i.modifiers.shift)];
        for (key, x, y) in [
            (egui::Key::ArrowLeft, -step, 0.0),
            (egui::Key::ArrowRight, step, 0.0),
            (egui::Key::ArrowUp, 0.0, -step),
            (egui::Key::ArrowDown, 0.0, step),
        ] {
            if i.key_pressed(key) {
                share[0] = (share[0] + x).clamp(0.0, 1.0);
                share[1] = (share[1] + y).clamp(0.0, 1.0);
                moved = true;
            }
        }
    });
    moved.then_some(share)
}

/// Whether the corners still go round a picture that can be drawn: every one of them turns the
/// same way, by more than a hair.
fn bulges_out(quad: &Quad) -> bool {
    let c = quad.corners;
    (0..4).all(|i| {
        let (a, b, d) = (c[i], c[(i + 1) % 4], c[(i + 2) % 4]);
        (b.x - a.x) * (d.y - b.y) - (b.y - a.y) * (d.x - b.x) > 0.01
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_never_folds_the_picture_over() {
        let whole = Quad::full_frame();
        assert!(bulges_out(&whole));
        for (corner, to, fine) in [
            (0, (0.3, 0.2), true),
            (0, (0.6, 0.6), false),
            (2, (0.7, 0.8), true),
            (2, (0.1, 0.1), false),
            (1, (0.0, 0.0), false),
        ] {
            let mut quad = whole;
            quad.set_corner(corner, Vec2::new(to.0, to.1));
            assert_eq!(bulges_out(&quad), fine, "{corner} to {to:?}");
        }
    }
}
