//! Procedural **Mote** animated character source drawn directly onto transparent RGBA8 frames.
//!
//! Mote is one smooth silhouette (a signed distance field of a body, head, ears, legs and tail
//! melted together) with glowing eyes, standing with its feet on the path of its
//! [`PetConfig`]. Nothing is ever drawn below the path, so on a real ledge it stands on the
//! ledge and not in it.

use crate::last_light_src::LastLightRoom;
use crate::{Frame, FrameSource};
use lumap_core::pet::{PetConfig, PetMood, PetPose, PATROL_DWELL};
use lumap_core::project::SourceKind;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Width of Mote's picture: 16:9 and fine enough that eyes and ears stay smooth on a wall.
pub const PET_W: u32 = 768;
/// Height of Mote's picture.
pub const PET_H: u32 = 432;
/// Pictures a second Mote is drawn at. Asked again inside the same 24th of a second, the
/// source hands back the picture it already has.
pub const PET_FPS: f64 = 24.0;
/// Mote's standing height in body half-widths, ears included.
const HEIGHT_IN_R: f32 = 2.75;

/// Live animated [`FrameSource`] drawing Mote according to [`PetConfig`].
pub struct PetSource {
    /// Its source id, by which the room's mood finds it.
    id: String,
    /// The show's own settings.
    config: PetConfig,
    /// The pose and mood the room asks for, and those it wears now, in place of its own.
    told: Option<(PetPose, PetMood)>,
    worn: Option<(PetPose, PetMood)>,
    /// What is drawn: the settings, with what is worn and where it stood when it put that on.
    shown: PetConfig,
    /// The frame-clock time its patrol is counted from.
    began: f64,
    /// Everything the picture depends on besides the clock, as one number.
    fingerprint: u64,
    /// The settings and the 24th of a second the kept picture was drawn for.
    drawn: Option<(u64, i64)>,
    cached: Option<Arc<Frame>>,
}

impl PetSource {
    /// Creates a new procedural pet source.
    #[must_use]
    pub fn new(config: PetConfig) -> Self {
        Self {
            id: String::new(),
            fingerprint: fingerprint(&config),
            shown: config.clone(),
            config,
            told: None,
            worn: None,
            began: 0.0,
            drawn: None,
            cached: None,
        }
    }

    /// The same Mote, as source `id` of the show.
    #[must_use]
    pub fn named(mut self, id: &str) -> Self {
        self.id = id.to_string();
        self
    }

    /// Puts on at `t` what the room asks for, where it stands and heading the way it went;
    /// with nothing asked, goes back to the show's own settings. In the air it lands first.
    fn wear(&mut self, t: f64) {
        let at = self.shown.placement(t - self.began);
        if self.told.is_some() && at.moving && at.leap.is_some() {
            return;
        }
        let mut next = self.config.clone();
        self.began = 0.0;
        if let Some((pose, mood)) = self.told {
            (next.pose, next.mood) = (pose, mood);
            next.position = at.progress;
            self.began = t;
            let along = self.shown.tangent_at(at.progress)[0];
            let ahead = if along.abs() > 1e-6 { along } else { 1.0 };
            let speed = next.patrol_speed();
            if at.moving && at.facing * ahead < 0.0 && speed > 0.0 {
                // On its way back: the patrol is past the far end already.
                let travel = next.path_length() / speed;
                self.began -= 2.0 * travel * (1.0 - at.progress) + PATROL_DWELL;
            }
        }
        self.worn = self.told;
        self.show(next);
    }

    fn show(&mut self, next: PetConfig) {
        self.fingerprint = fingerprint(&next);
        self.shown = next;
    }
}

/// One number that changes whenever any setting of `cfg` does: pose, mood, position, scale,
/// colour, patrol speed, every waypoint of the path and the gaps it leaps.
fn fingerprint(cfg: &PetConfig) -> u64 {
    let mut h = DefaultHasher::new();
    cfg.pose.hash(&mut h);
    cfg.mood.hash(&mut h);
    cfg.position.to_bits().hash(&mut h);
    cfg.scale.to_bits().hash(&mut h);
    cfg.patrol.to_bits().hash(&mut h);
    for c in cfg.color {
        c.to_bits().hash(&mut h);
    }
    cfg.path.len().hash(&mut h);
    for p in &cfg.path {
        p[0].to_bits().hash(&mut h);
        p[1].to_bits().hash(&mut h);
    }
    cfg.gaps.hash(&mut h);
    h.finish()
}

