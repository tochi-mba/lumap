//! What hides in the room: five kinds of creature, each with its own size and colour, drawn
//! with volumetric rim-lit fur/skin, ears/horns/stalks, soft upward wall-bounce glow, shelf-lip
//! contact crevice, real-scan occlusion clipping, and curved paws gripping over the edge.

use super::Place;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use crate::room_fx::light_kit::{tinted, unit};
use crate::room_fx::wonder_kit::{hash01, mix, v2};
use std::f32::consts::PI;

/// The kinds there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Round and shaggy, two eyes and fluffy cheek tufts.
    Shaggy,
    /// One great eye, with fanned lashes.
    Cyclops,
    /// Pointed ears with warm inner glow, slit pupils, tiny nose.
    Cat,
    /// Two curved stalks with glowing eye bulbs at the ends.
    Snail,
    /// Three eyes and curved glowing-tip horns.
    Imp,
}

const KINDS: [Kind; 5] = [
    Kind::Shaggy,
    Kind::Cat,
    Kind::Cyclops,
    Kind::Snail,
    Kind::Imp,
];
/// Their coat colours: lilac, amber, sea green, rose, sky blue and lime.
const COATS: [[f32; 3]; 6] = [
    [0.66, 0.36, 1.0],
    [1.0, 0.56, 0.14],
    [0.14, 0.92, 0.68],
    [1.0, 0.34, 0.58],
    [0.24, 0.64, 1.0],
    [0.66, 0.94, 0.24],
];

/// Soft highlight colour (kept slightly under pure white so pale walls never glare).
const CATCHLIGHT: [f32; 3] = [0.92, 0.91, 0.88];
const SCLERA: [f32; 3] = [0.90, 0.89, 0.85];

/// One of them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Creature {
    kind: Kind,
    /// Its size, 1 for the smallest.
    pub(super) size: f32,
    coat: [f32; 3],
    /// What tells it apart from others of its kind.
    seed: u32,
}

/// What it is doing in a frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pose {
    /// How far it is out, 0 hidden to 1.
    pub(super) up: f32,
    /// How far its lids are closed, 0 to 1.
    pub(super) shut: f32,
    /// The place it looks at.
    pub(super) look: [f32; 2],
    /// How far a beat has it down, 0 to 1.
    pub(super) bob: f32,
    /// Personal animation clock (seconds) for idle tilt and breathing.
    pub(super) clock: f32,
}

/// An eye: where on the head (in heads) and how large.
type Eye = ([f32; 2], f32);

/// Returns how much light is allowed at pixel `(x, y)` under reach, unreached shadow,
/// foreground relief, and clutter.
#[inline]
fn occlusion(fields: &RoomFields, x: f32, y: f32, wall_relief: f32, respect_clutter: bool) -> f32 {
    let mut keep = fields.projectable_at(x, y, respect_clutter);
    if keep <= 0.001 {
        return 0.0;
    }
    if !fields.relief.data.is_empty() {
        let r_here = fields.relief.sample(x, y);
        if r_here > wall_relief + 0.10 {
            keep *= 1.0 - unit((r_here - wall_relief - 0.10) / 0.08);
        }
    }
    keep
}

impl Creature {
    /// The one that lives at hiding place `n`.
    pub(super) fn new(n: usize, seed: u32) -> Self {
        let n = n as u32;
        let first = (seed % 5) as usize;
        Self {
            kind: KINDS[(n as usize + first) % KINDS.len()],
            size: 1.0 + 0.65 * hash01(n, 61, seed),
            coat: COATS[(n as usize * 5 + first) % COATS.len()],
            seed: seed ^ n,
        }
    }

