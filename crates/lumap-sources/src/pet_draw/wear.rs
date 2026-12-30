//! What a pet wears: hats, things round the neck and glasses. Bright colours that go with any
//! coat: its own glow colour, gold and white.

use super::face::{plain, Eyes, Head};
use super::light::{deep, Paint, Part};
use super::motion::Bearing;
use super::shapes::{add, ball, egg, mix3, rod, scale, sheet, Place, Solid, V3};
use lumap_core::pet::{PetBuild, PetHat, PetNeck};

const GOLD: V3 = [1.0, 0.78, 0.25];
const WHITE: V3 = [1.0, 0.97, 0.92];

/// The colour of its clothes: its glow colour, or one a third of the way round the wheel when
/// that would not show on its coat.
fn cloth(build: &PetBuild) -> V3 {
    let ([r, g, b], coat) = (build.glow, build.main);
    let off = (r - coat[0]).abs() + (g - coat[1]).abs() + (b - coat[2]).abs();
    if off < 0.75 {
        [g, b, r]
    } else {
        build.glow
    }
}

fn part(solids: Vec<Solid>, melt: f32, paint: Paint, place: Place) -> Part {
    Part {
        solids,
        melt,
        paint,
        place,
        thick: 1.0,
        hem: 1.0,
    }
}

/// The hat, on top of the head and a little to one side.
pub fn hat(parts: &mut Vec<Part>, build: &PetBuild, head: &Head) {
    let top = head
        .place
        .moved([0.0, head.r[1] * 0.86, 0.02])
        .turned(0.0, 0.0, -0.13);
    let p = |x: f32, y: f32, z: f32| top.point([x, y, z]);
    let dye = cloth(build);
    match build.hat {
        PetHat::None => {}
        PetHat::Party => {
            parts.push(part(
                vec![rod(p(0.0, 0.05, 0.0), p(0.0, 0.72, 0.0), 0.3, 0.03)],
                0.0,
                Paint::Bands(dye, WHITE, 0.16),
                top,
            ));
            parts.push(plain(vec![ball(p(0.0, 0.76, 0.0), 0.11)], 0.0, WHITE, top));
        }
        PetHat::Top => {
            let felt = mix3(deep(dye, 0.62), [0.35, 0.3, 0.45], 0.3);
            let drum = |y: f32, half: V3| Solid::Block {
                place: top.moved([0.0, y, 0.0]),
                half,
                round: 0.05,
                drum: true,
            };
            parts.push(plain(vec![drum(0.07, [0.5, 0.06, 0.5])], 0.0, felt, top));
            parts.push(plain(vec![drum(0.36, [0.31, 0.3, 0.31])], 0.0, felt, top));
            parts.push(plain(
                vec![drum(0.17, [0.335, 0.08, 0.335])],
                0.0,
                GOLD,
                top,
            ));
        }
        PetHat::Beanie => {
            let mid = top.moved([0.0, 0.05, 0.0]);
            let wide = head.r[0] * 0.8;
            parts.push(part(
                vec![egg(&mid, [wide, 0.42, head.r[2] * 0.82])],
                0.0,
                Paint::Bands(dye, mix3(dye, WHITE, 0.55), 0.13),
                top,
            ));
            parts.push(plain(
                vec![egg(&mid, [wide * 1.06, 0.13, head.r[2] * 0.9])],
                0.0,
                WHITE,
                top,
            ));
            parts.push(plain(vec![ball(p(0.0, 0.52, 0.0), 0.14)], 0.0, WHITE, top));
        }
        PetHat::Crown => {
            let mut points = vec![Solid::Block {
                place: top.moved([0.0, 0.12, 0.0]),
                half: [0.36, 0.12, 0.36],
                round: 0.03,
                drum: true,
            }];
            let mut gems = Vec::new();
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU + 0.3;
                let (s, c) = a.sin_cos();
                points.push(rod(
                    p(0.31 * s, 0.16, 0.31 * c),
                    p(0.37 * s, 0.44, 0.37 * c),
                    0.1,
                    0.025,
                ));
                gems.push(ball(p(0.37 * s, 0.47, 0.37 * c), 0.05));
            }
            parts.push(plain(points, 0.05, GOLD, top));
            parts.push(plain(gems, 0.0, mix3(dye, WHITE, 0.4), top));
        }
        PetHat::Wizard => {
            let felt = mix3(dye, deep(dye, 0.6), 0.5);
            let brim = top.moved([0.0, 0.03, 0.0]);
            parts.push(plain(vec![egg(&brim, [0.62, 0.075, 0.6])], 0.0, felt, top));
            parts.push(plain(
                vec![
                    rod(p(0.0, 0.08, 0.0), p(0.03, 0.55, -0.02), 0.33, 0.16),
                    rod(p(0.03, 0.55, -0.02), p(0.24, 0.98, -0.1), 0.15, 0.02),
                ],
                0.08,
                felt,
                top,
            ));
            parts.push(plain(
                vec![egg(&top.moved([0.0, 0.14, 0.0]), [0.345, 0.07, 0.345])],
                0.0,
                GOLD,
                top,
            ));
        }
    }
}

