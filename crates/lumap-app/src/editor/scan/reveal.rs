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
    /// Bitmask tracking which controller HID slots (`0..=7`) already fired their haptic crossing ping.
    pinged_mask: u8,
}

/// Controller coordinates shown inside a projector's reveal sweep or scan preview.
#[derive(Debug, Clone, PartialEq)]
pub struct RevealController {
    /// Normalised `[x, y]` inside the projector frame (or clamped to the nearest beam edge).
    pub pos: [f32; 2],
    /// True when the physical controller sits off-beam outside this projector's scanned area.
    pub edge: bool,
    /// Sony HID device slot index (`0..=3`), if known.
    pub hid_index: Option<u8>,
    /// Short display label (e.g. `"Pad 1"`, `"Pad 2"`, or `"DS4"`).
    pub label: String,
}

/// Physical `DualShock` 4 lightbar state synchronised to the reveal sweep crossing `pad_x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RevealLight {
    /// Lightbar RGB colour for the current moment of the sweep.
    pub rgb: [u8; 3],
    /// Flash intensity (`0.0..=1.0`) peaking right as the scan beam crosses the controller.
    pub flash: f32,
    /// True once the sweep beam has reached or passed `pad_x`.
    pub crossed: bool,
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
            pinged_mask: 0,
        }
    }

    /// True when it plays on this projector.
    pub fn covers(&self, projector: &str) -> bool {
        self.projectors.iter().any(|p| p == projector)
    }

    /// The projectors this reveal plays on.
    #[must_use]
    pub fn projectors(&self) -> &[String] {
        &self.projectors
    }

    /// Returns `true` once per HID `slot` when its haptic crossing ping should fire.
    pub fn mark_controller_pinged(&mut self, slot: u8) -> bool {
        let bit = 1u8 << slot.min(7);
        if (self.pinged_mask & bit) != 0 {
            false
        } else {
            self.pinged_mask |= bit;
            true
        }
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

/// Evaluates the `DualShock` 4 lightbar flash and post-sweep glow as the reveal crosses `pad_x`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn controller_light(moment: Moment, pad_x: f32) -> RevealLight {
    let pad_x = pad_x.clamp(0.0, 1.0);
    let delta = moment.sweep - pad_x;
    let flash = (-(delta / 0.055).powi(2)).exp() * moment.cover;
    let crossed = moment.sweep >= pad_x;
    let hold = if crossed {
        moment.edges * moment.cover * 0.72
    } else {
        0.0
    };
    let r = (hold * 100.0 + flash * 255.0).clamp(0.0, 255.0).round() as u8;
    let g = (hold * 218.0 + flash * 255.0).clamp(0.0, 255.0).round() as u8;
    let b = (hold * 198.0 + flash * 210.0).clamp(0.0, 255.0).round() as u8;
    RevealLight {
        rgb: [r, g, b],
        flash,
        crossed,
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
/// of [`glow`]) behind the line of light, the line, the found outlines as far as they are
/// drawn, and (when known) the locked controller sonar reticle & edge chevron.
#[allow(
    clippy::too_many_arguments,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    moment: Moment,
    edges: egui::TextureId,
    found: &[Suggestion],
    size: (u32, u32),
    dark: f32,
    controllers: &[RevealController],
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
    for ctrl in controllers {
        paint_controller_reticle(&painter, rect, moment, ctrl, thick);
    }
}

fn paint_controller_reticle(
    painter: &egui::Painter,
    rect: Rect,
    moment: Moment,
    ctrl: &RevealController,
    thick: f32,
) {
    let light = controller_light(moment, ctrl.pos[0]);
    if !light.crossed && light.flash <= 0.08 {
        return;
    }
    let at = egui::pos2(
        rect.min.x + ctrl.pos[0].clamp(0.0, 1.0) * rect.width(),
        rect.min.y + ctrl.pos[1].clamp(0.0, 1.0) * rect.height(),
    );
    let cyan = Color32::from_rgb(56, 189, 248);
    let flash_col = Color32::from_rgb(245, 255, 235);
    let base_r = (rect.height() * 0.022).max(7.0);

    if light.crossed {
        let age = ((moment.sweep - ctrl.pos[0].clamp(0.0, 1.0)) / 0.28).clamp(0.0, 1.0);
        if age < 1.0 {
            let ring_r = base_r + base_r * 2.8 * age;
            let alpha = (1.0 - age) * moment.cover * 0.85;
            painter.circle_stroke(
                at,
                ring_r,
                Stroke::new((thick * 1.6).max(2.0), cyan.gamma_multiply(alpha)),
            );
        }
    }

    let strength = if light.crossed {
        moment.cover * (0.75 + 0.25 * light.flash)
    } else {
        light.flash * moment.cover
    };
    let halo_col = if light.flash > 0.35 { flash_col } else { cyan };
    painter.circle_filled(at, base_r * 1.9, halo_col.gamma_multiply(strength * 0.16));
    painter.circle_stroke(
        at,
        base_r,
        Stroke::new((thick * 1.3).max(1.8), cyan.gamma_multiply(strength * 0.92)),
    );
    painter.circle_stroke(
        at,
        base_r * 0.55,
        Stroke::new(
            (thick * 1.0).max(1.4),
            flash_col.gamma_multiply(strength * 0.85),
        ),
    );
    painter.circle_filled(at, base_r * 0.28, flash_col.gamma_multiply(strength));

    let tick_stroke = Stroke::new((thick * 1.1).max(1.5), cyan.gamma_multiply(strength * 0.9));
    for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let p0 = at + egui::vec2(dx, dy) * (base_r * 1.12);
        let p1 = at + egui::vec2(dx, dy) * (base_r * 1.48);
        painter.line_segment([p0, p1], tick_stroke);
    }

    if ctrl.edge {
        let dir = edge_direction(ctrl.pos);
        let perp = egui::vec2(-dir.y, dir.x);
        let tip = at + dir * (base_r * 1.95);
        let back = at + dir * (base_r * 1.35);
        let chevron_stroke = Stroke::new((thick * 1.3).max(1.8), cyan.gamma_multiply(strength));
        painter.line_segment([back + perp * (base_r * 0.38), tip], chevron_stroke);
        painter.line_segment([back - perp * (base_r * 0.38), tip], chevron_stroke);
    }
}