impl FrameSource for PetSource {
    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Pet(cfg) = kind {
            if &self.config != cfg {
                let mut next = cfg.clone();
                if let Some((pose, mood)) = self.worn {
                    (next.pose, next.mood) = (pose, mood);
                    if cfg.position.to_bits() == self.config.position.to_bits() {
                        next.position = self.shown.position;
                    }
                }
                self.config = cfg.clone();
                self.show(next);
            }
        }
    }

    fn set_last_light_room(&mut self, room: &Arc<LastLightRoom>) {
        self.told = room.pets.get(&self.id).copied();
    }

    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let t = if t.is_finite() { t } else { 0.0 };
        let slot = (t * PET_FPS).floor() as i64;
        let at = slot as f64 / PET_FPS;
        if self.told != self.worn {
            self.wear(at);
        }
        let key = (self.fingerprint, slot);
        if self.drawn == Some(key) {
            if let Some(kept) = &self.cached {
                return Some(Arc::clone(kept));
            }
        }
        // Drawn for the slot's own instant, so the picture does not depend on when inside the
        // slot it was first asked for.
        let frame = Arc::new(render_pet(&self.shown, at - self.began));
        self.drawn = Some(key);
        self.cached = Some(Arc::clone(&frame));
        Some(frame)
    }
}

/// Mote's parts for one picture, in pixels: drawn looking towards +x, the path at `y = 0` and
/// up positive.
struct Rig {
    /// Body half-width, the unit every other length is a share of.
    r: f32,
    /// Body ellipse: centre x, centre y, radius x, radius y.
    body: [f32; 4],
    /// Head circle: centre x, centre y, radius.
    head: [f32; 3],
    /// Sine and cosine of the head's tilt.
    tilt: (f32, f32),
    /// How tall the ears stand, `1.0` at rest.
    perk: f32,
    /// Tail: base, bend, tip.
    tail: [[f32; 2]; 3],
    /// Front and rear leg: hip, foot.
    legs: [[[f32; 2]; 2]; 2],
    /// The raised greeting paw: shoulder, paw.
    paw: Option<[[f32; 2]; 2]>,
    /// How open the eyes are, `0.0` shut to `1.0` wide.
    eye_open: f32,
    /// How far the whole of it is off the path (a leap).
    lift: f32,
}

/// How fast a mood breathes, sways and bounces, in radians per second.
fn cadence(mood: PetMood) -> f64 {
    match mood {
        PetMood::Playful => 5.5,
        PetMood::Curious => 3.4,
        PetMood::Calm => 2.2,
        PetMood::Sleepy => 1.0,
    }
}

/// How open the eyes are at time `t`: wide, with a quick blink every few seconds. A curious
/// Mote blinks often, a sleepy one slowly and never opens them more than half.
fn eye_openness(t: f64, mood: PetMood) -> f32 {
    let (every, lasts, widest) = match mood {
        PetMood::Calm => (4.2, 0.16, 1.0),
        PetMood::Playful => (3.1, 0.12, 1.0),
        PetMood::Curious => (2.3, 0.14, 1.0),
        PetMood::Sleepy => (5.0, 0.55, 0.45),
    };
    let into = t.rem_euclid(every);
    let open = if into < lasts {
        (2.0 * into / lasts - 1.0).abs()
    } else {
        1.0
    };
    (open * widest) as f32
}

/// The eyes' glow: cyan on warm fur, gold on cool fur, so they always stand out from it.
fn eye_colour(fur: [f32; 3]) -> [f32; 3] {
    if fur[0] >= fur[2] {
        [0.35, 0.95, 1.0]
    } else {
        [1.0, 0.82, 0.3]
    }
}

/// Mote's parts at time `t`. `stride` is how far through a step it is, in radians, while it
/// walks.
fn pose_rig(cfg: &PetConfig, t: f64, r: f32, stride: Option<f32>) -> Rig {
    let beat = cadence(cfg.mood);
    let wave = |rate: f64| (t * rate).sin() as f32;
    let breath = 1.0 + 0.035 * wave(beat);
    let sway = wave(beat * 1.4) * 0.3 * r;
    let tilt = if cfg.mood == PetMood::Curious && cfg.pose != PetPose::Sleep {
        0.3 + 0.08 * wave(1.3)
    } else {
        0.0
    };
    // Standing on all fours, which Idle, Walk and Greet start from.
    let mut rig = Rig {
        r,
        body: [0.0, 0.92 * r, r, 0.62 * r * breath],
        head: [0.78 * r, 1.74 * r, 0.6 * r],
        tilt: tilt.sin_cos(),
        perk: if cfg.mood == PetMood::Sleepy {
            0.8
        } else {
            1.0
        },
        tail: [
            [-0.85 * r, 1.05 * r],
            [-1.4 * r, 1.3 * r],
            [-1.25 * r + sway, 1.95 * r],
        ],
        legs: [
            [[0.5 * r, 0.7 * r], [0.5 * r, 0.17 * r]],
            [[-0.5 * r, 0.7 * r], [-0.5 * r, 0.17 * r]],
        ],
        paw: None,
        eye_open: eye_openness(t, cfg.mood),
        lift: 0.0,
    };
    match cfg.pose {
        PetPose::Idle => {}
        PetPose::Walk => {
            if let Some(phase) = stride {
                // The foot swinging forward lifts; the other one stays on the path.
                let (s, c) = phase.sin_cos();
                rig.legs[0][1] = [(0.5 + 0.3 * s) * r, (0.17 + 0.14 * c.max(0.0)) * r];
                rig.legs[1][1] = [(-0.5 - 0.3 * s) * r, (0.17 + 0.14 * (-c).max(0.0)) * r];
                let bob = 0.06 * r * s.abs();
                rig.body[1] += bob;
                rig.head[1] += bob;
            }
        }
        PetPose::Greet => {
            rig.head[0] += 0.1 * r;
            rig.perk = 1.2;
            rig.paw = Some([[0.55 * r, r], [1.3 * r, (1.5 + 0.35 * wave(7.0)) * r]]);
        }
        PetPose::Sit => rig.sit(breath, sway),
        PetPose::Leap => rig.leap(wave(beat).abs(), sway),
        PetPose::Sleep => rig.sleep(1.0 + 0.06 * wave(1.2)),
    }
    rig
}

