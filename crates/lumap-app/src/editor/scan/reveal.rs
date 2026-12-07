//! The reveal. When a scan lands, each scanned projector draws what the scan found onto the
//! real wall for a few seconds: a line of light crosses it and leaves the room's edges glowing
//! exactly where they are, the found surfaces' outlines draw themselves on, and the show comes
//! back. It is the proof that lumap knows the room, and an honest check: outlines that sit
//! beside the real edges mean the camera or the projector moved since.
//!
//! This is the timeline, its geometry and its painting: the projector windows paint it on the
//! wall and the scan sheet paints the same moments over the projector's-eye photo.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_vision::find::Suggestion;
use lumap_vision::{Gray, Rgba};
use std::time::{Duration, Instant};

/// How long the whole reveal takes.
pub const LENGTH: Duration = Duration::from_millis(3600);
/// The show fades to black over this long, in seconds.
const DARK: f32 = 0.3;
/// The line of light has crossed the wall by this many seconds.
const SWEPT: f32 = 1.9;
/// The found outlines are drawn by this many seconds; then everything fades.
const DRAWN: f32 = 2.8;
/// How strongly the edges still glow once the outlines are drawn.
const EDGES_AFTER: f32 = 0.45;

/// A reveal in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reveal {
    started: Instant,
    /// The projectors it plays on.
    projectors: Vec<String>,
    /// Projector windows opened for it, to close when it ends.
    opened: Vec<String>,
}

/// One moment of a reveal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// How strongly the reveal covers the show: in over the first moments, out over the last.
    pub cover: f32,
    /// How far the line of light has crossed, 0 (left) to 1 (right).
    pub sweep: f32,
    /// How strongly the room's edges glow behind the line.
    pub edges: f32,
    /// How much of each found outline is drawn, 0 to 1.
    pub outlines: f32,
}

/// Slow, fast, slow, from 0 to 1.
fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Reveal {
    /// A reveal on `projectors` starting now; `opened` are the windows opened for it.
    pub fn new(projectors: Vec<String>, opened: Vec<String>, now: Instant) -> Self {
        Self {
            started: now,
            projectors,
            opened,
        }
    }

    /// True when it plays on this projector.
    pub fn covers(&self, projector: &str) -> bool {
        self.projectors.iter().any(|p| p == projector)
    }

    /// The projector windows opened for it.
    pub fn opened(&self) -> &[String] {
        &self.opened
    }

    /// The moment it has reached, or `None` once it is over.
    pub fn at(&self, now: Instant) -> Option<Moment> {
        let t = now.saturating_duration_since(self.started);
        (t < LENGTH).then(|| moment(t.as_secs_f32()))
    }
}

/// The reveal `t` seconds in.
fn moment(t: f32) -> Moment {
    let length = LENGTH.as_secs_f32();
    let out = 1.0 - ease((t - DRAWN) / (length - DRAWN));
    let outlines = ease((t - SWEPT) / (DRAWN - SWEPT));
    Moment {
        cover: ease(t / DARK) * out,
        sweep: ease((t - DARK) / (SWEPT - DARK)),
        edges: 1.0 - (1.0 - EDGES_AFTER) * outlines,
        outlines,
    }
}

/// The first `share` (0 to 1) of a closed outline, walked from its first point: the points to
/// draw as an open line. Empty for no share or no outline.
pub fn drawn(points: &[Pos2], share: f32) -> Vec<Pos2> {
    if points.len() < 2 || share <= 0.0 {
        return Vec::new();
    }
    let sides: Vec<(Pos2, Pos2)> = (0..points.len())
        .map(|i| (points[i], points[(i + 1) % points.len()]))
        .collect();
    let total: f32 = sides.iter().map(|(a, b)| a.distance(*b)).sum();
    let mut left = total * share.min(1.0);
    let mut out = vec![points[0]];
    for (a, b) in sides {
        let side = a.distance(b);
        if side <= left {
            out.push(b);
            left -= side;
        } else {
            if side > 0.0 {
                out.push(a + (b - a) * (left / side));
            }
            break;
        }
    }
    out
}

/// The room's edges as a soft white picture at most `across` wide, for tinting: each pixel as
/// opaque as the strongest edge under it.
pub fn glow(edges: &Gray, across: u32) -> Rgba {
    let step = edges.width.div_ceil(across.max(1)).max(1);
    let (w, h) = (edges.width.div_ceil(step), edges.height.div_ceil(step));
    Rgba::from_fn(w, h, |x, y| {
        let strongest = (0..step)
            .flat_map(|dy| (0..step).map(move |dx| (dx, dy)))
            .map(|(dx, dy)| edges.at(i64::from(x * step + dx), i64::from(y * step + dy)))
            .max()
            .unwrap_or(0);
        [255, 255, 255, strongest]
    })
}