fn edge_direction(pos: [f32; 2]) -> egui::Vec2 {
    if pos[0] >= 0.9 {
        egui::vec2(1.0, 0.0)
    } else if pos[0] <= 0.1 {
        egui::vec2(-1.0, 0.0)
    } else if pos[1] >= 0.9 {
        egui::vec2(0.0, 1.0)
    } else if pos[1] <= 0.1 {
        egui::vec2(0.0, -1.0)
    } else {
        egui::vec2(1.0, 0.0)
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

    #[test]
    fn controller_light_tracks_sweep_crossing_and_ping_fires_once() {
        let before = Moment {
            cover: 1.0,
            sweep: 0.1,
            edges: 1.0,
            outlines: 0.0,
        };
        let dark = controller_light(before, 0.7);
        assert!(!dark.crossed);
        assert!(*dark.rgb.iter().max().unwrap() < 20);

        let at_cross = Moment {
            cover: 1.0,
            sweep: 0.7,
            edges: 1.0,
            outlines: 0.0,
        };
        let bright = controller_light(at_cross, 0.7);
        assert!(bright.crossed);
        assert!(bright.flash > 0.9);
        assert!(*bright.rgb.iter().max().unwrap() >= 220);

        let behind = Moment {
            cover: 1.0,
            sweep: 1.0,
            edges: 0.6,
            outlines: 0.8,
        };
        let hold = controller_light(behind, 0.7);
        assert!(hold.crossed);
        assert!(hold.rgb[1] > hold.rgb[0]);

        let faded = controller_light(
            Moment {
                cover: 0.0,
                ..behind
            },
            0.7,
        );
        assert_eq!(faded.rgb, [0, 0, 0]);

        let mut rev = Reveal::new(vec!["wall".into()], Vec::new(), Instant::now());
        assert!(rev.mark_controller_pinged(0));
        assert!(!rev.mark_controller_pinged(0));
        assert!(rev.mark_controller_pinged(1));
        assert!(!rev.mark_controller_pinged(1));
    }
}
