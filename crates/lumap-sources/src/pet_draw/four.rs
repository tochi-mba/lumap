//! The kinds that go on four feet: Mote, cat, dog, bunny, dragon and axolotl. One way of
//! standing, sitting, lying, walking and leaping, with each kind's own measures.

use super::face::{self, Head};
use super::light::{Paint, Part};
use super::motion::Bearing;
use super::shapes::{add, ball, egg, mix, mix3, rod, scale, step, sub, Place, Solid, V3};
use super::{wear, Figure};
use lumap_core::pet::{PetBuild, PetEars, PetKind, PetTail};

/// A kind's measures, in body units.
struct Shape {
    /// The body: how wide, high and long, and how high its middle is.
    body: V3,
    high: f32,
    /// How far the legs are ahead and behind, to the side, and how thick.
    legs: [f32; 3],
    /// The head: its size, and how far ahead of and above the body's middle.
    head: V3,
    neck: [f32; 2],
    /// The muzzle: how wide, high and long, and how low on the face.
    muzzle: V3,
    low: f32,
    /// The nose's size (0 none).
    nose: f32,
    /// The ground one round of its feet covers, and how high they are lifted.
    stride: f32,
    lift: f32,
}

fn shape(kind: PetKind) -> Shape {
    let mote = Shape {
        body: [0.47, 0.46, 0.7],
        high: 0.72,
        legs: [0.4, 0.25, 0.15],
        head: [0.74, 0.66, 0.66],
        neck: [0.52, 0.86],
        muzzle: [0.24, 0.15, 0.16],
        low: -0.24,
        nose: 0.07,
        stride: 1.15,
        lift: 0.2,
    };
    match kind {
        PetKind::Cat => Shape {
            body: [0.42, 0.43, 0.74],
            head: [0.74, 0.62, 0.63],
            muzzle: [0.25, 0.14, 0.13],
            nose: 0.06,
            ..mote
        },
        PetKind::Dog => Shape {
            body: [0.48, 0.48, 0.74],
            head: [0.66, 0.63, 0.64],
            muzzle: [0.33, 0.23, 0.36],
            low: -0.2,
            nose: 0.11,
            legs: [0.44, 0.27, 0.17],
            ..mote
        },
        PetKind::Bunny => Shape {
            body: [0.5, 0.52, 0.64],
            high: 0.6,
            head: [0.66, 0.6, 0.6],
            neck: [0.42, 0.84],
            muzzle: [0.23, 0.15, 0.13],
            nose: 0.055,
            legs: [0.34, 0.24, 0.14],
            ..mote
        },
        PetKind::Dragon => Shape {
            body: [0.52, 0.5, 0.74],
            high: 0.76,
            head: [0.6, 0.55, 0.62],
            neck: [0.62, 1.04],
            muzzle: [0.36, 0.24, 0.4],
            low: -0.18,
            nose: 0.0,
            legs: [0.42, 0.29, 0.18],
            ..mote
        },
        PetKind::Axolotl => Shape {
            body: [0.42, 0.33, 0.9],
            high: 0.46,
            head: [0.8, 0.54, 0.6],
            neck: [0.82, 0.32],
            muzzle: [0.0; 3],
            nose: 0.0,
            legs: [0.5, 0.36, 0.11],
            stride: 0.9,
            lift: 0.14,
            ..mote
        },
        _ => mote,
    }
}

/// Which feet go when: a walk in four beats, or both hind feet together for a hopper.
const BEATS: [(f32, f32, f32); 4] = [
    // ahead or behind, side, when
    (1.0, 1.0, 0.25),
    (1.0, -1.0, 0.75),
    (-1.0, 1.0, 0.0),
    (-1.0, -1.0, 0.5),
];

struct Body {
    place: Place,
    r: V3,
}