/// What goes round a neck at `neck`, `r` wide, across its own up.
pub fn neck(parts: &mut Vec<Part>, build: &PetBuild, hold: &Bearing, neck: Place, r: f32) {
    let dye = cloth(build);
    match build.neck {
        PetNeck::None => {}
        PetNeck::Scarf => {
            parts.push(part(
                vec![egg(&neck, [r * 1.08, 0.19, r * 1.08])],
                0.0,
                Paint::Bands(dye, mix3(dye, WHITE, 0.5), 0.2),
                neck.turned(0.0, 0.0, 0.7),
            ));
            // The end hangs in front and swings after it.
            let swing = 0.1 * (hold.t * 2.3).sin() + 0.18 * hold.walk * (hold.t * 7.0).sin();
            let knot = neck.point([r * 0.42, -0.02, r * 0.95]);
            let end = add(knot, neck.turn([0.12 + swing, -0.55, 0.12]));
            parts.push(part(
                vec![rod(knot, end, 0.13, 0.15)],
                0.0,
                Paint::Bands(dye, mix3(dye, WHITE, 0.5), 0.2),
                neck,
            ));
        }
        PetNeck::Collar => {
            parts.push(plain(
                vec![egg(&neck, [r * 1.05, 0.09, r * 1.05])],
                0.0,
                dye,
                neck,
            ));
            let tag = neck.moved([0.0, -0.16, r * 1.02]);
            parts.push(plain(vec![egg(&tag, [0.13, 0.13, 0.07])], 0.0, GOLD, neck));
        }
        PetNeck::Bow => {
            let at = neck.moved([0.0, -0.04, r * 1.02]);
            let wing = |s: f32| {
                rod(
                    at.point([s * 0.06, 0.0, 0.0]),
                    at.point([s * 0.27, 0.02, 0.0]),
                    0.06,
                    0.17,
                )
            };
            parts.push(plain(vec![wing(-1.0), wing(1.0)], 0.03, dye, neck));
            let c = mix3(dye, WHITE, 0.45);
            parts.push(plain(
                vec![ball(at.moved([0.0, 0.0, 0.09]).at, 0.09)],
                0.0,
                c,
                neck,
            ));
        }
    }
}

/// Glasses: two rims and a bridge, so that nothing dims the eyes.
pub fn glasses(parts: &mut Vec<Part>, build: &PetBuild, head: &Head, eyes: Eyes) {
    if !build.glasses {
        return;
    }
    let rim = mix3(cloth(build), WHITE, 0.35);
    let mut inner = Vec::new();
    for side in [-1.0_f32, 1.0] {
        let on = head.on(side * eyes.round, eyes.up).moved([0.0, 0.0, 0.1]);
        let r = [eyes.r[0] * 1.2, eyes.r[1] * 1.14];
        parts.push(plain(
            vec![Solid::Hoop {
                place: on,
                r,
                wire: 0.038,
            }],
            0.0,
            rim,
            on,
        ));
        inner.push(on.point([-side * r[0], 0.02, 0.0]));
    }
    let up = scale(head.place.up, 0.05);
    let mid = add(
        scale(add(inner[0], inner[1]), 0.5),
        add(up, scale(head.place.ahead, 0.04)),
    );
    parts.push(plain(
        vec![
            rod(inner[0], mid, 0.034, 0.034),
            rod(mid, inner[1], 0.034, 0.034),
        ],
        0.02,
        rim,
        head.place,
    ));
}

/// A leaf-shaped sheet, for wings and fins: `corners` at `place`.
pub fn web(place: &Place, corners: &[[f32; 2]], c: V3) -> Part {
    plain(vec![sheet(place, corners, 0.035)], 0.0, c, *place)
}
