//! Relief contours ("Living relief contours"): the lines of a contour map drawn over what
//! stands off the wall, each one pixel-true however steep the ground (its width is worked out
//! from how fast the height changes there, the way a shader's `fwidth` does), drifting slowly
//! up the slopes, and shaded by a light that moves over the room (the lamps, once one is
//! located) as if the lines were cut into a surface with that shape.
//!
//! On a flat wall the height is made from the scan's edges instead (ridges along every edge),
//! and with no edges either, from the middle of the frame, so the effect always has a shape to
//! draw. Lines are thicker where the projector is soft (`blur_px`), so they stay readable.

use super::light_kit::{allowed, fits, unit, Drive};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields, VecField};

/// How many contour lines run from the lowest ground to the highest.
pub const LEVELS: f32 = 14.0;
/// How many levels the lines climb a second of the effect's clock.
const DRIFT: f64 = 0.08;
/// Every this many lines is an index line, drawn brighter.
const INDEX_EVERY: i64 = 5;
/// Half a line's width on sharp ground, in pixels.
const HALF_WIDTH: f32 = 0.6;
/// The most a soft projector widens half a line, in pixels.
const BLUR_WIDEN: f32 = 2.0;
/// Relief under this (the scan's 0 to 1) counts as a flat wall.
const FLAT: f32 = 0.02;
/// How hard the shading exaggerates the slopes: a slope this many times the height rises in
/// a pixel tilts the surface 45 degrees.
const EXAGGERATE: f32 = 0.5;

/// Contour lines over a scan's relief. Made once per scan; drawing a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Topography {
    width: u32,
    height: u32,
    /// The ground, 0 to 1.
    ground: Field,
    /// Which way the ground rises, and how steeply, per pixel.
    slope: VecField,
    /// What the ground was made from.
    from: Ground,
}

/// What a [`Topography`]'s ground was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// The scan's relief: what stands off the wall.
    Relief,
    /// Ridges along the scan's edges, on a flat wall.
    Edges,
    /// A dome over the middle of the frame, with nothing else to go on.
    Dome,
}

