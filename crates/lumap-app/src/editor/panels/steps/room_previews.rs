//! The Content library's tile pictures for room effects: small procedural drawings on ink,
//! made as shapes so they are drawn the same way everywhere and can be checked in a test.
//!
//! Every effect with a drawing of its own is in [`OWN`]; an effect that is not (one added
//! later) gets a generic picture made from the layers of the scan it reads, so a new effect
//! always has a tile.

use eframe::egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use lumap_core::project::{RoomEffect, ScanLayer};

/// A tile's drawing: the shapes it adds inside `img`.
pub type Draw = fn(Rect, &mut Vec<Shape>);

/// The effects with a drawing of their own.
const OWN: &[(RoomEffect, Draw)] = &[
    (RoomEffect::Trace, trace),
    (RoomEffect::Letters, letters),
    (RoomEffect::ShadowFill, shadow_fill),
    (RoomEffect::ShadowMonsters, shadow_monsters),
    (RoomEffect::KeepShadow, keep_shadow),
    (RoomEffect::Snow, snow),
    (RoomEffect::Bounce, bounce),
    (RoomEffect::MarbleRun, marble_run),
    (RoomEffect::Topography, topography),
    (RoomEffect::RoomArcs, arcs),
    (RoomEffect::Kintsugi, kintsugi),
    (RoomEffect::ShadowPortals, portals),
    (RoomEffect::ChristmasRoom, christmas),
    (RoomEffect::GlassLagoon, glass_lagoon),
    (RoomEffect::RoomApart, comes_apart),
    (RoomEffect::SecondAgo, second_ago),
    (RoomEffect::Stillness, stillness),
    (RoomEffect::FadeTheRoom, fade_the_room),
];

/// Whether `effect` has a drawing of its own (otherwise its tile is the generic one).
#[cfg(test)]
fn has_own(effect: RoomEffect) -> bool {
    OWN.iter().any(|(e, _)| *e == effect)
}

/// The shapes of `effect`'s tile picture inside `img`: the ink and its frame, then the drawing.
pub fn shapes(img: Rect, effect: RoomEffect) -> Vec<Shape> {
    let mut out = vec![
        Shape::rect_filled(img, 4.0, crate::theme::INK),
        Shape::rect_stroke(
            img,
            4.0,
            Stroke::new(1.0, crate::theme::LINE),
            StrokeKind::Inside,
        ),
    ];
    match OWN.iter().find(|(e, _)| *e == effect) {
        Some((_, draw)) => draw(img, &mut out),
        None => match super::wonder_previews::drawing(effect) {
            Some(draw) => draw(img, &mut out),
            None => generic(img, effect, &mut out),
        },
    }
    out
}

/// A point `(dx, dy)` of the picture's size away from its middle.
pub fn at(img: Rect, dx: f32, dy: f32) -> Pos2 {
    let c = img.center();
    Pos2::new(c.x + img.width() * dx, c.y + img.height() * dy)
}

pub fn line(a: Pos2, b: Pos2, width: f32, color: Color32) -> Shape {
    Shape::line_segment([a, b], Stroke::new(width, color))
}

/// A floor line along the bottom of the picture.
pub fn floor(img: Rect, width: f32, color: Color32) -> Shape {
    line(
        Pos2::new(img.left() + 6.0, img.bottom() - 7.0),
        Pos2::new(img.right() - 6.0, img.bottom() - 7.0),
        width,
        color,
    )
}

fn trace(img: Rect, out: &mut Vec<Shape>) {
    let r = Rect::from_center_size(
        img.center(),
        Vec2::new(img.width() * 0.56, img.height() * 0.58),
    );
    out.push(Shape::rect_stroke(
        r,
        2.0,
        Stroke::new(1.6, crate::theme::SIGNAL),
        StrokeKind::Inside,
    ));
    out.push(line(
        Pos2::new(
            img.left() + img.width() * 0.12,
            img.bottom() - img.height() * 0.22,
        ),
        Pos2::new(
            img.right() - img.width() * 0.12,
            img.bottom() - img.height() * 0.22,
        ),
        1.5,
        crate::theme::INFO,
    ));
}

