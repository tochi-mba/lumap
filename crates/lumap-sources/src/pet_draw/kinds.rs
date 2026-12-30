//! The kinds that do not go on four feet: owl, slime, ghost, octopus and robot.

use super::face::{self, plain, Head};
use super::four::{self, trick};
use super::light::{deep, Paint, Part};
use super::motion::Bearing;
use super::shapes::{add, ball, egg, mix, mix3, rod, scale, step, Place, Solid, V3};
use super::{wear, Figure};
use lumap_core::pet::{PetBuild, PetKind};
use std::f32::consts::{PI, TAU};

/// Puts `build`'s pet together as it holds itself.
pub fn build(build: &PetBuild, hold: &Bearing) -> Figure {
    match build.kind {
        PetKind::Owl => owl(build, hold),
        PetKind::Slime => slime(build, hold),
        PetKind::Ghost => ghost(build, hold),
        PetKind::Octopus => octopus(build, hold),
        PetKind::Robot => robot(build, hold),
        PetKind::Mote
        | PetKind::Cat
        | PetKind::Dog
        | PetKind::Bunny
        | PetKind::Dragon
        | PetKind::Axolotl => four::build(build, hold),
    }
}

fn empty(pool: [f32; 2]) -> Figure {
    Figure {
        parts: Vec::with_capacity(24),
        lamps: Vec::new(),
        shift: 0.0,
        lift: 0.0,
        pool,
        cut: None,
    }
}

/// The head part and everything on it, for a body that has a face of its own.
fn face_on(
    figure: &mut Figure,
    build: &PetBuild,
    hold: &Bearing,
    head: &Head,
    mut skin: Vec<Solid>,
    melt: f32,
) {
    let eyes = face::eyes_of(build.kind);
    face::ears(
        &mut figure.parts,
        &mut figure.lamps,
        &mut skin,
        build,
        hold,
        head,
    );
    figure.parts.push(Part {
        solids: skin,
        melt,
        paint: Paint::Coat {
            belly: -9.0,
            marks: true,
        },
        place: head.place,
        thick: 1.0,
        hem: 1.0,
    });
    face::eyes(&mut figure.parts, build, hold, head, eyes);
    wear::glasses(&mut figure.parts, build, head, eyes);
    wear::hat(&mut figure.parts, build, head);
}

const BEAK: V3 = [1.0, 0.68, 0.2];

