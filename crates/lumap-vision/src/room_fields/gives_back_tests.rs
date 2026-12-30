//! The six photos of a drawn room with coloured walls, worked back to what the walls give back.

#![allow(clippy::unwrap_used)]

use super::{ColourPhotos, GivesBack};
use crate::correspondence::{pixel_at, Correspondence, ProjectorMap};
use crate::studio::{truth, CameraModel, Room};
use crate::{Gray, Rgba};

const PROJ: (u32, u32) = (160, 90);
const CAM: (u32, u32) = (320, 180);

/// How much of red, green and blue light a paint sends back.
const CREAM: [f64; 3] = [0.80, 0.72, 0.55];
const GREEN: [f64; 3] = [0.10, 0.35, 0.12];
const RED: [f64; 3] = [0.60, 0.08, 0.06];
const WHITE: [f64; 3] = [0.85, 0.85, 0.85];
const SOOT: [f64; 3] = [0.004, 0.004, 0.004];

/// How much of each kind of light is in each of the projector's colours (light by colour), and
/// how much each of the camera's colours takes of it (colour by light): neither is pure.
const PROJECTOR: [[f64; 3]; 3] = [[0.92, 0.10, 0.01], [0.07, 0.84, 0.12], [0.01, 0.06, 0.87]];
const CAMERA: [[f64; 3]; 3] = [[0.86, 0.12, 0.02], [0.10, 0.82, 0.08], [0.03, 0.14, 0.83]];
/// How bright a perfect white is under the projector's white, of the most the camera takes.
const LEVEL: f64 = 0.42;
/// The room's own light, a warm lamp, on the same scale.
const LAMP: [f64; 3] = [0.045, 0.035, 0.025];
/// Half grey as light: what a projector makes of the number 128.
const HALF: f64 = 0.22;

/// The room: a cream wall with a green and a red part, a white door, a sooty patch, and two
/// lacquered spots on the cream that mirror the projector's lamp, the second far more.
fn paint(x: f64, y: f64) -> ([f64; 3], f64) {
    let within = |l: f64, t: f64, r: f64, b: f64| x >= l && x < r && y >= t && y < b;
    if within(20.0, 20.0, 24.0, 24.0) {
        (CREAM, 0.9)
    } else if within(20.0, 60.0, 24.0, 64.0) {
        (CREAM, 6.0)
    } else if within(60.0, 0.0, 90.0, 90.0) {
        (GREEN, 0.0)
    } else if within(90.0, 0.0, 115.0, 45.0) {
        (RED, 0.0)
    } else if within(90.0, 45.0, 115.0, 90.0) {
        (SOOT, 0.0)
    } else if within(130.0, 20.0, 150.0, 70.0) {
        (WHITE, 0.0)
    } else {
        (CREAM, 0.0)
    }
}

/// What the camera takes in of `light` (by kind) from a spot that sends back `back` of it.
fn taken(light: [f64; 3], back: [f64; 3]) -> [f64; 3] {
    CAMERA.map(|c| (0..3).map(|k| c[k] * back[k] * light[k]).sum())
}

/// What a matte spot at projector point `(x, y)` really gives back: camera by projector colour.
fn real(x: f64, y: f64) -> [[f64; 3]; 3] {
    let by_colour: [[f64; 3]; 3] = std::array::from_fn(|k| {
        taken(
            std::array::from_fn(|l| PROJECTOR[l][k] * LEVEL),
            paint(x, y).0,
        )
    });
    std::array::from_fn(|c| std::array::from_fn(|k| by_colour[k][c]))
}

fn wall() -> (Room, CameraModel) {
    let cam = CameraModel {
        width: CAM.0,
        height: CAM.1,
        ..CameraModel::default()
    };
    (Room::flat_wall(PROJ.0, PROJ.1, CAM.0, CAM.1), cam)
}

/// The camera's photo with the projector showing `shown` (as light), `exposure` times as bright.
fn shoot(shown: [f64; 3], exposure: f64) -> Rgba {
    let (room, cam) = wall();
    Rgba::from_fn(CAM.0, CAM.1, |x, y| {
        let mut light = LAMP;
        let mut back = CREAM;
        if let Some(p) = truth(&room, &cam, x, y) {
            let (matte, shine) = paint(p.x, p.y);
            back = matte;
            for (l, sum) in light.iter_mut().enumerate() {
                let beam: f64 = (0..3).map(|k| PROJECTOR[l][k] * shown[k] * LEVEL).sum();
                // A shine mirrors the projector's lamp in its own colour, whatever the paint.
                *sum += beam * (1.0 + shine / matte[l]);
            }
        }
        let [r, g, b] = taken(light, back).map(|v| {
            let v = (v * exposure).clamp(0.0, 1.0);
            let stored = if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (stored * 255.0).round() as u8
        });
        [r, g, b, 255]
    })
}

