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

#[test]
fn unreached_outward_points_outward_on_all_four_sides() {
    let empty = Gray::new(80, 60);
    let unreached = mask(80, 60, |x, y| {
        (30..50).contains(&x) && (20..40).contains(&y)
    });
    let photo = Rgba::from_fn(80, 60, |_, _| [220, 220, 220, 255]);
    let f = RoomFields::compute(&Layers {
        size: (80, 60),
        edges: &empty,
        off_wall: &Field::new(80, 60),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let left = f.unreached_outward(30.5, 30.5).unwrap();
    let right = f.unreached_outward(49.5, 30.5).unwrap();
    let top = f.unreached_outward(40.5, 20.5).unwrap();
    let bottom = f.unreached_outward(40.5, 39.5).unwrap();
    assert!(left[0] < -0.9, "left side points left: {left:?}");
    assert!(right[0] > 0.9, "right side points right: {right:?}");
    assert!(top[1] < -0.9, "top side points up: {top:?}");
    assert!(bottom[1] > 0.9, "bottom side points down: {bottom:?}");
    // Open reached wall has no outward unreached rim normal.
    assert!(f.unreached_outward(10.5, 10.5).is_none());
}

#[test]
fn orient_outward_and_compute_flip_inverted_normal_away_from_dark_curtain_and_relief() {
    let (w, h) = (100, 80);
    let empty = Gray::new(w, h);
    let edges = mask(w, h, |x, _| x == 65);
    let photo = Rgba::from_fn(w, h, |x, _| {
        if x >= 65 {
            [20, 20, 20, 255]
        } else {
            [235, 235, 235, 255]
        }
    });
    let off = Field::from_fn(w, h, |x, _| if x >= 65 { 0.8 } else { 0.0 });
    // Deliberately inverted normal pointing right (+1, 0) into the dark curtain.
    let mut rail = feature(FeatureKind::Upright, 0.64, 0.15, 0.66, 0.85);
    rail.normal = [1.0, 0.0];
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &edges,
        off_wall: &off,
        steps: &empty,
        unreached: &empty,
        features: &[rail],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    assert!(
        f.anchors.ledges[0].normal[0] < -0.9,
        "expected flipped outward normal pointing left, got {:?}",
        f.anchors.ledges[0].normal
    );
    let (dir, flipped) = f.orient_outward([65.0, 40.0], [1.0, 0.0], 8.0);
    assert!(flipped && dir[0] < -0.9);
}

#[test]
fn has_occluder_behind_distinguishes_real_occluders_from_flat_walls() {
    let (w, h) = (100, 80);
    let edges = mask(w, h, |x, _| x == 60);
    let steps = mask(w, h, |x, _| x == 60);
    let photo = Rgba::from_fn(w, h, |x, _| {
        if x >= 60 {
            [25, 25, 25, 255]
        } else {
            [230, 230, 230, 255]
        }
    });
    let off = Field::from_fn(w, h, |x, y| {
        if (20..40).contains(&x) && (20..40).contains(&y) {
            0.7
        } else {
            0.0
        }
    });
    let unreached = mask(w, h, |x, y| (10..30).contains(&x) && (50..70).contains(&y));
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &edges,
        off_wall: &off,
        steps: &steps,
        unreached: &unreached,
        features: &[],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    assert!(
        f.has_occluder_behind([40.0, 30.0], [1.0, 0.0], 10.0),
        "relief behind"
    );
    assert!(
        f.has_occluder_behind([30.0, 60.0], [1.0, 0.0], 10.0),
        "unreached behind"
    );
    assert!(
        f.has_occluder_behind([60.0, 40.0], [-1.0, 0.0], 10.0),
        "dark object across step"
    );
    // Open flat white area has no occluder behind either side.
    assert!(!f.has_occluder_behind([15.0, 10.0], [0.0, -1.0], 6.0));
}

#[test]
fn clean_mask_drops_speck_on_open_wall_and_leaves_zero_edges() {
    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    let unreached = mask(w, h, |x, y| {
        (120..130).contains(&x) && (80..84).contains(&y)
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    assert!(
        f.unreached_mask.data.iter().all(|&v| v == 0.0),
        "10x4 speck on 320x180 wall should be removed"
    );
    assert!(
        f.unreached_edges.data.iter().all(|&v| v == 0.0),
        "removed speck must produce zero unreached_edges"
    );
}

#[test]
fn clean_mask_fills_internal_hole_inside_tv_rectangle_and_preserves_corners() {
    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    // 100x80 TV unreached rectangle with a 20x20 reflection hole inside it, plus a 1-px spike.
    let unreached = mask(w, h, |x, y| {
        let in_tv = (110..210).contains(&x) && (50..130).contains(&y);
        let in_hole = (150..170).contains(&x) && (80..100).contains(&y);
        let is_spike = x == 160 && y == 49;
        (in_tv && !in_hole) || is_spike
    });
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    // Internal hole is filled solid.
    assert_eq!(f.unreached_mask.get(160, 90), 1.0);
    assert_eq!(f.unreached_edges.get(150, 90), 0.0);
    // 1-px spike is cleared.
    assert_eq!(f.unreached_mask.get(160, 49), 0.0);
    // Exact rectangle corners remain intact.
    assert_eq!(f.unreached_mask.get(110, 50), 1.0);
    assert_eq!(f.unreached_mask.get(209, 50), 1.0);
    assert_eq!(f.unreached_mask.get(110, 129), 1.0);
    assert_eq!(f.unreached_mask.get(209, 129), 1.0);
}

#[test]
fn unreached_outward_is_accurate_within_6_deg_on_30_deg_slanted_edge() {
    let (w, h) = (200, 200);
    let angle = 30.0_f32.to_radians();
    let expected = [angle.cos(), angle.sin()];
    let (cx, cy) = (100.0_f32, 100.0_f32);
    // Unreached half-plane lies behind `expected`.
    let unreached = mask(w, h, |x, y| {
        let dx = x as f32 + 0.5 - cx;
        let dy = y as f32 + 0.5 - cy;
        dx * expected[0] + dy * expected[1] <= 0.0
    });
    let empty = Gray::new(w, h);
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let mut checked = 0_usize;
    let mut max_err_deg = 0.0_f32;
    for y in 60..140_u32 {
        for x in 60..140_u32 {
            if f.unreached_edges.get(x, y) <= 0.5 {
                continue;
            }
            let n = f.unreached_outward(x as f32 + 0.5, y as f32 + 0.5).unwrap();
            let dot = (n[0] * expected[0] + n[1] * expected[1]).clamp(-1.0, 1.0);
            let err_deg = dot.acos().to_degrees();
            max_err_deg = max_err_deg.max(err_deg);
            checked += 1;
        }
    }
    assert!(checked > 20, "expected plenty of rim pixels, got {checked}");
    assert!(
        max_err_deg < 6.0,
        "expected < 6 deg error on 30 deg slanted edge, got {max_err_deg:.2} deg"
    );
}

#[test]
fn occluder_span_ok_accepts_wide_shelves_and_rejects_thin_edges() {
    let (w, h) = (160, 100);
    let empty = Gray::new(w, h);
    // Wide horizontal shelf (60 px wide) + thin vertical post (4 px wide).
    let off = Field::from_fn(w, h, |x, y| {
        let wide_shelf = (20..80).contains(&x) && (55..80).contains(&y);
        let thin_post = (120..124).contains(&x) && (55..80).contains(&y);
        if wide_shelf || thin_post {
            0.8
        } else {
            0.0
        }
    });
    let unreached = mask(w, h, |x, y| (20..80).contains(&x) && (10..35).contains(&y));
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &off,
        steps: &empty,
        unreached: &unreached,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    // Wide shelf accepts with outward normal pointing up.
    assert!(f.occluder_span_ok([50.0, 55.0], [0.0, -1.0], 14.0, 5.0));
    // Wide unreached curtain accepts with outward normal pointing down.
    assert!(f.occluder_span_ok([50.0, 35.0], [0.0, 1.0], 14.0, 5.0));
    // Thin 4-px post fails 14-px half_span check.
    assert!(!f.occluder_span_ok([122.0, 55.0], [0.0, -1.0], 14.0, 5.0));
    // Open wall fails behind check.
    assert!(!f.occluder_span_ok([50.0, 45.0], [0.0, -1.0], 10.0, 4.0));
    // Invalid normal or out-of-bounds cleanly returns false.
    assert!(!f.occluder_span_ok([50.0, 55.0], [0.0, 0.0], 10.0, 4.0));
    assert!(!f.occluder_span_ok([-5.0, -5.0], [0.0, -1.0], 10.0, 4.0));
}

#[test]
fn snap_to_edge_and_projectable_at_follow_mask_and_clutter() {
    let (w, h) = (100, 80);
    let empty = Gray::new(w, h);
    let unreached = mask(w, h, |x, y| (40..70).contains(&x) && (20..60).contains(&y));
    let clutter = [feature(FeatureKind::Clutter, 0.1, 0.1, 0.25, 0.5)];
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &clutter,
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    // Anchor slightly off the left rim (40.5) snaps onto it.
    let snapped = f.snap_to_edge([37.5, 40.5], [-1.0, 0.0], 5.0);
    assert!((snapped[0] - 40.5).abs() <= 0.6, "snapped={snapped:?}");
    // On flat uniform wall, falls back to original point.
    assert_eq!(f.snap_to_edge([85.0, 40.0], [1.0, 0.0], 5.0), [85.0, 40.0]);
    // projectable_at combines clutter, reach, and unreached mask.
    assert_eq!(f.projectable_at(85.0, 40.0, true), 1.0);
    assert_eq!(f.projectable_at(55.0, 40.0, true), 0.0, "inside unreached");
    assert_eq!(f.projectable_at(15.0, 20.0, true), 0.0, "inside clutter");
    assert_eq!(f.projectable_at(15.0, 20.0, false), 1.0, "clutter ignored");
    assert_eq!(f.projectable_at(-1.0, 20.0, true), 0.0, "out of bounds");
}

#[test]
fn occluder_anchors_rejects_wall_specks_and_internal_tv_holes() {
    let (w, h) = (320, 180);
    let empty = Gray::new(w, h);
    // Isolated 10x4 wall speck only: zero anchors should survive.
    let speck_only = mask(w, h, |x, y| {
        (120..130).contains(&x) && (80..84).contains(&y)
    });
    let f_speck = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &speck_only,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    assert!(f_speck.occluder_anchors(12.0, 16).is_empty());

    // 100x80 TV unreached rectangle with a 20x20 reflection hole inside it (150..170, 80..100).
    let tv_with_hole = mask(w, h, |x, y| {
        let in_tv = (110..210).contains(&x) && (50..130).contains(&y);
        let in_hole = (150..170).contains(&x) && (80..100).contains(&y);
        in_tv && !in_hole
    });
    let f_tv = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &tv_with_hole,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let anchors = f_tv.occluder_anchors(12.0, 24);
    assert!(!anchors.is_empty(), "TV outer rim must yield anchors");
    assert!(f_tv.occluder_anchors(12.0, 0).is_empty());
    for a in &anchors {
        let inside_hole = (145.0..=175.0).contains(&a.at[0]) && (75.0..=105.0).contains(&a.at[1]);
        assert!(!inside_hole, "no anchor allowed inside TV hole: {a:?}");
        let len = a.out[0].hypot(a.out[1]);
        assert!(
            (len - 1.0).abs() < 1e-3,
            "normal must be unit length: {a:?}"
        );
        assert!(
            f_tv.projectable_at(a.at[0] + a.out[0] * 4.0, a.at[1] + a.out[1] * 4.0, true) > 0.5,
            "anchor must face open projectable wall: {a:?}"
        );
    }
}

#[test]
fn occluder_anchors_snaps_and_orients_rail_and_curtain_rim_anchors() {
    let (w, h) = (240, 140);
    let empty = Gray::new(w, h);
    // Dark unreached curtain on the right side (x >= 170), open bright wall on the left.
    let unreached = mask(w, h, |x, _| x >= 170);
    let photo = Rgba::from_fn(w, h, |x, _| {
        if x >= 170 {
            [20, 20, 20, 255]
        } else {
            [235, 235, 235, 255]
        }
    });
    // Verified upright rail placed slightly left of the curtain edge with inverted normal (+1, 0).
    let mut rail = feature(
        FeatureKind::Upright,
        167.0 / f64::from(w),
        0.2,
        169.0 / f64::from(w),
        0.8,
    );
    rail.normal = [1.0, 0.0];
    let f = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &empty,
        off_wall: &Field::new(w, h),
        steps: &empty,
        unreached: &unreached,
        features: &[rail],
        photo: &photo,
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let anchors = f.occluder_anchors(14.0, 10);
    assert!(!anchors.is_empty());
    let from_rail: Vec<&OccluderAnchor> = anchors.iter().filter(|a| a.from_rail).collect();
    assert!(!from_rail.is_empty(), "expected verified rail anchors");
    for a in &from_rail {
        assert!(
            a.out[0] < -0.9,
            "rail anchor must flip outward to left: {a:?}"
        );
        assert!(
            (a.at[0] - 170.5).abs() <= 2.0,
            "rail anchor must snap near curtain rim x=170: {a:?}"
        );
    }
    // Check spacing guarantee between all returned anchors.
    for (i, a) in anchors.iter().enumerate() {
        for b in &anchors[i + 1..] {
            let d = (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
            assert!(
                d >= 14.0 * 1.1 - 1e-3,
                "anchors too close: {d} ({a:?} vs {b:?})"
            );
        }
    }
}
