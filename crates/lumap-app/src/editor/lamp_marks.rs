//! The lamps on the Map canvas and in the Simulated Wall: a ring in the colour of each one's
//! light with its name, and putting one somewhere by hand for a controller the camera cannot
//! find (no light bar, out of the camera's sight).

use super::handles::Mapping;
use super::panels::steps::map_views::{projector_norm_to_view_norm_with, SeenFrom};
use super::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::game::ControllerLocation;
use lumap_core::geom::Vec2;
use lumap_session::state::lamps::RoomLamp;

/// What the canvas says while a lamp is being placed.
#[must_use]
pub fn placing_hint(name: &str) -> String {
    format!("Click where {name} stands. Esc to stop.")
}

/// One lamp's mark at `at`: filled in its light's colour while it is here, hollow while it is
/// away.
pub fn mark(painter: &egui::Painter, at: Pos2, lamp: &RoomLamp) {
    let [r, g, b] = lamp.rgb;
    let ring = if lamp.here {
        crate::theme::INFO
    } else {
        crate::theme::MUTED
    };
    if lamp.here && lamp.rgb != [0, 0, 0] {
        let light = Color32::from_rgb(r, g, b);
        painter.circle_filled(at, 12.0, light.gamma_multiply(0.25));
        painter.circle_filled(at, 4.0, light);
    }
    painter.circle_stroke(at, 8.0, Stroke::new(1.8, ring));
    let text = if lamp.here {
        lamp.name.clone()
    } else {
        format!("{} (away)", lamp.name)
    };
    // On a dark tag, so it reads on any picture.
    let font = egui::FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(text, font, ring);
    let clip = painter.clip_rect();
    let mut corner = at + egui::vec2(12.0, -galley.size().y * 0.5);
    if corner.x + galley.size().x + 4.0 > clip.right() {
        corner.x = at.x - 12.0 - galley.size().x;
    }
    let tag = Rect::from_min_size(corner, galley.size()).expand2(egui::vec2(3.0, 1.0));
    painter.rect_filled(tag, 3.0, crate::theme::INK.gamma_multiply(0.78));
    painter.galley(corner, galley, ring);
}

/// A soft glow of `rgb` over `radius` round `at`, added to what is there as light is.
pub fn glow(painter: &egui::Painter, at: Pos2, radius: f32, rgb: [u8; 3], strength: f32) {
    const STEPS: u32 = 28;
    let share = strength.clamp(0.0, 1.0);
    let [r, g, b] = rgb.map(|c| (f32::from(c) * share).round().clamp(0.0, 255.0) as u8);
    if (r, g, b) == (0, 0, 0) {
        return;
    }
    let mut mesh = egui::Mesh::default();
    // No alpha: the colour adds to the picture instead of covering it.
    mesh.colored_vertex(at, Color32::from_rgba_premultiplied(r, g, b, 0));
    for (ring, level) in [(0.45f32, 0.30f32), (1.0, 0.0)] {
        for i in 0..STEPS {
            let turn = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            let p = at + egui::vec2(turn.cos(), turn.sin()) * radius * ring;
            let dim = |c: u8| (f32::from(c) * level) as u8;
            mesh.colored_vertex(
                p,
                Color32::from_rgba_premultiplied(dim(r), dim(g), dim(b), 0),
            );
        }
    }
    for i in 0..STEPS {
        let next = (i + 1) % STEPS;
        let (inner, outer) = (1 + i, 1 + STEPS + i);
        let (inner_next, outer_next) = (1 + next, 1 + STEPS + next);
        mesh.add_triangle(0, inner, inner_next);
        mesh.add_triangle(inner, outer, outer_next);
        mesh.add_triangle(inner, outer_next, inner_next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The place of the point `at` (0 to 1) of `output`'s picture.
#[must_use]
pub fn place_on(editor: &Editor, output: &str, at: Vec2) -> ControllerLocation {
    let camera = editor.scans.get(output).and_then(|scan| {
        let seen = &SeenFrom::MainCamera;
        projector_norm_to_view_norm_with(&scan, seen, at, &editor.project.viewpoints)
    });
    super::scan::beacon::place_by_hand(&editor.project, output, at, camera)
}

/// The name of the lamp being placed by hand, if one is.
#[must_use]
pub fn placing(editor: &Editor) -> Option<(String, String)> {
    let id = editor.game.pads.placing.clone()?;
    let name = editor.pad_name(&id);
    Some((id, name))
}

/// Draws the lamps standing in `output`'s picture, and takes the click that puts one there.
/// Returns whether a lamp is being placed: the click is then nobody else's.
pub fn on_canvas(
    ui: &egui::Ui,
    editor: &mut Editor,
    response: &egui::Response,
    map: &Mapping,
    output: &str,
) -> bool {
    let placing = placing(editor);
    let painter = ui.painter_at(response.rect);
    if !editor.builtin_game_active() || placing.is_some() {
        for lamp in editor.room_lamps() {
            let Some(place) = &lamp.place else { continue };
            if place.projector.as_deref() != Some(output) {
                continue;
            }
            if let Some([x, y]) = place.projector_pos {
                mark(&painter, map.to_screen(Vec2::new(x, y)), &lamp);
            }
        }
    }
    let Some((id, name)) = placing else {
        return false;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        editor.game.pads.placing = None;
        return true;
    }
    if let Some(at) = response.hover_pos().filter(|p| map.rect.contains(*p)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        painter.circle_stroke(at, 9.0, Stroke::new(2.0, crate::theme::SIGNAL));
    }
    banner(&painter, response.rect, &placing_hint(&name));
    if response.clicked() {
        let at = response
            .interact_pointer_pos()
            .filter(|p| map.rect.contains(*p));
        if let Some(p) = at {
            let place = place_on(editor, output, map.to_norm(p));
            put(editor, &id, &name, place);
        }
    }
    true
}

/// Puts the lamp being placed at `place`, and says so.
pub fn put(editor: &mut Editor, id: &str, name: &str, place: ControllerLocation) {
    let said = super::scan::beacon::describe_place(name, &place);
    editor.game.pads.placing = None;
    if editor.show_mode {
        editor.status = "Lamps keep their places while the show runs.".into();
        return;
    }
    editor.place_lamp(id, place);
    editor.status = format!("{said}, placed by hand.");
}

/// A line of words across the top of `area` that reads on any picture.
pub fn banner(painter: &egui::Painter, area: Rect, words: &str) {
    let font = egui::FontId::proportional(14.0);
    let wide = (area.width() - 32.0).max(80.0);
    let galley = painter.layout(words.to_string(), font, crate::theme::INK, wide);
    let at = Pos2::new(area.center().x - galley.size().x * 0.5, area.top() + 28.0);
    let tag = Rect::from_min_size(at, galley.size()).expand2(egui::vec2(10.0, 5.0));
    painter.rect_filled(tag, 6.0, crate::theme::SIGNAL);
    painter.galley(at, galley, crate::theme::INK);
}