/// Where the body is and how it leans.
fn body(build: &PetBuild, hold: &Bearing, s: &Shape, hop: (f32, f32, f32)) -> Body {
    let long = build.body as f32;
    let b = [
        s.body[0] * mix(1.18, 0.86, long),
        s.body[1] * mix(1.14, 0.88, long),
        s.body[2] * mix(0.86, 1.2, long),
    ];
    let low = build.kind == PetKind::Axolotl;
    let sit = (hold.sit + hold.greet) * if low { 0.25 } else { 1.0 };
    let bob = if hold.walk > 0.0 && build.kind != PetKind::Bunny {
        let (_, n) = hold.steps(s.stride);
        0.035 * (n * 2.0 * std::f32::consts::TAU).sin() * hold.begun(s.stride)
    } else {
        0.0
    };
    let stretch = match build.kind {
        PetKind::Cat => trick(hold),
        _ => 0.0,
    };
    let squash = 0.16 * hold.crouch + 0.1 * hop.2.max(0.0) + 0.08 * stretch;
    let y = s.high + bob + 0.012 * hold.breath
        - squash
        - 0.02 * sit
        - hold.nap * (s.high - b[1] * 0.86);
    let pitch =
        0.62 * sit + 0.42 * hold.rising * hold.air - 0.32 * stretch + 0.2 * hop.2.min(0.0) * -1.0;
    let puff = 1.0 + 0.02 * hold.breath * (1.0 + hold.nap);
    let ahead = -0.12 * sit;
    let yaw = hold.yaw;
    let flat = Place::new([0.0; 3], yaw, 0.0, 0.0);
    Body {
        place: Place::new(
            add(flat.point([0.0, 0.0, ahead]), [0.0, y, 0.0]),
            yaw,
            pitch,
            0.0,
        ),
        r: [
            b[0] * puff * (1.0 + 0.1 * hold.nap),
            b[1] * puff * (1.0 + 0.12 * sit),
            b[2] * (1.0 + 0.1 * hold.air - 0.1 * sit + 0.06 * stretch),
        ],
    }
}

/// How far into its trick a pet is: up at once, held, and gently down.
pub fn trick(hold: &Bearing) -> f32 {
    hold.trick * step(0.0, 0.18, hold.trick_at) * step(1.0, 0.8, hold.trick_at)
}

fn legs(
    build: &PetBuild,
    hold: &Bearing,
    s: &Shape,
    body: &Body,
    hop: (f32, f32, f32),
) -> Vec<(bool, Vec<Solid>)> {
    let flat = Place::new([0.0; 3], hold.yaw, 0.0, 0.0);
    let turn = hold.yaw.sin().abs().max(0.5);
    let sit = hold.sit + hold.greet;
    let hopper = build.kind == PetKind::Bunny;
    let low = build.kind == PetKind::Axolotl;
    let reach = mix(0.9, 1.18, build.body as f32);
    let thick = s.legs[2];
    let paw = [thick * 1.12, thick * 0.78, thick * 1.45];
    let lead = if hold.facing < 0.0 { -1.0 } else { 1.0 };
    let bow = if build.kind == PetKind::Cat {
        trick(hold)
    } else {
        0.0
    };
    BEATS
        .iter()
        .map(|&(end, side, when)| {
            let front = end > 0.0;
            let (mut ahead, mut up) = if hopper {
                // Hind feet push off and reach forward together.
                let swing = -hop.2.min(0.0) * if front { 0.25 } else { -0.3 };
                (swing, 0.0)
            } else {
                let (a, u) = hold.foot(s.stride, when, 0.62, s.lift);
                (a / turn, u)
            };
            ahead += end * s.legs[0] * reach + 0.05;
            let mut out = side * s.legs[1];
            // Sitting, the hind feet come forward and out and the front ones close together.
            if front {
                ahead += sit * if low { 0.0 } else { -0.02 };
                out *= 1.0 - 0.25 * sit;
                ahead += bow * 0.42;
            } else {
                ahead += sit * if low { 0.0 } else { 0.34 };
                out *= 1.0 + 0.55 * sit;
            }
            // In the air they stretch out, front and back.
            ahead += end * 0.34 * hold.air;
            up += hold.air * (0.16 + 0.22 * hold.rising * end).max(0.0);
            // Asleep they are folded under it.
            ahead = mix(ahead, end * 0.5 + 0.1, hold.nap);
            out = mix(out, side * (s.legs[1] + 0.06), hold.nap);
            let mut foot = add(flat.point([out, 0.0, ahead]), [0.0, up + paw[1], 0.0]);
            let hip = body.place.point([
                side * (s.legs[1] * 0.92),
                -body.r[1] * 0.35,
                end * body.r[2] * 0.52,
            ]);
            let mut hip = mix3(hip, add(foot, [0.0, 0.1, 0.0]), 0.7 * hold.nap);
            if front && side * lead > 0.0 && !low {
                // The paw that waves, out to the side of its face.
                let wave = (hold.t * 8.5).sin();
                let high = add(
                    body.place.at,
                    flat.turn([side * (0.98 + 0.12 * wave), 1.0 + 0.1 * wave.abs(), 0.42]),
                );
                foot = mix3(foot, high, hold.greet);
                hip = mix3(
                    hip,
                    body.place
                        .point([side * body.r[0] * 0.75, 0.2, body.r[2] * 0.7]),
                    hold.greet,
                );
            }
            let sole = Place {
                at: add(foot, scale(flat.ahead, thick * 0.4)),
                ..flat
            };
            let thigh = if front { 1.1 } else { 1.35 + 0.35 * sit };
            let solids = vec![rod(hip, foot, thick * thigh, thick * 0.82), egg(&sole, paw)];
            // The two legs further away lie behind the body.
            (side * lead > 0.0, solids)
        })
        .collect()
}

