//! The retro style: pixel-art icons on a 16 by 16 grid, segmented bars and LCD digits, the
//! unlit segments faintly there as on a real LCD. Its motions step rather than glide.

use super::canvas::{Canvas, Ink};
use super::motion::{phase, Moment, Palette};
use super::state::State;
use super::{Item, Thing};

/// The grid's cells a side.
const GRID: f32 = 16.0;
/// How strongly an unlit segment shows.
const GHOST: f32 = 0.07;

/// One pixel of the grid, cell `(gx, gy)` of a grid whose top left is `o` and cells `u` wide.
fn pixel(c: &mut Canvas, o: (f32, f32), u: f32, (gx, gy): (f32, f32), ink: Ink) {
    let (x, y) = (o.0 + (gx + 0.5) * u, o.1 + (gy + 0.5) * u);
    c.rounded(x, y, u * 0.42, u * 0.42, u * 0.1, ink);
}

/// A block of cells: centre `(gx, gy)` in cells, `w` by `h` cells.
fn block(
    c: &mut Canvas,
    o: (f32, f32),
    u: f32,
    (gx, gy): (f32, f32),
    (w, h): (f32, f32),
    ink: Ink,
) {
    let (x, y) = (o.0 + gx * u, o.1 + gy * u);
    c.rounded(
        x,
        y,
        w * u / 2.0 - u * 0.08,
        h * u / 2.0 - u * 0.08,
        u * 0.1,
        ink,
    );
}

/// A pixel cross, five cells across, centred on cell `(gx, gy)`.
fn cross(c: &mut Canvas, o: (f32, f32), u: f32, (gx, gy): (f32, f32), ink: Ink) {
    for d in -2..=2 {
        let d = d as f32;
        pixel(c, o, u, (gx + d, gy + d), ink);
        if d != 0.0 {
            pixel(c, o, u, (gx + d, gy - d), ink);
        }
    }
}

/// How many of `count` segments a charge lights, and how many more run up while charging
/// (one more every half second, round again every three seconds).
fn segments(item: &Item, m: &Moment, count: usize) -> (usize, usize) {
    let lit = (item.level() * count as f32)
        .ceil()
        .clamp(1.0, count as f32) as usize;
    let running = if m.state == State::Charging {
        ((phase(m.t, 3.0) * 6.0).floor() as usize).min(count - lit)
    } else {
        0
    };
    (lit, running)
}

/// The ink of a segment: lit in the state's colour, running half lit, else a ghost.
fn segment_ink(p: &Palette, m: &Moment, lit: bool, running: bool) -> Ink {
    let k = m.intensity();
    if lit {
        Ink::new(p.tone(m.state), 0.9 * k * m.gain).glow(0.25, 4.0)
    } else if running {
        Ink::new(p.accent, 0.45).glow(0.2, 3.0)
    } else {
        Ink::new(p.base, GHOST)
    }
}

/// Draws `item`'s icon, side `s` centred on `(cx, cy)`.
pub fn icon(c: &mut Canvas, p: &Palette, item: &Item, m: &Moment, (cx, cy, s): (f32, f32, f32)) {
    let u = s / GRID;
    let o = (cx - s / 2.0, cy - s / 2.0);
    let k = m.intensity();
    let line = if m.state.is_dark() {
        Ink::new(p.dim, 0.9 * k)
    } else {
        Ink::new(p.base, 0.85 * m.gain).glow(0.2, u)
    };
    let known = item.percent.is_some() && !m.state.is_dark();
    match item.thing {
        Thing::Laptop => {
            for x in 0..14 {
                pixel(c, o, u, (x as f32, 4.0), line);
                pixel(c, o, u, (x as f32, 11.0), line);
            }
            for y in 5..11 {
                pixel(c, o, u, (0.0, y as f32), line);
                pixel(c, o, u, (13.0, y as f32), line);
            }
            for y in 6..10 {
                pixel(c, o, u, (14.0, y as f32), line);
            }
            let (lit, running) = if known { segments(item, m, 5) } else { (0, 0) };
            for i in 0..5 {
                let ink = segment_ink(p, m, i < lit, i >= lit && i < lit + running);
                block(c, o, u, (3.0 + 2.0 * i as f32, 8.0), (2.0, 4.0), ink);
            }
        }
        Thing::Wifi => {
            let lit = match m.state {
                State::Strong => 4,
                State::Fine => 3,
                State::Weak => 1,
                _ => 0,
            };
            for i in 0..4 {
                let x = 2.5 + 3.5 * i as f32;
                let rows = 3 * (i + 1);
                let ink = segment_ink(p, m, i < lit, false);
                for j in 0..rows {
                    block(c, o, u, (x, 13.5 - j as f32), (2.4, 1.0), ink);
                }
            }
            if matches!(m.state, State::Offline | State::Unknown) {
                let col = if m.state == State::Offline {
                    p.low
                } else {
                    p.dim
                };
                cross(c, o, u, (8.0, 5.0), Ink::new(col, 0.85 * k));
            }
        }
        Thing::Phone => {
            for x in 4..12 {
                pixel(c, o, u, (x as f32, 1.0), line);
                pixel(c, o, u, (x as f32, 14.0), line);
            }
            for y in 2..14 {
                pixel(c, o, u, (4.0, y as f32), line);
                pixel(c, o, u, (11.0, y as f32), line);
            }
            pixel(c, o, u, (7.0, 3.0), line.times(0.6));
            pixel(c, o, u, (8.0, 3.0), line.times(0.6));
            let (lit, running) = if known { segments(item, m, 5) } else { (0, 0) };
            for j in 0..5 {
                let ink = segment_ink(p, m, j < lit, j >= lit && j < lit + running);
                block(c, o, u, (8.0, 13.0 - 2.0 * j as f32), (4.0, 2.0), ink);
            }
            if m.state == State::NotLinked {
                cross(c, o, u, (8.0, 8.0), Ink::new(p.dim, 0.9 * k));
            }
        }
    }
}