impl Rig {
    /// Haunches down, front legs straight, tail along the path.
    fn sit(&mut self, breath: f32, sway: f32) {
        let r = self.r;
        self.body = [-0.15 * r, 0.8 * r, 0.82 * r, 0.8 * r * breath];
        self.head = [0.3 * r, 1.95 * r, 0.6 * r];
        self.legs = [
            [[0.4 * r, 0.9 * r], [0.5 * r, 0.17 * r]],
            [[-0.3 * r, 0.4 * r], [0.15 * r, 0.17 * r]],
        ];
        self.tail = [
            [-0.8 * r, 0.3 * r],
            [-1.35 * r, 0.16 * r],
            [-1.5 * r + 0.3 * sway, 0.5 * r],
        ];
    }

    /// Stretched out in the air, `height` (`0.0..=1.0`) of the way up its jump.
    fn leap(&mut self, height: f32, sway: f32) {
        let r = self.r;
        self.lift = (0.5 + 1.1 * height) * r;
        self.body = [0.0, 0.92 * r, 1.15 * r, 0.52 * r];
        self.head = [0.98 * r, 1.55 * r, 0.6 * r];
        self.legs = [
            [[0.65 * r, 0.75 * r], [1.3 * r, 0.5 * r]],
            [[-0.65 * r, 0.75 * r], [-1.35 * r, 0.45 * r]],
        ];
        self.tail = [
            [-0.95 * r, 1.05 * r],
            [-1.5 * r, 1.2 * r],
            [-1.9 * r, 1.05 * r + sway],
        ];
    }

    /// Curled up flat on the path, eyes shut, tail wrapped round.
    fn sleep(&mut self, breath: f32) {
        let r = self.r;
        self.body = [-0.1 * r, 0.52 * r, 1.3 * r, 0.52 * r * breath];
        self.head = [r, 0.5 * r, 0.5 * r];
        self.perk = 0.7;
        self.legs = [
            [[0.5 * r, 0.3 * r], [0.8 * r, 0.17 * r]],
            [[-0.6 * r, 0.3 * r], [-0.3 * r, 0.17 * r]],
        ];
        self.tail = [
            [-1.2 * r, 0.4 * r],
            [-1.5 * r, 0.16 * r],
            [-0.7 * r, 0.14 * r],
        ];
        self.eye_open = 0.0;
    }
}

/// Signed distance to an ellipse about the origin (negative inside), close enough to true near
/// its edge for a smooth outline.
fn sd_ellipse(x: f32, y: f32, rx: f32, ry: f32) -> f32 {
    let k0 = (x / rx).hypot(y / ry);
    let k1 = (x / (rx * rx)).hypot(y / (ry * ry));
    if k1 <= 1e-9 {
        -rx.min(ry)
    } else {
        k0 * (k0 - 1.0) / k1
    }
}