fn owl(build: &PetBuild, hold: &Bearing) -> Figure {
    let mut figure = empty([0.95, 0.55]);
    let (ahead, up, flat) = hold.hop(1.0);
    (figure.shift, figure.lift) = (ahead, up * 0.35);
    let long = build.body as f32;
    let squash = flat * 0.1 + 0.1 * hold.crouch + 0.06 * hold.sit;
    let tall = mix(0.8, 1.02, long) * (1.0 - squash - 0.14 * hold.nap);
    let wide = mix(0.8, 0.64, long) * (1.0 + squash * 0.7 + 0.1 * hold.nap + 0.012 * hold.breath);
    let yaw = hold.yaw * 0.75;
    let body = Place::new([0.0, tall * 0.94 + 0.08, 0.0], yaw, -0.08 * hold.walk, 0.0);
    let front = Paint::Coat {
        belly: -9.0,
        marks: true,
    };
    figure.parts.push(Part {
        solids: vec![egg(&body, [wide, tall, wide * 0.9])],
        melt: 0.0,
        paint: front,
        place: body,
        thick: 1.0,
        hem: 1.0,
    });
    // The breast: a pale bib with rows of small feathers.
    let bib = body.moved([0.0, -0.1, wide * 0.2]);
    figure.parts.push(plain(
        vec![egg(&bib, [wide * 0.74, tall * 0.78, wide * 0.75])],
        0.0,
        build.second,
        body,
    ));
    figure.parts.push(plain(
        owl_feathers(&bib, wide, tall),
        0.0,
        mix3(build.main, build.second, 0.25),
        body,
    ));
    owl_limbs(&mut figure, build, hold, &body, wide, tall);
    // The head: turns right round in its trick, and stops to look at you backwards.
    let u = hold.trick_at;
    let round = if hold.trick > 0.0 && u < 1.0 {
        (0.5 * step(0.05, 0.38, u) + 0.5 * step(0.6, 0.94, u)) * TAU * hold.facing.signum()
    } else {
        0.0
    };
    let at = [0.0, body.at[1] + tall * mix(0.84, 0.7, hold.nap), 0.0];
    let head = Head {
        place: Place::new(
            add(at, body.turn([0.0, 0.0, 0.06])),
            hold.head + round,
            hold.nod * 0.7 - 0.12 * hold.nap,
            hold.tilt * 1.8,
        ),
        r: [0.76, 0.6, 0.64],
    };
    let mut skin = vec![head.egg()];
    let eyes = face::eyes_of(build.kind);
    face::ears(
        &mut figure.parts,
        &mut figure.lamps,
        &mut skin,
        build,
        hold,
        &head,
    );
    figure.parts.push(Part {
        solids: skin,
        melt: 0.12,
        paint: front,
        place: head.place,
        thick: 1.0,
        hem: 1.0,
    });
    for side in [-1.0_f32, 1.0] {
        let on = head.on(side * eyes.round, eyes.up).moved([0.0, 0.0, -0.1]);
        figure.parts.push(plain(
            vec![egg(&on, [0.37, 0.39, 0.13])],
            0.0,
            build.second,
            on,
        ));
    }
    face::eyes(&mut figure.parts, build, hold, &head, eyes);
    let beak = head.on(0.0, -0.2);
    figure.parts.push(plain(
        vec![rod(
            beak.point([0.0, 0.07, 0.0]),
            beak.point([0.0, -0.17, 0.12]),
            0.11,
            0.03,
        )],
        0.0,
        BEAK,
        beak,
    ));
    wear::glasses(&mut figure.parts, build, &head, eyes);
    wear::hat(&mut figure.parts, build, &head);
    let neck = Place {
        at: add(at, [0.0, -0.42, 0.0]),
        ..body.turned(0.0, -0.3, 0.0)
    };
    wear::neck(&mut figure.parts, build, hold, neck, wide);
    figure
}

fn owl_feathers(bib: &Place, wide: f32, tall: f32) -> Vec<Solid> {
    let mut rows = Vec::new();
    for (row, y) in [0.1_f32, -0.14, -0.38].into_iter().enumerate() {
        let n = 3 - (row % 2) as i32;
        for i in 0..n {
            let x = (i as f32 - (n - 1) as f32 * 0.5) * 0.25;
            let (bx, by) = (x / (wide * 0.74), y / (tall * 0.78));
            let z = wide * 0.75 * (1.0 - bx * bx - by * by).max(0.0).sqrt();
            for s in [-1.0_f32, 1.0] {
                rows.push(rod(
                    bib.point([x, y - 0.05, z + 0.005]),
                    bib.point([x + s * 0.075, y + 0.03, z]),
                    0.024,
                    0.018,
                ));
            }
        }
    }
    rows
}

fn owl_limbs(
    figure: &mut Figure,
    build: &PetBuild,
    hold: &Bearing,
    body: &Place,
    wide: f32,
    tall: f32,
) {
    let lead = if hold.facing < 0.0 { -1.0 } else { 1.0 };
    let flap = hold.air * (0.9 + 0.5 * (hold.t * 15.0).sin())
        + 0.5 * figure.lift.min(0.35) / 0.35 * hold.walk;
    for side in [-1.0_f32, 1.0] {
        let wave = if side * lead > 0.0 {
            hold.greet * (1.75 + 0.3 * (hold.t * 8.0).sin())
        } else {
            0.0
        };
        let open = 0.1 + flap + wave;
        let root = body
            .moved([side * wide * 0.84, tall * 0.4, 0.0])
            .turned(0.0, 0.0, side * open);
        let mid = root.moved([side * 0.04, -tall * 0.42, 0.02]);
        let tip = root.point([side * 0.02, -tall * 0.98, -0.12]);
        figure.parts.push(Part {
            solids: vec![
                egg(&mid, [0.17, tall * 0.5, 0.33]),
                rod(mid.at, tip, 0.17, 0.05),
            ],
            melt: 0.12,
            paint: Paint::Plain(deep(build.main, 0.8)),
            place: root,
            thick: 1.0,
            hem: 1.0,
        });
        // Toes: planted while it is down, tucked while it is up.
        let foot = body.turn([side * 0.27, 0.0, 0.42]);
        let toes = [-0.12_f32, 0.0, 0.12]
            .iter()
            .map(|x| {
                let out = body.turn([*x, 0.0, 0.2]);
                rod(
                    [foot[0], 0.09, foot[2]],
                    add([foot[0], 0.06, foot[2]], out),
                    0.075,
                    0.055,
                )
            })
            .collect();
        figure.parts.push(plain(toes, 0.02, BEAK, *body));
    }
}