/// The segments of a seven-segment digit, `abcdefg` as bits 0 to 6.
fn segments_of(ch: char) -> Option<u8> {
    Some(match ch {
        '0' => 0b011_1111,
        '1' => 0b000_0110,
        '2' => 0b101_1011,
        '3' => 0b100_1111,
        '4' => 0b110_0110,
        '5' => 0b110_1101,
        '6' => 0b111_1101,
        '7' => 0b000_0111,
        '8' => 0b111_1111,
        '9' => 0b110_1111,
        '-' => 0b100_0000,
        'o' => 0b101_1100,
        'f' => 0b111_0001,
        _ => return None,
    })
}

/// How far each character moves the pen, for digits `size` tall: all the same, as on an LCD.
fn advance(size: f32) -> f32 {
    0.62 * size
}

/// Writes `text` in LCD digits (digits, `-`, `o`, `f` and `%`), `size` tall, its middle at
/// `y`, starting at, centred on or ending at `x` as `align` is 0, 0.5 or 1. Unlit segments
/// show faintly.
pub fn lcd(c: &mut Canvas, text: &str, (x, y): (f32, f32), size: f32, align: f32, ink: Ink) {
    let h = size * 0.75;
    let w = h * 0.52;
    let th = h * 0.11;
    let total = text.chars().count() as f32 * advance(h);
    let mut pen = x - total * align;
    let ghost = Ink::new(ink.color, GHOST);
    for ch in text.chars() {
        let (l, r) = (pen + th / 2.0, pen + w - th / 2.0);
        let (top, mid, bottom) = (y - h / 2.0 + th / 2.0, y, y + h / 2.0 - th / 2.0);
        let gap = th * 0.35;
        let bars: [((f32, f32), (f32, f32)); 7] = [
            ((l + gap, top), (r - gap, top)),
            ((r, top + gap), (r, mid - gap)),
            ((r, mid + gap), (r, bottom - gap)),
            ((l + gap, bottom), (r - gap, bottom)),
            ((l, mid + gap), (l, bottom - gap)),
            ((l, top + gap), (l, mid - gap)),
            ((l + gap, mid), (r - gap, mid)),
        ];
        if ch == '%' {
            let (a, b) = (pen + w * 0.25, pen + w * 0.85);
            c.ring(a, y - h * 0.28, h * 0.1, th * 0.7, ink);
            c.ring(b, y + h * 0.28, h * 0.1, th * 0.7, ink);
            c.line(
                (pen + w * 0.95, y - h * 0.45),
                (pen + w * 0.15, y + h * 0.45),
                th * 0.8,
                ink,
            );
        } else if let Some(on) = segments_of(ch) {
            for (i, (a, b)) in bars.iter().enumerate() {
                let lit = on & (1 << i) != 0;
                c.line(*a, *b, th, if lit { ink } else { ghost });
            }
        }
        pen += advance(h);
    }
}
