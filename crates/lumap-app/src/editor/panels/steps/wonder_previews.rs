//! The Content library's tile pictures for the ten room wonders (Rising tide to
//! Thunderstorm): each at its moment, on a wall with a shelf or a frame of its own, so a
//! person sees what it does before there is any scan. Drawn as `room_previews` draws the
//! rest, in the theme's colours.

use super::room_previews::{at, floor, line, Draw};
use crate::theme::{INFO, MUTED, SIGNAL, TEXT};
use eframe::egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2};
use lumap_core::project::RoomEffect;
use std::f32::consts::TAU;

/// The drawing of `effect`'s tile, if it is one of the wonders.
pub fn drawing(effect: RoomEffect) -> Option<Draw> {
    Some(match effect {
        RoomEffect::Tide => tide,
        RoomEffect::Blueprint => blueprint,
        RoomEffect::LaserSweep => laser_sweep,
        RoomEffect::Frost => frost,
        RoomEffect::WindowLight => window_light,
        RoomEffect::Lanterns => lanterns,
        RoomEffect::Peekaboo => peekaboo,
        RoomEffect::Cobwebs => cobwebs,
        RoomEffect::BlackHole => black_hole,
        RoomEffect::Thunderstorm => thunderstorm,
        _ => return None,
    })
}

/// A line through `points`, each as [`at`] places it.
fn path(img: Rect, points: &[(f32, f32)], width: f32, color: Color32) -> Shape {
    let points = points.iter().map(|(x, y)| at(img, *x, *y)).collect();
    Shape::line(points, Stroke::new(width, color))
}

/// A shelf across the picture at `y`, from `a` to `b`.
fn shelf(img: Rect, y: f32, a: f32, b: f32) -> Shape {
    line(at(img, a, y), at(img, b, y), 2.0, MUTED)
}

/// Water up to a shelf, climbing the frame that stands in it.
fn tide(img: Rect, out: &mut Vec<Shape>) {
    out.push(path(
        img,
        &[(0.1, 0.42), (0.1, -0.3), (0.32, -0.3), (0.32, 0.42)],
        1.6,
        MUTED,
    ));
    let surface = |x: f32| -> f32 {
        let climb = |edge: f32| 0.14 * (-(x - edge).abs() * 30.0).exp();
        0.02 + 0.03 * (x * 16.0).sin() - climb(0.1) - climb(0.32)
    };
    let points: Vec<(f32, f32)> = (0..=48)
        .map(|i| {
            let x = -0.46 + 0.92 * i as f32 / 48.0;
            (x, surface(x))
        })
        .collect();
    for (x, y) in &points {
        let water = INFO.linear_multiply(0.3);
        out.push(line(at(img, *x, *y), at(img, *x, 0.44), 2.4, water));
    }
    out.push(path(img, &points, 1.8, TEXT));
}

/// A shelf with its construction lines, its dimension line and a ringed corner.
fn blueprint(img: Rect, out: &mut Vec<Shape>) {
    out.push(path(
        img,
        &[(-0.24, 0.3), (-0.24, -0.04), (0.24, -0.04), (0.24, 0.3)],
        1.8,
        INFO,
    ));
    for k in 0..12 {
        let x = -0.46 + 0.08 * k as f32;
        let faint = INFO.linear_multiply(0.45);
        out.push(line(
            at(img, x, -0.04),
            at(img, x + 0.04, -0.04),
            1.0,
            faint,
        ));
    }
    out.push(line(at(img, -0.24, -0.22), at(img, 0.24, -0.22), 1.0, TEXT));
    for x in [-0.24, 0.24] {
        out.push(line(at(img, x, -0.3), at(img, x, -0.12), 1.0, TEXT));
    }
    let ring = Stroke::new(1.2, SIGNAL);
    out.push(Shape::circle_stroke(at(img, 0.24, -0.04), 4.0, ring));
}

/// The laser's line jogging over a box, the box left glowing behind it.
fn laser_sweep(img: Rect, out: &mut Vec<Shape>) {
    out.push(path(
        img,
        &[
            (-0.3, 0.24),
            (-0.3, -0.2),
            (0.1, -0.2),
            (0.1, 0.24),
            (-0.3, 0.24),
        ],
        1.2,
        INFO.linear_multiply(0.7),
    ));
    for k in 0..14 {
        let (x, y) = ((k * 5 % 11) as f32 / 11.0, (k * 7 % 13) as f32 / 13.0);
        let point = at(img, -0.27 + 0.24 * x, -0.16 + 0.36 * y);
        out.push(Shape::circle_filled(point, 0.9, INFO));
    }
    out.push(path(
        img,
        &[
            (0.16, -0.44),
            (0.16, -0.2),
            (0.0, -0.2),
            (0.0, 0.24),
            (0.16, 0.24),
            (0.16, 0.44),
        ],
        2.2,
        SIGNAL,
    ));
}