fn slime(build: &PetBuild, hold: &Bearing) -> Figure {
    let mut figure = empty([1.35, 0.75]);
    let (ahead, up, flat) = hold.hop(1.7);
    // Its trick: it presses itself flat, then shoots up.
    let u = hold.trick_at;
    let on = hold.trick * f32::from(u < 1.0);
    let press = on * step(0.0, 0.3, u) * step(0.42, 0.34, u);
    let fly = ((u - 0.36) / 0.4).clamp(0.0, 1.0);
    let high = on * 4.0 * fly * (1.0 - fly);
    let land = on * step(0.74, 0.8, u) * step(1.0, 0.82, u);
    let up = up * 0.75 + high * 1.3;
    // In the air it pulls itself into a round drop.
    let round = step(0.0, 0.4, up);
    (figure.shift, figure.lift) = (ahead, up + 0.3 * round);
    figure.cut = Some(-0.6 * round);
    // It is never quite still: it wobbles by itself, and longer after a landing.
    let idle = 0.035 * (hold.t * 2.6 * hold.beat).sin();
    let ring = land * 0.2 * ((u - 0.74) * 60.0).sin();
    let squash = (idle + 0.34 * flat + 0.35 * hold.crouch - 0.25 * hold.air * hold.rising.abs()
        + 0.5 * press
        - 0.28 * high
        + ring
        + 0.28 * hold.nap
        + 0.08 * hold.sit)
        .clamp(-0.4, 0.62);
    let long = build.body as f32;
    let tall = mix(0.82, 1.12, long) * (1.0 - squash);
    let wide = mix(1.12, 0.92, long) / (1.0 - squash).sqrt();
    let lean = 0.12 * (hold.t * 1.9).sin();
    let yaw = hold.yaw * 0.5;

    let head = Head {
        place: Place::new(
            [0.0, tall * 0.42, 0.0],
            hold.head * 0.75,
            hold.nod * 0.5,
            hold.tilt * 0.6,
        ),
        r: [wide * 0.92, tall * 0.8, wide * 0.84],
    };
    let foot = Place::new([0.0, 0.05, 0.0], yaw, 0.0, 0.0);
    let mut skin = vec![
        head.egg(),
        egg(
            &foot,
            [
                wide * mix(1.06, 0.6, round),
                0.2,
                wide * mix(0.9, 0.5, round),
            ],
        ),
    ];
    if build.hat == lumap_core::pet::PetHat::None {
        // The tip of the drop bends after it.
        let top = tall * 1.18;
        let bend = lean - 0.35 * hold.walk * hold.facing;
        skin.push(rod(
            [0.0, top - 0.12, 0.0],
            [bend * 0.7, top + 0.26, 0.0],
            0.2,
            0.05,
        ));
    }
    face_on(&mut figure, build, hold, &head, skin, 0.42);
    face::smile(&mut figure.parts, build, &head, -0.12, 0.2);
    // Bubbles inside, rising slowly.
    for i in 0..4 {
        let k = (hold.t * 0.13 + i as f32 * 0.27).fract();
        let x = (i as f32 * 2.1 + 0.6).sin() * wide * 0.55;
        let at = [x, tall * (0.2 + 0.75 * k), 0.0];
        let bright = 0.22 * (k * PI).sin();
        figure
            .lamps
            .push((at, 0.09 + 0.03 * i as f32, scale(build.second, bright)));
    }
    figure
}