/// The photos of red, green, blue, white, half grey and black, each at its exposure.
fn six(exposures: [f64; 6]) -> [Rgba; 6] {
    let shown = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0; 3],
        [HALF; 3],
        [0.0; 3],
    ];
    std::array::from_fn(|i| shoot(shown[i], exposures[i]))
}

fn photos(p: &[Rgba; 6]) -> ColourPhotos<'_> {
    ColourPhotos {
        red: &p[0],
        green: &p[1],
        blue: &p[2],
        white: &p[3],
        grey: &p[4],
        black: &p[5],
    }
}

/// The map a scan of the room makes, and where the projector's light does not reach.
fn scanned() -> (ProjectorMap, Gray) {
    let (room, cam) = wall();
    let seen = |x: u32, y: u32| truth(&room, &cam, x, y);
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        proj: (0..CAM.0 * CAM.1)
            .map(|i| seen(i % CAM.0, i / CAM.0).map_or([f32::NAN; 2], |p| [p.x as f32, p.y as f32]))
            .collect(),
        confidence: vec![255; (CAM.0 * CAM.1) as usize],
        band: Vec::new(),
    };
    let unlit = Gray::from_fn(CAM.0, CAM.1, |x, y| u8::from(seen(x, y).is_none()));
    (corr.invert(), unlit)
}

/// The middle of each paint, by name.
const MIDDLES: [(&str, u32, u32); 4] = [
    ("cream", 40, 45),
    ("green", 75, 45),
    ("red", 102, 22),
    ("white", 140, 45),
];

