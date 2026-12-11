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

    /// The projectors it plays on.
    pub fn projectors(&self) -> &[String] {
        &self.projectors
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

/// Controller lightbar spatial brightness (`0.0..=1.0`) at horizontal projector coordinate `cx`
/// (`0.0` = left, `1.0` = right) during `moment`: stays dark before the sweep reaches `cx`, flares
/// to full brightness as the scan line crosses `cx`, settles to match the wall edges behind it,
/// and dims out with `moment.cover`.
#[must_use]
pub fn controller_intensity(moment: Moment, cx: f32) -> f32 {
    const LEAD: f32 = 0.055;
    const TAIL: f32 = 0.14;
    const EDGE_LEVEL: f32 = 0.72;
    if moment.cover <= 0.0 || moment.sweep <= 0.0 {
        return 0.0;
    }
    let cx = cx.clamp(0.0, 1.0);
    let d = moment.sweep - cx;
    if d <= -LEAD {
        return 0.0;
    }
    let gate = ease(moment.sweep / 0.03);
    let arrival = ease((d + LEAD) / LEAD);
    let flare = if d <= 0.0 { 1.0 } else { 1.0 - ease(d / TAIL) } * (1.0 - moment.outlines);
    let edge_floor = EDGE_LEVEL * moment.edges;
    let level = edge_floor + (1.0 - edge_floor) * flare;
    (gate * arrival * level * moment.cover).clamp(0.0, 1.0)
}

/// Controller lightbar RGB in `SIGNAL` lime-yellow at `cx` for the given reveal `moment`.
#[must_use]
pub fn controller_lightbar(moment: Moment, cx: f32) -> [u8; 3] {
    let raw = controller_intensity(moment, cx);
    if raw <= 0.002 {
        return [0, 0, 0];
    }
    let lit = raw.powf(1.5);
    let s = crate::theme::SIGNAL;
    [
        (f32::from(s.r()) * lit).round().clamp(0.0, 255.0) as u8,
        (f32::from(s.g()) * lit).round().clamp(0.0, 255.0) as u8,
        (f32::from(s.b()) * lit).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Normalised projector coordinates `[0..=1, 0..=1]` if `loc` sits inside `projector`'s beam.
#[must_use]
pub fn controller_on_projector(
    loc: &lumap_core::game::ControllerLocation,
    projector: &str,
) -> Option<[f32; 2]> {
    if loc.projector.as_deref() != Some(projector) {
        return None;
    }
    let [px, py] = loc.projector_pos?;
    Some([(px as f32).clamp(0.0, 1.0), (py as f32).clamp(0.0, 1.0)])
}

/// Normalised horizontal sweep coordinate `0.0..=1.0` for `loc` across a playing `reveal`, falling
/// back to the scanned footprint in camera coordinates if the controller sits just outside the
/// decoded projector mask.
#[must_use]
pub fn controller_reveal_x(
    loc: &lumap_core::game::ControllerLocation,
    reveal: &Reveal,
    scans: &super::ScanStore,
) -> Option<f32> {
    if let (Some(proj), Some([px, _])) = (&loc.projector, loc.projector_pos) {
        if reveal.covers(proj) {
            return Some((px as f32).clamp(0.0, 1.0));
        }
    }
    if reveal.projectors().is_empty() {
        return None;
    }
    let cam_x = loc.camera_pos[0].clamp(0.0, 1.0);
    for proj in reveal.projectors() {
        if let Some(scan) = scans.get(proj) {
            let cw = f64::from(scan.corr.cam_w.max(1));
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            for p in scan.map.footprint() {
                let nx = p.x / cw;
                min_x = min_x.min(nx);
                max_x = max_x.max(nx);
            }
            if min_x.is_finite() && max_x > min_x + 0.01 {
                return Some(((cam_x - min_x) / (max_x - min_x)).clamp(0.0, 1.0) as f32);
            }
        }
    }
    Some(cam_x as f32)
}

/// Paints one moment of a reveal over `rect`: the dark, the room's edges (`edges`, a texture
/// of [`glow`]) behind the line of light, the line, the found outlines as far as they are
/// drawn, and an optional spatial lock ring where the detected controller sits. `size` is the
/// projector's, the space `found` is in; `dark` is how black the dark goes (all the way on the
/// wall, less over a photo that should stay readable).
#[allow(clippy::too_many_arguments)]
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    moment: Moment,
    edges: egui::TextureId,
    found: &[Suggestion],
    size: (u32, u32),
    dark: f32,
    controller: Option<[f32; 2]>,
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
    if let Some([px, py]) = controller {
        let intensity = controller_intensity(moment, px);
        if intensity > 0.01 {
            let center = egui::pos2(
                rect.min.x + px.clamp(0.0, 1.0) * rect.width(),
                rect.min.y + py.clamp(0.0, 1.0) * rect.height(),
            );
            let r = (rect.height() * 0.022).max(6.0);
            let d = moment.sweep - px.clamp(0.0, 1.0);
            if d > 0.0 && d < 0.14 && moment.outlines < 1.0 {
                let p = ease(d / 0.14);
                let wave = (1.0 - p) * (1.0 - moment.outlines) * moment.cover;
                if wave > 0.01 {
                    painter.circle_stroke(
                        center,
                        r * (1.1 + 1.5 * p),
                        Stroke::new(thick * 1.4, signal.gamma_multiply(wave * 0.8)),
                    );
                }
            }
            let ring_col = signal.gamma_multiply(intensity);
            painter.circle_stroke(center, r, Stroke::new(thick * 1.6, ring_col));
            painter.circle_filled(center, (r * 0.28).max(2.0), ring_col);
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

    #[test]
    fn controller_lightbar_sweeps_dims_and_fades_with_the_reveal() {
        let cx = 0.6;
        // Dark during fade-in and before the line arrives.
        let fade_in = moment(0.2);
        assert_eq!(controller_lightbar(fade_in, cx), [0, 0, 0]);
        let before = Moment {
            cover: 1.0,
            sweep: 0.3,
            edges: 1.0,
            outlines: 0.0,
        };
        assert_eq!(controller_lightbar(before, cx), [0, 0, 0]);

        // Full SIGNAL brightness right as the horizontal sweep crosses cx.
        let at_hit = Moment {
            cover: 1.0,
            sweep: cx,
            edges: 1.0,
            outlines: 0.0,
        };
        assert_eq!(controller_intensity(at_hit, cx), 1.0);
        assert_eq!(controller_lightbar(at_hit, cx), [215, 255, 63]);

        // Settles to strong edge glow behind the sweep, then dims further as edges dim.
        let after = Moment {
            cover: 1.0,
            sweep: 0.95,
            edges: 1.0,
            outlines: 0.0,
        };
        let dim_edges = Moment {
            cover: 1.0,
            sweep: 1.0,
            edges: EDGES_AFTER,
            outlines: 1.0,
        };
        let fading = Moment {
            cover: 0.3,
            sweep: 1.0,
            edges: EDGES_AFTER,
            outlines: 1.0,
        };
        let i_after = controller_intensity(after, cx);
        let i_dim = controller_intensity(dim_edges, cx);
        let i_fade = controller_intensity(fading, cx);
        assert!(i_after < 1.0 && i_after > 0.6);
        assert!(i_dim < i_after && i_dim > 0.2);
        assert!(i_fade < i_dim && i_fade > 0.0);
        assert_eq!(controller_lightbar(moment(3.6), cx), [0, 0, 0]);

        // Edge positions x=0 and x=1 remain dark at start/end.
        assert_eq!(controller_lightbar(moment(0.0), 0.0), [0, 0, 0]);
        assert!(controller_intensity(at_hit, 0.0) > 0.6);
        let end_hit = Moment {
            cover: 1.0,
            sweep: 1.0,
            edges: 1.0,
            outlines: 0.0,
        };
        assert_eq!(controller_lightbar(end_hit, 1.0), [215, 255, 63]);
    }

    #[test]
    fn controller_reveal_x_resolves_projector_and_camera_fallback() {
        let t0 = Instant::now();
        let rev = Reveal::new(vec!["main".into()], Vec::new(), t0);
        let scans = super::super::ScanStore::default();
        let mapped = lumap_core::game::ControllerLocation {
            camera_pos: [0.2, 0.5],
            projector: Some("main".into()),
            projector_pos: Some([0.72, 0.44]),
            stage_pos: [0.72, 0.44],
            surface_id: None,
            confidence: 0.9,
        };
        assert_eq!(controller_on_projector(&mapped, "main"), Some([0.72, 0.44]));
        assert_eq!(controller_on_projector(&mapped, "other"), None);
        assert!((controller_reveal_x(&mapped, &rev, &scans).unwrap() - 0.72).abs() < 1e-4);

        let cam_only = lumap_core::game::ControllerLocation {
            camera_pos: [0.35, 0.6],
            projector: None,
            projector_pos: None,
            stage_pos: [0.35, 0.6],
            surface_id: None,
            confidence: 0.85,
        };
        assert!((controller_reveal_x(&cam_only, &rev, &scans).unwrap() - 0.35).abs() < 1e-4);
    }
}