/// A curve through four points as one bent rod that thins from `ra` to `rb`, `bulge` thicker in
/// the middle.
fn curve(p: [V3; 4], ra: f32, rb: f32, bulge: f32) -> Solid {
    const PIECES: usize = 8;
    let at = |k: usize| {
        let t = k as f32 / PIECES as f32;
        let q = 1.0 - t;
        let w = [q * q * q, 3.0 * q * q * t, 3.0 * q * t * t, t * t * t];
        let sum = p
            .iter()
            .zip(w)
            .fold([0.0; 3], |s, (p, w)| add(s, scale(*p, w)));
        (
            sum,
            mix(ra, rb, t) + bulge * (t * std::f32::consts::PI).sin(),
        )
    };
    Solid::Chain((0..=PIECES).map(at).collect())
}

fn tail(figure: &mut Figure, skin: &mut Vec<Solid>, build: &PetBuild, hold: &Bearing, body: &Body) {
    let quick = if build.kind == PetKind::Dog { 4.2 } else { 1.5 };
    let quick = quick * hold.beat * (1.0 + 0.8 * hold.greet);
    let wag = (hold.t * quick).sin() * (0.16 + 0.1 * hold.greet) * (1.0 - hold.nap);
    let tip = (hold.t * quick - 0.9).sin() * 0.22 * (1.0 - hold.nap);
    let root = [0.0, body.r[1] * 0.25, -body.r[2] * 0.86];
    // Asleep it lies round the body on the ground.
    let at = |across: f32, up: f32, back: f32, nap: V3| {
        let p = add(root, [across, up, -back]);
        let awake = body.place.point(p);
        let level = Place::new([0.0; 3], hold.yaw, 0.0, 0.0);
        let lying = level.point(nap);
        mix3(awake, lying, hold.nap)
    };
    let lead = if hold.facing < 0.0 { 1.0 } else { -1.0 };
    let p0 = body.place.point(root);
    let floor = 0.12;
    let laid = [
        [lead * 0.2, floor, -1.15],
        [lead * 0.75, floor, -0.9],
        [lead * 0.78, floor, -0.15],
    ];
    match build.tail {
        PetTail::None => {}
        PetTail::Light | PetTail::Slim => {
            let light = build.tail == PetTail::Light;
            let p = [
                p0,
                at(wag * 0.4, 0.02, 0.55, laid[0]),
                at(wag, 0.55, 0.72, laid[1]),
                at(wag + tip, 1.0 + 0.06 * hold.breath, 0.42, laid[2]),
            ];
            skin.push(curve(p, 0.12, if light { 0.06 } else { 0.085 }, 0.0));
            if light {
                spark(figure, build, hold, p[3]);
            }
        }
        PetTail::Bushy => {
            let p = [
                p0,
                at(wag * 0.5, 0.12, 0.35, laid[0]),
                at(wag, 0.5, 0.62, laid[1]),
                at(wag + tip, 0.85, 0.66, laid[2]),
            ];
            skin.push(curve(p, 0.12, 0.05, 0.15));
        }
        PetTail::Curl => {
            let p = [
                p0,
                at(wag * 0.3, 0.55, 0.45, laid[0]),
                at(wag * 0.6, 0.85, -0.05, laid[1]),
                at(wag, 0.42, 0.04, laid[2]),
            ];
            skin.push(curve(p, 0.13, 0.09, 0.03));
        }
        PetTail::Puff => {
            let p = body.place.point(add(root, [wag * 0.3, 0.08, -0.1]));
            figure.parts.push(face::plain(
                vec![ball(p, 0.24)],
                0.0,
                mix3(build.second, [1.0, 0.98, 0.95], 0.6),
                body.place,
            ));
        }
        PetTail::Arrow => {
            let p = [
                p0,
                at(wag * 0.4, -0.12, 0.5, laid[0]),
                at(wag, -0.05, 0.95, laid[1]),
                at(wag + tip, 0.42, 1.12, laid[2]),
            ];
            skin.push(curve(p, 0.27, 0.05, 0.0));
            // The arrow head points the way the tail ends.
            let way = super::shapes::unit(sub(p[3], p[2]));
            let side = [-way[1], way[0], 0.0];
            let to = |along: f32, out: f32| {
                let q = add(p[3], add(scale(way, along), scale(side, out)));
                [q[0], q[1]]
            };
            figure.parts.push(face::plain(
                vec![Solid::Sheet {
                    at: add(p[3], [0.0, 0.0, 0.05]),
                    n: super::shapes::unit([way[0] * -0.3, 0.45, 0.85]),
                    corners: vec![to(0.3, 0.0), to(-0.08, 0.2), to(0.0, 0.0), to(-0.08, -0.2)],
                    round: 0.03,
                }],
                0.0,
                build.second,
                body.place,
            ));
        }
        PetTail::Fin => fin(figure, build, hold, body, p0),
    }
}

