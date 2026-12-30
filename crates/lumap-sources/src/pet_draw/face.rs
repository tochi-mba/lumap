//! Heads: eyes, ears, horns, gills, nose and mouth, all fixed to the head so that they turn
//! with it.

use super::light::{deep, Eye, Paint, Part};
use super::motion::Bearing;
use super::shapes::{add, ball, egg, mix, mix3, rod, scale, Place, Solid, V3};
use lumap_core::pet::{PetBuild, PetEars, PetEyes, PetKind};

/// A head: where it is and how large, across, up and ahead.
#[derive(Clone, Copy)]
pub struct Head {
    pub place: Place,
    pub r: V3,
}

/// Where the eyes sit and how large they are.
#[derive(Clone, Copy)]
pub struct Eyes {
    /// How far round the head from its middle, in radians, and how far up.
    pub round: f32,
    pub up: f32,
    pub r: [f32; 2],
}

impl Head {
    /// A place on the head's skin, `round` and `up` from its middle, facing outwards.
    pub fn on(&self, round: f32, up: f32) -> Place {
        let (sr, cr) = round.sin_cos();
        let (su, cu) = up.sin_cos();
        let p = [self.r[0] * sr * cu, self.r[1] * su, self.r[2] * cr * cu];
        // Outwards from an egg is steeper than from a ball where it is flatter.
        let out = [0, 1, 2].map(|i| p[i] / (self.r[i] * self.r[i]));
        let yaw = out[0].atan2(out[2]);
        let pitch = out[1].atan2(out[0].hypot(out[2]));
        self.place.moved(p).turned(yaw, pitch, 0.0)
    }

    /// The head's own egg.
    pub fn egg(&self) -> Solid {
        egg(&self.place, self.r)
    }

    /// A point given in shares of the head's radii.
    pub fn at(&self, p: V3) -> V3 {
        self.place
            .point([p[0] * self.r[0], p[1] * self.r[1], p[2] * self.r[2]])
    }
}

/// A part in one plain colour.
pub fn plain(solids: Vec<Solid>, melt: f32, c: V3, place: Place) -> Part {
    Part {
        solids,
        melt,
        paint: Paint::Plain(c),
        place,
        thick: 1.0,
        hem: 1.0,
    }
}

/// Both eyes.
pub fn eyes(parts: &mut Vec<Part>, build: &PetBuild, hold: &Bearing, head: &Head, eyes: Eyes) {
    for side in [-1.0, 1.0] {
        let on = head.on(side * eyes.round, eyes.up);
        let on = on.moved([0.0, 0.0, -0.03]);
        let r = if build.eyes == PetEyes::Glow {
            eyes.r.map(|v| v * 0.92)
        } else {
            eyes.r
        };
        parts.push(Part {
            solids: vec![egg(&on, [r[0], r[1], 0.075])],
            melt: 0.0,
            paint: Paint::Eye(Eye {
                r,
                // Turned a little towards each other, as eyes that look at something are.
                gaze: [hold.gaze[0] - side * 0.12, hold.gaze[1]],
                open: hold.open,
                glad: hold.glad,
                style: build.eyes,
            }),
            place: on,
            thick: 1.0,
            hem: 1.0,
        });
    }
}

/// A small nose. `on` is where the nose is, `r` its size.
pub fn nose(parts: &mut Vec<Part>, build: &PetBuild, on: Place, r: f32) {
    let ink = mix3(deep(build.main, 0.2), [0.3, 0.08, 0.14], 0.6);
    parts.push(plain(vec![egg(&on, [r * 1.25, r * 0.85, r])], 0.0, ink, on));
}

/// A simple smile, for faces without a nose.
pub fn smile(parts: &mut Vec<Part>, build: &PetBuild, head: &Head, up: f32, wide: f32) {
    let at = |k: f32| {
        let on = head.on(k * wide, up + 0.13 * k * k * wide.signum());
        on.at
    };
    let w = 0.03;
    let k = [-1.0, -0.5, 0.0, 0.5, 1.0];
    parts.push(plain(
        k.windows(2)
            .map(|p| rod(at(p[0]), at(p[1]), w, w))
            .collect(),
        w,
        deep(build.main, 0.3),
        head.place,
    ));
}

/// Something that sways a little after the head: `-1.0..=1.0`.
fn flick(hold: &Bearing, salt: f32) -> f32 {
    // Mostly still, with a quick twitch now and then.
    let w = (hold.t * 0.9 + salt).sin();
    let burst = (w - 0.93).max(0.0) / 0.07;
    burst * (hold.t * 22.0).sin()
}