/// Letters drawn as strokes (the tile needs no font): an A, an L and an M, falling.
fn letters(img: Rect, out: &mut Vec<Shape>) {
    let s = img.height() * 0.09;
    let glyph = |c: Pos2, strokes: &[[(f32, f32); 2]], color: Color32, out: &mut Vec<Shape>| {
        for [a, b] in strokes {
            out.push(line(
                Pos2::new(c.x + a.0 * s, c.y + a.1 * s),
                Pos2::new(c.x + b.0 * s, c.y + b.1 * s),
                1.4,
                color,
            ));
        }
    };
    let a = [
        [(-1.0, 1.0), (0.0, -1.0)],
        [(0.0, -1.0), (1.0, 1.0)],
        [(-0.5, 0.2), (0.5, 0.2)],
    ];
    let l = [[(-0.6, -1.0), (-0.6, 1.0)], [(-0.6, 1.0), (0.7, 1.0)]];
    let m = [
        [(-1.0, 1.0), (-1.0, -1.0)],
        [(-1.0, -1.0), (0.0, 0.3)],
        [(0.0, 0.3), (1.0, -1.0)],
        [(1.0, -1.0), (1.0, 1.0)],
    ];
    glyph(at(img, -0.22, -0.18), &a, crate::theme::SIGNAL, out);
    glyph(at(img, 0.0, -0.05), &l, crate::theme::TEXT, out);
    glyph(at(img, 0.22, 0.08), &m, crate::theme::INFO, out);
    out.push(line(
        at(img, -0.28, 0.32),
        at(img, 0.28, 0.32),
        2.0,
        crate::theme::MUTED,
    ));
}

fn shadow_fill(img: Rect, out: &mut Vec<Shape>) {
    out.push(Shape::circle_filled(
        at(img, 0.0, -0.12),
        img.height() * 0.16,
        crate::theme::INFO,
    ));
    out.push(Shape::rect_filled(
        Rect::from_center_size(
            at(img, 0.0, 0.18),
            Vec2::new(img.width() * 0.28, img.height() * 0.34),
        ),
        4.0,
        crate::theme::SIGNAL.linear_multiply(0.8),
    ));
}

fn shadow_monsters(img: Rect, out: &mut Vec<Shape>) {
    out.push(Shape::rect_filled(
        Rect::from_center_size(
            img.center(),
            Vec2::new(img.width() * 0.44, img.height() * 0.62),
        ),
        8.0,
        crate::theme::RAISED,
    ));
    out.push(Shape::circle_filled(
        at(img, -0.09, -0.08),
        2.5,
        crate::theme::SIGNAL,
    ));
    out.push(Shape::circle_filled(
        at(img, 0.09, -0.08),
        2.5,
        crate::theme::SIGNAL,
    ));
    out.push(line(
        at(img, -0.1, 0.12),
        at(img, 0.1, 0.12),
        1.5,
        crate::theme::TEXT,
    ));
}

/// A dark figure with its arms up on a glowing wall, in the ring that has just closed.
fn keep_shadow(img: Rect, out: &mut Vec<Shape>) {
    let h = img.height();
    out.push(Shape::rect_filled(
        img.shrink(4.0),
        3.0,
        crate::theme::SIGNAL.linear_multiply(0.35),
    ));
    out.push(Shape::circle_stroke(
        img.center(),
        h * 0.4,
        Stroke::new(1.6, crate::theme::TEXT),
    ));
    let limb = |a: (f32, f32), b: (f32, f32), wide: f32| {
        let p = |(x, y): (f32, f32)| img.center() + Vec2::new(x, y) * h;
        line(p(a), p(b), wide * h, crate::theme::INK)
    };
    out.push(Shape::circle_filled(
        at(img, 0.0, -0.17),
        h * 0.065,
        crate::theme::INK,
    ));
    out.push(limb((0.0, -0.1), (0.0, 0.1), 0.13));
    for side in [-1.0, 1.0] {
        out.push(limb((side * 0.04, -0.07), (side * 0.18, -0.24), 0.05));
        out.push(limb((side * 0.03, 0.08), (side * 0.09, 0.3), 0.06));
    }
}