fn ghost(build: &PetBuild, hold: &Bearing) -> Figure {
    let mut figure = empty([0.95, 0.34]);
    // It never touches the ground, and sinks low to sleep.
    let bob = 0.09 * (hold.t * 1.3).sin();
    figure.lift = mix(0.42, 0.12, hold.nap) + bob * (1.0 - 0.6 * hold.nap) + 0.1 * hold.walk;
    // Its trick: it thins until it is hardly there, and comes back.
    let there = 1.0 - 0.88 * trick(hold);
    let long = build.body as f32;
    let tall = mix(1.25, 1.75, long) * (1.0 - 0.18 * hold.nap - 0.1 * hold.crouch);
    let wide = mix(0.86, 0.7, long);
    let trail = -hold.walk * hold.facing * 0.42;
    let yaw = hold.yaw * 0.6;
    let head = Head {
        place: Place::new(
            [0.0, tall, 0.0],
            hold.head * 0.85,
            hold.nod,
            hold.tilt - trail * 0.25,
        ),
        r: [wide, wide * 0.94, wide * 0.88],
    };
    let mut skin = vec![head.egg()];
    // A smooth flared bell sheet ending in shallow ripples along the bottom hem only.
    let hem = 0.24;
    let bell = Solid::Chain(vec![
        ([0.0, tall * 0.95, 0.0], wide * 0.9),
        ([trail * 0.28, tall * 0.68, 0.0], wide * 0.9),
        ([trail * 0.55, tall * 0.44, 0.0], wide * 0.89),
        ([trail * 0.78, hem + 0.34, 0.0], wide * 0.86),
    ]);
    skin.push(bell);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + yaw;
        let (s, c) = a.sin_cos();
        let wave = 0.07 * (hold.t * 2.4 - i as f32 * 1.7).sin();
        // Seated inside the bell's rim so the sides stay smooth and only the hem ripples.
        let r = wide * 0.54;
        skin.push(rod(
            [s * r + trail * 0.76, hem + 0.3, c * r * 0.42],
            [s * r * 1.04 + trail * 0.94, hem - 0.04 + wave, c * r * 0.42],
            0.22,
            0.16,
        ));
    }
    let lead = if hold.facing < 0.0 { -1.0 } else { 1.0 };
    let body = Place::new([0.0, tall * 0.72, 0.0], yaw, 0.0, 0.0);
    for side in [-1.0_f32, 1.0] {
        let wave = if side * lead > 0.0 { hold.greet } else { 0.0 };
        let sway = 0.08 * (hold.t * 1.7 + side).sin();
        let hand = [
            side * (wide + mix(0.3, 0.42, wave) + 0.1 * wave * (hold.t * 8.0).sin()),
            mix(-0.14 + sway, 0.62, wave),
            0.25,
        ];
        skin.push(rod(
            body.point([side * wide * 0.7, 0.02, 0.1]),
            body.point(hand),
            0.2,
            0.13,
        ));
    }
    let eyes = face::eyes_of(build.kind);
    face::ears(
        &mut figure.parts,
        &mut figure.lamps,
        &mut skin,
        build,
        hold,
        &head,
    );
    figure.parts.push(Part {
        solids: skin,
        melt: 0.2,
        paint: Paint::Coat {
            belly: -tall - 9.0,
            marks: true,
        },
        place: head.place,
        thick: 0.94 * there,
        hem: 0.3,
    });
    face::eyes(&mut figure.parts, build, hold, &head, eyes);
    let mouth = head.on(0.0, -0.33);
    figure.parts.push(plain(
        vec![egg(&mouth, [0.085, 0.1 + 0.05 * hold.greet, 0.04])],
        0.0,
        deep(build.second, 0.32),
        mouth,
    ));
    wear::glasses(&mut figure.parts, build, &head, eyes);
    wear::hat(&mut figure.parts, build, &head);
    let neck = Place {
        at: [trail * 0.1, tall * 0.62, 0.0],
        ..body.turned(0.0, -0.3, 0.0)
    };
    wear::neck(&mut figure.parts, build, hold, neck, wide * 1.02);
    figure
}

/// How far an octopus's arms reach, and the ground one round of them covers.
const ARMS: usize = 8;
const REACH: f32 = 0.98;
const ROUND: f32 = 1.0;