/// Signed distance to a line from `a` to `b` made `radius` thick with round ends.
fn sd_capsule(x: f32, y: f32, a: [f32; 2], b: [f32; 2], radius: f32) -> f32 {
    let (pax, pay) = (x - a[0], y - a[1]);
    let (bax, bay) = (b[0] - a[0], b[1] - a[1]);
    let den = bax * bax + bay * bay;
    let h = if den > 1e-9 {
        ((pax * bax + pay * bay) / den).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (pax - bax * h).hypot(pay - bay * h) - radius
}

/// The smaller of two distances, with the crease where the shapes meet rounded over `k`.
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

impl Rig {
    /// A point in the head's own tilted frame, in head radii: +x towards the nose, +y up.
    fn in_head(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.head[0], y - self.head[1]);
        let (s, c) = self.tilt;
        (
            (dx * c + dy * s) / self.head[2],
            (dy * c - dx * s) / self.head[2],
        )
    }

    /// Signed distance to the whole silhouette at `(x, y)`, in pixels.
    fn distance(&self, x: f32, y: f32) -> f32 {
        let r = self.r;
        let melt = 0.22 * r;
        let limb = 0.13 * r;
        let hr = self.head[2];
        let (hx, hy) = self.in_head(x, y);
        let mut head = (hx.hypot(hy) - 1.0) * hr;
        for ear_x in [-0.38, 0.42] {
            let ear = sd_ellipse(hx - ear_x, hy - 0.78, 0.22, 0.5 * self.perk) * hr;
            head = smooth_min(head, ear, 0.12 * r);
        }
        let [bx, by, brx, bry] = self.body;
        let mut d = smooth_min(sd_ellipse(x - bx, y - by, brx, bry), head, melt);
        for [hip, foot] in self.legs {
            d = smooth_min(d, sd_capsule(x, y, hip, foot, 0.17 * r), limb);
        }
        let [base, bend, tip] = self.tail;
        d = smooth_min(d, sd_capsule(x, y, base, bend, 0.13 * r), limb);
        d = smooth_min(d, sd_capsule(x, y, bend, tip, 0.12 * r), limb);
        if let Some([shoulder, paw]) = self.paw {
            d = smooth_min(d, sd_capsule(x, y, shoulder, paw, 0.15 * r), limb);
        }
        d
    }

    /// The colour of the fur at `(x, y)`, `d` pixels from the outline, eyes and nose included.
    fn colour(&self, x: f32, y: f32, d: f32, fur: [f32; 3]) -> [f32; 3] {
        let r = self.r;
        // Lit from above, with a bright rim so the outline reads as light on a wall.
        let height = (y / (HEIGHT_IN_R * r)).clamp(0.0, 1.0);
        let rim = ((d + 0.22 * r) / (0.22 * r)).clamp(0.0, 1.0);
        let light = 0.74 + 0.2 * height + 0.16 * rim * rim;
        let mut rgb = fur.map(|c| (c * light).min(1.0));
        let (hx, hy) = self.in_head(x, y);
        // The nose: a small darker dot low on the side it looks to.
        if (hx - 0.62).hypot(hy + 0.22) < 0.1 {
            rgb = rgb.map(|c| c * 0.45);
        }
        let glow = eye_colour(fur);
        let lid = self.eye_open.max(0.14);
        for eye_x in [0.02, 0.5] {
            let k = ((hx - eye_x) / 0.14).hypot((hy - 0.06) / (0.2 * lid));
            if k < 1.0 {
                // Open: white-hot in the middle, its colour at the edge. Shut: a dark line.
                let lit = [0, 1, 2].map(|i| 1.0 + (glow[i] - 1.0) * k * k);
                let shut = fur.map(|c| c * 0.3);
                let open = (self.eye_open / 0.3).clamp(0.0, 1.0);
                return [0, 1, 2].map(|i| shut[i] + (lit[i] - shut[i]) * open);
            }
            // The glow spills a little onto the fur round an open eye.
            let spill = ((2.2 - k) / 1.2).clamp(0.0, 1.0);
            let amount = 0.55 * spill * spill * self.eye_open;
            rgb = [0, 1, 2].map(|i| (rgb[i] + glow[i] * amount).min(1.0));
        }
        rgb
    }
}

/// How far through a step Mote is, in radians: by the distance walked while a patrol carries
/// it (so its feet do not slide), by the clock while it walks on the spot.
fn stride_phase(cfg: &PetConfig, progress: f64, moving: bool, t: f64, r: f32) -> Option<f32> {
    if cfg.pose != PetPose::Walk {
        return None;
    }
    if moving {
        let walked = progress * cfg.path_length() * f64::from(PET_W);
        return Some((walked / (1.8 * f64::from(r)) * std::f64::consts::TAU) as f32);
    }
    // Resting at an end of its patrol it stands still; with no patrol it walks on the spot.
    (cfg.patrol_speed() <= 0.0).then(|| (t * cadence(cfg.mood) * 2.0) as f32)
}

