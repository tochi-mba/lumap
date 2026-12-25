#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

const W: u32 = 160;
const H: u32 = 90;

fn alpha_at(out: &Rgba, x: u32, y: u32) -> u8 {
    out.get(x, y)[3]
}

/// A canvas whose pen draws with `brush`, `color` and `size`.
fn canvas_with(brush: Brush, color: [f32; 4], size: f32) -> Canvas {
    let mut canvas = Canvas::new(W, H);
    canvas.set_style(Style { brush, color, size });
    canvas
}

/// A horizontal stroke from (20, 45) to (120, 45) drawn in small steps.
fn line(canvas: &mut Canvas, t0: f64) {
    for i in 0..=50 {
        canvas.pen(
            Some(Vec2::new(20.0 + f64::from(i) * 2.0, 45.0)),
            t0 + f64::from(i) * 0.01,
        );
    }
    canvas.pen(None, t0 + 0.6);
}

#[test]
fn every_brush_lights_the_path_and_nothing_far_from_it() {
    let mut out = Rgba::default();
    for brush in Brush::ALL {
        let mut canvas = canvas_with(brush, [0.2, 0.6, 1.0, 1.0], 6.0);
        line(&mut canvas, 0.0);
        assert_eq!(canvas.strokes(), 1);
        canvas.render(&mut out, 0.0, 1.0);
        assert!(out.is_consistent() && out.width == W && out.height == H);
        if brush != Brush::Sparkle {
            for x in (20..=120).step_by(10) {
                assert!(alpha_at(&out, x, 45) > 200, "{brush:?} misses x={x}");
            }
        }
        let lit = (0..W).filter(|&x| alpha_at(&out, x, 45) > 0).count();
        assert!(lit > 40, "{brush:?} lit only {lit}");
        for x in 0..W {
            assert_eq!(
                alpha_at(&out, x, 5),
                0,
                "{brush:?} leaked to the top at {x}"
            );
            assert_eq!(
                alpha_at(&out, x, 85),
                0,
                "{brush:?} leaked to the bottom at {x}"
            );
        }
        for y in 0..H {
            assert_eq!(
                alpha_at(&out, 150, y),
                0,
                "{brush:?} leaked past the end at {y}"
            );
        }
    }
}

#[test]
fn caps_are_round_and_the_line_is_anti_aliased() {
    let mut canvas = canvas_with(Brush::Ink, [1.0; 4], 10.0);
    line(&mut canvas, 0.0);
    let mut out = Rgba::default();
    canvas.render(&mut out, 0.0, 1.0);
    // The cap reaches past the last point by half the width...
    assert!(alpha_at(&out, 123, 45) > 200);
    // ...but rounds off at the corner of the bounding square.
    assert_eq!(alpha_at(&out, 124, 49), 0);
    // The edge has partial coverage.
    let edge: Vec<u8> = (38..=52).map(|y| alpha_at(&out, 70, y)).collect();
    assert!(edge.iter().any(|&a| a > 0 && a < 255), "{edge:?}");
    assert_eq!(out.get(70, 45), [255, 255, 255, 255]);
}

#[test]
fn points_are_thinned_and_straight_runs_merge() {
    let mut canvas = Canvas::new(W, H);
    for i in 0..100 {
        canvas.pen(Some(Vec2::new(10.0 + f64::from(i) * 0.5, 20.0)), 0.0);
    }
    let points = canvas.strokes[0].points.len();
    // 50 px of straight line at 0.5 px steps: thinned and merged to a handful of points.
    assert!(points <= 4, "{points}");
    assert!((canvas.strokes[0].length() - 49.5).abs() < 1.6);
    // A curve keeps its shape.
    let mut curve = Canvas::new(W, H);
    for i in 0..=90 {
        let a = f64::from(i) / 90.0 * std::f64::consts::PI;
        curve.pen(
            Some(Vec2::new(80.0 + 30.0 * a.cos(), 45.0 + 30.0 * a.sin())),
            0.0,
        );
    }
    assert!(curve.strokes[0].points.len() > 10);
}

