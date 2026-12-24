//! The first Mote is still the first Mote, and a new pet is drawn at the shape of its place.

use super::*;
use lumap_core::pet::PetKind;

/// What the first Mote's picture weighs: the sums of its four channels, and the middle of its
/// light in pixels. Written down from the renderer as it was before the new kinds.
type Weighed = (PetPose, f64, bool, [u64; 4], [f64; 2]);

/// One picture of each pose, half of them on a path of their own with a patrol.
const FIRST_MOTE: &[Weighed] = &[
    (
        PetPose::Idle,
        0.5,
        false,
        [1_420_994, 1_036_819, 501_193, 809_690],
        [386.78, 302.08],
    ),
    (
        PetPose::Walk,
        2.0,
        true,
        [1_413_062, 1_031_229, 498_601, 783_932],
        [501.95, 182.52],
    ),
    (
        PetPose::Sit,
        1.0,
        false,
        [1_260_504, 921_146, 446_485, 787_691],
        [381.47, 304.04],
    ),
    (
        PetPose::Leap,
        0.7,
        true,
        [1_520_356, 1_107_715, 534_507, 789_293],
        [388.26, 117.12],
    ),
    (
        PetPose::Sleep,
        3.0,
        false,
        [858_339, 618_618, 292_242, 587_249],
        [384.13, 322.19],
    ),
    (
        PetPose::Greet,
        1.3,
        true,
        [1_476_500, 1_076_973, 520_162, 814_272],
        [387.94, 159.22],
    ),
];

#[test]
fn an_old_show_draws_the_very_same_mote() {
    for (pose, t, path, sums, middle) in FIRST_MOTE {
        let mut cfg = PetConfig {
            pose: *pose,
            ..Default::default()
        };
        if *path {
            cfg.path = vec![[0.1, 0.3], [0.9, 0.6]];
            cfg.patrol = 0.1;
        }
        let mut src = PetSource::new(cfg);
        // The shape of its surface never changed it, and does not now.
        assert!(!src.set_shown_aspect(Some(0.4)));
        let f = src.frame(*t).unwrap();
        assert_eq!((f.width, f.height), (PET_W, PET_H));
        let mut got = [0_u64; 4];
        let mut at = [0.0_f64; 2];
        for (i, px) in f.rgba.chunks_exact(4).enumerate() {
            for (sum, v) in got.iter_mut().zip(px) {
                *sum += u64::from(*v);
            }
            at[0] += f64::from(i as u32 % f.width) * f64::from(px[3]);
            at[1] += f64::from(i as u32 / f.width) * f64::from(px[3]);
        }
        for (now, then) in got.iter().zip(sums) {
            // Another machine's sine may round one pixel in a thousand the other way.
            let off = now.abs_diff(*then) as f64 / *then as f64;
            assert!(off < 1e-4, "{pose:?}: {got:?} was {sums:?}");
        }
        for (now, then) in at.iter().zip(middle) {
            let now = now / got[3] as f64;
            assert!((now - then).abs() < 0.02, "{pose:?}: {now} was {then}");
        }
    }
}

#[test]
fn a_new_pet_is_drawn_at_the_shape_of_its_place() {
    let mut src = PetSource::new(PetConfig::of_kind(PetKind::Owl));
    let wide = src.frame(1.0).unwrap();
    assert_eq!((wide.width, wide.height), size_for(None));
    // A door, nine wide to twenty high.
    assert!(src.set_shown_aspect(Some(0.45)));
    let door = src.frame(1.0).unwrap();
    let shape = f64::from(door.width) / f64::from(door.height);
    assert!((shape - 0.45).abs() < 0.01, "{shape}");
    // The same place again is no news, and neither is one that has no shape.
    assert!(!src.set_shown_aspect(Some(0.45)));
    assert!(src.set_shown_aspect(None));
    assert_eq!(size_for(Some(f64::NAN)), size_for(None));
    // The longest strip still has a picture, and none is larger than the sharpest.
    for aspect in [1e-9, 0.1, 1.0, 5.0, 1e9] {
        let (w, h) = size_for(Some(aspect));
        assert!(w.min(h) >= 100, "{aspect}: {w}x{h}");
        assert!(f64::from(w.max(h)) <= SHARP.0 && f64::from(w.min(h)) <= SHARP.1);
    }
}

#[test]
fn a_pet_told_to_sit_sits_where_it_is() {
    let cfg = PetConfig {
        pose: PetPose::Walk,
        ..PetConfig::of_kind(PetKind::Cat)
    };
    let mut src = PetSource::new(cfg.clone());
    src.frame(9.0).unwrap();
    let before = src.moment(9.0);
    src.configure(&SourceKind::Pet(PetConfig {
        pose: PetPose::Sit,
        ..cfg.clone()
    }));
    let after = src.moment(9.0);
    assert!((after.progress - before.progress).abs() < 1e-9);
    assert!((after.facing - before.facing).abs() < 1e-9);
    // Long after, it still sits there.
    assert!((src.moment(20.0).progress - before.progress).abs() < 1e-9);
    // Putting it somewhere else puts it there.
    src.configure(&SourceKind::Pet(PetConfig {
        pose: PetPose::Sit,
        position: 0.9,
        ..cfg
    }));
    assert!((src.moment(20.0).progress - 0.9).abs() < 1e-9);
}
