//! The lamps on the Map canvas and in the Simulated Wall: a ring in the colour of each one's
//! light with its name, and putting one in its place by hand: the ring that shows where its
//! controller points, and the click or the drag for one that cannot point.

use super::handles::Mapping;
use super::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::game::ControllerLocation;
use lumap_core::geom::Vec2;
use lumap_session::state::lamps::RoomLamp;
use std::time::{Duration, Instant};

/// Half the width of a lamp's ring.
const RING: f32 = 8.0;

/// The marks of the lamps of one picture, each where it stands: a ring filled in its light's
/// colour while it is here, hollow while it is away, with its name beside it. A name keeps
/// clear of the other lamps: it goes to whichever side is free, shortened when none is. The
/// pointer or the keyboard on a ring shows the whole name.
pub fn marks(ui: &egui::Ui, painter: &egui::Painter, lamps: &[(Pos2, &RoomLamp)]) {
    let rings = lamps.iter().map(|(at, _)| ring_rect(*at));
    let mut busy: Vec<Rect> = rings.collect();
    for (at, lamp) in lamps {
        let colour = ring_colour(lamp);
        // On a dark tag, so it reads on any picture.
        let written =
            |text: String| painter.layout_no_wrap(text, egui::FontId::proportional(11.0), colour);
        let clip = painter.clip_rect();
        let whole = written(name_of(lamp));
        let place = free_spot(*at, whole.size(), clip, &busy);
        let (tag, galley) = if let Some(tag) = place {
            (tag, whole)
        } else {
            let short = written(shortened(&name_of(lamp)));
            let place = free_spot(*at, short.size(), clip, &busy);
            let tag = place.unwrap_or_else(|| spots(*at, short.size(), clip)[0]);
            (tag, short)
        };
        busy.push(tag);
        painter.rect_filled(tag, 3.0, crate::theme::INK.gamma_multiply(0.78));
        painter.galley(tag.min + TAG_EDGE, galley, colour);
    }
    // Over every name: where a lamp stands shows even in a crowd.
    for (at, lamp) in lamps {
        let [r, g, b] = lamp.rgb;
        if lamp.here && lamp.rgb != [0, 0, 0] {
            let light = Color32::from_rgb(r, g, b);
            painter.circle_filled(*at, 12.0, light.gamma_multiply(0.25));
            painter.circle_filled(*at, 4.0, light);
        }
        let id = ui.scope_id().with(("lamp-mark", &lamp.id, lamp.number));
        // It takes no click: those are for what lies under it.
        let r = ui.interact(ring_rect(*at), id, egui::Sense::focusable_noninteractive());
        let name = name_of(lamp);
        let label = format!("Lamp on the wall: {name}");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &label));
        let ring = if r.has_focus() {
            r.show_tooltip_text(&name);
            crate::theme::SIGNAL
        } else {
            ring_colour(lamp)
        };
        painter.circle_stroke(*at, RING, Stroke::new(1.8, ring));
        r.on_hover_text(name);
    }
}

/// What the lamp is called on the wall.
fn name_of(lamp: &RoomLamp) -> String {
    if lamp.here {
        lamp.name.clone()
    } else {
        format!("{} (away)", lamp.name)
    }
}

/// `name` cut to what fits in a crowd.
fn shortened(name: &str) -> String {
    const KEPT: usize = 8;
    if name.chars().count() <= KEPT + 3 {
        return name.to_string();
    }
    let start: String = name.chars().take(KEPT).collect();
    format!("{}...", start.trim_end())
}

fn ring_colour(lamp: &RoomLamp) -> Color32 {
    if lamp.here {
        crate::theme::TEXT
    } else {
        crate::theme::MUTED
    }
}

fn ring_rect(at: Pos2) -> Rect {
    Rect::from_center_size(at, egui::Vec2::splat(2.0 * RING))
}

/// From a name to the edge of its tag.
const TAG_EDGE: egui::Vec2 = egui::vec2(3.0, 1.0);

/// Where the tag of a name of `size` can go for the lamp at `at`, best first: right of it,
/// left, below and above, moved along to stay inside `clip`.
fn spots(at: Pos2, size: egui::Vec2, clip: Rect) -> [Rect; 4] {
    let size = size + 2.0 * TAG_EDGE;
    let gap = RING + 1.0;
    let middle = at.y - size.y * 0.5;
    let half = at.x - size.x * 0.5;
    let half = half.min(clip.right() - size.x).max(clip.left());
    [
        Pos2::new(at.x + gap, middle),
        Pos2::new(at.x - gap - size.x, middle),
        Pos2::new(half, at.y + gap),
        Pos2::new(half, at.y - gap - size.y),
    ]
    .map(|corner| Rect::from_min_size(corner, size))
}

/// The first of the [`spots`] that is inside `clip` and off everything in `busy`.
fn free_spot(at: Pos2, size: egui::Vec2, clip: Rect, busy: &[Rect]) -> Option<Rect> {
    let free = |r: &Rect| clip.contains_rect(*r) && !busy.iter().any(|b| b.intersects(*r));
    spots(at, size, clip).into_iter().find(free)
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
    editor.place_on(output, at)
}

/// The lamp being placed by hand, by id, if one is.
#[must_use]
pub fn placing(editor: &Editor) -> Option<String> {
    editor.game.pads.placing.as_ref().map(|p| p.id.clone())
}