/// What stands on the head. Shapes that belong to the head itself go into `skin`, to be melted
/// into it; the rest are parts of their own.
pub fn ears(
    parts: &mut Vec<Part>,
    lamps: &mut Vec<(V3, f32, V3)>,
    skin: &mut Vec<Solid>,
    build: &PetBuild,
    hold: &Bearing,
    head: &Head,
) {
    // Up when it greets, laid back while it sleeps or leaps.
    let perk = 1.0 - 0.35 * hold.nap - 0.35 * hold.air + 0.08 * hold.greet;
    let hatted = build.hat != lumap_core::pet::PetHat::None;
    match build.ears {
        PetEars::None => {}
        PetEars::Antenna if hatted => {}
        PetEars::Antenna => antenna(parts, lamps, build, hold, head),
        PetEars::Gills => gills(parts, build, hold, head),
        _ => {
            for side in [-1.0_f32, 1.0] {
                ear(parts, skin, build, hold, head, side, perk);
            }
        }
    }
}

fn ear(
    parts: &mut Vec<Part>,
    skin: &mut Vec<Solid>,
    build: &PetBuild,
    hold: &Bearing,
    head: &Head,
    side: f32,
    perk: f32,
) {
    let t = flick(hold, side * 1.3 + 2.0) * 0.12;
    let p = |x: f32, y: f32, z: f32| head.at([side * x, y, z]);
    let inside = mix3(build.second, [1.0, 0.5, 0.58], 0.42);
    match build.ears {
        PetEars::Pointed => {
            let tip = p(0.78 + t + 0.25 * (1.0 - perk), 0.78 + 0.86 * perk, -0.12);
            skin.push(rod(p(0.5, 0.6, -0.02), tip, 0.27, 0.05));

            let tip = add(tip, scale(head.place.up, -0.12));
            parts.push(plain(
                vec![rod(
                    p(0.52, 0.72, 0.24),
                    add(tip, scale(head.place.ahead, 0.08)),
                    0.15,
                    0.02,
                )],
                0.0,
                inside,
                head.place,
            ));
        }
        PetEars::Oval => {
            let lean = 0.2 + t + 0.6 * (1.0 - perk);
            let at = head
                .place
                .moved([side * head.r[0] * 0.55, head.r[1] * 0.7, -0.02])
                .turned(side * 0.25, 0.0, -side * lean);
            let mid = at.moved([0.0, 0.3, 0.0]);
            skin.push(egg(&mid, [0.22, 0.42, 0.13]));
            let front = mid.moved([0.0, -0.02, 0.08]);
            parts.push(plain(
                vec![egg(&front, [0.12, 0.27, 0.09])],
                0.0,
                inside,
                at,
            ));
        }
        PetEars::Round => {
            let at = head
                .place
                .moved([side * head.r[0] * 0.72, head.r[1] * 0.78 * perk, 0.0]);
            skin.push(egg(&at, [0.29, 0.29, 0.16]));
            let front = at.moved([0.0, 0.0, 0.1]);
            parts.push(plain(vec![egg(&front, [0.17, 0.17, 0.1])], 0.0, inside, at));
        }
        PetEars::Long => {
            let lean = 0.16 + t + 0.5 * (1.0 - perk) + 0.05 * (hold.t * 1.1 + side).sin();
            let back = -0.12 - 0.5 * (1.0 - perk) - 0.1 * hold.walk;
            let at = head
                .place
                .moved([side * head.r[0] * 0.36, head.r[1] * 0.72, -0.05])
                .turned(0.0, 0.0, -side * lean);
            let mid = at.moved([0.0, 0.52, back * 0.5]);
            skin.push(egg(&mid, [0.2, 0.62, 0.13]));
            let front = mid.moved([0.0, 0.0, 0.08]);
            parts.push(plain(
                vec![egg(&front, [0.105, 0.44, 0.09])],
                0.0,
                inside,
                at,
            ));
        }
        PetEars::Floppy => {
            let swing = 0.1 * (hold.t * 2.1 + side).sin() * hold.walk + t;
            let at = head
                .place
                .moved([side * head.r[0] * 0.9, head.r[1] * 0.52, -0.02])
                .turned(side * 0.5, 0.0, side * (0.22 + swing + 0.5 * hold.air));
            let mid = at.moved([0.0, -0.4, 0.04]);
            let ear = egg(&mid, [0.23, 0.52, 0.12]);
            let c = deep(build.main, 0.72);
            parts.push(plain(vec![ear, ball(at.at, 0.15)], 0.2, c, at));
        }
        PetEars::Tufts => {
            let tip = p(1.02 + t, 1.32, 0.12);
            skin.push(rod(p(0.6, 0.72, 0.12), tip, 0.24, 0.02));
        }
        PetEars::Horns => {
            let a = p(0.42, 0.78, 0.05);
            let b = p(0.64, 1.2, -0.05);
            let c = p(0.56, 1.62, -0.3);
            let ivory = mix3(build.second, [1.0, 0.93, 0.75], 0.5);
            parts.push(Part {
                solids: vec![rod(a, b, 0.13, 0.09), rod(b, c, 0.09, 0.015)],
                melt: 0.06,
                paint: Paint::Bands(ivory, deep(ivory, 0.75), 0.1),
                place: head.place,
                thick: 1.0,
                hem: 1.0,
            });
        }
        PetEars::None | PetEars::Gills | PetEars::Antenna => {}
    }
}