/// The light on a tail's tip. During Mote's trick it lets go, and circles its head.
fn spark(figure: &mut Figure, build: &PetBuild, hold: &Bearing, tip: V3) {
    let away = if build.kind == PetKind::Mote {
        trick(hold)
    } else {
        0.0
    };
    let a = hold.trick_at * 3.0 * std::f32::consts::TAU;
    let round = [
        a.sin() * 1.15 + 0.3 * hold.facing,
        2.0 + 0.3 * (a * 0.5).sin(),
        a.cos() * 1.1,
    ];
    let at = mix3(tip, round, away);
    let on = 0.85 + 0.15 * (hold.t * 2.3).sin();
    figure.parts.push(Part {
        solids: vec![ball(at, 0.135)],
        melt: 0.0,
        paint: Paint::Lamp(build.glow),
        place: Place::new(at, 0.0, 0.0, 0.0),
        thick: 1.0,
        hem: 1.0,
    });
    figure.lamps.push((at, 0.85, scale(build.glow, 0.5 * on)));
}

/// An axolotl's tail: thick at the root, with a clear fin above and below that ripples.
fn fin(figure: &mut Figure, build: &PetBuild, hold: &Bearing, body: &Body, root: V3) {
    let level = Place::new([0.0; 3], hold.yaw, 0.0, 0.0);
    let quick = mix(1.7, 3.2, hold.walk) * hold.beat * (1.0 - 0.6 * hold.nap);
    let at = |k: f32| {
        let sway = 0.26 * k * (hold.t * quick - k * 2.2).sin();
        add(root, level.turn([sway, -0.05 * k + 0.1 * k * k, -1.15 * k]))
    };
    let spine = |r: [f32; 3], up: f32| {
        let bend = (0..=8)
            .map(|i| {
                let k = i as f32 / 8.0;
                let wide = mix(r[0], r[2], k) + r[1] * (k * std::f32::consts::PI).sin();
                let p = at(k);
                (
                    [p[0], p[1] + up * (k * std::f32::consts::PI).sin(), p[2]],
                    wide,
                )
            })
            .collect();
        vec![Solid::Chain(bend)]
    };
    figure.parts.push(Part {
        solids: spine([0.27, 0.0, 0.05], 0.0),
        melt: 0.0,
        paint: Paint::Coat {
            belly: -0.6,
            marks: true,
        },
        place: body.place,
        thick: 1.0,
        hem: 1.0,
    });
    let mut sail = spine([0.2, 0.24, 0.1], 0.06);
    if let Some(Solid::Chain(p)) = sail.first_mut() {
        // Behind the tail itself, so that it shows only above and below it.
        for (at, r) in p {
            at[2] -= *r;
        }
    }
    figure.parts.push(Part {
        solids: sail,
        melt: 0.0,
        paint: Paint::Plain(mix3(build.second, build.main, 0.3)),
        place: body.place,
        thick: 0.75,
        hem: 1.0,
    });
}