/// Draws the lamps standing in `output`'s picture, the ring of one being placed, and takes the
/// click or the drag that puts it there. Returns whether a lamp is being placed: the click is
/// then nobody else's.
pub fn on_canvas(
    ui: &egui::Ui,
    editor: &mut Editor,
    response: &egui::Response,
    map: &Mapping,
    output: &str,
) -> bool {
    editor.placing_on(output);
    let placing = placing(editor);
    let painter = ui.painter_at(response.rect);
    if !editor.builtin_game_active() || placing.is_some() {
        let lamps = editor.room_lamps();
        // The one being placed is where its ring is.
        let others = lamps.iter().filter(|l| Some(&l.id) != placing.as_ref());
        let here = others.filter_map(|lamp| {
            let place = lamp.at.as_ref()?;
            let [x, y] = place.projector_pos?;
            (place.projector.as_deref() == Some(output))
                .then(|| (map.to_screen(Vec2::new(x, y)), lamp))
        });
        marks(ui, &painter, &here.collect::<Vec<_>>());
    }
    if placing.is_some() {
        take_place(ui, editor, response, map, output);
    }
    let rings = editor.placing_rings(Instant::now());
    for ring in rings.iter().filter(|r| r.projector == output) {
        let [x, y] = ring.pos;
        let at = map.to_screen(Vec2::new(x, y));
        paint_ring(&painter, at, CANVAS_RING, ring.rgb, ring.locked);
        // The controller moves it, and no mouse or key wakes the window for that.
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    if let Some(hint) = editor.placing_hint() {
        banner(&painter, response.rect, &hint);
    }
    placing.is_some()
}

/// Half the width of the ring of the lamp being placed, on the canvas.
const CANVAS_RING: f32 = 14.0;

/// The mouse puts the lamp being placed where it clicks, or where it lets go of the ring.
fn take_place(
    ui: &egui::Ui,
    editor: &mut Editor,
    response: &egui::Response,
    map: &Mapping,
    output: &str,
) {
    let inside = |p: Option<Pos2>| p.filter(|p| map.rect.contains(*p));
    if inside(response.hover_pos()).is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let at = inside(response.interact_pointer_pos()).map(|p| map.to_norm(p));
    let left = egui::PointerButton::Primary;
    if response.dragged_by(left) {
        if let Some(at) = at {
            editor.drag_placing(at);
        }
    }
    let dragged = editor.game.pads.placing.as_ref().and_then(|p| p.dragged);
    let put = if response.clicked() {
        at
    } else if response.drag_stopped_by(left) {
        // A drag that only moved the canvas about held no ring.
        dragged.map(|[x, y]| Vec2::new(x, y))
    } else {
        None
    };
    if let Some(at) = put {
        let place = place_on(editor, output, at);
        editor.put_lamp(place, false, Instant::now());
    }
}

/// The ring of a lamp being placed, on the wall itself: large enough to follow from across the
/// room. There is none while a show runs ([`Editor::placing_rings`]).
pub fn ring_on_wall(ui: &egui::Ui, editor: &Editor, area: Rect, output: &str, now: Instant) {
    let rings = editor.placing_rings(now);
    for ring in rings.iter().filter(|r| r.projector == output) {
        let [x, y] = ring.pos.map(|v| v as f32);
        let at = area.min + egui::vec2(x * area.width(), y * area.height());
        let radius = area.height() * 0.05;
        paint_ring(ui.painter(), at, radius, ring.rgb, ring.locked);
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
}

/// A ring with a dot in its middle, filled once it is locked.
fn paint_ring(painter: &egui::Painter, at: Pos2, radius: f32, rgb: [u8; 3], locked: bool) {
    let [r, g, b] = rgb;
    let colour = Color32::from_rgb(r, g, b);
    let line = (radius * 0.16).max(2.0);
    if locked {
        painter.circle_filled(at, radius, colour.gamma_multiply(0.6));
    }
    // Dark on both sides, so it shows on a picture of its own colour.
    painter.circle_stroke(at, radius, Stroke::new(line * 2.0, Color32::BLACK));
    painter.circle_stroke(at, radius, Stroke::new(line, colour));
    painter.circle_filled(at, line * 1.2, colour);
}

/// Puts the lamp `id` at `place`, and says so.
pub fn put(editor: &mut Editor, id: &str, place: ControllerLocation) {
    if placing(editor).as_deref() == Some(id) || editor.start_placing(id) {
        editor.put_lamp(place, false, Instant::now());
    }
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_keeps_off_the_lamps_beside_it() {
        let clip = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0));
        let (short, long) = (egui::vec2(30.0, 14.0), egui::vec2(160.0, 14.0));
        let (a, b) = (Pos2::new(200.0, 100.0), Pos2::new(330.0, 100.0));
        let rings = [ring_rect(a), ring_rect(b)];
        let spot = free_spot(a, short, clip, &rings).unwrap();
        assert!(spot.left() > a.x, "right of it when there is room");
        // At the right edge, with a lamp on the left: below.
        let spot = free_spot(b, long, clip, &rings).unwrap();
        assert!(!spot.intersects(rings[0]) && !spot.intersects(rings[1]));
        assert!(spot.top() > b.y, "{spot:?}");
        // With no room on any side the name is cut.
        assert_eq!(free_spot(a, long, clip, &[clip]), None);
        assert_eq!(shortened("The one on the top shelf"), "The one...");
        assert_eq!(shortened("Pad 7 (away)"), "Pad 7 (a...");
        assert_eq!(shortened("Top shelf"), "Top shelf");
    }
}