#[test]
fn pen_up_jumps_and_bad_points_start_new_strokes() {
    let mut canvas = canvas_with(Brush::Neon, [1.0; 4], 6.0);
    canvas.pen(Some(Vec2::new(10.0, 10.0)), 0.0);
    canvas.pen(Some(Vec2::new(20.0, 10.0)), 0.1);
    canvas.pen(None, 0.2);
    canvas.pen(Some(Vec2::new(30.0, 30.0)), 0.3);
    assert_eq!(canvas.strokes(), 2);
    // A jump across the frame is a new stroke.
    canvas.pen(Some(Vec2::new(150.0, 80.0)), 0.4);
    assert_eq!(canvas.strokes(), 3);
    // Non-finite positions lift the pen.
    canvas.pen(Some(Vec2::new(f64::NAN, 1.0)), 0.5);
    canvas.pen(Some(Vec2::new(152.0, 80.0)), 0.6);
    assert_eq!(canvas.strokes(), 4);
    // A tap draws a dot.
    let mut out = Rgba::default();
    canvas.render(&mut out, 0.0, 1.0);
    assert!(alpha_at(&out, 30, 30) > 200);
    canvas.clear();
    assert_eq!(canvas.strokes(), 0);
    canvas.render(&mut out, 0.0, 1.0);
    assert!(out.data.iter().all(|&v| v == 0));
}

#[test]
fn fading_dims_old_strokes_and_drops_them_on_the_next_pen_call() {
    let mut canvas = canvas_with(Brush::Ink, [1.0; 4], 6.0);
    line(&mut canvas, 0.0);
    let mut out = Rgba::default();
    // Half way through a 2 s fade the stroke is about half as strong.
    canvas.render(&mut out, 2.0, 1.5);
    let half = alpha_at(&out, 70, 45);
    assert!((100..160).contains(&half), "{half}");
    // Fully faded: nothing drawn, and the next pen call drops it.
    canvas.render(&mut out, 2.0, 3.0);
    assert!(out.data.iter().all(|&v| v == 0));
    assert_eq!(canvas.strokes(), 1);
    canvas.pen(None, 3.0);
    assert_eq!(canvas.strokes(), 0);
    // A zero fade keeps strokes forever.
    line(&mut canvas, 10.0);
    canvas.render(&mut out, 0.0, 1000.0);
    canvas.pen(None, 1000.0);
    assert_eq!(canvas.strokes(), 1);
    assert!(alpha_at(&out, 70, 45) > 200);
}

#[test]
fn sparkle_twinkles_with_time_and_rainbow_changes_hue_along_the_stroke() {
    let mut canvas = canvas_with(Brush::Sparkle, [1.0; 4], 6.0);
    line(&mut canvas, 0.0);
    let (mut a, mut b, mut c) = (Rgba::default(), Rgba::default(), Rgba::default());
    canvas.render(&mut a, 0.0, 1.0);
    canvas.render(&mut b, 0.0, 1.0);
    canvas.render(&mut c, 0.0, 1.7);
    assert_eq!(a, b);
    assert_ne!(a, c);
    let mut canvas = canvas_with(Brush::Rainbow, [1.0; 4], 6.0);
    line(&mut canvas, 0.0);
    let mut r = Rgba::default();
    canvas.render(&mut r, 0.0, 0.0);
    let start = r.get(22, 45);
    let mid = r.get(60, 45);
    assert_ne!(&start[..3], &mid[..3]);
    let mut later = Rgba::default();
    canvas.render(&mut later, 0.0, 0.5);
    assert_ne!(r, later);
}

/// A horizontal stroke along row `y` from x = 20 to x = 120, the pen lifted after it.
fn row(canvas: &mut Canvas, y: f64) {
    for i in 0..=50 {
        canvas.pen(Some(Vec2::new(20.0 + f64::from(i) * 2.0, y)), 0.0);
    }
    canvas.pen(None, 0.1);
}

#[test]
fn every_stroke_keeps_the_brush_colour_and_width_it_was_drawn_with() {
    // A thin red line, then the pen is changed and draws a thick blue one under it.
    let mut canvas = canvas_with(Brush::Ink, [1.0, 0.0, 0.0, 1.0], 4.0);
    row(&mut canvas, 20.0);
    canvas.set_style(Style {
        brush: Brush::Ink,
        color: [0.0, 0.0, 1.0, 1.0],
        size: 12.0,
    });
    row(&mut canvas, 60.0);
    assert_eq!(canvas.strokes(), 2);
    let mut out = Rgba::default();
    canvas.render(&mut out, 0.0, 1.0);
    // The first is still red and thin, the second blue and thick.
    assert_eq!(out.get(70, 20), [255, 0, 0, 255]);
    assert_eq!(alpha_at(&out, 70, 24), 0);
    assert_eq!(out.get(70, 60), [0, 0, 255, 255]);
    assert_eq!(alpha_at(&out, 70, 64), 255);
    // A copy of the canvas keeps the styles too.
    let mut copy = Rgba::default();
    canvas.clone().render(&mut copy, 0.0, 1.0);
    assert_eq!(copy, out);
}

