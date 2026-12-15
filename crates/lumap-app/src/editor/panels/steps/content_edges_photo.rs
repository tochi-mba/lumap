//! The room's own photo above the list of its edges: every edge the list shows is outlined
//! where it is, so a name and a place are learnt together, before anything is switched on.

use crate::editor::scan::ScanData;
use crate::editor::state::room_edges::EdgeRow;
use crate::theme::{INK, OVERLAY_CLUTTER, SIGNAL, TEXT};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, TextureHandle};
use std::sync::{Arc, Weak};

/// The widest picture kept on the graphics card for it; the panel is narrower than this.
const WIDEST: u32 = 720;
/// The tallest the photo is drawn, so the list under it stays in sight.
const TALLEST: f32 = 260.0;
/// How near an outline the pointer picks it up, in points.
const NEAR: f32 = 16.0;
/// The photo is drawn this bright, so the outlines stand out on it.
const DIMMED: Color32 = Color32::from_gray(176);
/// Light that is on, as it is drawn on the photo.
const LIT: Color32 = Color32::from_rgb(255, 196, 120);

/// A scan's photo, cut to what the projector lights, kept until another scan takes its place.
#[derive(Clone)]
struct Photo {
    of: Weak<ScanData>,
    tex: TextureHandle,
    /// Left, top, right and bottom of the cut, as shares of the photo.
    frame: [f64; 4],
}

/// Cuts `scan`'s photo to the part the projector lights, no wider than [`WIDEST`].
fn cut(scan: &ScanData) -> (egui::ColorImage, [f64; 4]) {
    let photo = scan.camera_photo();
    let frame = scan.lit_frame();
    let (w, h) = (f64::from(photo.width), f64::from(photo.height));
    let (x0, y0) = (frame[0] * w, frame[1] * h);
    let (cw, ch) = ((frame[2] - frame[0]) * w, (frame[3] - frame[1]) * h);
    let step = (cw / f64::from(WIDEST)).max(1.0);
    let (tw, th) = (
        (cw / step).round().max(1.0) as u32,
        (ch / step).round().max(1.0) as u32,
    );
    let pixels = (0..th)
        .flat_map(|y| (0..tw).map(move |x| (x, y)))
        .map(|(x, y)| {
            let px = (x0 + (f64::from(x) + 0.5) * step) as u32;
            let py = (y0 + (f64::from(y) + 0.5) * step) as u32;
            let [r, g, b, _] = photo.get(px.min(photo.width - 1), py.min(photo.height - 1));
            Color32::from_rgb(r, g, b)
        })
        .collect();
    (
        egui::ColorImage::new([tw as usize, th as usize], pixels),
        frame,
    )
}

/// The texture of `scan`'s photo, made the first time a scan is shown.
fn texture(ctx: &egui::Context, scan: &Arc<ScanData>) -> Photo {
    let id = egui::Id::NULL.with(("lumap-room-edge-photo", &scan.projector));
    let kept = ctx
        .data(|d| d.get_temp::<Photo>(id))
        .filter(|p| p.of.as_ptr() == Arc::as_ptr(scan));
    kept.unwrap_or_else(|| {
        let (image, frame) = cut(scan);
        let name = format!("room-edges:{}", scan.projector);
        let made = Photo {
            of: Arc::downgrade(scan),
            tex: ctx.load_texture(name, image, egui::TextureOptions::LINEAR),
            frame,
        };
        ctx.data_mut(|d| d.insert_temp(id, made.clone()));
        made
    })
}