fn snow(img: Rect, out: &mut Vec<Shape>) {
    for (dx, dy) in [
        (-0.28, -0.22),
        (-0.08, -0.10),
        (0.14, -0.25),
        (0.26, -0.04),
        (-0.18, 0.12),
        (0.06, 0.10),
    ] {
        out.push(Shape::circle_filled(
            at(img, dx, dy),
            1.6,
            crate::theme::TEXT,
        ));
    }
    out.push(floor(img, 2.2, crate::theme::INFO));
}

fn bounce(img: Rect, out: &mut Vec<Shape>) {
    out.push(line(
        Pos2::new(img.left() + 8.0, img.bottom() - 8.0),
        img.center() + Vec2::new(0.0, 4.0),
        1.2,
        crate::theme::MUTED,
    ));
    out.push(Shape::circle_filled(
        at(img, 0.14, -0.16),
        4.5,
        crate::theme::SIGNAL,
    ));
    out.push(floor(img, 1.8, crate::theme::INFO));
}

fn marble_run(img: Rect, out: &mut Vec<Shape>) {
    let (w, h) = (img.width(), img.height());
    out.push(line(
        Pos2::new(img.left() + 6.0, img.top() + h * 0.30),
        Pos2::new(img.right() - 8.0, img.top() + h * 0.56),
        1.6,
        crate::theme::INFO,
    ));
    out.push(line(
        Pos2::new(img.left() + 8.0, img.bottom() - h * 0.20),
        Pos2::new(img.right() - 6.0, img.bottom() - h * 0.38),
        1.6,
        crate::theme::MUTED,
    ));
    out.push(Shape::circle_filled(
        Pos2::new(img.center().x - w * 0.10, img.top() + h * 0.36),
        3.2,
        crate::theme::SIGNAL,
    ));
    out.push(Shape::circle_filled(
        Pos2::new(img.center().x + w * 0.16, img.bottom() - h * 0.34),
        3.2,
        crate::theme::TEXT,
    ));
}

/// Contour rings round a bump, the inner ones lit by a lamp at the top right.
fn topography(img: Rect, out: &mut Vec<Shape>) {
    let c = at(img, -0.06, 0.06);
    let r = img.height() * 0.38;
    for k in 0..5 {
        let rk = r * (1.0 - k as f32 * 0.19);
        let color = if k % 2 == 0 {
            crate::theme::SIGNAL
        } else {
            crate::theme::MUTED
        };
        out.push(Shape::ellipse_stroke(
            c,
            Vec2::new(rk * 1.35, rk),
            Stroke::new(1.2, color),
        ));
    }
    out.push(Shape::circle_filled(
        at(img, 0.34, -0.3),
        2.6,
        crate::theme::TEXT,
    ));
}

/// A jagged bolt between two corners and a fork to a third.
fn arcs(img: Rect, out: &mut Vec<Shape>) {
    let bolt = [
        (-0.36, -0.28),
        (-0.22, -0.12),
        (-0.12, -0.2),
        (0.02, 0.02),
        (0.1, -0.06),
        (0.22, 0.14),
        (0.36, 0.26),
    ];
    let points: Vec<Pos2> = bolt.iter().map(|(x, y)| at(img, *x, *y)).collect();
    out.push(Shape::line(points, Stroke::new(1.8, crate::theme::TEXT)));
    out.push(line(
        at(img, 0.02, 0.02),
        at(img, -0.08, 0.3),
        1.1,
        crate::theme::INFO,
    ));
    for (x, y) in [(-0.36, -0.28), (0.36, 0.26), (-0.08, 0.3)] {
        out.push(Shape::circle_filled(
            at(img, x, y),
            2.6,
            crate::theme::SIGNAL,
        ));
    }
}

/// A crack across the wall filled with gold, hottest where the wave is.
fn kintsugi(img: Rect, out: &mut Vec<Shape>) {
    let crack = [
        (-0.4, -0.1),
        (-0.2, -0.02),
        (-0.08, -0.22),
        (0.1, -0.04),
        (0.26, 0.1),
        (0.4, 0.02),
    ];
    let points: Vec<Pos2> = crack.iter().map(|(x, y)| at(img, *x, *y)).collect();
    out.push(Shape::line(
        points,
        Stroke::new(2.0, crate::theme::SIGNAL.linear_multiply(0.6)),
    ));
    out.push(line(
        at(img, -0.08, -0.22),
        at(img, 0.1, -0.04),
        2.4,
        crate::theme::TEXT,
    ));
    out.push(line(
        at(img, 0.1, -0.04),
        at(img, 0.04, 0.3),
        1.2,
        crate::theme::SIGNAL,
    ));
}