/// Ferns of frost out of a corner.
fn frost(img: Rect, out: &mut Vec<Shape>) {
    out.push(path(
        img,
        &[(-0.4, 0.42), (-0.4, -0.36), (0.42, -0.36)],
        1.8,
        MUTED,
    ));
    let root = at(img, -0.4, -0.36);
    let long = img.height() * 0.8;
    for (angle, share) in [(0.2f32, 1.0f32), (0.62, 0.95), (1.05, 0.8), (1.4, 0.75)] {
        let along = |r: f32, turn: f32| Vec2::angled(angle + turn) * r * share;
        out.push(line(root, root + along(long, 0.0), 1.4, TEXT));
        for k in 1..6 {
            let r = long * k as f32 / 6.0;
            let from = root + along(r, 0.0);
            let barb = (long - r) * 0.32;
            for turn in [-0.9, 0.9] {
                out.push(line(from, from + along(barb, turn), 0.9, INFO));
            }
        }
    }
}

/// A window's light across the wall, a shelf's long shadow cut out of it.
fn window_light(img: Rect, out: &mut Vec<Shape>) {
    let pane = |x: f32, y: f32| {
        let slant = |y: f32| x + (y + 0.36) * 0.25;
        let corners = [(0.0, 0.0), (0.2, 0.0), (0.2, 0.32), (0.0, 0.32)];
        let points: Vec<Pos2> = corners
            .iter()
            .map(|(dx, dy)| at(img, slant(y + dy) + dx, y + dy))
            .collect();
        Shape::convex_polygon(points, SIGNAL.linear_multiply(0.6), Stroke::NONE)
    };
    for (x, y) in [(-0.34, -0.36), (-0.1, -0.36), (-0.34, 0.0), (-0.1, 0.0)] {
        out.push(pane(x, y));
    }
    let shade: Vec<Pos2> = [(-0.12, 0.02), (0.18, 0.02), (0.3, 0.2), (0.0, 0.2)]
        .iter()
        .map(|(x, y)| at(img, *x, *y))
        .collect();
    out.push(Shape::convex_polygon(
        shade,
        crate::theme::INK,
        Stroke::NONE,
    ));
    out.push(line(at(img, -0.12, 0.0), at(img, 0.18, 0.0), 3.0, TEXT));
}

/// Two lanterns under a shelf, each in its own light.
fn lanterns(img: Rect, out: &mut Vec<Shape>) {
    out.push(shelf(img, -0.3, -0.38, 0.38));
    for (hook, x, y) in [(-0.2, -0.23, 0.08), (0.2, 0.25, 0.0)] {
        let c = at(img, x, y);
        for (r, share) in [(0.34, 0.1), (0.24, 0.14), (0.15, 0.2)] {
            let glow = SIGNAL.linear_multiply(share);
            out.push(Shape::circle_filled(c, img.height() * r, glow));
        }
        out.push(line(at(img, hook, -0.3), c, 1.0, MUTED));
        let size = Vec2::new(img.height() * 0.08, img.height() * 0.11);
        out.push(Shape::ellipse_filled(c, size, SIGNAL));
    }
}

/// Two pairs of eyes over a shelf.
fn peekaboo(img: Rect, out: &mut Vec<Shape>) {
    let r = img.height() * 0.12;
    for (x, up) in [(-0.2, 0.13), (0.24, 0.05)] {
        for side in [-1.2, 1.2] {
            let c = at(img, x, 0.1 - up) + Vec2::new(side * r, 0.0);
            out.push(Shape::circle_filled(c, r, TEXT));
            let pupil = c + Vec2::new(r * 0.35, -r * 0.1);
            out.push(Shape::circle_filled(pupil, r * 0.45, crate::theme::INK));
        }
    }
    // What is under the shelf's edge is hidden behind it.
    let front = Rect::from_min_max(at(img, -0.46, 0.1), at(img, 0.46, 0.44));
    out.push(Shape::rect_filled(front, 0.0, crate::theme::INK));
    out.push(shelf(img, 0.1, -0.42, 0.42));
}