fn octopus(build: &PetBuild, hold: &Bearing) -> Figure {
    let mut figure = empty([1.35, 0.55]);
    let long = build.body as f32;
    let (_, n) = hold.steps(ROUND);
    let bob = 0.05 * (n * 2.0 * TAU).sin() * hold.begun(ROUND);
    let up =
        1.22 + 0.03 * hold.breath + bob - 0.42 * hold.nap - 0.16 * hold.sit - 0.2 * hold.crouch
            + 0.1 * trick(hold);
    let r = [
        mix(0.86, 0.7, long),
        mix(0.76, 0.96, long),
        mix(0.82, 0.7, long),
    ];
    let head = Head {
        place: Place::new(
            [0.0, up + r[1] * 0.12, 0.0],
            hold.head * 0.8,
            hold.nod * 0.6,
            hold.tilt * 1.6 - 0.1 * hold.walk * hold.facing,
        ),
        r,
    };
    let base = [0.0, up - r[1] * 0.62, 0.0];
    let lead = if hold.facing < 0.0 { -1.0 } else { 1.0 };
    let turn = hold.yaw * 0.4;
    for i in 0..ARMS {
        let a = (i as f32 + 0.5) / ARMS as f32 * TAU + turn;
        let (s, c) = a.sin_cos();
        // Every other arm goes together; a planted tip stays where it is.
        let when = if i % 2 == 0 { 0.0 } else { 0.5 };
        let (go, lift) = hold.foot(ROUND, when + 0.06 * (i / 2) as f32, 0.6, 0.32);
        let go = go * lead;
        let root = add(base, [s * 0.42, 0.0, c * 0.36]);
        let far = REACH * (1.0 - 0.1 * hold.sit + 0.12 * hold.nap) + 0.08 * (i as f32 * 1.9).sin();
        let mut tip = [s * far + go, 0.09 + lift, c * far * 0.75];
        // The arms in front stay down, so that its face is never hidden.
        let waving = trick(hold) * step(0.5, 0.1, c)
            + if i == if lead > 0.0 { 1 } else { 6 } {
                hold.greet
            } else {
                0.0
            };
        let waving = waving.min(1.0);
        let sway = (hold.t * mix(1.4, 5.0, waving) - i as f32 * 0.8).sin();
        let raised = [
            s * 1.1 + 0.16 * sway * s.signum(),
            up + 0.25 + 0.3 * c.abs() + 0.12 * sway,
            c * 0.7,
        ];
        tip = mix3(tip, raised, waving);
        // In the air the arms trail below it.
        tip = mix3(
            tip,
            [s * 0.5, 0.1 - 0.25 * hold.rising.max(0.0), c * 0.4],
            hold.air * 0.7,
        );
        let knee = add(
            mix3(root, tip, 0.5),
            [s * 0.16, mix(0.13, -0.12, waving) + 0.35 * lift, c * 0.1],
        );
        // The end curls up.
        let out = [s, 0.0, c];
        let curl = add(
            tip,
            add(
                scale(out, 0.16 + 0.03 * sway),
                [0.0, 0.1 + 0.05 * sway, 0.0],
            ),
        );
        let solids = arm([root, knee, tip, curl]);
        figure.parts.push(Part {
            solids,
            melt: 0.07,
            paint: Paint::Coat {
                belly: -up + 0.02,
                marks: false,
            },
            place: Place::new([0.0, up, 0.0], 0.0, 0.0, 0.0),
            thick: 1.0,
            hem: 1.0,
        });
    }
    let skirt = Place::new(add(base, [0.0, 0.05, 0.0]), 0.0, 0.0, 0.0);
    let skin = vec![head.egg(), egg(&skirt, [0.62, 0.3, 0.55])];
    face_on(&mut figure, build, hold, &head, skin, 0.22);
    face::smile(&mut figure.parts, build, &head, -0.48, 0.2);
    figure
}

/// An arm through four points, thinning to its tip.
fn arm(p: [V3; 4]) -> Vec<Solid> {
    let half = |a: V3, b: V3, c: V3| add(scale(add(a, c), 0.25), scale(b, 0.5));
    let (k, t) = (half(p[0], p[1], p[2]), half(p[1], p[2], p[3]));
    vec![
        rod(p[0], k, 0.24, 0.18),
        rod(k, mix3(k, t, 0.5), 0.18, 0.145),
        rod(mix3(k, t, 0.5), t, 0.145, 0.11),
        rod(t, p[3], 0.11, 0.05),
    ]
}