/// A dragon's wings: half folded while it stands, beating when it leaps or waves. The nearer
/// one lies back along the body and the further one opens to the side, so that both are seen.
fn wings(figure: &mut Figure, build: &PetBuild, hold: &Bearing, body: &Body) {
    let open = (0.35 + 0.65 * hold.air + 0.35 * hold.greet + 0.35 * trick(hold)).min(1.0)
        * (1.0 - 0.7 * hold.nap);
    let beat =
        0.07 * (hold.t * 1.6).sin() + (0.5 * hold.air + 0.25 * hold.greet) * (hold.t * 13.0).sin();
    let level = Place::new([0.0; 3], hold.yaw, 0.0, 0.0);
    for side in [-1.0_f32, 1.0] {
        let far = (side * hold.yaw.sin() * 1.3).clamp(-1.0, 1.0);
        let back = mix(0.95, 0.1, 0.5 + 0.5 * far);
        let out = super::shapes::unit(level.turn([side * 0.8, 0.0, -back]));
        let root = body
            .place
            .point([side * body.r[0] * 0.5, body.r[1] * 0.72, 0.1]);
        let lift = 0.5 + 0.35 * open + beat;
        let (s, c) = lift.sin_cos();
        // `long` out along the leading edge, `down` back from it.
        let sheet = Place {
            at: root,
            across: out,
            up: [0.0, 1.0, 0.0],
            ahead: [-out[2], 0.0, out[0]],
        };
        let p = |long: f32, down: f32| [long * c + down * s * 0.55, long * s - down * c];
        let long = mix(1.0, 1.35, open);
        let corners = [
            p(0.0, 0.05),
            p(long * 0.5, -0.16),
            p(long, 0.02),
            p(long * 0.88, 0.3),
            p(long * 0.72, 0.26),
            p(long * 0.58, 0.52),
            p(long * 0.42, 0.4),
            p(long * 0.2, 0.55),
        ];
        let skin = mix3(build.second, build.main, 0.1);
        figure.parts.push(wear::web(&sheet, &corners, skin));
        let bone = |a: [f32; 2], b: [f32; 2], r: f32| {
            let lift = |p: [f32; 2]| add(sheet.point([p[0], p[1], 0.0]), [0.0, 0.0, 0.03]);
            rod(lift(a), lift(b), r, r * 0.5)
        };
        figure.parts.push(Part {
            solids: vec![
                bone(corners[0], corners[1], 0.1),
                bone(corners[1], corners[2], 0.075),
                bone(corners[1], corners[3], 0.045),
                bone(corners[1], corners[5], 0.045),
            ],
            melt: 0.04,
            paint: Paint::Plain(build.main),
            place: sheet,
            thick: 1.0,
            hem: 1.0,
        });
    }
}

