//! The new pets on a wall: seen by their pixels.

use super::*;
use lumap_core::pet::{PetAct, PetEars, PetHat, PetNeck, PetPose, CHAPTER};

const WIDE: (u32, u32) = (640, 360);

fn pet(kind: PetKind, pose: PetPose) -> PetConfig {
    PetConfig {
        pose,
        scale: 0.5,
        path: vec![[0.1, 0.8], [0.9, 0.8]],
        position: 0.5,
        ..PetConfig::of_kind(kind)
    }
}

fn shot(cfg: &PetConfig, t: f64, size: (u32, u32)) -> Frame {
    let aspect = f64::from(size.0) / f64::from(size.1);
    draw(cfg, &cfg.build().unwrap(), &cfg.moment(t, aspect), t, size)
}

/// How much light one pixel throws on the wall, `0..=255`.
fn light(p: &[u8]) -> u32 {
    let top = u32::from(p[0].max(p[1]).max(p[2]));
    top * u32::from(p[3]) / 255
}

/// Left, top, right and bottom of everything brighter than `over`.
fn extent(f: &Frame, over: u32) -> [u32; 4] {
    let mut e = [u32::MAX, u32::MAX, 0, 0];
    for (i, p) in f.rgba.chunks_exact(4).enumerate() {
        if light(p) > over {
            let (x, y) = (i as u32 % f.width, i as u32 / f.width);
            e = [e[0].min(x), e[1].min(y), e[2].max(x), e[3].max(y)];
        }
    }
    e
}

/// The pet's outline as a small grid of covered and clear cells.
fn outline(f: &Frame) -> Vec<bool> {
    const CELL: u32 = 8;
    let mut grid = Vec::new();
    for y in (0..f.height).step_by(CELL as usize) {
        for x in (0..f.width).step_by(CELL as usize) {
            let p = f.pixel(i64::from(x + CELL / 2), i64::from(y + CELL / 2));
            grid.push(p[3] > 220);
        }
    }
    grid
}

#[test]
fn every_kind_has_an_outline_of_its_own() {
    let shapes: Vec<Vec<bool>> = PetKind::ALL
        .iter()
        .map(|k| outline(&shot(&pet(*k, PetPose::Idle), 4.0, WIDE)))
        .collect();
    for (i, a) in shapes.iter().enumerate() {
        let size = a.iter().filter(|c| **c).count();
        assert!(size > 60, "{:?} is there: {size}", PetKind::ALL[i]);
        for (j, b) in shapes.iter().enumerate().skip(i + 1) {
            let differs = a.iter().zip(b).filter(|(x, y)| x != y).count();
            assert!(
                differs * 12 > size,
                "{:?} and {:?} look the same: {differs} of {size}",
                PetKind::ALL[i],
                PetKind::ALL[j]
            );
        }
    }
}

#[test]
fn all_round_a_pet_is_truly_black() {
    for kind in PetKind::ALL.iter().copied() {
        for pose in PetPose::ALL {
            let mut cfg = pet(kind, pose);
            cfg.scale = 0.3;
            let f = shot(&cfg, 21.3, WIDE);
            assert!(f.is_consistent());
            // Nothing is lit further from its feet than its size and its glow can reach.
            let far = cfg.moment(21.3, 16.0 / 9.0).at[0] * f64::from(f.width);
            for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                let x = f64::from(i as u32 % f.width);
                if (x - far).abs() > 0.45 * f64::from(f.height) {
                    assert_eq!(p[3], 0, "{kind:?} {pose:?} lights pixel {i}");
                }
            }
            let corner = f.pixel(0, 0);
            assert_eq!(corner[3], 0, "{kind:?} {pose:?}");
        }
    }
}

#[test]
fn a_pet_keeps_its_shape_on_a_wall_a_door_and_a_panel() {
    for kind in PetKind::ALL.iter().copied() {
        let shape = |size: (u32, u32)| {
            let mut cfg = pet(kind, PetPose::Sit);
            cfg.scale = 0.3;
            let [l, t, r, b] = extent(&shot(&cfg, 6.0, size), 110);
            f64::from(r - l) / f64::from(b - t)
        };
        let wall = shape((960, 540));
        for size in [(486, 1080), (1920, 480), (540, 540)] {
            let there = shape(size);
            assert!(
                (there / wall - 1.0).abs() < 0.08,
                "{kind:?} at {size:?}: {there} against {wall}"
            );
        }
    }
}

#[test]
fn the_same_moment_is_the_same_picture() {
    for kind in PetKind::ALL.iter().copied() {
        let cfg = pet(kind, PetPose::Roam);
        for t in [0.0, 33.3, CHAPTER + 17.0] {
            let one = shot(&cfg, t, (320, 180));
            assert_eq!(one, shot(&cfg, t, (320, 180)));
        }
        assert_ne!(
            shot(&cfg, 2.0, (320, 180)),
            shot(&cfg, 9.0, (320, 180)),
            "{kind:?} lives"
        );
    }
}

#[test]
fn a_part_that_does_not_fit_changes_nothing() {
    let plain = pet(PetKind::Octopus, PetPose::Idle);
    let mut odd = plain.clone();
    let look = odd.look.as_mut().unwrap();
    look.ears = Some(PetEars::Gills);
    look.neck = PetNeck::Scarf;
    assert_eq!(shot(&plain, 5.0, WIDE), shot(&odd, 5.0, WIDE));
    odd.look.as_mut().unwrap().hat = PetHat::Crown;
    assert_ne!(shot(&plain, 5.0, WIDE), shot(&odd, 5.0, WIDE));
}