/// A cast shadow whose rim burns, with embers rising off it.
fn portals(img: Rect, out: &mut Vec<Shape>) {
    let shadow = Rect::from_center_size(
        at(img, 0.0, 0.12),
        Vec2::new(img.width() * 0.36, img.height() * 0.46),
    );
    out.push(Shape::rect_filled(shadow, 3.0, Color32::BLACK));
    out.push(Shape::rect_stroke(
        shadow,
        3.0,
        Stroke::new(1.6, crate::theme::INFO),
        StrokeKind::Middle,
    ));
    for (dx, dy, r) in [(-0.1, -0.2, 1.6), (0.04, -0.3, 1.2), (0.12, -0.18, 1.8)] {
        out.push(Shape::circle_filled(
            at(img, dx, dy),
            r,
            crate::theme::SIGNAL,
        ));
    }
}

/// A tree with a star and lights, and a string of lights hanging in a bow over it.
fn christmas(img: Rect, out: &mut Vec<Shape>) {
    let green = crate::theme::SIGNAL.linear_multiply(0.45);
    for (top, low, half) in [(-0.24, 0.0, 0.08), (-0.1, 0.16, 0.12), (0.04, 0.34, 0.16)] {
        out.push(Shape::convex_polygon(
            vec![at(img, 0.0, top), at(img, half, low), at(img, -half, low)],
            green,
            Stroke::NONE,
        ));
    }
    out.push(Shape::circle_filled(
        at(img, 0.0, -0.27),
        2.6,
        crate::theme::TEXT,
    ));
    for (x, y) in [(-0.03, -0.04), (0.05, 0.08), (-0.07, 0.13), (0.02, 0.24)] {
        out.push(Shape::circle_filled(
            at(img, x, y),
            1.4,
            crate::theme::WARNING,
        ));
    }
    for side in [-1.0, 1.0] {
        let bow = |i: u8| {
            let t = f32::from(i) / 5.0;
            at(img, side * (0.08 + 0.34 * t), -0.36 + 0.56 * t * (1.0 - t))
        };
        out.push(Shape::line(
            (0..=5).map(bow).collect(),
            Stroke::new(0.8, crate::theme::MUTED),
        ));
        for i in 1..=5 {
            out.push(Shape::circle_filled(bow(i), 1.5, crate::theme::WARNING));
        }
    }
}

/// A shelf and a frame in dots, the right of them coming off the wall in a curl.
fn comes_apart(img: Rect, out: &mut Vec<Shape>) {
    let mut dot = |x: f32, y: f32, r: f32, color: Color32| {
        out.push(Shape::circle_filled(at(img, x, y), r, color));
    };
    for i in 0..22 {
        let t = i as f32 / 21.0;
        // How far it has come off: nothing at the left, all the way at the right.
        let off = (t - 0.35).max(0.0) / 0.65;
        let (turn, r) = (off * 5.0, 1.0 + 1.6 * off * off);
        let color = if off > 0.0 && i % 3 != 0 {
            crate::theme::SIGNAL
        } else {
            crate::theme::TEXT
        };
        let x = -0.4 + 0.74 * t;
        dot(x, 0.22 - 0.42 * off * off + 0.05 * turn.sin(), r, color);
        if i < 8 {
            // The frame over the shelf, still in its place.
            let (across, down) = (i % 4, i / 4);
            let y = -0.28 + 0.26 * down as f32;
            dot(-0.36 + 0.07 * across as f32, y, 1.0, crate::theme::TEXT);
        }
    }
    for (x, y, r) in [(0.36, -0.3, 1.5), (0.2, -0.32, 1.1), (0.3, 0.02, 1.9)] {
        dot(x, y, r, crate::theme::INFO);
    }
}