    fn eyes(&self) -> &'static [Eye] {
        match self.kind {
            Kind::Shaggy => &[([-0.58, 0.22], 0.50), ([0.58, 0.22], 0.50)],
            Kind::Cyclops => &[([0.0, 0.16], 0.78)],
            Kind::Cat => &[([-0.60, 0.10], 0.46), ([0.60, 0.10], 0.46)],
            Kind::Snail => &[([-0.56, 1.62], 0.34), ([0.56, 1.62], 0.34)],
            Kind::Imp => &[
                ([-0.74, 0.02], 0.35),
                ([0.0, 0.40], 0.42),
                ([0.74, 0.02], 0.35),
            ],
        }
    }

    /// Draws the creature at `place`, clipped cleanly against the shelf edge and real room
    /// occluders, with an upward wall-bounce glow and curved paws curled over the lip.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &self,
        out: &mut Rgba,
        fields: &RoomFields,
        wall_relief: f32,
        respect_clutter: bool,
        place: &Place,
        r: f32,
        pose: Pose,
        (rgb, a0): ([f32; 3], f32),
    ) {
        if pose.up <= 0.01 {
            return;
        }
        let r = r * self.size;
        let o = place.out;
        let side = [-o[1], o[0]];
        let breath = 0.035 * (pose.clock * 1.9).sin();
        let (sx, sy) = (1.0 - breath, 1.0 + breath);
        let tilt = 0.09 * (pose.clock * 0.85).sin();
        let (ts, tc) = tilt.sin_cos();
        let rise = -1.45 + pose.up * (2.05 - 0.42 * pose.bob);
        let coat = tinted(self.coat, rgb, 0.55);
        let head = [place.at[0] + o[0] * rise * r, place.at[1] + o[1] * rise * r];
        let to = [pose.look[0] - head[0], pose.look[1] - head[1]];
        let len = to[0].hypot(to[1]).max(1e-3);
        let far = unit(len / (r * 3.0));
        let gaze = [
            (to[0] * side[0] + to[1] * side[1]) / len * far,
            (to[0] * o[0] + to[1] * o[1]) / len * far,
        ];
        // Soft upward wall-bounce glow tying the peeking creature to the real shelf lip.
        Self::wall_bounce(
            out,
            fields,
            wall_relief,
            respect_clutter,
            place,
            r,
            pose.up,
            (coat, a0),
        );
        let pixel = 1.0 / r;
        light::radial(out, v2(head), f64::from(r) * 3.2, |_, off| {
            let ox = off.x as f32;
            let oy = off.y as f32;
            let px = head[0] + ox;
            let py = head[1] + oy;
            let u_raw = (ox * side[0] + oy * side[1]) / r;
            let v_raw = (ox * o[0] + oy * o[1]) / r;
            // Strictly above the real shelf lip (`lip_dist = 0` sits right on the edge).
            let lip_dist = v_raw + rise;
            let over = unit(lip_dist / pixel.max(0.01) + 0.25);
            if over <= 0.0 {
                return [0.0; 4];
            }
            let occ = occlusion(fields, px, py, wall_relief, respect_clutter);
            if occ <= 0.004 {
                return [0.0; 4];
            }
            // Apply subtle breathing squash-and-stretch plus idle head tilt.
            let u = (u_raw * tc + v_raw * ts) / sx;
            let v = (-u_raw * ts + v_raw * tc) / sy;
            let [red, green, blue, a] = self.shade([u, v], gaze, pose.shut, pixel, coat);
            if a <= 0.002 {
                return [0.0; 4];
            }
            // Crisp contact crevice darkening right along `lip_dist = 0`.
            let crevice = 0.42 + 0.58 * unit(lip_dist / 0.18);
            let k = a0 * over * occ * crevice;
            [red * k, green * k, blue * k, a * k]
        });
        if pose.up > 0.35 {
            let held = unit((pose.up - 0.35) * 3.0);
            self.paws(
                out,
                fields,
                wall_relief,
                respect_clutter,
                place,
                r,
                held,
                (coat, a0),
            );
        }
    }

    /// Soft upward glow fanning from the shelf lip behind the creature.
    #[allow(clippy::too_many_arguments)]
    fn wall_bounce(
        out: &mut Rgba,
        fields: &RoomFields,
        wall_relief: f32,
        respect_clutter: bool,
        place: &Place,
        r: f32,
        up: f32,
        (coat, a0): ([f32; 3], f32),
    ) {
        let o = place.out;
        let side = [-o[1], o[0]];
        let strength = a0 * unit(up) * 0.32;
        if strength <= 0.01 {
            return;
        }
        let anchor = [place.at[0] + o[0] * r * 0.3, place.at[1] + o[1] * r * 0.3];
        let pixel = 1.0 / r.max(1e-3);
        light::radial_add(out, v2(anchor), f64::from(r) * 2.8, |_, off| {
            let ox = off.x as f32;
            let oy = off.y as f32;
            let u = (ox * side[0] + oy * side[1]) / r;
            let v = (ox * o[0] + oy * o[1]) / r + 0.3;
            let edge = unit(v / pixel);
            if edge <= 0.0 {
                return [0.0; 4];
            }
            let fan = (-(u / (1.8 + 0.45 * v)).powi(2) - (v / 1.55).powi(2)).exp();
            if fan <= 0.01 {
                return [0.0; 4];
            }
            let occ = occlusion(
                fields,
                anchor[0] + ox,
                anchor[1] + oy,
                wall_relief,
                respect_clutter,
            );
            light::tint(coat, strength * fan * occ * edge, 0.0)
        });
    }

    /// The volumetric light at `(u, v)` of its head, in heads, `v` toward the way out.
    fn shade(
        &self,
        [u, v]: [f32; 2],
        gaze: [f32; 2],
        shut: f32,
        pixel: f32,
        coat: [f32; 3],
    ) -> light::Light {
        for &([eu, ev], er) in self.eyes() {
            let (x, y) = ((u - eu) / er, (v - ev) / er);
            let d = x.hypot(y);
            if d < 1.0 + pixel / er {
                return self.eye([x, y], gaze, shut, pixel / er, coat);
            }
            if self.kind == Kind::Cyclops && d < 1.44 && y > 0.32 {
                let fan = (x.atan2(y) * 7.0).cos();
                if fan > 0.70 {
                    return light::tint(coat, 0.94, 0.22);
                }
            }
        }
        let crown = self.crown(u, v, pixel, coat);
        let angle = u.atan2(v);
        let mut edge = 1.0;
        if self.kind == Kind::Shaggy {
            edge += 0.09 * (angle * 15.0).sin() + 0.05 * (angle * 29.0 + 0.7).sin();
        } else if self.kind == Kind::Cat {
            edge += 0.04 * (angle * 6.0 - 0.5).cos().max(0.0);
        }
        // Main head plus slightly wider rounded shoulders tucked behind the lip.
        let head_d = (u / 1.48).hypot(v / 1.12) / edge;
        let shoulder_d = (u / 1.85).hypot((v + 0.85) / 0.85);
        let d = head_d.min(shoulder_d);
        let mut body = [0.0; 4];
        if d < 1.0 + pixel {
            let mask = unit((1.0 - d) / pixel.max(0.03) + 0.5);
            let rim = (-((1.0 - d).max(0.0) / 0.22).powi(2)).exp();
            // Warm directional top-outward rim highlight plus visible saturated coat body.
            let top_light = 0.65 + 0.35 * unit((v + 0.6) / 1.5);
            let muzzle = (u / 0.42).hypot((v + 0.30) / 0.24);
            let nose_dip = 1.0 - 0.38 * (-muzzle * muzzle).exp();
            let deep = coat.map(|c| c * 0.52);
            let bright = mix(coat, CATCHLIGHT, 0.28);
            let colour = mix(deep, bright, 0.38 + 0.62 * rim * top_light).map(|c| c * nose_dip);
            let alpha = mask * (0.58 + 0.36 * rim) * top_light;
            body = light::tint(colour, alpha, 0.14 * rim * top_light);
        }
        if crown[3] > body[3] {
            crown
        } else {
            body
        }
    }

    /// Its ears, stalks, or horns at `(u, v)` with warm inner/tip accents.
    fn crown(&self, u: f32, v: f32, pixel: f32, coat: [f32; 3]) -> light::Light {
        let x = u.abs();
        let warm_tip = [1.0, 0.82, 0.48];
        match self.kind {
            Kind::Cat => {
                let k = (v - 0.52) / 1.08;
                let half = 0.46 * (1.0 - k);
                let off = (x - 0.82 - 0.10 * k).abs();
                if !(0.0..1.0).contains(&k) || off > half {
                    return [0.0; 4];
                }
                let inner = unit((half * 0.52 - off) / pixel.max(0.04) + 0.5) * unit(1.0 - k * 1.4);
                let col = mix(coat, [1.0, 0.58, 0.68], inner * 0.72);
                light::tint(col, 0.86 + 0.10 * (1.0 - inner), 0.16 * (1.0 - inner))
            }
            Kind::Snail => {
                let bend = 0.34 + 0.24 * (v - 0.75);
                let stalk = if (0.72..1.62).contains(&v) {
                    unit(1.0 - (x - bend).abs() / (0.11 + pixel))
                } else {
                    0.0
                };
                if stalk <= 0.01 {
                    return [0.0; 4];
                }
                let col = mix(coat.map(|c| c * 0.65), coat, unit((v - 0.72) / 0.9));
                light::tint(col, stalk * 0.88, 0.12 * stalk)
            }
            Kind::Imp => {
                let k = (v - 0.72) / 0.92;
                if !(0.0..1.0).contains(&k) {
                    return [0.0; 4];
                }
                let middle = 0.72 + 0.42 * k * k;
                let m =
                    unit((0.23 * (1.0 - k * 0.88) - (x - middle).abs()) / pixel.max(0.03) + 0.5);
                if m <= 0.01 {
                    return [0.0; 4];
                }
                let col = mix(coat.map(|c| c * 0.7), warm_tip, k * k);
                light::tint(col, m * 0.92, 0.20 * k * m)
            }
            Kind::Shaggy => {
                // Cute center tuft of fur right at the crown.
                let tuft = (x / 0.36).hypot((v - 1.18) / 0.30);
                let m = unit((1.0 - tuft) / pixel.max(0.04) + 0.5);
                light::tint(mix(coat, CATCHLIGHT, 0.22), m * 0.84, 0.12 * m)
            }
            Kind::Cyclops => [0.0; 4],
        }
    }

    /// The light at `(x, y)` of an eye of radius 1.
    fn eye(
        &self,
        [x, y]: [f32; 2],
        gaze: [f32; 2],
        shut: f32,
        pixel: f32,
        coat: [f32; 3],
    ) -> light::Light {
        let d = x.hypot(y);
        let resting = if self.kind == Kind::Cat { 0.18 } else { 0.08 };
        let shut = resting + (1.0 - resting) * shut;
        let (top, bottom) = (1.0 - 1.45 * shut, -1.0 + 0.55 * shut);
        let curve = 0.24 * (1.0 - x * x);
        let lid = (y - (top + curve * shut)).max((bottom - curve * shut) - y);
        if lid > 0.0 {
            let line = unit(1.0 - lid / (0.14 + pixel));
            return light::tint(coat, 0.45 + 0.50 * line, 0.18 * line);
        }
        let (px, py) = (x - gaze[0] * 0.38, y - gaze[1] * 0.38);
        if (px + 0.22).hypot(py - 0.24) < 0.16 {
            return light::tint(CATCHLIGHT, 0.96, 0.0);
        }
        if (px - 0.18).hypot(py + 0.20) < 0.07 {
            return light::tint(CATCHLIGHT, 0.65, 0.0);
        }
        let narrow = if self.kind == Kind::Cat { 2.3 } else { 1.0 };
        let pupil = (px * narrow).hypot(py * if narrow > 1.0 { 0.78 } else { 1.0 });
        if pupil < 0.33 {
            return [0.0; 4];
        }
        let iris = px.hypot(py);
        if iris < 0.62 {
            let own = mix([coat[1], coat[2], coat[0]], [0.96, 0.88, 0.42], 0.28);
            let ring = unit((iris - 0.33) / 0.29);
            return light::tint(own, 0.72 + 0.24 * ring, 0.08);
        }
        let rim = unit((1.0 - d) / pixel.max(0.02) + 0.5);
        light::tint(SCLERA, rim * 0.94, 0.08)
    }

    /// Two rounded paws with curved fingers curled over the shelf lip.
    #[allow(clippy::too_many_arguments)]
    fn paws(
        &self,
        out: &mut Rgba,
        fields: &RoomFields,
        wall_relief: f32,
        respect_clutter: bool,
        place: &Place,
        r: f32,
        held: f32,
        (coat, a0): ([f32; 3], f32),
    ) {
        let o = place.out;
        let side = [-o[1], o[0]];
        let pt = |u: f32, v: f32| {
            [
                place.at[0] + (side[0] * u + o[0] * v) * r,
                place.at[1] + (side[1] * u + o[1] * v) * r,
            ]
        };
        let behind_unreached = !fields.unreached_mask.data.is_empty()
            && fields
                .unreached_mask
                .sample(place.at[0] - o[0] * 3.0, place.at[1] - o[1] * 3.0)
                >= 0.5;
        let thick = f64::from(r * 0.16);
        let px_v = 1.0 / r.max(1e-3);
        for paw in [-1.0_f32, 1.0] {
            for f in 0..3_u8 {
                let across = f32::from(f) - 1.0;
                let u0 = paw * 1.90 + across * 0.34;
                let own = hash01(u32::from(f), 3, self.seed);
                let arch = 0.11 + 0.04 * (across * PI * 0.5).cos();
                let drop = (0.28 + 0.12 * (across * PI * 0.5).cos() + 0.05 * own) * held;
                // Anchor knuckles directly onto `lip_dist = 0` so paws hug slanted and straight
                // rims without floating. Behind an unreached cutout, rest on the geometric rim
                // boundary (`0.55 px` outside the unreached pixel center) so occlusion keeps them.
                let (back, knuckle, tip) = if behind_unreached {
                    (
                        pt(
                            u0,
                            (0.08 + 0.04 * (across * PI * 0.5).cos()).max(px_v * 1.15)
                                + 0.04 * held,
                        ),
                        pt(u0 + paw * across * 0.05, px_v * 0.55 + 0.02 * held),
                        pt(u0 + paw * across * 0.03, px_v * 0.15),
                    )
                } else {
                    (
                        pt(u0, arch),
                        pt(u0 + paw * across * 0.05, 0.01 - drop * 0.20),
                        pt(u0 + paw * across * 0.03, -drop * 0.65 - 0.05 * held),
                    )
                };
                for (seg, (a, b)) in [(back, knuckle), (knuckle, tip)].into_iter().enumerate() {
                    let shade = if seg == 0 { 0.92 } else { 0.72 };
                    paw_segment(
                        out,
                        fields,
                        wall_relief,
                        respect_clutter,
                        a,
                        b,
                        thick + 1.5,
                        seg == 1,
                        |d, u, occ| {
                            let inside = light::disc(d, thick);
                            let rim = light::glow(d - thick * 0.65, thick * 0.38) * inside;
                            let grip = if seg == 0 {
                                0.74 + 0.26 * (1.0 - u as f32)
                            } else {
                                0.78 + 0.22 * (1.0 - u as f32)
                            };
                            let col = mix(coat.map(|c| c * shade * grip), CATCHLIGHT, 0.24 * rim);
                            light::tint(col, a0 * occ * inside * (0.68 + 0.28 * rim), 0.12 * rim)
                        },
                    );
                }
            }
        }
    }
}