impl Topography {
    /// The contours of `fields` (see the module's notes for what the ground is made from).
    #[must_use]
    pub fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width, fields.height);
        let short = w.min(h).max(1) as f32;
        let far = (w + h) as f32;
        let relief_top = if fits(fields, w, h) {
            fields.relief.max()
        } else {
            0.0
        };
        let has_edges = fits(fields, w, h) && fields.edge_dt.data.iter().any(|d| *d < far);
        let (ground, from) = if relief_top >= FLAT {
            let mut g = fields.relief.clone();
            for v in &mut g.data {
                *v = unit(*v / relief_top);
            }
            (g, Ground::Relief)
        } else if has_edges {
            let reach = short / 10.0;
            let mut g = fields.edge_dt.clone();
            for v in &mut g.data {
                *v = (-*v / reach).exp();
            }
            (g, Ground::Edges)
        } else {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let r = (cx.hypot(cy)).max(1.0);
            let g = Field::from_fn(w, h, |x, y| {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                unit(1.0 - d / r)
            });
            (g, Ground::Dome)
        };
        let slope = ground.gradient();
        Self {
            width: w,
            height: h,
            ground,
            slope,
            from,
        }
    }

    /// The ground at pixel `(x, y)`, 0 to 1 (0 outside the frame).
    #[must_use]
    pub fn ground_at(&self, x: u32, y: u32) -> f32 {
        if x < self.width && y < self.height {
            self.ground.get(x, y)
        } else {
            0.0
        }
    }

    /// What the ground was made from.
    #[must_use]
    pub fn ground(&self) -> Ground {
        self.from
    }

    /// The level (in lines from the bottom, fractional) the lines have climbed by clock `t`.
    #[must_use]
    pub fn drift(t: f64) -> f32 {
        Self::climb(t).1
    }

    /// How far the lines have climbed by clock `t`: the whole lines gone by, counted round the
    /// index lines' spacing, and the part of a line since ([`Topography::drift`]). The whole
    /// part keeps a line the line it was when the part wraps: without it every line would take
    /// its upper neighbour's number there, and the bright index lines would jump.
    fn climb(t: f64) -> (i64, f32) {
        if !t.is_finite() {
            return (0, 0.0);
        }
        let levels = t * DRIFT;
        let whole = levels.floor();
        (
            whole.rem_euclid(INDEX_EVERY as f64) as i64,
            (levels - whole) as f32,
        )
    }

    /// What lights the relief at clock `t`, in pixels: the lamps in the frame, otherwise a
    /// light of its own on a slow figure of eight over the room.
    fn lamps(&self, drive: &Drive<'_>) -> Lamps {
        let lamps = drive.lamps.within(self.width, self.height);
        if !lamps.is_empty() {
            return lamps;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let t = drive.clock();
        let moving = [
            w * (0.5 + 0.4 * (t * 0.31).sin() as f32),
            h * (0.5 + 0.35 * (t * 0.23 + 1.0).sin() as f32),
        ];
        Lamps::one(moving, [1.0; 3])
    }

    /// Draws one frame into `out` (resized to the frame), reading the clutter and the soft
    /// focus from `fields` (the same scan this was made from).
    pub fn render(&self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let blur_ok = fields.blur_px.data.len() == w as usize * h as usize;
        let strength = drive.strength();
        let rgb = drive.rgb();
        let audio = unit(drive.audio);
        let (climbed, drift) = Self::climb(drive.clock());
        let short = w.min(h) as f32;
        let lamps = self.lamps(drive);
        let lamp_z = short * 0.45;
        let lift = short * EXAGGERATE;
        let people = drive.people_at(w, h);
        let wide = HALF_WIDTH + audio * 0.6;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let g = self.slope.data[i];
                let fw = LEVELS * g[0].hypot(g[1]);
                if fw < 1e-4 {
                    // Flat ground has no contour through it.
                    continue;
                }
                let v = self.ground.data[i] * LEVELS - drift;
                let near = v.round();
                let blur = if blur_ok {
                    fields.blur_px.data[i].clamp(0.0, 2.0 * BLUR_WIDEN) * 0.5
                } else {
                    0.0
                };
                let half = wide + blur;
                let dpx = (v - near).abs() / fw;
                let cover = (half + 0.5 - dpx).clamp(0.0, 1.0) * (1.0 / fw).min(1.0);
                if cover <= 0.0 {
                    continue;
                }
                // The surface's normal, from the slope, and how squarely the lamp that lights
                // it best does.
                let (nx, ny, nz) = (-g[0] * lift, -g[1] * lift, 1.0f32);
                let nl = (nx * nx + ny * ny + nz * nz).sqrt();
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (mut lit, mut glint) = (0.0f32, 0.0f32);
                for lamp in lamps.iter() {
                    let (lx, ly, lz) = (lamp.pos[0] - px, lamp.pos[1] - py, lamp_z);
                    let ll = (lx * lx + ly * ly + lz * lz).sqrt().max(1e-3);
                    lit = lit.max((nx * lx + ny * ly + nz * lz) / (nl * ll));
                    // A glint where the lamp's light comes straight back off the surface.
                    let (hx, hy, hz) = (lx / ll, ly / ll, lz / ll + 1.0);
                    let hl = (hx * hx + hy * hy + hz * hz).sqrt().max(1e-3);
                    glint = glint.max((nx * hx + ny * hy + nz * hz) / (nl * hl));
                }
                let glint = glint.powi(24);
                let index = (near as i64 - climbed).rem_euclid(INDEX_EVERY) == 0;
                let mut bright = if index { 1.0 } else { 0.55 };
                let mut white = glint * 0.7 + audio * 0.25;
                if people.is_some_and(|p| p.data[i] > 0) {
                    // Someone standing in the light raises the lines they stand over.
                    bright = 1.0;
                    white += 0.35;
                }
                bright *= 0.35 + 0.65 * lit;
                let a = strength * bright * cover * allowed(fields, x, y, drive.respect_clutter);
                light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, white));
            }
        }
        light::finish(out);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::image::Gray;

    /// Fields `n` by `n` whose relief is a cone of radius `r` standing 1 high at the middle
    /// of the centre pixel, and nothing else.
    fn cone(n: u32, r: f32) -> RoomFields {
        let c = n as f32 / 2.0;
        let relief = Field::from_fn(n, n, |x, y| {
            let d = (x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c);
            (1.0 - d / r).max(0.0)
        });
        flat(n, n, relief)
    }

    fn flat(w: u32, h: u32, relief: Field) -> RoomFields {
        let far = (w + h) as f32;
        RoomFields {
            width: w,
            height: h,
            edge_dt: Field::filled(w, h, far),
            edge_grad: VecField::new(w, h),
            relief_grad: relief.gradient(),
            relief,
            steps_proj: Field::new(w, h),
            unreached_mask: Field::new(w, h),
            unreached_edges: Field::new(w, h),
            unreached_dt: Field::filled(w, h, far),
            unreached_grad: VecField::new(w, h),
            clutter_keep: Field::filled(w, h, 1.0),
            albedo_luma: Field::filled(w, h, 0.5),
            darkness_pref: Field::filled(w, h, 0.5),
            blur_px: Field::new(w, h),
            anchors: crate::room_fields::RoomAnchors::default(),
            reach: crate::reach::Reach::whole(w, h),
        }
    }

    fn alpha(out: &Rgba, x: u32, y: u32) -> u8 {
        out.get(x, y)[3]
    }

    #[test]
    fn contours_ring_a_dome_at_its_levels_and_nowhere_between() {
        // A cone 70 px across its radius: the levels lie 5 px apart, at radius 70 (1 - k/14).
        let (n, r) = (161u32, 70.0f32);
        let fields = cone(n, r);
        let topo = Topography::new(&fields);
        assert_eq!(topo.ground(), Ground::Relief);
        assert_eq!(topo.ground_at(80, 80), 1.0, "the apex is the top");
        let mut out = Rgba::default();
        topo.render(&mut out, &fields, &Drive::default());
        assert_eq!((out.width, out.height), (n, n));
        let c = n as f32 / 2.0;
        let rings: Vec<f32> = (0..=14).map(|k| r * (1.0 - k as f32 / LEVELS)).collect();
        let mut lit = 0;
        for y in 0..n {
            for x in 0..n {
                if alpha(&out, x, y) == 0 {
                    continue;
                }
                lit += 1;
                let d = (x as f32 + 0.5 - c).hypot(y as f32 + 0.5 - c);
                let off = rings.iter().map(|k| (d - k).abs()).fold(f32::MAX, f32::min);
                assert!(off < 1.5, "({x}, {y}) is {off} px off every contour");
            }
        }
        assert!(lit > 500, "every ring is drawn ({lit} px)");
        // Along the row through the middle: lit on every ring, dark half way between them.
        for (k, radius) in rings.iter().enumerate().take(14).skip(1) {
            let ring = (c + radius).floor() as u32;
            assert!(alpha(&out, ring, 80) > 0, "ring {k} at x {ring}");
            let between = (c + radius + 2.5).floor() as u32;
            assert_eq!(
                alpha(&out, between, 80),
                0,
                "between rings {k} and {}",
                k - 1
            );
        }
        // The flat wall round the cone is true black.
        assert_eq!(out.get(2, 2), [0, 0, 0, 0]);
    }

    #[test]
    fn contours_climb_with_time_and_shade_toward_the_lamp() {
        let (n, r) = (161u32, 70.0f32);
        let fields = cone(n, r);
        let topo = Topography::new(&fields);
        let c = n as f32 / 2.0;
        let ring = |k: f32| (c + r * (1.0 - k / LEVELS)).floor() as u32;
        let mut out = Rgba::default();
        // Half a level on (6.25 s), every line has moved half the gap up the slope.
        let later = Drive {
            t: 6.25,
            ..Drive::default()
        };
        assert!((Topography::drift(6.25) - 0.5).abs() < 1e-6);
        topo.render(&mut out, &fields, &later);
        assert_eq!(alpha(&out, ring(5.0), 80), 0, "the old line is gone");
        assert!(alpha(&out, ring(5.5), 80) > 0, "it moved up the slope");
        // A lamp (the controller) on the right lights the right side's lines more.
        let lamp = Drive {
            lamps: Lamps::one([155.0, 80.5], [0.0; 3]),
            ..Drive::default()
        };
        topo.render(&mut out, &fields, &lamp);
        let (right, left) = (ring(5.0), (2.0 * c) as u32 - 1 - ring(5.0));
        assert!(alpha(&out, right, 80) > alpha(&out, left, 80));
        // Keep-dark clutter over the right half is respected, unless the show says not to.
        let mut cluttered = fields.clone();
        for y in 0..n {
            for x in 81..n {
                cluttered.clutter_keep.data[(y * n + x) as usize] = 0.0;
            }
        }
        topo.render(&mut out, &cluttered, &lamp);
        assert!((81..n).all(|x| alpha(&out, x, 80) == 0));
        assert!(alpha(&out, left, 80) > 0);
        let careless = Drive {
            respect_clutter: false,
            ..lamp
        };
        topo.render(&mut out, &cluttered, &careless);
        assert!(alpha(&out, right, 80) > 0);
    }

    #[test]
    fn no_line_jumps_when_the_drift_wraps_and_a_month_on_they_climb_as_ever() {
        let (n, r) = (161u32, 70.0f32);
        let fields = cone(n, r);
        let topo = Topography::new(&fields);
        // The most any pixel changes between the frames 10 ms either side of clock `t`,
        // under a lamp that stays put.
        let step = |t: f64| {
            let (mut a, mut b) = (Rgba::default(), Rgba::default());
            let at = |t: f64| Drive {
                t,
                lamps: Lamps::one([100.0, 40.0], [1.0; 3]),
                ..Drive::default()
            };
            topo.render(&mut a, &fields, &at(t - 0.01));
            topo.render(&mut b, &fields, &at(t + 0.01));
            // How bright each pixel is: its alpha, the tint being white.
            let bright =
                |o: &Rgba| -> Vec<u8> { o.data.iter().skip(3).step_by(4).copied().collect() };
            let (a, b) = (bright(&a), bright(&b));
            a.iter().zip(&b).map(|(p, q)| p.abs_diff(*q)).max().unwrap()
        };
        // The drift wraps every 12.5 s. Across the wrap a frame changes as little as in the
        // middle of a climb (a line moves 0.008 px, 2 or 3 of 255 in a model of the sums): an
        // index line that jumped to its neighbour would change both by as much as 90. (The
        // cone's foot, nearly flat, lights and goes out quickly just before and after a wrap,
        // as it always has; frames evenly either side of the wrap do not see that.)
        let (ordinary, wrap) = (step(6.0), step(12.5));
        assert!(ordinary <= 8, "{ordinary}");
        assert!(wrap <= 8, "a pixel changed by {wrap} across the wrap");
        // And across the fifth wrap, where the count of whole lines wraps too.
        assert!(step(62.5) <= 8, "{}", step(62.5));
        assert_eq!(Topography::climb(12.49).0, 0);
        assert_eq!(Topography::climb(12.51).0, 1);
        assert_eq!(Topography::climb(62.51), (0, Topography::drift(0.01)));
        assert_eq!(Topography::climb(-0.01).0, 4);
        // Thirty days on the lines climb a thirtieth of a second's worth in a frame, as at 10 s.
        let month = 30.0 * 86_400.0;
        let per_frame = |t: f64| Topography::drift(t + 1.0 / 30.0) - Topography::drift(t);
        assert!((per_frame(10.0) - 0.08 / 30.0).abs() < 1e-6);
        assert!((per_frame(month + 3.0) - 0.08 / 30.0).abs() < 1e-6);
        assert!(step(month + 3.0) <= 8);
    }

    #[test]
    fn a_flat_wall_takes_its_shape_from_the_edges_or_the_frame() {
        let (w, h) = (64u32, 36u32);
        let mut fields = flat(w, h, Field::new(w, h));
        let none = Topography::new(&fields);
        assert_eq!(none.ground(), Ground::Dome);
        let mut out = Rgba::default();
        none.render(&mut out, &fields, &Drive::default());
        assert!(out.data.chunks_exact(4).any(|p| p[3] > 0), "a dome to draw");
        // An edge down the middle: ridges along it, lines parallel to it.
        fields.edge_dt = Field::from_fn(w, h, |x, _| (x as f32 - 32.0).abs());
        let edged = Topography::new(&fields);
        assert_eq!(edged.ground(), Ground::Edges);
        assert_eq!(edged.ground_at(32, 5), 1.0);
        edged.render(&mut out, &fields, &Drive::default());
        // Whether a pixel is on a line depends on its column alone (the lamp only shades it).
        for x in 0..w {
            let column: Vec<u8> = (0..h).map(|y| alpha(&out, x, y)).collect();
            let (lo, hi) = (column.iter().min().unwrap(), column.iter().max().unwrap());
            if *hi >= 8 {
                assert!(*lo > 0, "column {x} is lit all the way down");
            }
        }
        assert!(out.data.chunks_exact(4).any(|p| p[3] > 0));
        // People standing in the light brighten the lines they stand over.
        let mut people = Gray::new(w, h);
        for y in 0..h {
            for x in 0..w {
                people.set(x, y, 255);
            }
        }
        let mut lifted = Rgba::default();
        edged.render(
            &mut lifted,
            &fields,
            &Drive {
                people: Some(&people),
                ..Drive::default()
            },
        );
        let total = |o: &Rgba| o.data.iter().map(|v| u32::from(*v)).sum::<u32>();
        assert!(total(&lifted) > total(&out));
        // A frame of nothing draws nothing, and odd fields read as a dome.
        Topography::new(&RoomFields::default()).render(&mut out, &fields, &Drive::default());
        assert!(out.data.is_empty());
        assert_eq!(edged.ground_at(999, 0), 0.0);
        assert_eq!(Topography::drift(f64::NAN), 0.0);
    }
}
