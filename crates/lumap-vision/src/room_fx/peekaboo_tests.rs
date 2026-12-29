#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn peekaboo_reads_the_room() {
    // Two and a half seconds: the first pair of eyes is all the way out.
    reads_the_room(Peekaboo::new, 25);
}

#[test]
fn they_hide_along_the_shelf_out_of_the_shadow_and_over_the_box() {
    let f = room(0);
    let peek = Peekaboo::new(&f, 1);
    let places = peek.places();
    let on_shelf = places
        .iter()
        .filter(|p| (p.at[1] - 30.0).abs() < 0.5 && p.out == [0.0, -1.0])
        .count();
    assert_eq!(on_shelf, 3, "three along a long shelf: {places:?}");
    assert!(
        places
            .iter()
            .any(|p| (p.at[1] - 40.0).abs() < 1.5 && (100.0..130.0).contains(&p.at[0])),
        "over the top of the box: {places:?}"
    );
    assert!(
        places
            .iter()
            .any(|p| (128.0..138.0).contains(&p.at[0]) && p.at[1] > 42.0),
        "out of the shadow beside the box: {places:?}"
    );
    assert!(Peekaboo::new(&bare(), 1).places().is_empty());
}

#[test]
fn a_trigger_brings_them_all_up_and_only_what_is_over_the_edge_shows() {
    let f = room(0);
    let mut peek = Peekaboo::new(&f, 1);
    let mut out = Rgba::default();
    let drive = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    peek.render(&mut out, &f, &drive(0.0));
    peek.render(&mut out, &f, &drive(1.0));
    // The wave has crossed the room after a second.
    for _ in 0..18 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    assert_eq!(peek.peeking(), peek.places().len(), "every hiding place");
    // Above the shelf (row 30, x 10 to 80) eyes show; under it, none.
    let above = (10..80).flat_map(|x| (20..30).map(move |y| (x, y)));
    assert!(above.filter(|(x, y)| out.get(*x, *y)[3] > 0).count() > 10);
    // Only their paws hang over it, and those not far (light a glow leaves there does not
    // count).
    let under = (10..80).flat_map(|x| (35..40).map(move |y| (x, y)));
    assert_eq!(under.filter(|(x, y)| out.get(*x, *y)[3] > 60).count(), 0);
    // After a while they all go back.
    for _ in 0..60 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    assert!(peek.peeking() < peek.places().len());
}

