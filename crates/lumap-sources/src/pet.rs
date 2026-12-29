//! Procedural **Mote** animated character source drawn directly onto transparent RGBA8 frames.
//!
//! Mote is one smooth silhouette (a signed distance field of a body, head, ears, legs and tail
//! melted together) with glowing eyes, standing with its feet on the path of its
//! [`PetConfig`]. Nothing is ever drawn below the path, so on a real ledge it stands on the
//! ledge and not in it.
//!
//! That is the first Mote, for shows that have one. A pet with a
//! [`PetLook`](lumap_core::pet::PetLook) is drawn by `pet_draw`, in the shape of its surface.

use crate::{Frame, FrameSource};
use lumap_core::pet::{PetConfig, PetMoment, PetMood, PetPose, TURN};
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

/// The longer and the shorter side a new pet's picture may have: a pet is as sharp as a wall of
/// this size. Only the pet's own box is worked out. A 1920 wide picture is sharper and costs
/// nearly three times as much: too much at [`NEW_FPS`] until `pet_sheet time` says otherwise.
const SHARP: (f64, f64) = (1280.0, 720.0);
/// Pictures a second a new pet is drawn at.
const NEW_FPS: f64 = 30.0;
/// The shape of a picture nothing shows yet.
const WIDE: f64 = 16.0 / 9.0;

/// The picture's size for a place `aspect` times as wide as it is high.
fn size_for(aspect: Option<f64>) -> (u32, u32) {
    let a = aspect
        .filter(|a| a.is_finite() && *a > 0.0)
        .unwrap_or(WIDE)
        .clamp(1.0 / 12.0, 12.0);
    let (long, short) = SHARP;
    let ratio = a.max(a.recip());
    let short = short.min(long / ratio);
    let sides = (short * ratio, short);
    let (w, h) = if a >= 1.0 { sides } else { (sides.1, sides.0) };
    (w.round() as u32, h.round() as u32)
}

/// Live animated [`FrameSource`] drawing Mote according to [`PetConfig`].
pub struct PetSource {
    config: PetConfig,
    /// Everything the picture depends on besides the clock, as one number.
    fingerprint: u64,
    /// The settings and the 24th of a second the kept picture was drawn for.
    drawn: Option<(u64, i64)>,
    cached: Option<Arc<Frame>>,
    /// How many times as wide as high the place that shows it is.
    aspect: Option<f64>,
    /// The last moment asked for.
    now: f64,
    /// Set when somebody changes what a new pet does while it is on.
    changed: Option<Changed>,
}

/// What a pet did when it was told to do something else. It goes on from there: it stays where
/// it is and eases into the new pose, rather than jumping to the start of its path.
#[derive(Clone, Copy)]
struct Changed {
    at: f64,
    was: PetMoment,
}

impl PetSource {
    /// Creates a new procedural pet source.
    #[must_use]
    pub fn new(config: PetConfig) -> Self {
        Self {
            fingerprint: fingerprint(&config),
            config,
            drawn: None,
            cached: None,
            aspect: None,
            now: 0.0,
            changed: None,
        }
    }

    /// The shape its picture has.
    fn shape(&self) -> f64 {
        let (w, h) = size_for(self.aspect);
        f64::from(w) / f64::from(h)
    }

    /// What a new pet does at `t`.
    fn moment(&self, t: f64) -> PetMoment {
        let Some(Changed { at, was }) = self.changed.filter(|c| t >= c.at) else {
            return self.config.moment(t, self.shape());
        };
        let here = PetConfig {
            position: was.progress,
            ..self.config.clone()
        };
        let into = t - at;
        let mut m = here.moment(into, self.shape());
        if m.since >= into {
            // Still the first thing since the change.
            (m.since, m.before) = (into, was.act);
        }
        let turned = (into / TURN).clamp(0.0, 1.0);
        m.facing = was.facing + (m.facing - was.facing) * turned * turned * (3.0 - 2.0 * turned);
        m
    }

    /// Draws a new pet, or the first Mote.
    fn draw(&self, t: f64) -> Frame {
        match self.config.build() {
            Some(build) => crate::pet_draw::draw(
                &self.config,
                &build,
                &self.moment(t),
                t,
                size_for(self.aspect),
            ),
            None => render_pet(&self.config, t),
        }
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
    if let Some(look) = &cfg.look {
        // Everything a look can hold has its place in its written form.
        format!("{look:?}").hash(&mut h);
    }
    if let Some(ch) = &cfg.character {
        format!("{ch:?}").hash(&mut h);
    }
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
                let same_place = self.config.position.to_bits() == cfg.position.to_bits()
                    && self.config.path == cfg.path;
                let same_life = self.config.pose == cfg.pose
                    && self.config.mood == cfg.mood
                    && self.config.patrol.to_bits() == cfg.patrol.to_bits();
                if !same_place || cfg.look.is_none() {
                    self.changed = None;
                } else if !same_life && self.config.look.is_some() && self.drawn.is_some() {
                    self.changed = Some(Changed {
                        at: self.now,
                        was: self.moment(self.now),
                    });
                }
                self.config = cfg.clone();
                self.fingerprint = fingerprint(cfg);
            }
        }
    }

    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let t = if t.is_finite() { t } else { 0.0 };
        let fps = if self.config.look.is_some() {
            NEW_FPS
        } else {
            PET_FPS
        };
        let slot = (t * fps).floor() as i64;
        let key = (self.fingerprint, slot);
        if self.drawn == Some(key) {
            if let Some(kept) = &self.cached {
                return Some(Arc::clone(kept));
            }
        }
        // Drawn for the slot's own instant, so the picture does not depend on when inside the
        // slot it was first asked for.
        self.now = slot as f64 / fps;
        let frame = Arc::new(self.draw(self.now));
        self.drawn = Some(key);
        self.cached = Some(Arc::clone(&frame));
        Some(frame)
    }

    fn set_shown_aspect(&mut self, aspect: Option<f64>) -> bool {
        // The first Mote keeps the one shape it always had.
        let changes = self.config.look.is_some() && size_for(aspect) != size_for(self.aspect);
        self.aspect = aspect;
        if changes {
            self.drawn = None;
        }
        changes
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
        PetPose::Walk | PetPose::Roam => {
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
    if !matches!(cfg.pose, PetPose::Walk | PetPose::Roam) {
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
#[allow(clippy::unwrap_used)]
mod new_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
