#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::nature::fixture::fields;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_lanterns_read_the_room() {
    reads_the_room(Lanterns::new, 20);
}

#[test]
fn they_hang_from_the_shelf_and_the_shelf_keeps_their_light_off_the_wall_above() {
    let f = room(0);
    let mut lanterns = Lanterns::new(&f, 2);
    // A long shelf (x 10 to 80, row 30): two lanterns, tied just under it.
    let hooks: Vec<[f32; 2]> = lanterns.hooks().collect();
    assert_eq!(hooks.len(), 2);
    for hook in &hooks {
        assert!((hook[1] - 32.0).abs() < 0.5, "{hook:?}");
        assert!((10.0..80.0).contains(&hook[0]));
    }
    let mut out = Rgba::default();
    lanterns.render(&mut out, &f, &Drive::default());
    let bob = lanterns.positions().next().unwrap();
    assert!(bob[1] > 32.0, "it hangs below its hook");
    let (x, y) = (bob[0] as u32, bob[1] as u32);
    // As far above the lantern as below it: the shelf is in the way above.
    let gap = y - 18;
    let above = out.get(x, 18)[3];
    let below = out.get(x, y + gap)[3];
    assert!(below > 0, "its light falls on the wall below");
    assert!(
        u32::from(above) * 3 < u32::from(below),
        "{above} above, {below} below"
    );
    // A bare wall has nothing to hang them from.
    let blank = bare();
    let mut none = Lanterns::new(&blank, 2);
    none.render(&mut out, &blank, &Drive::default());
    assert_eq!(lit(&out), 0);
}

#[test]
fn a_trigger_sets_them_swinging_and_with_no_shelf_they_hang_from_the_top_edge() {
    let f = room(1);
    let spread = |trigger: f32| {
        let mut lanterns = Lanterns::new(&f, 2);
        let mut out = Rgba::default();
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        // Four seconds: before the first gust comes by itself.
        for i in 0..40 {
            let drive = Drive {
                dt: 0.1,
                trigger: if i == 1 { trigger } else { 0.0 },
                ..Drive::default()
            };
            lanterns.render(&mut out, &f, &drive);
            let x = lanterns.positions().next().unwrap()[0];
            lo = lo.min(x);
            hi = hi.max(x);
        }
        hi - lo
    };
    let calm = spread(0.0);
    let pushed = spread(1.0);
    assert!(calm > 0.0, "they sway on their own");
    assert!(pushed > calm * 3.0, "{pushed} against {calm}");
    // An edge across the top of the wall and no shelf named: the lanterns hang from it.
    let mut edges = Gray::new(160, 90);
    for x in 0..160 {
        edges.set(x, 12, 255);
    }
    let plain = fields((160, 90), Some(&edges), None, None, &[]);
    let lanterns = Lanterns::new(&plain, 2);
    let hooks: Vec<[f32; 2]> = lanterns.hooks().collect();
    assert_eq!(hooks.len(), 3, "{hooks:?}");
    assert!(hooks.iter().all(|h| (h[1] - 14.0).abs() < 0.5), "{hooks:?}");
}

#[test]
fn a_gust_comes_by_itself() {
    let f = room(0);
    let mut lanterns = Lanterns::new(&f, 2);
    let mut out = Rgba::default();
    let mut widest = [0.0f32; 2];
    for i in 0..100 {
        let drive = Drive {
            dt: 0.1,
            ..Drive::default()
        };
        lanterns.render(&mut out, &f, &drive);
        let hook = lanterns.hooks().next().unwrap();
        let off = (lanterns.positions().next().unwrap()[0] - hook[0]).abs();
        let half = usize::from(i >= 50);
        widest[half] = widest[half].max(off);
    }
    assert!(widest[1] > 2.0 * widest[0], "{widest:?}");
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
fn every_controller_draws_the_lanterns_near_it() {
    // Two lanterns under the shelf (x 10 to 80, row 30). Where they hang after four seconds,
    // the same swings with and without controllers.
    let f = room(0);
    let after = |at: &[[f32; 2]]| -> Vec<f32> {
        let mut lanterns = Lanterns::new(&f, 2);
        let mut out = Rgba::default();
        for _ in 0..40 {
            let drive = Drive {
                lamps: lamps(at, None),
                dt: 0.1,
                ..Drive::default()
            };
            lanterns.render(&mut out, &f, &drive);
        }
        lanterns.positions().map(|p| p[0]).collect()
    };
    let calm = after(&[]);
    // One to the left of the left lantern, one to the right of the right one.
    let two = after(&[[8.0, 45.0], [82.0, 45.0]]);
    let (left, right) = if calm[0] < calm[1] { (0, 1) } else { (1, 0) };
    assert!(two[left] < calm[left] - 1.0, "{two:?} from {calm:?}");
    assert!(two[right] > calm[right] + 1.0, "{two:?} from {calm:?}");
}

#[test]
fn lanterns_never_bleed_inside_solid_unreached_tv_rectangle() {
    use crate::room_features::FeatureKind;
    use crate::room_fx::nature::fixture::feature;

    let tv = Gray::from_fn(160, 90, |x, y| {
        if (60..110).contains(&x) && (35..75).contains(&y) {
            255
        } else {
            0
        }
    });
    // Long shelf above and to the left of the TV so lantern light shines right toward it.
    let shelf = feature(FeatureKind::Ledge, 0.08, 0.22, 0.40, 0.24);
    let f = fields((160, 90), None, None, Some(&tv), &[shelf]);
    let mut lanterns = Lanterns::new(&f, 2);
    let mut out = Rgba::default();
    lanterns.render(
        &mut out,
        &f,
        &Drive {
            intensity: 1.0,
            ..Drive::default()
        },
    );
    assert!(lit(&out) > 100, "lantern glows outside the TV");
    for y in 35..75 {
        for x in 60..110 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