#[test]
fn eyes_have_a_dark_middle_and_a_glint_so_they_read_from_far() {
    for kind in [PetKind::Mote, PetKind::Dog, PetKind::Owl, PetKind::Slime] {
        let mut cfg = pet(kind, PetPose::Idle);
        cfg.scale = 0.5;
        // Any open-eyed moment will do: it blinks now and then.
        let seen = (0..4).any(|i| {
            let f = shot(&cfg, 3.0 + f64::from(i) * 0.7, (720, 720));
            let solid = || f.rgba.chunks_exact(4).filter(|p| p[3] > 250);
            let dark = solid().filter(|p| light(p) < 60).count();
            let white = solid().filter(|p| p[0].min(p[1]).min(p[2]) > 215).count();
            dark > 250 && white > 100
        });
        assert!(seen, "{kind:?} has no eyes to speak of");
    }
}

#[test]
fn it_greets_with_a_paw_that_moves() {
    for kind in PetKind::ALL.iter().copied() {
        let cfg = pet(kind, PetPose::Greet);
        let a = shot(&cfg, 5.0, WIDE);
        let b = shot(&cfg, 5.2, WIDE);
        let moved = a
            .rgba
            .chunks_exact(4)
            .zip(b.rgba.chunks_exact(4))
            .filter(|(p, q)| light(p).abs_diff(light(q)) > 60)
            .count();
        assert!(moved > 60, "{kind:?} only moved {moved} pixels");
    }
}

#[test]
fn a_planted_foot_stays_where_it_is() {
    // The foot's place on the wall is the walk so far plus where the foot is ahead of the body.
    let moment = |walked: f64| PetMoment {
        progress: 0.5,
        at: [0.5, 0.8],
        slope: 0.0,
        facing: 1.0,
        act: PetAct::Walk,
        since: 5.0,
        left: 5.0,
        before: PetAct::Stand,
        walked,
        stretch: 5.0,
        height: 0.0,
    };
    let unit = 0.1;
    let mut planted = 0;
    let mut last: Option<(f32, f32)> = None;
    for i in 0..400 {
        let m = moment(1.0 + f64::from(i) * 0.002);
        let hold = Bearing::of(PetKind::Cat, &m, lumap_core::pet::PetMood::Calm, 1.0, unit);
        let (ahead, up) = hold.foot(1.15, 0.25, 0.62, 0.2);
        let place = hold.walked + ahead;
        if let Some((was, was_up)) = last {
            if up == 0.0 && was_up == 0.0 {
                assert!((place - was).abs() < 1e-3, "it slid from {was} to {place}");
                planted += 1;
            }
        }
        last = Some((place, up));
    }
    assert!(planted > 150, "planted {planted} times");
}

#[test]
fn a_small_portrait_shows_the_whole_pet() {
    for kind in PetKind::ALL.iter().copied() {
        let f = portrait(&PetConfig::of_kind(kind), 4.0, 64, 64);
        assert_eq!((f.width, f.height), (64, 64));
        let [l, t, r, b] = extent(&f, 120);
        assert!(r - l > 20 && b - t > 20, "{kind:?} fills its picture");
        assert!(t > 0, "{kind:?} is not cut off at the top");
    }
    let tiny = portrait(&PetConfig::default(), f64::NAN, 1, 1);
    assert_eq!(
        (tiny.width, tiny.height),
        (16, 16),
        "never too small to draw"
    );
}

#[test]
fn hats_and_axolotl_gills_stay_inside_portraits() {
    for hat in [PetHat::Party, PetHat::Wizard, PetHat::Top, PetHat::Crown] {
        for kind in [
            PetKind::Mote,
            PetKind::Ghost,
            PetKind::Axolotl,
            PetKind::Cat,
        ] {
            let mut cfg = PetConfig::of_kind(kind);
            if let Some(look) = &mut cfg.look {
                look.hat = hat;
            }
            let f = portrait(&cfg, 4.0, 96, 96);
            let [l, t, r, _] = extent(&f, 120);
            assert!(t > 0, "{kind:?} with {hat:?} clipped at top");
            assert!(
                l > 0 && r + 1 < f.width,
                "{kind:?} with {hat:?} clipped sideways"
            );
        }
    }
    let ax = portrait(&PetConfig::of_kind(PetKind::Axolotl), 4.0, 96, 96);
    let [l, t, r, b] = extent(&ax, 120);
    assert!(
        l > 0 && r + 1 < ax.width && t > 0 && b + 1 < ax.height,
        "axolotl gills clipped: {l},{t},{r},{b}"
    );
}

#[test]
fn star_pattern_shows_clearly_on_dog_bunny_and_axolotl() {
    use lumap_core::pet::PetPattern;
    for kind in [PetKind::Dog, PetKind::Bunny, PetKind::Axolotl] {
        let mut plain_cfg = pet(kind, PetPose::Idle);
        plain_cfg.look.as_mut().unwrap().pattern = Some(PetPattern::Plain);
        let mut star_cfg = plain_cfg.clone();
        star_cfg.look.as_mut().unwrap().pattern = Some(PetPattern::Stars);
        let a = shot(&plain_cfg, 4.0, (320, 180));
        let b = shot(&star_cfg, 4.0, (320, 180));
        let changed = a
            .rgba
            .chunks_exact(4)
            .zip(b.rgba.chunks_exact(4))
            .filter(|(p, q)| {
                u32::from(p[0].abs_diff(q[0]))
                    + u32::from(p[1].abs_diff(q[1]))
                    + u32::from(p[2].abs_diff(q[2]))
                    > 60
            })
            .count();
        assert!(changed > 30, "{kind:?} stars barely visible: {changed} px");
    }
}