#[test]
fn a_beat_or_someone_coming_near_sends_them_down() {
    let f = room(1);
    let step = |peek: &mut Peekaboo, out: &mut Rgba, audio: f32, people: Option<&Gray>| {
        peek.render(
            out,
            &f,
            &Drive {
                audio,
                people,
                dt: 0.1,
                ..Drive::default()
            },
        );
    };
    let mut peek = Peekaboo::new(&f, 4);
    let mut out = Rgba::default();
    // The first one is out after a second and a half.
    for _ in 0..15 {
        step(&mut peek, &mut out, 0.0, None);
    }
    assert_eq!(peek.peeking(), 1);
    assert!(lit(&out) > 0);
    step(&mut peek, &mut out, 1.0, None);
    for _ in 0..5 {
        step(&mut peek, &mut out, 0.0, None);
    }
    assert_eq!(peek.peeking(), 0, "startled away");
    assert_eq!(lit(&out), 0);
    // Someone standing everywhere: they come up and duck straight back.
    let crowd = Gray::from_fn(160, 90, |_, _| 255);
    let mut shy = Peekaboo::new(&f, 4);
    let mut most = 0;
    for _ in 0..40 {
        step(&mut shy, &mut out, 0.0, Some(&crowd));
        most = most.max(lit(&out));
    }
    let mut bold = Peekaboo::new(&f, 4);
    let mut bold_most = 0;
    for _ in 0..40 {
        step(&mut bold, &mut out, 0.0, None);
        bold_most = bold_most.max(lit(&out));
    }
    assert!(
        most < bold_most,
        "{most} with people near, {bold_most} without"
    );
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn the_eyes_share_their_looks_between_the_controllers() {
    let f = room(0);
    let peek = Peekaboo::new(&f, 1);
    let at = [[10.0, 80.0], [150.0, 10.0]];
    let looks = |pulled| {
        let drive = Drive {
            lamps: lamps(&at, pulled),
            ..Drive::default()
        };
        [0, 1].map(|who| peek.look_at(&drive, who, [80.0, 45.0], 0.0))
    };
    assert_eq!(looks(None), at, "each at another one");
    assert_eq!(looks(Some(1)), [at[1], at[1]], "all at a pulled trigger");
}

#[test]
fn the_whole_crowd_comes_by_itself_and_one_ducks_from_a_controller_held_close() {
    let f = room(0);
    let mut peek = Peekaboo::new(&f, 1);
    let mut out = Rgba::default();
    let all = peek.places().len();
    let at = peek.places()[1].at;
    let here = [at];
    let step = |near: bool| Drive {
        lamps: lamps(if near { &here[..] } else { &[] }, None),
        dt: 0.1,
        ..Drive::default()
    };
    let mut crowds = 0;
    let mut was = false;
    for _ in 0..600 {
        peek.render(&mut out, &f, &step(false));
        let crowd = peek.peeking() == all;
        crowds += u32::from(crowd && !was);
        was = crowd;
    }
    assert!((2..=5).contains(&crowds), "{crowds} in a minute");
    // Everyone up, then a controller held at one of them: it goes, the others stay.
    let mut peek = Peekaboo::new(&f, 1);
    let up = |peek: &mut Peekaboo, near: bool| {
        let mut out = Rgba::default();
        let pulled = Drive {
            trigger: 1.0,
            ..step(near)
        };
        peek.render(&mut out, &f, &pulled);
        for _ in 0..20 {
            peek.render(&mut out, &f, &step(near));
        }
        let (x, y) = (at[0] as u32, at[1] as u32);
        (x - 5..x + 5)
            .flat_map(|x| (y - 6..y).map(move |y| (x, y)))
            .map(|(x, y)| u32::from(out.get(x, y)[3]))
            .sum::<u32>()
    };
    let there = up(&mut peek, false);
    let mut peek = Peekaboo::new(&f, 1);
    let ducked = up(&mut peek, true);
    assert!(ducked * 3 < there, "{ducked} against {there}");
}

#[test]
fn vertical_curtain_with_inverted_normal_flips_left_and_draws_nothing_on_curtain() {
    use crate::room_features::{FeatureKind, RoomFeature};
    use crate::room_fields::{Field, Layers};
    use lumap_core::geom::Vec2;

    let (w, h) = (160, 90);
    let empty = Gray::new(w, h);
    let edges = Gray::from_fn(w, h, |x, _| if x == 110 { 255 } else { 0 });
    let photo = Rgba::from_fn(w, h, |x, _| {
        if x >= 110 {
            [20, 20, 20, 255]
        } else {
            [235, 235, 235, 255]
        }
    });
    let off = Field::from_fn(w, h, |x, _| if x >= 110 { 0.85 } else { 0.0 });
    let mut curtain = RoomFeature::from_outline(
        "curtain",
        FeatureKind::Upright,
        vec![
            Vec2::new(109.0 / f64::from(w), 0.1),
            Vec2::new(111.0 / f64::from(w), 0.1),
            Vec2::new(111.0 / f64::from(w), 0.9),
            Vec2::new(109.0 / f64::from(w), 0.9),
        ],
    );
    curtain.normal = [1.0, 0.0]; // Deliberately inverted into the curtain.
    curtain.score = 0.9;
    curtain.sure = true;
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &edges,
        off_wall: &off,
        steps: &empty,
        unreached: &empty,
        features: &[curtain],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let mut peek = Peekaboo::new(&f, 1);
    assert!(!peek.places().is_empty());
    assert!(
        peek.places().iter().all(|p| p.out[0] < -0.9),
        "creatures must peek left onto the white wall: {:?}",
        peek.places()
    );
    let mut out = Rgba::default();
    let drive = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    peek.render(&mut out, &f, &drive(1.0));
    for _ in 0..16 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    let on_curtain = (114..w)
        .flat_map(|x| (0..h).map(move |y| (x, y)))
        .filter(|&(x, y)| out.get(x, y)[3] > 60)
        .count();
    assert_eq!(on_curtain, 0, "no opaque creature pixels on curtain");
}

#[test]
fn unreached_patch_top_left_only_spawns_creatures_peeking_outward() {
    use crate::room_fields::{Field, Layers};

    let (w, h) = (160, 90);
    let empty = Gray::new(w, h);
    let unreached = Gray::from_fn(w, h, |x, y| if x < 45 && y < 35 { 255 } else { 0 });
    let photo = Rgba::from_fn(w, h, |x, y| {
        if x < 45 && y < 35 {
            [15, 15, 15, 255]
        } else {
            [225, 225, 225, 255]
        }
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let peek = Peekaboo::new(&f, 1);
    assert!(!peek.places().is_empty());
    for p in peek.places() {
        let front = (p.at[0] + p.out[0] * 4.0, p.at[1] + p.out[1] * 4.0);
        let back = (p.at[0] - p.out[0] * 4.0, p.at[1] - p.out[1] * 4.0);
        assert!(
            f.unreached_mask.sample(front.0, front.1) < 0.5,
            "must peek into reached space: {p:?}"
        );
        assert!(
            f.unreached_mask.sample(back.0, back.1) >= 0.5,
            "must hide inside unreached patch: {p:?}"
        );
    }
}

#[test]
fn flat_wall_rail_with_no_occluder_on_textured_scan_spawns_nothing() {
    use crate::room_features::{FeatureKind, RoomFeature};
    use crate::room_fields::{Field, Layers};
    use lumap_core::geom::Vec2;

    let (w, h) = (160, 90);
    let empty = Gray::new(w, h);
    // Textured non-uniform photo (so `has_real_scan_detail` is true), but completely flat wall
    // on both sides of the rail with no relief, unreached cutout, clutter, or dark occluder.
    let photo = Rgba::from_fn(w, h, |x, _| {
        let v = if x < 80 { 190 } else { 225 };
        [v, v, v, 255]
    });
    let mut flat_rail = RoomFeature::from_outline(
        "paint-line",
        FeatureKind::Ledge,
        vec![
            Vec2::new(0.1, 0.45),
            Vec2::new(0.7, 0.45),
            Vec2::new(0.7, 0.47),
            Vec2::new(0.1, 0.47),
        ],
    );
    flat_rail.normal = [0.0, -1.0];
    flat_rail.score = 0.8;
    flat_rail.sure = true;
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &empty,
        features: &[flat_rail],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let peek = Peekaboo::new(&f, 1);
    assert!(
        peek.places().is_empty(),
        "flat wall rail should spawn no floating creature: {:?}",
        peek.places()
    );
}

#[test]
fn tiny_unreached_speck_on_white_wall_spawns_nothing() {
    use crate::room_fields::{Field, Layers};

    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    // 10x4 decode speck sitting alone on a bright white wall.
    let speck = |x: u32, y: u32| (150..160).contains(&x) && (88..92).contains(&y);
    let unreached = Gray::from_fn(w, h, |x, y| if speck(x, y) { 255 } else { 0 });
    let photo = Rgba::from_fn(w, h, |x, y| {
        if speck(x, y) {
            [20, 20, 20, 255]
        } else {
            [230, 230, 230, 255]
        }
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let peek = Peekaboo::new(&f, 1);
    assert!(
        peek.places().is_empty(),
        "10x4 unreached speck must spawn 0 creatures: {:?}",
        peek.places()
    );
}

#[test]
fn internal_hole_inside_tv_unreached_rectangle_spawns_no_internal_creatures() {
    use crate::room_fields::{Field, Layers};

    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    // 100x80 TV unreached rectangle with a 20x16 internal reached hole.
    let in_tv = |x: u32, y: u32| (110..210).contains(&x) && (50..130).contains(&y);
    let in_hole = |x: u32, y: u32| (150..170).contains(&x) && (82..98).contains(&y);
    let unreached = Gray::from_fn(w, h, |x, y| {
        if in_tv(x, y) && !in_hole(x, y) {
            255
        } else {
            0
        }
    });
    let photo = Rgba::from_fn(w, h, |x, y| {
        if in_tv(x, y) && !in_hole(x, y) {
            [18, 18, 18, 255]
        } else {
            [225, 225, 225, 255]
        }
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let peek = Peekaboo::new(&f, 1);
    assert!(
        !peek.places().is_empty(),
        "outer TV rim should still host valid peekers"
    );
    for p in peek.places() {
        let inside_tv = (113.0..207.0).contains(&p.at[0]) && (53.0..127.0).contains(&p.at[1]);
        assert!(
            !inside_tv,
            "internal TV hole must spawn 0 internal creatures: {p:?}"
        );
        let front = (p.at[0] + p.out[0] * 5.0, p.at[1] + p.out[1] * 5.0);
        assert!(
            f.unreached_mask.sample(front.0, front.1) < 0.5,
            "outer TV peekers must face into reached wall space: {p:?}"
        );
    }
}

#[test]
fn slanted_curtain_rim_snaps_cleanly_and_faces_outward() {
    use crate::room_fields::{Field, Layers};

    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    // 30-degree slanted curtain/TV rim: boundary x = 190 + (y - 90) * tan(30 deg).
    let slope = 3.0_f32.sqrt() / 3.0;
    let rim_x = |y: f32| 190.0 + (y - 90.0) * slope;
    let norm = (1.0 + slope * slope).sqrt();
    let expected_out = [-1.0 / norm, slope / norm];
    let on_curtain = |x: u32, y: u32| (x as f32 + 0.5) >= rim_x(y as f32 + 0.5);
    let unreached = Gray::from_fn(w, h, |x, y| if on_curtain(x, y) { 255 } else { 0 });
    let photo = Rgba::from_fn(w, h, |x, y| {
        if on_curtain(x, y) {
            [22, 22, 22, 255]
        } else {
            [230, 230, 230, 255]
        }
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let mut peek = Peekaboo::new(&f, 1);
    assert!(
        !peek.places().is_empty(),
        "slanted curtain rim should spawn peekers"
    );
    for p in peek.places() {
        let signed = (p.at[0] - rim_x(p.at[1])) / norm;
        assert!(
            signed.abs() <= 1.75,
            "anchor should snap cleanly onto slanted rim (signed dist {signed}): {p:?}"
        );
        let dot = p.out[0] * expected_out[0] + p.out[1] * expected_out[1];
        assert!(
            dot > 0.96,
            "normal should face outward perpendicular to slant (dot {dot}): {p:?}"
        );
        let front = (p.at[0] + p.out[0] * 5.0, p.at[1] + p.out[1] * 5.0);
        let back = (p.at[0] - p.out[0] * 5.0, p.at[1] - p.out[1] * 5.0);
        assert!(f.unreached_mask.sample(front.0, front.1) < 0.5, "{p:?}");
        assert!(f.unreached_mask.sample(back.0, back.1) >= 0.5, "{p:?}");
    }
    let mut out = Rgba::default();
    let drive = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    peek.render(&mut out, &f, &drive(1.0));
    for _ in 0..16 {
        peek.render(&mut out, &f, &drive(0.0));
    }
    let inside_curtain = (0..w)
        .flat_map(|x| (0..h).map(move |y| (x, y)))
        .filter(|&(x, y)| ((x as f32 + 0.5) - rim_x(y as f32 + 0.5)) / norm > 3.5)
        .filter(|&(x, y)| out.get(x, y)[3] > 60)
        .count();
    assert_eq!(
        inside_curtain, 0,
        "no opaque creature pixels deep inside slanted curtain"
    );
}