#[test]
fn changing_the_pen_while_it_is_down_carries_the_line_on_in_the_new_style() {
    let mut canvas = canvas_with(Brush::Ink, [1.0, 0.0, 0.0, 1.0], 6.0);
    for i in 0..=20 {
        canvas.pen(Some(Vec2::new(20.0 + f64::from(i) * 2.0, 45.0)), 0.0);
    }
    let green = Style {
        brush: Brush::Ink,
        color: [0.0, 1.0, 0.0, 1.0],
        size: 6.0,
    };
    canvas.set_style(green);
    for i in 21..=50 {
        canvas.pen(Some(Vec2::new(20.0 + f64::from(i) * 2.0, 45.0)), 0.0);
    }
    assert_eq!(canvas.strokes(), 2);
    let mut out = Rgba::default();
    canvas.render(&mut out, 0.0, 1.0);
    assert_eq!(out.get(40, 45), [255, 0, 0, 255]);
    assert_eq!(out.get(100, 45), [0, 255, 0, 255]);
    for x in 20..=120 {
        assert_eq!(
            alpha_at(&out, x, 45),
            255,
            "a gap where the pen changed, at {x}"
        );
    }
    // Changed while the pen rests: a dot in the new style where it is, and still no jump.
    canvas.set_style(Style {
        size: 14.0,
        ..green
    });
    canvas.pen(Some(Vec2::new(120.0, 45.0)), 0.0);
    assert_eq!(canvas.strokes(), 3);
    canvas.render(&mut out, 0.0, 1.0);
    assert_eq!(out.get(120, 50), [0, 255, 0, 255]);
    // Changed and moved across the frame at once: a new stroke, nothing joining the two.
    canvas.set_style(green);
    canvas.pen(Some(Vec2::new(20.0, 80.0)), 0.0);
    assert_eq!(canvas.strokes(), 4);
    canvas.render(&mut out, 0.0, 1.0);
    assert_eq!(alpha_at(&out, 70, 62), 0);
}

#[test]
fn long_strokes_carry_on_and_clones_are_independent() {
    let mut canvas = Canvas::new(4000, 100);
    let mut x = 0.0;
    for i in 0..(MAX_POINTS + 10) {
        // A zig-zag so no points merge.
        let y = if i % 2 == 0 { 40.0 } else { 44.0 };
        canvas.pen(Some(Vec2::new(x, y)), 0.0);
        x += 0.9;
    }
    assert_eq!(canvas.strokes(), 2);
    let copy = canvas.clone();
    canvas.clear();
    assert_eq!(copy.strokes(), 2);
}

#[test]
fn a_line_that_was_not_meant_is_taken_back_and_the_ones_before_stay() {
    let mut canvas = canvas_with(Brush::Ink, [1.0; 4], 6.0);
    line(&mut canvas, 0.0);
    let before = canvas.mark();
    canvas.pen(Some(Vec2::new(40.0, 20.0)), 1.0);
    canvas.pen(Some(Vec2::new(44.0, 20.0)), 1.03);
    assert_eq!(canvas.strokes(), 2);
    canvas.take_back(before);
    assert_eq!(canvas.strokes(), 1);
    let mut out = Rgba::default();
    canvas.render(&mut out, 0.0, 1.1);
    assert_eq!(alpha_at(&out, 42, 20), 0);
    assert!(alpha_at(&out, 70, 45) > 200);
}

#[test]
fn what_a_wipe_took_comes_back_as_it_was() {
    let mut canvas = canvas_with(Brush::Ink, [1.0; 4], 6.0);
    line(&mut canvas, 0.0);
    let (mut before, mut after) = (Rgba::default(), Rgba::default());
    canvas.render(&mut before, 4.0, 1.0);
    canvas.wipe(1.0);
    assert_eq!(canvas.strokes(), 0);
    // An empty canvas wiped again keeps what the first wipe took.
    canvas.wipe(5.0);
    canvas.pen(Some(Vec2::new(40.0, 20.0)), 6.0);
    canvas.pen(None, 6.1);
    // Ten seconds off the wall do not count as time to fade in four.
    canvas.bring_back(11.0);
    assert_eq!(canvas.strokes(), 2);
    canvas.render(&mut after, 4.0, 11.0);
    assert!(alpha_at(&before, 70, 45) > 100);
    let (was, is) = (alpha_at(&before, 70, 45), alpha_at(&after, 70, 45));
    assert!(was.abs_diff(is) <= 1, "{was} and {is}");
    // It is back once.
    canvas.clear();
    canvas.bring_back(12.0);
    assert_eq!(canvas.strokes(), 0);
}