/// A web in a corner, and the spider on its thread.
fn cobwebs(img: Rect, out: &mut Vec<Shape>) {
    out.push(path(
        img,
        &[(-0.42, 0.42), (-0.42, -0.38), (0.42, -0.38)],
        1.8,
        MUTED,
    ));
    let hub = at(img, -0.42, -0.38);
    let long = img.height() * 0.68;
    let threads: Vec<Vec2> = (0..5)
        .map(|k| Vec2::angled(TAU / 4.0 * k as f32 / 4.0))
        .collect();
    for t in &threads {
        out.push(line(hub, hub + *t * long, 0.9, TEXT));
    }
    for ring in 1..5 {
        let r = long * ring as f32 / 4.6;
        let points = threads.iter().map(|t| hub + *t * r).collect();
        out.push(Shape::line(points, Stroke::new(0.9, INFO)));
    }
    let spider = at(img, 0.22, 0.12);
    out.push(line(at(img, 0.22, -0.38), spider, 0.9, TEXT));
    out.push(Shape::circle_filled(spider, 3.2, SIGNAL));
    for side in [-1.0, 1.0] {
        for k in [-3.0, 0.0, 3.0] {
            let foot = spider + Vec2::new(side * 7.0, k);
            out.push(line(spider, foot, 0.9, SIGNAL));
        }
    }
}

/// The hole and its ring, a frame's lines bending into it.
fn black_hole(img: Rect, out: &mut Vec<Shape>) {
    for (y, pull) in [(-0.34, 0.12), (-0.2, 0.16), (0.2, -0.16), (0.34, -0.12)] {
        let points: Vec<(f32, f32)> = (0..=30)
            .map(|i| {
                let x = -0.46 + 0.92 * i as f32 / 30.0;
                (x, y + pull * (-x * x * 40.0).exp())
            })
            .collect();
        out.push(path(img, &points, 1.2, INFO));
    }
    let c = img.center();
    let r = img.height() * 0.17;
    out.push(Shape::circle_filled(c, r, Color32::BLACK));
    out.push(Shape::circle_stroke(c, r, Stroke::new(2.4, SIGNAL)));
    out.push(Shape::circle_stroke(
        c,
        r + 2.5,
        Stroke::new(1.0, SIGNAL.linear_multiply(0.5)),
    ));
}

/// A bolt, and the hard shadow a box throws away from it.
fn thunderstorm(img: Rect, out: &mut Vec<Shape>) {
    let lit = Rect::from_min_max(at(img, -0.46, -0.44), at(img, 0.46, 0.38));
    out.push(Shape::rect_filled(lit, 2.0, INFO.linear_multiply(0.22)));
    let shade: Vec<Pos2> = [(0.08, 0.02), (0.28, 0.02), (0.46, 0.38), (0.2, 0.38)]
        .iter()
        .map(|(x, y)| at(img, *x, *y))
        .collect();
    out.push(Shape::convex_polygon(
        shade,
        crate::theme::INK,
        Stroke::NONE,
    ));
    let thing = Rect::from_min_max(at(img, 0.08, 0.0), at(img, 0.28, 0.38));
    out.push(Shape::rect_filled(thing, 1.0, TEXT));
    out.push(path(
        img,
        &[
            (-0.2, -0.44),
            (-0.3, -0.18),
            (-0.2, -0.14),
            (-0.32, 0.12),
            (-0.22, 0.14),
            (-0.3, 0.36),
        ],
        2.4,
        TEXT,
    ));
    out.push(floor(img, 1.4, MUTED));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wonder_has_a_picture_of_its_own_and_no_other_effect_does() {
        let img = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(120.0, 68.0));
        let mut seen: Vec<String> = Vec::new();
        for e in RoomEffect::ALL {
            let Some(draw) = drawing(e) else { continue };
            let mut out = Vec::new();
            draw(img, &mut out);
            assert!(out.len() >= 3, "{e:?}");
            for shape in &out {
                let r = shape.visual_bounding_rect();
                assert!(
                    img.expand(3.0).contains_rect(r),
                    "{e:?} stays in its tile: {r:?}"
                );
            }
            let picture = format!("{out:?}");
            assert!(!seen.contains(&picture), "{e:?} looks like another");
            seen.push(picture);
        }
        assert_eq!(seen.len(), 10);
        assert!(drawing(RoomEffect::Kintsugi).is_none());
    }
}