/// A light in its throat that glows with each breath, and a puff of sparks as its trick.
fn throat(figure: &mut Figure, build: &PetBuild, hold: &Bearing, head: &Head, chest: V3) {
    let puff = trick(hold);
    let on = 0.4 + 0.25 * (hold.t * 1.5).sin() + 0.5 * puff;
    figure
        .lamps
        .push((chest, 0.5 + 0.12 * puff, scale(build.glow, on)));
    if puff > 0.01 {
        for i in 0..7 {
            let k = (hold.t * 0.9 + i as f32 * 0.143).fract();
            let wobble = (i as f32 * 2.4).sin() * 0.3 * k;
            let at = add(
                head.at([0.0, -0.3, 1.5]),
                head.place
                    .turn([wobble, 0.35 * k * k + wobble * 0.5, 0.95 * k]),
            );
            let size = 0.13 * (1.0 - k) * puff;
            if size > 0.01 {
                figure
                    .lamps
                    .push((at, size * 3.0, scale(build.glow, 0.8 * (1.0 - k))));
                figure.parts.push(Part {
                    solids: vec![ball(at, size)],
                    melt: 0.0,
                    paint: Paint::Lamp(build.glow),
                    place: head.place,
                    thick: 1.0 - k,
                    hem: 1.0,
                });
            }
        }
    }
}

/// Builds one of the four-footed kinds.
pub fn build(build: &PetBuild, held: &Bearing) -> Figure {
    let s = shape(build.kind);
    let mut hold = *held;
    if build.kind == PetKind::Dog {
        // It chases its own tail: twice round, then a little dizzy.
        let u = step(0.08, 0.86, hold.trick_at);
        let spin = u * 2.0 * std::f32::consts::TAU * hold.facing.signum();
        if hold.trick > 0.0 && hold.trick_at < 1.0 {
            hold.yaw += spin;
            hold.head += spin + 0.7 * hold.facing.signum() * trick(&hold);
        }
    }
    let hop = if build.kind == PetKind::Bunny {
        let (ahead, up, flat) = hold.hop(1.35);
        // Its trick is a jump for joy, with a twist.
        let u = ((hold.trick_at * 3.0).fract() * 1.5).min(1.0);
        let joy = 4.0 * u * (1.0 - u) * hold.trick * f32::from(hold.trick_at < 1.0);
        hold.yaw += 0.7 * joy * (hold.trick_at * 9.0).sin();
        (ahead, up * 0.42 + joy * 0.75, flat - 0.6 * joy)
    } else {
        (0.0, 0.0, 0.0)
    };
    let hold = &hold;
    let body = body(build, hold, &s, hop);
    let mut figure = Figure {
        parts: Vec::with_capacity(32),
        lamps: Vec::new(),
        shift: hop.0,
        lift: hop.1,
        pool: [1.15, 0.55],
        cut: None,
    };
    let coat = Paint::Coat {
        belly: -body.r[1] * 0.55,
        marks: true,
    };
    let mut skin = vec![egg(&body.place, body.r)];
    let head = head(build, hold, &s, &body);
    // A neck, so that the head never floats.
    let chest = body.place.point([0.0, body.r[1] * 0.3, body.r[2] * 0.62]);
    skin.push(rod(chest, mix3(chest, head.place.at, 0.7), 0.36, 0.3));
    tail(&mut figure, &mut skin, build, hold, &body);
    let mut far = Vec::new();
    for (away, leg) in legs(build, hold, &s, &body, hop) {
        if away {
            far.push(leg);
        } else {
            skin.extend(leg);
        }
    }
    for solids in far {
        figure.parts.push(Part {
            solids,
            melt: 0.08,
            paint: Paint::Coat {
                belly: -9.0,
                marks: false,
            },
            place: body.place,
            thick: 1.0,
            hem: 1.0,
        });
    }
    figure.parts.push(Part {
        solids: skin,
        melt: 0.14,
        paint: coat,
        place: body.place,
        thick: 1.0,
        hem: 1.0,
    });
    if build.kind == PetKind::Dragon {
        wings(&mut figure, build, hold, &body);
        let front = body.place.point([0.0, body.r[1] * 0.45, body.r[2] * 0.95]);
        throat(&mut figure, build, hold, &head, front);
        crest(&mut figure, build, &body);
    }
    features(&mut figure, build, hold, &s, &head);
    let collar = Place {
        at: mix3(chest, head.place.at, 0.36),
        ..body.place.turned(0.0, -0.45, 0.0)
    };
    wear::neck(&mut figure.parts, build, hold, collar, 0.44);
    figure
}

