//! Outlines compared, listed and drawn.

use lumap_core::geom::Vec2;
use lumap_vision::find::Weighed;
use lumap_vision::Rgba;

/// Whether `p` is inside the outline.
fn inside(p: Vec2, outline: &[Vec2]) -> bool {
    let mut odd = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

/// What two outlines share, over what they fill together.
pub fn share(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let (mut lo, mut hi) = (a[0], a[0]);
    for p in a.iter().chain(b) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let (mut both, mut either) = (0u32, 0u32);
    for k in 0..3600u32 {
        let p = Vec2::new(
            lo.x + (hi.x - lo.x) * (f64::from(k % 60) + 0.5) / 60.0,
            lo.y + (hi.y - lo.y) * (f64::from(k / 60) + 0.5) / 60.0,
        );
        let (one, two) = (inside(p, a), inside(p, b));
        both += u32::from(one && two);
        either += u32::from(one || two);
    }
    f64::from(both) / f64::from(either.max(1))
}

fn to_outline(p: Vec2, outline: &[Vec2]) -> f64 {
    outline
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let d = outline[(i + 1) % outline.len()] - a;
            let t = ((p - a).dot(d) / d.dot(d).max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + d * t)
        })
        .fold(f64::MAX, f64::min)
}

/// How far the outline is from the middle four fifths of the side `a` to `b`, at the worst.
pub fn side_miss(a: Vec2, b: Vec2, outline: &[Vec2]) -> f64 {
    (0..=16)
        .map(|k| to_outline(a.lerp(b, 0.1 + 0.8 * f64::from(k) / 16.0), outline))
        .fold(0.0, f64::max)
}

/// How far the nearest corner of the outline is.
pub fn corner_miss(corner: Vec2, outline: &[Vec2]) -> f64 {
    outline
        .iter()
        .map(|p| p.distance(corner))
        .fold(f64::MAX, f64::min)
}

fn dot(img: &mut Rgba, x: i64, y: i64, colour: [u8; 4]) {
    if x >= 0 && y >= 0 && x < i64::from(img.width) && y < i64::from(img.height) {
        img.set(x as u32, y as u32, colour);
    }
}

/// Draws a closed outline, `half` pixels each side of its line.
pub fn draw(img: &mut Rgba, outline: &[Vec2], colour: [u8; 4], half: i64) {
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let n = a.distance(b).ceil().max(1.0) as u32;
        for k in 0..=n {
            let p = a.lerp(b, f64::from(k) / f64::from(n));
            for dy in -half..=half {
                for dx in -half..=half {
                    dot(img, p.x as i64 + dx, p.y as i64 + dy, colour);
                }
            }
        }
    }
}

/// The ten digits, three dots across and five down, a row to three bits.
const DIGITS: [u16; 10] = [
    0b111_101_101_101_111,
    0b010_110_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_010_010_010,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
];

/// Writes a number in black on yellow with its top left at `at`.
pub fn number(img: &mut Rgba, at: Vec2, n: usize) {
    const DOT: i64 = 6;
    for (place, digit) in n.to_string().bytes().enumerate() {
        let bits = DIGITS[usize::from(digit - b'0')];
        let (x0, y0) = (at.x as i64 + place as i64 * 4 * DOT, at.y as i64);
        for y in -DOT / 2..5 * DOT + DOT / 2 {
            for x in -DOT / 2..3 * DOT + DOT / 2 {
                let (cx, cy) = (x.div_euclid(DOT), y.div_euclid(DOT));
                let on = (0..3).contains(&cx)
                    && (0..5).contains(&cy)
                    && bits >> (14 - cy * 3 - cx) & 1 == 1;
                let colour = if on {
                    [0, 0, 0, 255]
                } else {
                    [255, 230, 0, 255]
                };
                dot(img, x0 + x, y0 + y, colour);
            }
        }
    }
}

/// An outline as text: `x,y x,y ...`.
pub fn places(outline: &[Vec2]) -> String {
    let each: Vec<String> = outline
        .iter()
        .map(|p| format!("{:.2},{:.2}", p.x, p.y))
        .collect();
    each.join(" ")
}

/// Every shape the finder weighed, a line each, its parts between tabs.
pub fn list(name: &str, shapes: &[Weighed], projector: (u32, u32)) {
    println!("SIZE\t{name}\t{}\t{}", projector.0, projector.1);
    for w in shapes {
        let numbers = [
            w.shown,
            w.least,
            w.closed,
            f64::from(u8::from(w.backed)),
            w.step.0,
            w.step.1,
            w.across,
            w.read,
            w.light.0,
            w.light.1,
            w.on_plane,
            w.placed,
            w.beyond,
            w.lean.0,
            w.lean.1,
            w.border,
            w.offer.score,
        ]
        .map(|n| format!("{n:.3}"))
        .join("\t");
        println!(
            "SHAPE\t{name}\t{:?}\t{:?}\t{numbers}\t{}\t{}",
            w.source,
            w.offer.kind,
            places(&w.camera),
            places(&w.offer.points)
        );
    }
}
