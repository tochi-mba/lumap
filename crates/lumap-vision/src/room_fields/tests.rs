#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_core::geom::Vec2;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn mask(w: u32, h: u32, marked: impl Fn(u32, u32) -> bool) -> Gray {
    Gray::from_fn(w, h, |x, y| if marked(x, y) { 255 } else { 0 })
}

/// A feature boxed by normalised corners `(l, t)` and `(r, b)`.
fn feature(kind: FeatureKind, l: f64, t: f64, r: f64, b: f64) -> RoomFeature {
    RoomFeature {
        normal: [0.0, -2.0],
        score: 0.8,
        ..RoomFeature::from_outline(
            &format!("{}-1", kind.name()),
            kind,
            vec![
                Vec2::new(l, t),
                Vec2::new(r, t),
                Vec2::new(r, b),
                Vec2::new(l, b),
            ],
        )
    }
}

#[test]
fn the_distance_is_the_straight_line_one_and_points_away_from_the_mark() {
    let one = distance(&mask(5, 1, |x, _| x == 0));
    assert_eq!(one.dt.data, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(one.grad.get(3, 0), [1.0, 0.0]);
    assert_eq!(one.grad.get(0, 0), [0.0, 0.0], "on the mark");
    let dot = distance(&mask(7, 7, |x, y| (x, y) == (3, 3)));
    assert!(near(dot.dt.get(0, 0), 18f32.sqrt()));
    assert!(near(dot.dt.get(6, 3), 3.0));
    assert_eq!(dot.grad.get(6, 3), [1.0, 0.0]);
    assert_eq!(dot.grad.get(3, 0), [0.0, -1.0]);
    let g = dot.grad.get(0, 0);
    assert!(near(g[0], -std::f32::consts::FRAC_1_SQRT_2) && near(g[1], g[0]));
    // A line: the way out is across it, either side.
    let line = distance(&mask(6, 6, |_, y| y == 2));
    assert_eq!(line.dt.get(4, 5), 3.0);
    assert_eq!(line.grad.get(4, 5), [0.0, 1.0]);
    assert_eq!(line.grad.get(1, 0), [0.0, -1.0]);
    // Nothing marked: further than anything in the frame, and no way out.
    let none = distance(&Gray::new(4, 3));
    assert!(none.dt.data.iter().all(|d| *d == 7.0));
    assert!(none.grad.data.iter().all(|g| *g == [0.0, 0.0]));
    assert!(distance(&Gray::new(0, 0)).dt.data.is_empty());
}

#[test]
fn fields_sample_blur_and_slope() {
    let ramp = Field::from_fn(6, 4, |x, _| x as f32 * 0.5);
    assert_eq!(ramp.get(3, 2), 1.5);
    assert_eq!(ramp.at(-5, 9), 0.0, "outside: the nearest edge pixel");
    assert_eq!(ramp.at(99, 0), 2.5);
    assert!(
        near(ramp.sample(1.0, 0.5), 0.25),
        "between two pixel centres"
    );
    assert!(near(ramp.sample(1.5, 1.5), 0.5), "on a centre");
    assert_eq!(ramp.sample(f32::NAN, 1.0), 0.0);
    assert_eq!(ramp.max(), 2.5);
    let slope = ramp.gradient();
    assert!(near(slope.get(3, 1)[0], 0.5) && near(slope.get(3, 1)[1], 0.0));
    assert!(near(slope.get(0, 1)[0], 0.25), "half along the rim");
    // A blur keeps an even field even, and spreads a spike over its square.
    let even = Field::filled(5, 5, 0.4).blurred(2);
    assert!(even.data.iter().all(|v| near(*v, 0.4)));
    let mut spike = Field::new(5, 5);
    spike.data[12] = 9.0;
    let spread = spike.blurred(1);
    assert!(near(spread.get(2, 2), 1.0) && near(spread.get(1, 3), 1.0));
    assert_eq!(spread.get(0, 0), 0.0);
    assert_eq!(spike.blurred(0), spike);
    let arrows = VecField {
        width: 2,
        height: 1,
        data: vec![[0.0, 0.0], [2.0, -2.0]],
    };
    assert_eq!(arrows.sample(1.0, 0.5), [1.0, -1.0]);
    assert_eq!(arrows.at(5, 5), [2.0, -2.0]);
    assert_eq!(VecField::default().at(0, 0), [0.0, 0.0]);
    assert_eq!(Field::default().at(0, 0), 0.0);
}

#[test]
fn anchors_come_from_the_named_features_and_never_from_clutter() {
    let size = (40, 30);
    let features = [
        feature(FeatureKind::Ledge, 0.25, 0.6, 0.5, 0.62),
        feature(FeatureKind::Ledge, 0.75, 0.2, 0.77, 0.8),
        feature(FeatureKind::Lip, 0.1, 0.1, 0.3, 0.15),
        feature(FeatureKind::Corner, 0.5, 0.5, 0.6, 0.6),
        feature(FeatureKind::Clutter, 0.0, 0.0, 1.0, 1.0),
    ];
    let a = RoomAnchors::from_features(&features, size);
    assert_eq!(a.ledges.len(), 2);
    let level = a.ledges[0];
    assert!(level.is_level());
    assert!(near(level.a[0], 10.0) && near(level.b[0], 20.0));
    assert!(near(level.a[1], 18.3) && near(level.b[1], 18.3));
    assert!(near(level.length(), 10.0));
    assert!(near(level.at(0.5)[0], 15.0) && near(level.at(7.0)[0], 20.0));
    assert!(near(level.at(f32::NAN)[0], 10.0));
    assert_eq!(
        level.normal,
        [0.0, -1.0],
        "the scan's normal at unit length"
    );
    assert!(near(level.score, 0.8));
    let upright = a.ledges[1];
    assert!(!upright.is_level());
    assert!(near(upright.a[1], 6.0) && near(upright.b[1], 24.0));
    assert_eq!(a.lips.len(), 1);
    assert!(near(a.lips[0].a[1], 3.0) && near(a.lips[0].a[0], 4.0));
    assert_eq!(a.corners.len(), 1);
    assert!(near(a.corners[0].at[0], 22.0) && near(a.corners[0].at[1], 16.5));
    assert_eq!(a.rails().count(), 3);
    // Two ends of three rails and the corner.
    assert_eq!(a.points().count(), 7);
    assert!(!a.is_empty());
    assert!(RoomAnchors::from_features(&features[4..], size).is_empty());
    // One the scan doubts is kept to look at and never leaned on.
    let mut doubted = features[..1].to_vec();
    doubted[0].sure = false;
    let d = RoomAnchors::from_features(&doubted, size);
    assert_eq!((d.ledges.len(), d.rails().count()), (1, 0));
    assert!(d.is_empty() && !d.ledges[0].sure && a.ledges[0].sure);
    assert!(
        peaks(&Field::new(10, 10)).is_empty(),
        "nothing stands off the wall"
    );
}

/// A 40 by 30 frame: an edge down x = 10, clutter over x 20 to 29 and y 0 to 14, a block
/// standing off the wall at x 30 to 35 and y 18 to 25, an unreached patch in the corner at x
/// and y 0 to 4, one step at (7, 7), a photo white on its left half and black on its right,
/// and a projector blurred on the left.
fn fields() -> RoomFields {
    let size = (40, 30);
    let edges = mask(40, 30, |x, _| x == 10);
    let off_wall = Field::from_fn(40, 30, |x, y| {
        if (30..36).contains(&x) && (18..26).contains(&y) {
            1.0
        } else {
            0.0
        }
    });
    let steps = mask(40, 30, |x, y| (x, y) == (7, 7));
    let unreached = mask(40, 30, |x, y| x < 5 && y < 5);
    let features = [feature(FeatureKind::Clutter, 0.5, 0.0, 0.75, 0.5)];
    let photo = Rgba::from_fn(80, 60, |x, _| {
        if x < 40 {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    });
    let blur = BlurField {
        width: 2,
        height: 1,
        px: vec![Some(6.0), None],
    };
    RoomFields::compute(&Layers {
        size,
        edges: &edges,
        off_wall: &off_wall,
        steps: &steps,
        unreached: &unreached,
        features: &features,
        photo: &photo,
        blur: Some(&blur),
        projector_per_px: 3.0,
        reach: None,
    })
}

#[test]
fn room_fields_read_the_distance_to_the_edges_and_the_way_out() {
    let f = fields();
    assert_eq!((f.width, f.height), (40, 30));
    assert_eq!(f.edge_dt.get(15, 12), 5.0);
    assert_eq!(f.edge_grad.get(15, 12), [1.0, 0.0]);
    assert_eq!(f.edge_grad.get(5, 12), [-1.0, 0.0]);
    let (on, d) = f.nearest_edge([15.5, 12.5]).unwrap();
    assert_eq!(d, 5.0);
    assert!(near(on[0], 10.5) && near(on[1], 12.5));
    assert!(f.nearest_edge([f32::NAN, 1.0]).is_none());
}

#[test]
fn clutter_is_kept_dark_and_light_comes_back_over_a_feather() {
    let f = fields();
    // Inside the clutter, nothing; a pixel out, half; three out (the feather is two), all.
    assert_eq!(f.clutter_keep.get(25, 7), 0.0);
    assert_eq!(f.clutter_keep.get(29, 14), 0.0);
    assert_eq!(f.clutter_keep.get(30, 7), 0.5);
    assert_eq!(f.clutter_keep.get(32, 7), 1.0);
    assert_eq!(f.clutter_keep.get(25, 17), 1.0);
    assert_eq!(f.light_allowed([25.5, 7.5], true), 0.0);
    assert_eq!(f.light_allowed([25.5, 7.5], false), 1.0);
    assert_eq!(f.light_allowed([5.5, 25.5], true), 1.0);
}

#[test]
fn relief_is_smoothed_and_rises_toward_what_stands_off_the_wall() {
    let f = fields();
    assert!(near(f.relief.get(32, 22), 1.0), "the middle of the block");
    assert_eq!(f.relief.get(5, 5), 0.0);
    let flank = f.relief_grad.get(30, 22);
    assert!(flank[0] > 0.05, "rises to the right: {flank:?}");
    assert!(flank[1].abs() < 1e-6, "level along the block: {flank:?}");
    assert!(
        f.relief_grad.get(35, 22)[0] < -0.05,
        "falls away on the right"
    );
    let peak = f.anchors.peaks[0];
    assert!((30.0..36.0).contains(&peak.at[0]) && (18.0..26.0).contains(&peak.at[1]));
    assert!(peak.height > 0.9, "{peak:?}");
    // Things run down a flat wall and turn aside round the block.
    assert_eq!(f.downhill([5.5, 5.5]), [0.0, 1.0]);
    let round = f.downhill([30.5, 22.5]);
    assert!(round[0] < -0.1 && round[1] > 0.0, "{round:?}");
}

#[test]
fn unreached_patches_have_a_rim_a_distance_and_a_way_out() {
    let f = fields();
    assert_eq!(f.unreached_mask.get(2, 2), 1.0);
    assert_eq!(f.unreached_mask.get(6, 2), 0.0);
    assert_eq!(f.unreached_edges.get(4, 2), 1.0);
    assert_eq!(f.unreached_edges.get(2, 4), 1.0);
    assert_eq!(f.unreached_edges.get(2, 2), 0.0);
    assert_eq!(
        f.unreached_edges.get(0, 0),
        0.0,
        "the frame's border is no rim"
    );
    assert_eq!(f.unreached_dt.get(10, 2), 6.0);
    assert_eq!(f.unreached_grad.get(10, 2), [1.0, 0.0]);
    assert_eq!(f.steps_proj.get(7, 7), 1.0);
    assert_eq!(f.steps_proj.get(8, 7), 0.0);
}

#[test]
fn the_wall_s_lightness_its_darkness_and_the_projector_s_blur() {
    let f = fields();
    assert!(f.albedo_luma.get(5, 5) > 0.99);
    assert!(f.albedo_luma.get(35, 5) < 0.01);
    assert!(f.darkness_pref.get(2, 15) < 0.01, "the lightest part");
    assert!(f.darkness_pref.get(38, 15) > 0.99, "the darkest part");
    assert_eq!(f.blur_px.get(5, 5), 2.0, "6 projector pixels, 3 to a pixel");
    assert_eq!(f.blur_px.get(35, 5), 0.0, "not measured");
}

#[test]
fn missing_layers_read_as_nothing_there() {
    let empty = Gray::default();
    let photo = Rgba::from_fn(4, 4, |_, _| [200, 0, 0, 0]);
    let f = RoomFields::compute(&Layers {
        size: (12, 8),
        edges: &empty,
        off_wall: &Field::default(),
        steps: &empty,
        unreached: &empty,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: f32::NAN,
        reach: None,
    });
    assert!(f.edge_dt.data.iter().all(|d| *d == 20.0));
    assert!(f.nearest_edge([3.0, 3.0]).is_none());
    assert!(f.relief.data.iter().all(|v| *v == 0.0));
    assert!(f.steps_proj.data.iter().all(|v| *v == 0.0));
    assert!(f.unreached_mask.data.iter().all(|v| *v == 0.0));
    assert!(f.clutter_keep.data.iter().all(|v| *v == 1.0));
    assert!(f.albedo_luma.data.iter().all(|v| *v == 0.5), "nothing seen");
    assert!(f.darkness_pref.data.iter().all(|v| *v == 0.5));
    assert!(f.blur_px.data.iter().all(|v| *v == 0.0));
    assert!(f.anchors.is_empty());
    assert_eq!(f.light_allowed([1.0, 1.0], true), 1.0);
}