fn render_pet(cfg: &PetConfig, t: f64) -> Frame {
    let place = cfg.placement(t);
    let (feet_x, feet_y) = (
        place.feet[0] as f32 * PET_W as f32,
        place.feet[1] as f32 * PET_H as f32,
    );
    let facing = place.facing as f32;
    let r = (cfg.scale.clamp(0.06, 0.5) as f32 * PET_H as f32 / HEIGHT_IN_R).max(8.0);
    // Across a gap between two ledges it leaps, in an arc over the straight line between them.
    let rig = match place.leap {
        Some(height) => {
            let leaping = PetConfig {
                pose: PetPose::Leap,
                ..cfg.clone()
            };
            let mut rig = pose_rig(&leaping, t, r, None);
            rig.lift = height as f32 * PET_H as f32;
            rig
        }
        None => pose_rig(
            cfg,
            t,
            r,
            stride_phase(cfg, place.progress, place.moving, t, r),
        ),
    };
    let fur = [0, 1, 2].map(|i| cfg.color[i].clamp(0.0, 1.0));
    let opacity = cfg.color[3].clamp(0.0, 1.0);
    let halo = 0.35 * r;
    // Nothing of Mote is further from its feet than this, so the rest of the picture is clear
    // without working anything out.
    let (reach_x, reach_up) = (2.6 * r + halo, (HEIGHT_IN_R + 0.6) * r + rig.lift + halo);

    Frame::from_fn(PET_W, PET_H, |px, py| {
        let x = (px as f32 + 0.5 - feet_x) * facing;
        let above = feet_y - (py as f32 + 0.5);
        // Never below the path: Mote stands on the ledge, not in it.
        if above <= -0.5 || above > reach_up || x.abs() > reach_x {
            return [0, 0, 0, 0];
        }
        let y = above - rig.lift;
        let d = rig.distance(x, y);
        if d >= halo {
            return [0, 0, 0, 0];
        }
        let ground = (above + 0.5).clamp(0.0, 1.0);
        let body = (0.5 - d).clamp(0.0, 1.0);
        // A faint glow hugs the outline, fading out a third of a body away.
        let aura = (1.0 - d.max(0.0) / halo).powi(2) * 0.22;
        let alpha = body.max(aura) * ground * opacity;
        let rgb = if body > 0.0 {
            rig.colour(x, y, d, fur)
        } else {
            fur
        };
        [
            (rgb[0] * 255.0).round() as u8,
            (rgb[1] * 255.0).round() as u8,
            (rgb[2] * 255.0).round() as u8,
            (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// Rows and columns of the pixels more than `over` opaque: `(top, bottom, left, right)`.
    fn extent(f: &Frame, over: u8) -> Option<(u32, u32, u32, u32)> {
        let mut found: Option<(u32, u32, u32, u32)> = None;
        for (i, px) in f.rgba.chunks_exact(4).enumerate() {
            if px[3] > over {
                let (x, y) = (i as u32 % f.width, i as u32 / f.width);
                found = Some(found.map_or((y, y, x, x), |(t, b, l, r)| {
                    (t.min(y), b.max(y), l.min(x), r.max(x))
                }));
            }
        }
        found
    }

    #[test]
    fn pet_draws_luminous_silhouette_and_moves_with_position() {
        let left_cfg = PetConfig {
            position: 0.15,
            pose: PetPose::Idle,
            ..Default::default()
        };
        let right_cfg = PetConfig {
            position: 0.85,
            pose: PetPose::Greet,
            ..Default::default()
        };
        let mut src = PetSource::new(left_cfg);
        let f_left = src.frame(0.5).unwrap();
        assert_eq!((f_left.width, f_left.height), (PET_W, PET_H));
        assert!(f_left.width >= 720 && f_left.height >= 405);
        assert!(f_left.is_consistent());
        let left_mass = f_left
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, px)| (*i as u32 % f_left.width) < f_left.width / 2 && px[3] > 200)
            .count();
        assert!(left_mass > 400, "{left_mass}");

        src.configure(&SourceKind::Pet(right_cfg));
        let f_right = src.frame(1.0).unwrap();
        let right_mass = f_right
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(i, px)| (*i as u32 % f_right.width) > f_right.width / 2 && px[3] > 200)
            .count();
        assert!(right_mass > 400, "{right_mass}");
        assert_ne!(f_left.rgba, f_right.rgba);
        // A picture this size is mostly clear: only Mote is lit.
        let lit = f_right.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(lit < (PET_W * PET_H / 4) as usize, "{lit}");
    }

    fn told(id: &str, look: Option<(PetPose, PetMood)>) -> Arc<LastLightRoom> {
        Arc::new(LastLightRoom {
            pets: look.map(|l| (id.to_string(), l)).into_iter().collect(),
            ..LastLightRoom::default()
        })
    }

    #[test]
    fn mote_wears_what_the_room_asks_where_it_stands_and_then_its_own_again() {
        let own = PetConfig {
            pose: PetPose::Walk,
            patrol: 0.2,
            ..PetConfig::default()
        };
        let mut src = PetSource::new(own.clone()).named("mote");
        // On its way back along the path.
        let travel = own.path_length() / own.patrol_speed();
        let slot = ((travel * 1.4 - own.position * travel + PATROL_DWELL) * PET_FPS).floor();
        // The instant the picture is drawn for, and one a little later in the same slot.
        let (at, t) = (slot / PET_FPS, (slot + 0.25) / PET_FPS);
        let before = own.placement(at);
        assert!(before.moving && before.facing < 0.0);
        let plain = src.frame(t).unwrap();

        // Another Mote's mood is not this one's.
        src.set_last_light_room(&told("other", Some((PetPose::Sleep, PetMood::Sleepy))));
        assert!(Arc::ptr_eq(&plain, &src.frame(t).unwrap()));

        // Livelier: it goes on from where it is, the same way.
        src.set_last_light_room(&told("mote", Some((PetPose::Walk, PetMood::Playful))));
        src.frame(t).unwrap();
        let after = src.shown.placement(at - src.began);
        assert!((after.progress - before.progress).abs() < 1e-6);
        assert!(after.moving && after.facing < 0.0);

        // Asleep: on that very spot, however late it gets.
        src.set_last_light_room(&told("mote", Some((PetPose::Sleep, PetMood::Sleepy))));
        let asleep = src.frame(t).unwrap();
        assert_ne!(asleep.rgba, plain.rgba);
        let there = src.shown.placement(at + 60.0 - src.began);
        assert!((there.progress - before.progress).abs() < 1e-6);

        // A new colour does not wake or move it.
        let blue = PetConfig {
            color: [0.2, 0.4, 1.0, 1.0],
            ..own.clone()
        };
        src.configure(&SourceKind::Pet(blue.clone()));
        assert_eq!(src.shown.pose, PetPose::Sleep);
        assert_eq!(src.shown.position, there.progress);

        // Let go, it is the show's own Mote.
        src.set_last_light_room(&told("mote", None));
        let mut fresh = PetSource::new(blue);
        assert_eq!(src.frame(t).unwrap().rgba, fresh.frame(t).unwrap().rgba);
    }

    #[test]
    fn a_mote_in_the_air_lands_before_it_falls_asleep() {
        let own = PetConfig {
            pose: PetPose::Walk,
            patrol: 0.2,
            position: 0.0,
            path: vec![[0.1, 0.8], [0.3, 0.8], [0.5, 0.8], [0.9, 0.8]],
            gaps: vec![1],
            ..PetConfig::default()
        };
        let travel = own.path_length() / own.patrol_speed();
        let mut src = PetSource::new(own.clone()).named("mote");
        src.set_last_light_room(&told("mote", Some((PetPose::Sleep, PetMood::Sleepy))));
        let over_the_gap = travel * 0.375;
        assert!(own.placement(over_the_gap).leap.is_some());
        src.frame(over_the_gap).unwrap();
        assert_eq!(src.shown.pose, PetPose::Walk);
        src.frame(travel * 0.6).unwrap();
        assert_eq!(src.shown.pose, PetPose::Sleep);
        assert!(src.shown.placement(0.0).leap.is_none());
    }

    #[test]
    fn the_same_24th_of_a_second_hands_back_the_same_picture() {
        let mut src = PetSource::new(PetConfig {
            pose: PetPose::Walk,
            ..Default::default()
        });
        // 60 pictures a second are asked for: three clocks inside the first 24th.
        let a = src.frame(0.001).unwrap();
        let b = src.frame(0.017).unwrap();
        let c = src.frame(0.034).unwrap();
        assert!(Arc::ptr_eq(&a, &b) && Arc::ptr_eq(&b, &c), "cache missed");
        // The next 24th is a new picture, and Mote has moved in it.
        let d = src.frame(0.05).unwrap();
        assert!(!Arc::ptr_eq(&a, &d));
        let later = src.frame(2.0).unwrap();
        assert_ne!(a.rgba, later.rgba);
        // Going back to a slot draws the very same picture again: it depends on the slot only.
        let again = src.frame(0.03).unwrap();
        assert!(!Arc::ptr_eq(&a, &again));
        assert_eq!(a.rgba, again.rgba);
        // A clock that is not a number is the start, not a panic.
        assert_eq!(src.frame(f64::NAN).unwrap().rgba, a.rgba);
        assert!(src.is_live() && src.rests());
    }

    #[test]
    fn a_new_colour_or_path_is_a_new_picture_even_inside_one_slot() {
        let base = PetConfig::default();
        let mut src = PetSource::new(base.clone());
        let a = src.frame(0.01).unwrap();
        // The same settings again change nothing.
        src.configure(&SourceKind::Pet(base.clone()));
        assert!(Arc::ptr_eq(&a, &src.frame(0.02).unwrap()));
        // Another kind of source is not for it.
        src.configure(&SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        });
        assert!(Arc::ptr_eq(&a, &src.frame(0.02).unwrap()));

        src.configure(&SourceKind::Pet(PetConfig {
            color: [0.2, 0.4, 1.0, 1.0],
            ..base.clone()
        }));
        let blue = src.frame(0.02).unwrap();
        assert!(!Arc::ptr_eq(&a, &blue));
        assert_ne!(a.rgba, blue.rgba);

        src.configure(&SourceKind::Pet(PetConfig {
            path: vec![[0.1, 0.3], [0.9, 0.3]],
            ..base.clone()
        }));
        let high = src.frame(0.02).unwrap();
        assert_ne!(a.rgba, high.rgba);
        let (_, low_bottom, ..) = extent(&a, 200).unwrap();
        let (_, high_bottom, ..) = extent(&high, 200).unwrap();
        assert!(high_bottom < low_bottom, "the path moved up, so did Mote");

        let every = [
            PetConfig {
                patrol: 0.2,
                ..base.clone()
            },
            PetConfig {
                scale: 0.3,
                ..base.clone()
            },
            PetConfig {
                position: 0.1,
                ..base.clone()
            },
            PetConfig {
                mood: PetMood::Sleepy,
                ..base.clone()
            },
        ];
        for other in every {
            assert_ne!(fingerprint(&other), fingerprint(&base), "{other:?}");
        }
    }

    #[test]
    fn mote_stands_on_the_path_and_never_in_it() {
        for (path_y, scale) in [(0.78, 0.18), (0.5, 0.4), (0.3, 0.06)] {
            let ledge = f64::from(PET_H) * path_y;
            for pose in PetPose::ALL {
                for mood in PetMood::ALL {
                    let cfg = PetConfig {
                        pose,
                        mood,
                        scale,
                        path: vec![[0.2, path_y], [0.8, path_y]],
                        ..Default::default()
                    };
                    for t in [0.31, 1.07] {
                        let f = render_pet(&cfg, t);
                        let (top, bottom, ..) =
                            extent(&f, 0).unwrap_or_else(|| panic!("{pose:?} {mood:?} is blank"));
                        assert!(
                            f64::from(bottom) < ledge,
                            "{pose:?} {mood:?} at {t}: row {bottom} is in the ledge at {ledge}"
                        );
                        assert!(f64::from(top) < ledge - 4.0, "{pose:?} has no height");
                        if pose != PetPose::Leap {
                            // Its feet (or its belly, asleep) rest right on the path.
                            let (_, solid, ..) = extent(&f, 200).unwrap();
                            assert!(
                                ledge - f64::from(solid) <= 3.0,
                                "{pose:?} {mood:?} at {t} floats {} px over the path",
                                ledge - f64::from(solid)
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_walk_bobs_up_and_a_leap_leaves_the_path() {
        let top_of = |pose: PetPose, t: f64| {
            let cfg = PetConfig {
                pose,
                patrol: 0.0,
                ..Default::default()
            };
            extent(&render_pet(&cfg, t), 200).unwrap()
        };
        let (idle_top, ..) = top_of(PetPose::Idle, 0.0);
        // Walking on the spot: over a step the head is never lower than standing, and at
        // some moment it is higher. Up the wall is a smaller row.
        let tops: Vec<u32> = (0..12)
            .map(|i| top_of(PetPose::Walk, f64::from(i) * 0.07).0)
            .collect();
        assert!(
            tops.iter().all(|&t| t <= idle_top + 1),
            "{tops:?} {idle_top}"
        );
        assert!(tops.iter().any(|&t| t < idle_top), "{tops:?} {idle_top}");
        // A leap is clear of the path altogether.
        let ledge = f64::from(PET_H) * 0.78;
        let (_, leap_bottom, ..) = top_of(PetPose::Leap, 0.3);
        assert!(ledge - f64::from(leap_bottom) > 4.0);
    }

    #[test]
    fn across_a_gap_between_ledges_mote_leaps_in_an_arc() {
        // Two ledges, the second higher; halfway across the gap the straight line between them
        // is at (0.5, 0.65), and the arc is half the gap's length (about 0.18 of the frame) up.
        let walked = PetConfig {
            position: 0.5,
            path: vec![[0.1, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]],
            ..Default::default()
        };
        let total = walked.path_length();
        let mid = (0.3 + 0.13_f64.sqrt() * 0.5) / total;
        let walked = PetConfig {
            position: mid,
            ..walked
        };
        let leapt = PetConfig {
            gaps: vec![1],
            ..walked.clone()
        };
        assert_ne!(fingerprint(&walked), fingerprint(&leapt));
        let height = leapt.placement(0.0).leap.unwrap();
        let (_, walk_bottom, ..) = extent(&render_pet(&walked, 0.5), 200).unwrap();
        let (_, leap_bottom, ..) = extent(&render_pet(&leapt, 0.5), 200).unwrap();
        // Walking, it stands on the line; leaping, it is well up in the air above it.
        let line = f64::from(PET_H) * 0.65;
        assert!(
            line - f64::from(walk_bottom) <= 6.0,
            "{walk_bottom} vs {line}"
        );
        assert!(
            f64::from(walk_bottom) - f64::from(leap_bottom) > 0.5 * height * f64::from(PET_H),
            "{leap_bottom} not above {walk_bottom}"
        );
    }

    /// Mean column of the brightest eye pixels (white-hot centres).
    fn eyes_x(f: &Frame) -> f64 {
        let xs: Vec<f64> = f
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, p)| p[3] > 200 && p[0] > 215 && p[1] > 235 && p[2] > 235)
            .map(|(i, _)| f64::from(i as u32 % f.width))
            .collect();
        assert!(xs.len() >= 4, "no glowing eyes found ({})", xs.len());
        xs.iter().sum::<f64>() / xs.len() as f64
    }

    #[test]
    fn mote_looks_the_way_it_walks_and_patrols_by_itself() {
        let cfg = PetConfig {
            pose: PetPose::Walk,
            mood: PetMood::Playful,
            position: 0.0,
            patrol: 0.2,
            scale: 0.3,
            path: vec![[0.2, 0.7], [0.8, 0.7]],
            ..Default::default()
        };
        // 0.6 long at 0.2 x 1.6 a second: 1.875 s a crossing.
        let travel = 0.6 / (0.2 * PetMood::Playful.pace());
        let out = render_pet(&cfg, travel * 0.5);
        let feet_out = cfg.placement(travel * 0.5).feet[0] * f64::from(PET_W);
        assert!((feet_out - 0.5 * f64::from(PET_W)).abs() < 2.0);
        assert!(eyes_x(&out) > feet_out + 4.0, "walking right, eyes ahead");

        let back_at = travel + lumap_core::pet::PATROL_DWELL + travel * 0.5;
        let back = render_pet(&cfg, back_at);
        let feet_back = cfg.placement(back_at).feet[0] * f64::from(PET_W);
        assert!((feet_back - feet_out).abs() < 2.0, "same spot, other way");
        assert!(eyes_x(&back) < feet_back - 4.0, "walking left, eyes ahead");

        // The whole silhouette moved along the path between two moments of the walk.
        let (.., l0, r0) = extent(&render_pet(&cfg, travel * 0.2), 200).unwrap();
        let (.., l1, r1) = extent(&render_pet(&cfg, travel * 0.8), 200).unwrap();
        assert!(l1 > l0 + 100 && r1 > r0 + 100, "{l0}..{r0} then {l1}..{r1}");
    }

    #[test]
    fn eyes_glow_blink_and_tilt_with_mood() {
        // Warm fur gets cyan eyes, cool fur gold ones.
        assert_eq!(eye_colour([1.0, 0.7, 0.3]), [0.35, 0.95, 1.0]);
        assert_eq!(eye_colour([0.2, 0.4, 1.0]), [1.0, 0.82, 0.3]);
        // Wide open between blinks, shut in the middle of one, never more than half open
        // when sleepy.
        assert!((eye_openness(2.0, PetMood::Calm) - 1.0).abs() < 1e-6);
        assert!(eye_openness(0.08, PetMood::Calm) < 0.05);
        assert!(eye_openness(2.0, PetMood::Sleepy) <= 0.45 + 1e-6);
        for m in PetMood::ALL {
            assert!(cadence(m) > 0.0);
            assert!((0.0..=1.0).contains(&eye_openness(1.234, m)));
        }

        let count_glow = |cfg: &PetConfig, t: f64| {
            render_pet(cfg, t)
                .rgba
                .chunks_exact(4)
                .filter(|p| p[3] > 200 && p[2] > 225 && p[1] > 225)
                .count()
        };
        let calm = PetConfig {
            scale: 0.4,
            ..Default::default()
        };
        let open = count_glow(&calm, 2.0);
        assert!(open > 30, "{open} glowing eye pixels");
        // Mid-blink and asleep the eyes are shut: no glow.
        assert!(count_glow(&calm, 0.08) < open / 4);
        let asleep = PetConfig {
            pose: PetPose::Sleep,
            ..calm.clone()
        };
        assert_eq!(count_glow(&asleep, 2.0), 0);

        // A curious Mote tilts its head: the picture differs from a calm one's.
        let curious = PetConfig {
            mood: PetMood::Curious,
            ..calm.clone()
        };
        let calm_rig = pose_rig(&calm, 1.0, 40.0, None);
        let curious_rig = pose_rig(&curious, 1.0, 40.0, None);
        assert!(calm_rig.tilt.0.abs() < 1e-6);
        assert!(curious_rig.tilt.0 > 0.2);
        assert_ne!(render_pet(&calm, 1.0).rgba, render_pet(&curious, 1.0).rgba);
    }

    #[test]
    fn shapes_melt_together_smoothly() {
        // Far apart, the smaller distance wins untouched; close, the crease is rounded inwards.
        assert!((smooth_min(1.0, 9.0, 2.0) - 1.0).abs() < 1e-6);
        assert!(smooth_min(1.0, 1.0, 2.0) < 1.0);
        // Ellipse and capsule distances are negative inside, zero on the edge, positive out.
        assert!(sd_ellipse(0.0, 0.0, 4.0, 2.0) < 0.0);
        assert!(sd_ellipse(4.0, 0.0, 4.0, 2.0).abs() < 1e-4);
        assert!(sd_ellipse(9.0, 0.0, 4.0, 2.0) > 0.0);
        assert!((sd_capsule(0.0, 3.0, [-2.0, 0.0], [2.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
        assert!((sd_capsule(5.0, 0.0, [-2.0, 0.0], [2.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
        // A capsule with no length is a circle.
        assert!((sd_capsule(3.0, 0.0, [0.0, 0.0], [0.0, 0.0], 1.0) - 2.0).abs() < 1e-5);
        // The outline is smooth: plenty of part-covered pixels along the edge.
        let f = render_pet(&PetConfig::default(), 0.4);
        let soft = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[3] > 70 && p[3] < 250)
            .count();
        assert!(soft > 60, "{soft} edge pixels");
    }
}