/// How far `p` is from the shape `points`, 0 inside it.
fn away(points: &[Pos2], p: Pos2) -> f32 {
    let mut inside = false;
    let mut near = f32::INFINITY;
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        let along = b - a;
        let t = ((p - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
        near = near.min(p.distance(a + along * t));
    }
    if inside {
        0.0
    } else {
        near
    }
}

/// The photo on screen with the edges that can be pointed at on it. The outlines are drawn
/// last ([`Self::outline`]), when it is known which row of the list is pointed at.
pub(super) struct EdgePhoto {
    rect: Rect,
    painter: egui::Painter,
    over: egui::layers::ShapeIdx,
    /// Each edge's place in the list it was made from, and its outline on screen.
    shapes: Vec<(usize, Vec<Pos2>)>,
    /// The edge under the pointer, by its place in the list.
    pub pointed: Option<usize>,
    /// Whether it was clicked.
    pub clicked: bool,
}

impl EdgePhoto {
    /// Draws the photo across the panel with `rows` ready to be outlined on it.
    pub(super) fn show(ui: &mut egui::Ui, scan: &Arc<ScanData>, rows: &[&EdgeRow]) -> Self {
        let photo = texture(ui.ctx(), scan);
        let [tw, th] = photo.tex.size().map(|v| v.max(1) as f32);
        let width = ui.available_width().max(40.0);
        let scale = (width / tw).min(TALLEST / th);
        let (whole, response) = ui.allocate_exact_size(egui::vec2(width, th * scale), Sense::CLICK);
        let rect = Rect::from_center_size(whole.center(), egui::vec2(tw, th) * scale);
        response.widget_info(|| {
            let name = format!("Photo of your room with its edges, {}", scan.projector);
            egui::WidgetInfo::labeled(egui::Role::Image, true, name)
        });
        let painter = ui.painter_at(rect);
        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
        painter.image(photo.tex.id(), rect, uv, DIMMED);
        let [l, t, r, b] = photo.frame;
        let shapes: Vec<(usize, Vec<Pos2>)> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.seen.len() >= 3)
            .map(|(i, row)| {
                let at = |p: &lumap_core::geom::Vec2| {
                    egui::pos2(
                        rect.left() + ((p.x - l) / (r - l)) as f32 * rect.width(),
                        rect.top() + ((p.y - t) / (b - t)) as f32 * rect.height(),
                    )
                };
                (i, row.seen.iter().map(at).collect())
            })
            .collect();
        let pointed = response.hover_pos().and_then(|p| {
            shapes
                .iter()
                .map(|(i, s)| (*i, away(s, p)))
                .filter(|(_, d)| *d <= NEAR)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        let clicked = pointed.is_some() && response.clicked();
        if pointed.is_some() {
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let over = painter.add(Shape::Noop);
        Self {
            rect,
            painter,
            over,
            shapes,
            pointed,
            clicked,
        }
    }

    /// Outlines the edges: lit ones in the colour of light, the one pointed at in the signal
    /// colour with its name beside it.
    pub(super) fn outline(self, rows: &[&EdgeRow], pointed: Option<usize>) {
        let mut all = Vec::new();
        let last = self.shapes.iter().filter(|(i, _)| Some(*i) == pointed);
        let first = self.shapes.iter().filter(|(i, _)| Some(*i) != pointed);
        for (i, shape) in first.chain(last) {
            let row = rows[*i];
            let here = Some(*i) == pointed;
            let lit = row.light.is_on();
            let (colour, width) = match (here, lit, row.keep_dark) {
                (true, _, _) => (SIGNAL, 2.5),
                (_, true, _) => (LIT, 2.5),
                (_, _, true) => (OVERLAY_CLUTTER, 1.0),
                _ => (TEXT, 1.2),
            };
            if lit || here {
                let fill = colour.gamma_multiply(if lit { 0.55 } else { 0.25 });
                all.push(Shape::convex_polygon(shape.clone(), fill, Stroke::NONE));
            }
            // A dark line under the bright one, so it reads on a white wall too.
            for (colour, width) in [(INK.gamma_multiply(0.7), width + 2.0), (colour, width)] {
                all.push(Shape::closed_line(
                    shape.clone(),
                    Stroke::new(width, colour),
                ));
            }
        }
        if let Some((i, shape)) = self.shapes.iter().find(|(i, _)| Some(*i) == pointed) {
            all.extend(self.name_tag(&rows[*i].name, shape));
        }
        self.painter.set(self.over, Shape::Vec(all));
    }

    /// The name of the edge pointed at, over or under it, always inside the photo.
    fn name_tag(&self, name: &str, shape: &[Pos2]) -> [Shape; 2] {
        let pad = egui::vec2(6.0, 3.0);
        let room = (self.rect.width() - 2.0 * pad.x - 8.0).max(40.0);
        let font = egui::FontId::proportional(12.0);
        let text = self.painter.layout(name.to_string(), font, TEXT, room);
        let size = text.size() + 2.0 * pad;
        let on = Rect::from_points(shape);
        let above = on.top() - size.y - 5.0;
        let y = if above >= self.rect.top() + 2.0 {
            above
        } else {
            (on.bottom() + 5.0).min(self.rect.bottom() - size.y - 2.0)
        };
        let least = self.rect.left() + 2.0;
        let x = (on.center().x - size.x / 2.0)
            .min(self.rect.right() - size.x - 2.0)
            .max(least);
        let tag = Rect::from_min_size(egui::pos2(x, y), size);
        [
            Shape::rect_filled(tag, 5.0, INK.gamma_multiply(0.88)),
            Shape::galley(tag.min + pad, text, TEXT),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_outline_is_picked_up_and_one_under_the_pointer_first() {
        let bar = [
            egui::pos2(10.0, 10.0),
            egui::pos2(110.0, 10.0),
            egui::pos2(110.0, 14.0),
            egui::pos2(10.0, 14.0),
        ];
        assert!(away(&bar, egui::pos2(50.0, 12.0)) <= 0.0);
        assert!((away(&bar, egui::pos2(50.0, 24.0)) - 10.0).abs() < 1e-4);
        assert!((away(&bar, egui::pos2(113.0, 18.0)) - 5.0).abs() < 1e-4);
    }

    #[test]
    fn the_photo_is_cut_to_the_lit_part_and_never_wider_than_it_needs_to_be() {
        let mut scan = crate::editor::scan::leaning_scan("left");
        scan.lit = Some([40, 20, 120, 70]);
        let (image, frame) = cut(&scan);
        assert!(frame[0] > 0.0 && frame[2] < 1.0);
        assert!(image.size[0] <= WIDEST as usize && image.size[0] >= 80);
    }
}