fn antenna(
    parts: &mut Vec<Part>,
    lamps: &mut Vec<(V3, f32, V3)>,
    build: &PetBuild,
    hold: &Bearing,
    head: &Head,
) {
    let sway = 0.07 * (hold.t * 2.7).sin() + 0.06 * hold.walk * (hold.t * 9.0).sin();
    let root = head.at([0.0, 0.92, 0.0]);
    let tip = add(root, head.place.turn([sway, 0.52, 0.0]));
    let rod_c = mix3(build.main, [0.9; 3], 0.4);
    parts.push(plain(
        vec![rod(root, tip, 0.05, 0.035), ball(root, 0.1)],
        0.04,
        rod_c,
        head.place,
    ));
    // It beats like a slow pulse, and flashes while the pet does its trick.
    let beat = mix(1.4, 9.0, hold.trick);
    let on = 0.65 + 0.35 * (hold.t * beat).sin();
    parts.push(Part {
        solids: vec![ball(tip, 0.13)],
        melt: 0.0,
        paint: Paint::Lamp(scale(build.glow, 0.5 + 0.5 * on)),
        place: head.place,
        thick: 1.0,
        hem: 1.0,
    });
    lamps.push((tip, 0.6, scale(build.glow, 0.55 * on)));
}

/// Three feathery stalks a side that wave one after another.
fn gills(parts: &mut Vec<Part>, build: &PetBuild, hold: &Bearing, head: &Head) {
    let wide = 1.0 + 0.35 * hold.trick + 0.12 * hold.greet;
    for side in [-1.0_f32, 1.0] {
        for (i, up) in [0.95_f32, 0.42, -0.1].into_iter().enumerate() {
            let phase = hold.t * mix(1.6, 5.0, hold.trick) * hold.beat - i as f32 * 0.8;
            let wave = 0.16 * phase.sin() * wide;
            let root = head.place.point([
                side * head.r[0] * 0.86,
                head.r[1] * (0.42 + 0.42 * (up - 0.42)),
                -0.12,
            ]);
            let long = 0.62 * wide * (1.0 - 0.12 * i as f32);
            let turn = up + wave;
            let bend = |k: f32| {
                let a = turn + 0.35 * k * k + wave * k;
                let out = [side * a.cos() * long * k, a.sin() * long * k, -0.18 * k];
                add(root, head.place.turn(out))
            };
            let stalk = [0.0, 0.35, 0.7, 1.0].map(bend);
            let mut solids: Vec<Solid> = stalk
                .windows(2)
                .enumerate()
                .map(|(j, p)| rod(p[0], p[1], 0.1 - 0.02 * j as f32, 0.08 - 0.02 * j as f32))
                .collect();
            // The feathery fringe.
            for k in [0.34, 0.56, 0.78, 0.98] {
                let from = bend(k);
                let a = turn + wave * k;
                for s in [-1.0_f32, 1.0] {
                    let b = a + s * 0.95;
                    let out = head
                        .place
                        .turn([side * b.cos() * 0.15, b.sin() * 0.15, 0.0]);
                    solids.push(rod(from, add(from, out), 0.06, 0.045));
                }
            }
            parts.push(plain(
                solids,
                0.07,
                mix3(build.second, build.main, 0.25),
                head.place,
            ));
        }
    }
}

/// The shape of a kind's face: how large its eyes are and where they sit.
pub fn eyes_of(kind: PetKind) -> Eyes {
    let (round, up, r) = match kind {
        PetKind::Mote => (0.45, 0.0, [0.215, 0.28]),
        PetKind::Cat => (0.48, 0.04, [0.215, 0.245]),
        PetKind::Dog => (0.42, 0.12, [0.18, 0.23]),
        PetKind::Bunny => (0.5, 0.06, [0.2, 0.26]),
        PetKind::Dragon => (0.52, 0.22, [0.2, 0.25]),
        PetKind::Owl => (0.44, 0.05, [0.27, 0.28]),
        PetKind::Axolotl => (0.62, 0.1, [0.14, 0.17]),
        PetKind::Slime => (0.36, 0.02, [0.17, 0.24]),
        PetKind::Ghost => (0.4, 0.05, [0.17, 0.25]),
        PetKind::Octopus => (0.42, -0.1, [0.2, 0.25]),
        PetKind::Robot => (0.42, 0.0, [0.17, 0.19]),
    };
    Eyes { round, up, r }
}