fn robot(build: &PetBuild, hold: &Bearing) -> Figure {
    let mut figure = empty([0.95, 0.55]);
    let long = build.body as f32;
    let stride = 0.95;
    let (_, n) = hold.steps(stride);
    let step_on = hold.begun(stride);
    let dance = trick(hold);
    let sway = (n * TAU).sin() * 0.07 * step_on + 0.16 * dance * (hold.t * 6.5).sin();
    let sit = hold.sit.max(hold.nap);
    let up = 0.92 - 0.33 * sit - 0.12 * hold.crouch
        + 0.03 * (n * 2.0 * TAU).cos() * step_on
        + 0.07 * dance * (hold.t * 13.0).sin().abs();
    let yaw = hold.yaw * 0.8 + 0.3 * dance * (hold.t * 3.25).sin();
    let body = Place::new([0.0, up, 0.0], yaw, 0.0, sway);
    let half = [mix(0.52, 0.42, long), mix(0.35, 0.44, long), 0.36];
    let block = |place: Place, half: V3, round: f32| Solid::Block {
        place,
        half,
        round,
        drum: false,
    };
    figure.parts.push(Part {
        solids: vec![block(body, half, 0.13)],
        melt: 0.0,
        paint: Paint::Coat {
            belly: -9.0,
            marks: true,
        },
        place: body,
        thick: 1.0,
        hem: 1.0,
    });
    // A plate on its chest with a light that beats like a heart.
    let plate = body.moved([0.0, 0.02, half[2] - 0.02]);
    figure.parts.push(plain(
        vec![block(plate, [half[0] * 0.62, half[1] * 0.55, 0.05], 0.04)],
        0.0,
        build.second,
        body,
    ));
    let heart = plate.point([0.0, 0.0, 0.05]);
    let on = 0.6 + 0.4 * (hold.t * 2.0 * hold.beat).sin();
    figure.parts.push(Part {
        solids: vec![ball(heart, 0.085)],
        melt: 0.0,
        paint: Paint::Lamp(scale(build.glow, 0.45 + 0.55 * on)),
        place: body,
        thick: 1.0,
        hem: 1.0,
    });
    figure
        .lamps
        .push((heart, 0.32, scale(build.glow, 0.35 * on)));
    robot_limbs(&mut figure, build, hold, &body, half, stride);
    let nod = hold.nod - 0.3 * hold.nap;
    let at = add(
        body.at,
        body.turn([0.0, half[1] + 0.5 - 0.06 * hold.nap, 0.02]),
    );
    let head = Head {
        place: Place::new(at, hold.head, nod, hold.tilt * 1.5 - sway * 0.8),
        r: [0.68, 0.47, 0.5],
    };
    figure.parts.push(plain(
        vec![rod(
            body.point([0.0, half[1], 0.0]),
            head.at([0.0, -0.8, 0.0]),
            0.16,
            0.16,
        )],
        0.0,
        deep(build.main, 0.6),
        body,
    ));
    robot_face(&mut figure, build, hold, &head);
    let neck = Place {
        at: body.point([0.0, half[1] + 0.02, 0.0]),
        ..body
    };
    wear::neck(&mut figure.parts, build, hold, neck, 0.42);
    figure
}