/// Every one of the nine numbers of each matte paint is within 5 % of the real one, counted
/// against the largest of the nine.
fn assert_true_to_the_room(got: &GivesBack) {
    for (name, mx, my) in MIDDLES {
        for (x, y) in (my - 8..my + 8).flat_map(|y| (mx - 6..mx + 6).map(move |x| (x, y))) {
            let real = real(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let most = real.iter().flatten().copied().fold(0.0, f64::max);
            let mix = got.get(x, y);
            assert!(mix.is_some(), "{name} at {x} {y} is unknown");
            for (g, r) in mix.unwrap().iter().flatten().zip(real.iter().flatten()) {
                let off = (f64::from(*g) - r).abs() / most;
                assert!(off < 0.05, "{name} at {x} {y}: {g} for {r}");
            }
        }
    }
}

#[test]
fn coloured_walls_give_back_their_own_mix() {
    let (map, _) = scanned();
    let p = six([1.0; 6]);
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    assert_eq!((got.width, got.height), PROJ);
    assert_true_to_the_room(&got);
    assert!((got.adds_up - 1.0).abs() < 0.03, "{}", got.adds_up);
    // The nine numbers are a mix: green light comes back from the white door in the camera's red.
    let white = got.get(140, 45).unwrap();
    assert!(white[0][1] > 0.1 * white[1][1], "{white:?}");
}

#[test]
fn what_is_too_dark_burnt_out_or_shiny_is_unknown() {
    let (map, _) = scanned();
    let p = six([1.0; 6]);
    // The first lacquered spot is not burnt out: only its brightness gives it away.
    let at = |x, y| pixel_at(map.reading(x, y).unwrap(), CAM.0, CAM.1).unwrap();
    let (sx, sy) = at(22, 22);
    assert!(p[3].get(sx, sy)[..3].iter().all(|v| *v < 250));
    let (bx, by) = at(22, 62);
    assert_eq!(p[3].get(bx, by)[0], 255, "the second one is");
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    for (what, x, y) in [
        ("shiny", 22, 22),
        ("burnt out", 22, 62),
        ("soot", 102, 67),
        ("outside the picture", PROJ.0, 0),
    ] {
        assert_eq!(got.get(x, y), None, "{what}");
    }
    assert!(got.get(30, 22).is_some(), "the cream beside the shine");
}

#[test]
fn photos_at_other_exposures_are_scaled_by_the_unlit_wall() {
    let (map, unlit) = scanned();
    let p = six([1.5, 1.3, 1.7, 0.8, 1.2, 1.0]);
    let got = GivesBack::measure(&photos(&p), Some(&unlit), &map).unwrap();
    assert_true_to_the_room(&got);
    // Read as if at one exposure they say something else.
    let blind = GivesBack::measure(&photos(&p), None, &map).unwrap();
    let red = |m: &GivesBack| m.get(40, 45).unwrap()[0][0];
    assert!(red(&blind) > 1.2 * red(&got));
    // Nowhere unlit, nothing tells the exposure, and nothing is guessed.
    let nowhere = Gray::new(CAM.0, CAM.1);
    assert_eq!(GivesBack::measure(&photos(&p), Some(&nowhere), &map), None);
}

#[test]
fn a_spot_somebody_passed_in_front_of_is_unknown() {
    let (map, _) = scanned();
    let mut p = six([1.0; 6]);
    // A sleeve before the green wall, in the red photo alone.
    for y in 80..100 {
        for x in 140..160 {
            p[0].set(x, y, [120, 120, 120, 255]);
        }
    }
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    let hidden = |x: u32, y: u32| {
        let (cx, cy) = pixel_at(map.reading(x, y).unwrap(), CAM.0, CAM.1).unwrap();
        (140..160).contains(&cx) && (80..100).contains(&cy)
    };
    let spots: Vec<_> = (0..PROJ.1)
        .flat_map(|y| (62..88).map(move |x| (x, y)))
        .filter(|(x, y)| hidden(*x, *y))
        .collect();
    assert!(spots.len() > 50, "{}", spots.len());
    assert!(spots.iter().all(|(x, y)| got.get(*x, *y).is_none()));
    assert!(got.get(75, 80).is_some(), "the green below the sleeve");
}

#[test]
fn a_spot_changed_in_half_grey_only_is_unknown() {
    let (map, _) = scanned();
    let mut p = six([1.0; 6]);
    // A sleeve before the green wall, in the half-grey photo alone (below CLIPPED = 250).
    for y in 80..100 {
        for x in 140..160 {
            p[4].set(x, y, [180, 180, 180, 255]);
        }
    }
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    let hidden = |x: u32, y: u32| {
        let (cx, cy) = pixel_at(map.reading(x, y).unwrap(), CAM.0, CAM.1).unwrap();
        (140..160).contains(&cx) && (80..100).contains(&cy)
    };
    let spots: Vec<_> = (0..PROJ.1)
        .flat_map(|y| (62..88).map(move |x| (x, y)))
        .filter(|(x, y)| hidden(*x, *y))
        .collect();
    assert!(spots.len() > 50, "{}", spots.len());
    assert!(spots.iter().all(|(x, y)| got.get(*x, *y).is_none()));
    assert!(got.get(75, 80).is_some(), "the green below the sleeve");
}

#[test]
fn a_filled_pixel_in_the_map_is_unknown() {
    let (mut map, _) = scanned();
    let p = six([1.0; 6]);
    let (fx, fy) = (40u32, 45u32);
    if map.filled.is_empty() {
        map.filled = vec![false; (map.proj_w * map.proj_h) as usize];
    }
    map.filled[fy as usize * map.proj_w as usize + fx as usize] = true;
    assert!(map.get(fx, fy).is_some() && map.reading(fx, fy).is_none());
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    assert_eq!(got.get(fx, fy), None, "filled pixel must be skipped");
    assert!(got.get(fx + 1, fy).is_some(), "neighbour reading kept");
}

#[test]
fn a_projector_that_adds_light_to_its_white_still_tells_its_colours() {
    let (map, _) = scanned();
    let mut p = six([1.0; 6]);
    // A clear segment in the colour wheel: white and greys come out a third brighter.
    p[3] = shoot([1.33; 3], 1.0);
    p[4] = shoot([1.33 * HALF; 3], 1.0);
    let got = GivesBack::measure(&photos(&p), None, &map).unwrap();
    assert_true_to_the_room(&got);
    assert!((got.adds_up - 0.75).abs() < 0.03, "{}", got.adds_up);
}

#[test]
fn photos_that_do_not_belong_together_or_show_nothing_measure_nothing() {
    let (map, _) = scanned();
    let p = six([1.0; 6]);
    let small = Rgba::new(8, 8);
    let odd = ColourPhotos {
        grey: &small,
        ..photos(&p)
    };
    assert_eq!(GivesBack::measure(&odd, None, &map), None);
    // The projector was off: six photos of the room's own light.
    let dark = std::array::from_fn(|_| p[5].clone());
    assert_eq!(GivesBack::measure(&photos(&dark), None, &map), None);
}