/// Calm aqua water line with rising glossy glass bubbles and a soft upper-left sky glow.
fn glass_lagoon(img: Rect, out: &mut Vec<Shape>) {
    let water = Rect::from_min_max(
        Pos2::new(img.left() + 2.0, img.top() + img.height() * 0.62),
        Pos2::new(img.right() - 2.0, img.bottom() - 2.0),
    );
    out.push(Shape::rect_filled(
        water,
        2.0,
        Color32::from_rgba_unmultiplied(24, 128, 152, 160),
    ));
    let crest: Vec<Pos2> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let wave = (t * std::f32::consts::TAU * 1.2).sin() * img.height() * 0.035;
            at(img, -0.44 + 0.88 * t, 0.12 + wave / img.height().max(1.0))
        })
        .collect();
    out.push(Shape::line(
        crest,
        Stroke::new(1.5, Color32::from_rgb(138, 224, 220)),
    ));
    // Soft sun halo above and slightly left.
    out.push(Shape::circle_filled(
        at(img, -0.26, -0.26),
        img.height() * 0.16,
        Color32::from_rgba_unmultiplied(110, 198, 225, 70),
    ));
    // Three uneven glossy glass bubbles with crisp upper-left glints.
    for (x, y, frac) in [
        (-0.12, -0.02, 0.14),
        (0.18, -0.18, 0.10),
        (0.28, 0.06, 0.07),
    ] {
        let c = at(img, x, y);
        let r = img.height() * frac;
        out.push(Shape::circle_stroke(
            c,
            r,
            Stroke::new(1.2, Color32::from_rgb(122, 214, 232)),
        ));
        out.push(Shape::circle_filled(
            Pos2::new(c.x - r * 0.35, c.y - r * 0.35),
            (r * 0.28).max(1.1),
            Color32::from_rgb(200, 238, 240),
        ));
    }
}

/// The tile of an effect with no drawing of its own: a wall with a mark for each layer of
/// the scan it reads, and a spark for the effect.
fn generic(img: Rect, effect: RoomEffect, out: &mut Vec<Shape>) {
    let tags = effect.scan_tags();
    out.push(floor(img, 1.4, crate::theme::MUTED));
    for (k, tag) in tags.iter().enumerate() {
        let x = -0.36 + 0.14 * k as f32;
        let color = match tag {
            ScanLayer::Edges | ScanLayer::Features => crate::theme::INFO,
            _ => crate::theme::MUTED,
        };
        out.push(Shape::circle_filled(at(img, x, -0.32), 2.0, color));
    }
    out.push(Shape::circle_stroke(
        at(img, 0.08, 0.02),
        img.height() * 0.2,
        Stroke::new(1.4, crate::theme::SIGNAL),
    ));
    out.push(Shape::circle_filled(
        at(img, 0.08, 0.02),
        2.4,
        crate::theme::TEXT,
    ));
}

fn second_ago(img: Rect, out: &mut Vec<Shape>) {
    // Five shifted figure outlines across the tile, each copy a little fainter.
    let head_r = img.height() * 0.11;
    for i in 0..5_u8 {
        let step = f32::from(i);
        let dx = -0.26 + step * 0.13;
        let dy = 0.04 - step * 0.015;
        let alpha = (235.0 - step * 44.0).round() as u8;
        let stroke = Stroke::new(1.3, Color32::from_rgba_unmultiplied(191, 153, 255, alpha));
        let head = at(img, dx, dy - 0.18);
        out.push(Shape::circle_stroke(head, head_r, stroke));
        let body = [
            at(img, dx - 0.065, dy + 0.24),
            at(img, dx - 0.055, dy - 0.02),
            at(img, dx + 0.055, dy - 0.02),
            at(img, dx + 0.065, dy + 0.24),
        ];
        out.push(Shape::closed_line(body.to_vec(), stroke));
    }
}