/// Small plates down a dragon's back.
fn crest(figure: &mut Figure, build: &PetBuild, body: &Body) {
    let solids = [0.42_f32, 0.05, -0.32, -0.66]
        .iter()
        .map(|k| {
            let y = body.r[1] * (1.0 - k * k).sqrt();
            let z = k * body.r[2];
            rod(
                body.place.point([0.0, y - 0.05, z]),
                body.place.point([0.0, y + 0.2, z - 0.12]),
                0.12,
                0.02,
            )
        })
        .collect();
    figure
        .parts
        .push(face::plain(solids, 0.0, build.second, body.place));
}

fn head(build: &PetBuild, hold: &Bearing, s: &Shape, body: &Body) -> Head {
    let sit = hold.sit + hold.greet;
    let low = build.kind == PetKind::Axolotl;
    let level = Place::new(body.place.at, hold.yaw, 0.0, 0.0);
    let bow = if build.kind == PetKind::Cat {
        trick(hold)
    } else {
        0.0
    };
    let ahead = s.neck[0] * mix(0.9, 1.12, build.body as f32) - if low { 0.0 } else { 0.24 * sit }
        + 0.1 * bow;
    let up = s.neck[1]
        + if low {
            0.04
        } else if build.kind == PetKind::Dragon {
            -0.12 * sit
        } else {
            0.12 * sit
        }
        - 0.1 * hold.crouch
        - 0.5 * bow
        + 0.18 * hold.air * hold.rising;
    let awake = level.point([0.0, up, ahead]);
    // Asleep the chin is on the ground, beside its paws.
    let lying = level.point([0.0, s.head[1] * 0.92 - body.place.at[1], ahead + 0.14]);
    let at = mix3(awake, lying, hold.nap);
    let nod = hold.nod - 0.1 * hold.nap + 0.16 * hold.greet - 0.04 + 0.25 * bow;
    Head {
        place: Place::new(at, hold.head, nod, hold.tilt * 1.4 + 0.14 * hold.nap),
        r: s.head,
    }
}

fn features(figure: &mut Figure, build: &PetBuild, hold: &Bearing, s: &Shape, head: &Head) {
    let mut skin = vec![head.egg()];
    let parts = &mut figure.parts;
    let mut muzzle_at = [0.0, 0.0];
    let mut mouth = [0.0, 0.0];
    if s.muzzle[2] > 0.0 {
        let on = head.place.moved([0.0, s.low, head.r[2] * 0.84]);
        skin.push(egg(&on, s.muzzle));
        muzzle_at = [s.low, s.muzzle[1] * 1.45];
        mouth = [
            s.low - s.muzzle[1] * 0.12 - s.nose * 0.5,
            0.13 + 0.4 * s.nose,
        ];
        let front = on.moved([0.0, s.muzzle[1] * 0.42, s.muzzle[2] * 0.92]);
        if s.nose > 0.0 {
            face::nose(parts, build, front, s.nose);
        } else {
            // A dragon has two nostrils and a long smile.
            let ink = super::light::deep(build.main, 0.3);
            let dots = [-1.0_f32, 1.0]
                .iter()
                .map(|x| ball(front.point([x * 0.13, 0.03, -0.02]), 0.04))
                .collect();
            parts.push(face::plain(dots, 0.0, ink, front));
        }
    } else {
        face::smile(parts, build, head, -0.3, 0.55);
    }
    if matches!(build.ears, PetEars::Pointed | PetEars::Round) && build.kind != PetKind::Dog {
        // Fuller cheeks.
        for x in [-1.0_f32, 1.0] {
            skin.push(ball(head.at([x * 0.62, -0.32, 0.3]), 0.24));
        }
    }
    face::ears(parts, &mut figure.lamps, &mut skin, build, hold, head);
    let eyes = face::eyes_of(build.kind);
    parts.push(Part {
        solids: skin,
        melt: 0.12,
        paint: Paint::Face {
            muzzle: muzzle_at,
            cheeks: [eyes.round.sin() * head.r[0] + 0.12, -0.2],
            mouth,
        },
        place: head.place,
        thick: 1.0,
        hem: 1.0,
    });
    face::eyes(parts, build, hold, head, eyes);
    wear::glasses(parts, build, head, eyes);
    wear::hat(parts, build, head);
}