fn robot_face(figure: &mut Figure, build: &PetBuild, hold: &Bearing, head: &Head) {
    let mut skin = Vec::new();
    face::ears(
        &mut figure.parts,
        &mut figure.lamps,
        &mut skin,
        build,
        hold,
        head,
    );
    skin.push(Solid::Block {
        place: head.place,
        half: head.r,
        round: 0.17,
        drum: false,
    });
    figure.parts.push(Part {
        solids: skin,
        melt: 0.06,
        paint: Paint::Coat {
            belly: -9.0,
            marks: false,
        },
        place: head.place,
        thick: 1.0,
        hem: 1.0,
    });
    // Knobs at the sides, and a screen for a face.
    let knobs = [-1.0_f32, 1.0]
        .iter()
        .map(|s| ball(head.place.point([s * (head.r[0] + 0.02), 0.0, 0.0]), 0.14))
        .collect();
    figure
        .parts
        .push(plain(knobs, 0.0, build.second, head.place));
    let screen = head.place.moved([0.0, 0.0, head.r[2] - 0.02]);
    let dim = mix3(deep(build.glow, 0.2), [0.08, 0.1, 0.18], 0.5);
    figure.parts.push(plain(
        vec![Solid::Block {
            place: screen,
            half: [0.53, 0.33, 0.06],
            round: 0.055,
            drum: false,
        }],
        0.0,
        dim,
        screen,
    ));
    // Its eyes are flat on the screen.
    let flat = Head {
        place: screen.moved([0.0, 0.03, -1.94]),
        r: [2.0, 2.0, 2.0],
    };
    let eyes = face::Eyes {
        round: 0.122,
        up: 0.0,
        r: face::eyes_of(build.kind).r,
    };
    face::eyes(&mut figure.parts, build, hold, &flat, eyes);
    let line = |x: f32, y: f32| screen.point([x, y, 0.06]);
    let smile = [
        (-0.13, -0.17),
        (-0.05, -0.215),
        (0.05, -0.215),
        (0.13, -0.17),
    ];
    figure.parts.push(Part {
        solids: smile
            .windows(2)
            .map(|p| rod(line(p[0].0, p[0].1), line(p[1].0, p[1].1), 0.025, 0.025))
            .collect(),
        melt: 0.02,
        paint: Paint::Lamp(build.glow),
        place: screen,
        thick: 1.0,
        hem: 1.0,
    });
    wear::glasses(&mut figure.parts, build, &flat, eyes);
    wear::hat(&mut figure.parts, build, head);
}

fn robot_limbs(
    figure: &mut Figure,
    build: &PetBuild,
    hold: &Bearing,
    body: &Place,
    half: V3,
    stride: f32,
) {
    let flat = Place::new([0.0; 3], body.ahead[0].atan2(body.ahead[2]), 0.0, 0.0);
    let turn = hold.yaw.sin().abs().max(0.5);
    let lead = if hold.facing < 0.0 { -1.0 } else { 1.0 };
    let joint = deep(build.main, 0.6);
    let sit = hold.sit.max(hold.nap);
    let dance = trick(hold);
    for side in [-1.0_f32, 1.0] {
        let when = if side > 0.0 { 0.0 } else { 0.5 };
        let (go, lift) = hold.foot(stride, when, 0.56, 0.2);
        let lift = lift + hold.air * 0.12 + 0.12 * dance * (side * (hold.t * 6.5).sin()).max(0.0);
        let foot = flat.point([side * 0.25, 0.12 + lift, go / turn + 0.05 + 0.45 * sit]);
        let hip = body.point([side * 0.24, -half[1] * 0.85, 0.0]);
        figure
            .parts
            .push(plain(vec![rod(hip, foot, 0.115, 0.1)], 0.0, joint, *body));
        let sole = Place {
            at: add(foot, scale(flat.ahead, 0.06)),
            ..flat
        };
        figure.parts.push(plain(
            vec![Solid::Block {
                place: sole,
                half: [0.19, 0.12, 0.26],
                round: 0.08,
                drum: false,
            }],
            0.0,
            build.main,
            sole,
        ));
        let wave = if side * lead > 0.0 { hold.greet } else { 0.0 };
        let swing = -go / turn * 0.7;
        let shoulder = body.point([side * (half[0] + 0.05), half[1] * 0.55, 0.0]);
        let down = body.point([side * (half[0] + 0.2), -0.3, 0.1 + swing]);
        let high = body.point([
            side * (half[0] + 0.55 + 0.13 * (hold.t * 8.0).sin()),
            0.85,
            0.15,
        ]);
        let party = body.point([
            side * (half[0] + 0.45),
            0.25 + 0.45 * side * (hold.t * 6.5).sin(),
            0.1,
        ]);
        let hand = mix3(mix3(down, high, wave), party, dance);
        figure.parts.push(plain(
            vec![rod(shoulder, hand, 0.09, 0.085), ball(shoulder, 0.13)],
            0.0,
            joint,
            *body,
        ));
        figure
            .parts
            .push(plain(vec![ball(hand, 0.15)], 0.0, build.main, *body));
    }
}