/// Draws a single paw finger segment with per-pixel room occlusion clipping so rounded caps
/// never bleed onto unreached cutouts or foreground relief occluders.
#[allow(clippy::too_many_arguments)]
fn paw_segment(
    out: &mut Rgba,
    fields: &RoomFields,
    wall_relief: f32,
    respect_clutter: bool,
    a: [f32; 2],
    b: [f32; 2],
    reach: f64,
    end: bool,
    mut shade: impl FnMut(f64, f64, f32) -> light::Light,
) {
    let (a, b) = (v2(a), v2(b));
    if !a.is_finite() || !b.is_finite() || !reach.is_finite() || reach <= 0.0 {
        return;
    }
    let x0 = ((a.x.min(b.x) - reach - 0.5).ceil() as i64).max(0);
    let x1 = ((a.x.max(b.x) + reach - 0.5).floor() as i64).min(i64::from(out.width) - 1);
    let y0 = ((a.y.min(b.y) - reach - 0.5).ceil() as i64).max(0);
    let y1 = ((a.y.max(b.y) + reach - 0.5).floor() as i64).min(i64::from(out.height) - 1);
    if x0 > x1 || y0 > y1 {
        return;
    }
    let ab = b - a;
    let len2 = ab.dot(ab);
    let inv = if len2 > 1e-12 { 1.0 / len2 } else { 0.0 };
    let r2 = reach * reach;
    for y in y0..=y1 {
        let py = y as f64 + 0.5;
        for x in x0..=x1 {
            let px = x as f64 + 0.5;
            let p = lumap_core::geom::Vec2::new(px, py);
            let raw = (p - a).dot(ab) * inv;
            if raw >= 1.0 && !end {
                continue;
            }
            let u = raw.clamp(0.0, 1.0);
            let q = p - (a + ab * u);
            let d2 = q.dot(q);
            if d2 > r2 {
                continue;
            }
            let occ = occlusion(fields, px as f32, py as f32, wall_relief, respect_clutter);
            if occ <= 0.004 {
                continue;
            }
            light::blend(out, x, y, shade(d2.sqrt(), u, occ));
        }
    }
}