fn stillness(img: Rect, out: &mut Vec<Shape>) {
    // Door outline with flowers climbing its left edge and a few petals blowing right.
    let door = [
        at(img, -0.24, 0.36),
        at(img, -0.24, -0.32),
        at(img, 0.08, -0.32),
        at(img, 0.08, 0.36),
    ];
    out.push(Shape::closed_line(
        door.to_vec(),
        Stroke::new(1.3, crate::theme::MUTED),
    ));
    let stem = vec![
        at(img, -0.24, 0.34),
        at(img, -0.26, 0.16),
        at(img, -0.22, -0.02),
        at(img, -0.24, -0.20),
        at(img, -0.18, -0.31),
    ];
    out.push(Shape::line(
        stem,
        Stroke::new(1.6, Color32::from_rgb(115, 215, 130)),
    ));
    for (x, y, r, color) in [
        (-0.25, 0.20, 3.0, Color32::from_rgb(245, 175, 200)),
        (-0.21, 0.04, 3.4, Color32::from_rgb(255, 205, 220)),
        (-0.25, -0.12, 3.2, Color32::from_rgb(245, 165, 195)),
        (-0.21, -0.26, 2.8, Color32::from_rgb(255, 220, 232)),
    ] {
        out.push(Shape::circle_filled(at(img, x, y), r, color));
    }
    for (x, y, r, alpha) in [
        (0.04, -0.10, 2.0, 220),
        (0.16, -0.02, 2.2, 185),
        (0.26, 0.09, 1.9, 145),
        (0.35, 0.22, 1.6, 105),
    ] {
        let col = Color32::from_rgba_unmultiplied(255, 196, 214, alpha);
        out.push(Shape::circle_filled(at(img, x, y), r, col));
    }
}

fn fade_the_room(img: Rect, out: &mut Vec<Shape>) {
    // A room split in half: warm colour on the left, black and white on the right.
    let inner = img.shrink(3.0);
    let mid = inner.center().x;
    let left = Rect::from_min_max(inner.min, Pos2::new(mid, inner.max.y));
    let right = Rect::from_min_max(Pos2::new(mid, inner.min.y), inner.max);
    out.push(Shape::rect_filled(left, 1.0, Color32::from_rgb(76, 62, 54)));
    out.push(Shape::rect_filled(
        right,
        1.0,
        Color32::from_rgb(66, 66, 66),
    ));
    // Red cushion left, grey cushion right.
    let lc = Rect::from_min_max(
        Pos2::new(
            inner.left() + inner.width() * 0.14,
            inner.bottom() - inner.height() * 0.42,
        ),
        Pos2::new(mid - 2.0, inner.bottom() - 4.0),
    );
    let rc = Rect::from_min_max(
        Pos2::new(mid + 2.0, inner.bottom() - inner.height() * 0.42),
        Pos2::new(inner.right() - inner.width() * 0.14, inner.bottom() - 4.0),
    );
    out.push(Shape::rect_filled(lc, 2.0, Color32::from_rgb(198, 68, 64)));
    out.push(Shape::rect_filled(
        rc,
        2.0,
        Color32::from_rgb(122, 122, 122),
    ));
    out.push(line(
        Pos2::new(mid, inner.top()),
        Pos2::new(mid, inner.bottom()),
        1.2,
        crate::theme::TEXT,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_room_effect_has_a_tile_picture_inside_its_tile() {
        let img = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(120.0, 60.0));
        let room = img.expand(3.0);
        for e in RoomEffect::ALL {
            let drawn = shapes(img, e);
            assert!(drawn.len() > 3, "{e:?} draws more than its frame");
            for s in &drawn {
                let r = s.visual_bounding_rect();
                assert!(room.contains_rect(r), "{e:?}: {r:?} spills out of {img:?}");
            }
        }
        // Each drawing of its own looks like no other.
        let pictures: Vec<(RoomEffect, String)> = OWN
            .iter()
            .map(|(e, _)| (*e, format!("{:?}", shapes(img, *e))))
            .collect();
        for (i, (e, a)) in pictures.iter().enumerate() {
            for (f, b) in &pictures[i + 1..] {
                assert_ne!(a, b, "{e:?} and {f:?} look the same");
            }
        }
        for e in [
            RoomEffect::Trace,
            RoomEffect::Snow,
            RoomEffect::KeepShadow,
            RoomEffect::Topography,
            RoomEffect::RoomArcs,
            RoomEffect::Kintsugi,
            RoomEffect::ShadowPortals,
            RoomEffect::ChristmasRoom,
            RoomEffect::GlassLagoon,
            RoomEffect::SecondAgo,
            RoomEffect::FadeTheRoom,
        ] {
            assert!(has_own(e), "{e:?} has a drawing of its own");
        }
        // The generic picture marks each layer the effect reads.
        let mut out = Vec::new();
        generic(img, RoomEffect::ShadowPortals, &mut out);
        assert_eq!(
            out.len(),
            1 + RoomEffect::ShadowPortals.scan_tags().len() + 2
        );
    }
}