/// Paints one moment of a reveal over `rect`: the dark, the room's edges (`edges`, a texture
/// of [`glow`]) behind the line of light, the line, and the found outlines as far as they are
/// drawn. `size` is the projector's, the space `found` is in; `dark` is how black the dark
/// goes (all the way on the wall, less over a photo that should stay readable).
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    moment: Moment,
    edges: egui::TextureId,
    found: &[Suggestion],
    size: (u32, u32),
    dark: f32,
) {
    let signal = crate::theme::SIGNAL;
    let painter = painter.with_clip_rect(rect);
    let black = (255.0 * moment.cover * dark).round() as u8;
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(black));
    let x = rect.min.x + rect.width() * moment.sweep;
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter
        .with_clip_rect(Rect::from_min_max(rect.min, egui::pos2(x, rect.max.y)))
        .image(
            edges,
            rect,
            uv,
            signal.gamma_multiply(moment.edges * moment.cover),
        );
    let thick = (rect.height() * 0.004).max(1.5);
    if moment.sweep > 0.0 && moment.sweep < 1.0 {
        // The line of light, with a tail behind it.
        for (back, wide, alpha) in [(6.0, 9.0, 0.12), (2.5, 4.0, 0.35), (0.0, 1.0, 1.0)] {
            painter.vline(
                x - back * thick,
                rect.y_range(),
                Stroke::new(thick * wide, signal.gamma_multiply(alpha * moment.cover)),
            );
        }
    }
    if moment.outlines > 0.0 {
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let stroke = Stroke::new(thick * 1.5, signal.gamma_multiply(moment.cover));
        for surface in found {
            let points: Vec<Pos2> = surface
                .points
                .iter()
                .map(|p| {
                    egui::pos2(
                        rect.min.x + p.x as f32 / w * rect.width(),
                        rect.min.y + p.y as f32 / h * rect.height(),
                    )
                })
                .collect();
            let line = drawn(&points, moment.outlines);
            if line.len() > 1 {
                painter.add(egui::Shape::line(line, stroke));
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_reveal_fades_in_sweeps_draws_and_fades_out() {
        let t0 = Instant::now();
        let r = Reveal::new(vec!["left".into()], vec!["left".into()], t0);
        assert!(r.covers("left") && !r.covers("right"));
        assert_eq!(r.opened(), ["left".to_string()]);
        let at = |ms: u64| r.at(t0 + Duration::from_millis(ms));
        // It starts over the show, with nothing drawn.
        let start = at(0).unwrap();
        assert_eq!((start.cover, start.sweep, start.outlines), (0.0, 0.0, 0.0));
        // Black, then the line crosses with the edges at full strength behind it.
        let crossing = at(1100).unwrap();
        assert_eq!((crossing.cover, crossing.edges), (1.0, 1.0));
        assert!(crossing.sweep > 0.4 && crossing.sweep < 0.6 && crossing.outlines == 0.0);
        // Then the outlines draw on and the edges settle back.
        let drawing = at(2350).unwrap();
        assert_eq!(drawing.sweep, 1.0);
        assert!(drawing.outlines > 0.4 && drawing.outlines < 0.6);
        assert!(drawing.edges < 1.0 && drawing.edges > EDGES_AFTER);
        // It fades, and is over.
        let fading = at(3300).unwrap();
        assert!(fading.cover < 0.5 && fading.outlines == 1.0);
        assert!(at(3600).is_none());
        // A clock that reads earlier than the start is the start.
        assert_eq!(
            r.at(t0.checked_sub(Duration::from_secs(1)).unwrap_or(t0)),
            at(0)
        );
    }

    #[test]
    fn an_outline_is_drawn_as_far_as_its_share() {
        let square = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        assert!(drawn(&square, 0.0).is_empty());
        assert!(drawn(&square[..1], 0.5).is_empty());
        // An eighth: half of the first side.
        assert_eq!(drawn(&square, 0.125), vec![square[0], Pos2::new(5.0, 0.0)]);
        // Half: two sides.
        assert_eq!(drawn(&square, 0.5)[..3], square[..3]);
        // All of it, and more than all of it, closes back on the first point.
        for share in [1.0, 4.0] {
            let all = drawn(&square, share);
            assert_eq!(all.len(), 5);
            assert_eq!(all[4], square[0]);
        }
        // Points on top of each other draw nothing odd.
        let dot = [Pos2::new(3.0, 3.0), Pos2::new(3.0, 3.0)];
        assert_eq!(drawn(&dot, 0.5).len(), 3);
    }
}
