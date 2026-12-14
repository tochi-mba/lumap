//! Text Rain: falling glyphs that land on silhouettes and on the room's ledges, ride a shadow
//! that rises under them, and fall again when it moves away.
//!
//! A letter is a box five dots wide and seven tall. Whatever lies under any part of the box's
//! foot holds it up, the rain moves in fixed steps of time and a row at a time, so neither a
//! fast letter nor a slow frame takes one through a line a pixel thin, and what has no shape
//! (a space, a mark without a glyph) never falls at all.
use crate::physics::rng::hash01;
use crate::{Gray, Rgba};
/// A compact 5×7 uppercase bitmap glyph, one five-bit row per byte (16 is the left column).
/// Every ASCII letter and digit has its own shape, as do the common marks; lower case falls
/// back to upper case and anything else has none.
pub fn glyph(c: char) -> Option<[u8; 7]> {
    let c = c.to_ascii_uppercase();
    if c.is_ascii_uppercase() {
        return Some(LETTERS[c as usize - 'A' as usize]);
    }
    if c.is_ascii_digit() {
        return Some(DIGITS[c as usize - '0' as usize]);
    }
    let g = match c {
        ' ' => [0; 7],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '\'' => [12, 4, 8, 0, 0, 0, 0],
        '"' => [10, 10, 0, 0, 0, 0, 0],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        ';' => [0, 12, 12, 0, 12, 4, 8],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '/' => [0, 1, 2, 4, 8, 16, 0],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '*' => [0, 4, 21, 14, 21, 4, 0],
        _ => return None,
    };
    Some(g)
}

/// `A` to `Z`.
const LETTERS: [[u8; 7]; 26] = [
    [14, 17, 17, 31, 17, 17, 17],
    [30, 17, 17, 30, 17, 17, 30],
    [14, 17, 16, 16, 16, 17, 14],
    [28, 18, 17, 17, 17, 18, 28],
    [31, 16, 16, 30, 16, 16, 31],
    [31, 16, 16, 30, 16, 16, 16],
    [14, 17, 16, 23, 17, 17, 15],
    [17, 17, 17, 31, 17, 17, 17],
    [31, 4, 4, 4, 4, 4, 31],
    [7, 2, 2, 2, 2, 18, 12],
    [17, 18, 20, 24, 20, 18, 17],
    [16, 16, 16, 16, 16, 16, 31],
    [17, 27, 21, 21, 17, 17, 17],
    [17, 25, 21, 19, 17, 17, 17],
    [14, 17, 17, 17, 17, 17, 14],
    [30, 17, 17, 30, 16, 16, 16],
    [14, 17, 17, 17, 21, 18, 13],
    [30, 17, 17, 30, 20, 18, 17],
    [15, 16, 16, 14, 1, 1, 30],
    [31, 4, 4, 4, 4, 4, 4],
    [17, 17, 17, 17, 17, 17, 14],
    [17, 17, 17, 17, 17, 10, 4],
    [17, 17, 17, 21, 21, 21, 10],
    [17, 17, 10, 4, 10, 17, 17],
    [17, 17, 10, 4, 4, 4, 4],
    [31, 1, 2, 4, 8, 16, 31],
];

/// `0` to `9`.
const DIGITS: [[u8; 7]; 10] = [
    [14, 17, 19, 21, 25, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 31],
    [31, 2, 4, 2, 1, 17, 14],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 30, 1, 1, 17, 14],
    [6, 8, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 2, 12],
];
/// The rain's step of time: a frame of any length is cut into steps this long, so the same
/// seconds give the same rain however they are sliced.
const STEP: f64 = 1.0 / 120.0;
/// The longest gap one call catches up on; anything longer was a stall, not motion.
const MAX_GAP: f64 = 0.5;
/// Seconds between one letter and the next.
const EVERY: f64 = 0.12;
/// The most letters falling and resting at once; the oldest go first.
const MOST: usize = 512;
/// Rows a rising shadow lifts a letter in one step.
const LIFT: i64 = 2;
/// How long a letter waits on a ledge of the room before it slips off, in seconds: the
/// shortest wait, and how much longer the most patient letter waits.
const WAIT: (f64, f64) = (2.5, 3.0);
/// Slack for sums of steps that should land exactly on a boundary.
const SLACK: f64 = 1e-9;

/// One letter of the rain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letter {
    /// The character it draws.
    pub c: char,
    /// The left edge of its box, in pixels.
    pub x: f64,
    /// The top edge of its box, in pixels.
    pub y: f64,
    /// Whether something holds it up.
    pub resting: bool,
}

#[derive(Debug, Clone)]
struct Drop {
    c: char,
    x: f64,
    y: f64,
    speed: f64,
    resting: bool,
    /// Seconds it has waited on a ledge of the room.
    held: f64,
    /// Seconds it waits there before it slips off.
    patience: f64,
    /// It has slipped off a ledge: until its top reaches this row the room does not hold it.
    through: i64,
}

/// Whether `c` has a glyph with at least one dot.
fn has_shape(c: char) -> bool {
    glyph(c).is_some_and(|rows| rows.iter().any(|&row| row != 0))
}

/// Whether `map` has anything in row `row` under a box `wide` pixels wide whose left edge is
/// at column `left`. Outside the map there is nothing.
fn under(map: Option<&Gray>, left: i64, wide: i64, row: i64) -> bool {
    let Some(map) = map else {
        return false;
    };
    if row < 0 || row >= i64::from(map.height) {
        return false;
    }
    let (x0, x1) = (left.max(0), (left + wide).min(i64::from(map.width)));
    if x0 >= x1 {
        return false;
    }
    let at = row as usize * map.width as usize;
    map.data
        .get(at + x0 as usize..at + x1 as usize)
        .is_some_and(|span| span.iter().any(|&v| v > 0))
}

/// One step of one letter whose box is `wide` by `tall` pixels: a shadow over its foot lifts
/// it, whatever is under its foot holds it, and otherwise it falls, a row at a time.
fn settle(d: &mut Drop, (wide, tall): (i64, i64), room: Option<&Gray>, shadow: Option<&Gray>) {
    let left = d.x.floor() as i64;
    let mut top = d.y.floor() as i64;
    let mut lifted = 0;
    while lifted < LIFT && under(shadow, left, wide, top + tall - 1) {
        top -= 1;
        lifted += 1;
    }
    if lifted > 0 {
        d.y = top as f64;
    }
    let on_shadow = under(shadow, left, wide, top + tall);
    let on_room = top >= d.through && under(room, left, wide, top + tall);
    d.resting = lifted > 0 || on_shadow || on_room;
    if d.resting {
        if on_room && !on_shadow && lifted == 0 {
            d.held += STEP;
            if d.held + SLACK >= d.patience {
                // Long enough on this ledge: it slips off, and falls clear of it before the
                // room holds it again.
                d.held = 0.0;
                d.through = top + tall + 1;
            }
        } else {
            d.held = 0.0;
        }
        return;
    }
    d.held = 0.0;
    let goal = d.y + d.speed.max(0.0) * STEP;
    let last = goal.floor() as i64;
    while top < last {
        top += 1;
        let held = under(shadow, left, wide, top + tall)
            || (top >= d.through && under(room, left, wide, top + tall));
        if held {
            d.y = top as f64;
            d.resting = true;
            return;
        }
    }
    d.y = goal;
}

/// Deterministic falling-letter simulation.
#[derive(Debug, Clone)]
pub struct LetterRain {
    w: u32,
    h: u32,
    /// Pixels to a glyph's dot.
    scale: i64,
    drops: Vec<Drop>,
    cursor: usize,
    /// Seconds since the last letter began to fall.
    clock: f64,
    /// Seconds handed to `step` that no step of the rain has used yet.
    carry: f64,
    /// The letters to rain, over and over: the text's characters that have a shape.
    text: Vec<char>,
    seed: u64,
}

impl LetterRain {
    /// A rain of `text`, over and over, in a frame `w` by `h` pixels, each glyph dot `scale`
    /// pixels square (rounded, at least one). Spaces and marks without a glyph are left out.
    pub fn new(w: u32, h: u32, text: &str, scale: f32, seed: u64) -> Self {
        let scale = if scale.is_finite() {
            (scale.round() as i64).clamp(1, 64)
        } else {
            1
        };
        Self {
            w,
            h,
            scale,
            drops: Vec::new(),
            cursor: 0,
            clock: 0.0,
            carry: 0.0,
            text: text.chars().filter(|&c| has_shape(c)).collect(),
            seed: seed.max(1),
        }
    }

    /// The size of a letter's box in pixels: five dots by seven.
    pub fn letter_size(&self) -> (u32, u32) {
        ((5 * self.scale) as u32, (7 * self.scale) as u32)
    }

    /// Advances the rain by `dt` seconds. A letter comes to rest on anything in `room` (the
    /// room's ledges, which let it slip off after a few seconds) or in `shadow` (a live
    /// silhouette, which holds it as long as it is there and lifts it when it rises) under any
    /// part of its foot. Both are masks the size of the frame, anything above zero solid; one
    /// of another size is ignored. Time that is not a positive number does nothing.
    pub fn step(&mut self, dt: f64, room: Option<&Gray>, shadow: &Gray) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let (w, h) = (self.w, self.h);
        let fits = |g: &&Gray| g.width == w && g.height == h && g.is_consistent();
        let room = room.filter(fits);
        let shadow = Some(shadow).filter(fits);
        let size = (5 * self.scale, 7 * self.scale);
        self.carry += dt.min(MAX_GAP);
        while self.carry + SLACK >= STEP {
            self.carry -= STEP;
            self.spawn();
            for d in &mut self.drops {
                settle(d, size, room, shadow);
            }
        }
        let floor = f64::from(h);
        self.drops.retain(|d| d.y < floor);
        if self.drops.len() > MOST {
            self.drops.drain(..self.drops.len() - MOST);
        }
    }

    /// Lets the next letter go when its time has come.
    fn spawn(&mut self) {
        self.clock += STEP;
        if self.clock + SLACK < EVERY {
            return;
        }
        self.clock -= EVERY;
        if self.text.is_empty() {
            return;
        }
        let c = self.text[self.cursor % self.text.len()];
        self.cursor = (self.cursor + 1) % self.text.len();
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        // Anywhere its whole box fits across the frame, starting just above it.
        let across = (i64::from(self.w) - 5 * self.scale).max(1) as u64;
        self.drops.push(Drop {
            c,
            x: (self.seed % across) as f64,
            y: -((7 * self.scale + 1) as f64),
            speed: 28.0 + ((self.seed >> 16) % 45) as f64,
            resting: false,
            held: 0.0,
            patience: WAIT.0 + WAIT.1 * hash01(self.seed, 0x1e77),
            through: i64::MIN,
        });
    }

    /// Draws every letter into `out` (resized to the frame and cleared) in `color`, straight
    /// RGBA in `0..=1`.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4]) {
        out.clear_resize(self.w, self.h);
        let rgba = color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
        let s = self.scale;
        for d in &self.drops {
            let Some(rows) = glyph(d.c) else { continue };
            let (left, top) = (d.x.floor() as i64, d.y.floor() as i64);
            for (row, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    if (bits >> (4 - col)) & 1 == 0 {
                        continue;
                    }
                    for yy in 0..s {
                        for xx in 0..s {
                            let x = left + col * s + xx;
                            let y = top + row as i64 * s + yy;
                            if x >= 0 && y >= 0 && x < i64::from(self.w) && y < i64::from(self.h) {
                                out.set(x as u32, y as u32, rgba);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The letters falling and resting, oldest first.
    pub fn letters(&self) -> impl Iterator<Item = Letter> + '_ {
        self.drops.iter().map(|d| Letter {
            c: d.c,
            x: d.x,
            y: d.y,
            resting: d.resting,
        })
    }

    /// How many letters are falling or resting.
    pub fn len(&self) -> usize {
        self.drops.len()
    }

    /// Whether no letter is falling or resting.
    pub fn is_empty(&self) -> bool {
        self.drops.is_empty()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const W: u32 = 240;
    const H: u32 = 360;

    /// A rain of `text` with letters 15 by 21 pixels.
    fn rain(text: &str) -> LetterRain {
        LetterRain::new(W, H, text, 3.0, 7)
    }

    /// Puts a letter that never tires of a ledge at `(x, y)`, falling at `speed`.
    fn place(r: &mut LetterRain, c: char, x: f64, y: f64, speed: f64) {
        r.drops.push(Drop {
            c,
            x,
            y,
            speed,
            resting: false,
            held: 0.0,
            patience: f64::MAX,
            through: i64::MIN,
        });
    }

    fn run(r: &mut LetterRain, seconds: u32, room: Option<&Gray>, shadow: &Gray) {
        for _ in 0..seconds * 30 {
            r.step(1.0 / 30.0, room, shadow);
        }
    }

    fn first(r: &LetterRain) -> Letter {
        r.letters().next().unwrap()
    }

    #[test]
    fn a_letter_lands_on_whatever_is_under_any_part_of_its_foot() {
        let mut r = rain("");
        assert_eq!(r.letter_size(), (15, 21));
        let mut room = Gray::new(W, H);
        // Under the last column of a letter at x = 50 (it covers columns 50 to 64)...
        room.set(64, 100, 255);
        // ...and one column past a letter at x = 80 (columns 80 to 94).
        room.set(95, 100, 255);
        place(&mut r, 'H', 50.0, 0.0, 60.0);
        place(&mut r, 'H', 80.0, 0.0, 60.0);
        let none = Gray::new(W, H);
        run(&mut r, 3, Some(&room), &none);
        let l: Vec<Letter> = r.letters().collect();
        assert_eq!(l.len(), 2);
        // Its rows 79 to 99 stand on the pixel in row 100.
        assert!(l[0].resting && l[0].y == 79.0, "{:?}", l[0]);
        assert!(!l[1].resting && l[1].y > 150.0, "{:?}", l[1]);
        // The same pixel in the shadow holds it the same way.
        let mut r = rain("");
        place(&mut r, 'H', 50.0, 0.0, 60.0);
        run(&mut r, 3, None, &room);
        assert!(first(&r).resting && first(&r).y == 79.0);
        // A mask of another size is no mask.
        let mut r = rain("");
        place(&mut r, 'H', 50.0, 0.0, 60.0);
        let small = Gray::from_fn(24, 36, |_, _| 255);
        run(&mut r, 3, Some(&small), &small);
        assert!(!first(&r).resting && first(&r).y > 150.0);
    }

    #[test]
    fn no_speed_or_frame_time_takes_a_letter_through_a_thin_line() {
        let none = Gray::new(W, H);
        let mut room = Gray::new(W, H);
        for x in 0..W {
            room.set(x, 200, 255);
        }
        for (speed, dt) in [
            (40.0, 1.0 / 30.0),
            (73.0, 0.1),
            (73.0, 0.5),
            (900.0, 1.0 / 60.0),
            (20000.0, 0.25),
            (20000.0, 7.0),
        ] {
            let mut r = rain("");
            place(&mut r, 'T', 100.0, -22.0, speed);
            let mut t = 0.0;
            while t < 12.0 {
                r.step(dt, Some(&room), &none);
                t += dt;
            }
            let l = first(&r);
            assert!(l.resting && l.y == 179.0, "{speed} px/s in {dt} s: {l:?}");
        }
    }

    #[test]
    fn the_same_seconds_give_the_same_rain_however_they_are_sliced() {
        let none = Gray::new(W, H);
        let mut floor = Gray::new(W, H);
        for x in 0..W {
            floor.set(x, 150, 255);
        }
        let sliced = |dt: f64, calls: u32| {
            let mut r = rain("RAIN ON ME");
            for _ in 0..calls {
                r.step(dt, Some(&floor), &none);
            }
            r.letters().collect::<Vec<Letter>>()
        };
        let a = sliced(1.0 / 60.0, 240);
        assert!(a.len() > 20 && a.iter().any(|l| l.resting));
        assert_eq!(a, sliced(1.0 / 30.0, 120));
        assert_eq!(a, sliced(0.25, 16));
        // Time that is no time does nothing, and a stall is not caught up on.
        let mut r = rain("");
        place(&mut r, 'A', 10.0, 0.0, 60.0);
        r.step(f64::NAN, None, &none);
        r.step(-1.0, None, &none);
        r.step(0.0, None, &none);
        assert_eq!(first(&r).y, 0.0);
        r.step(1e9, None, &none);
        assert!((first(&r).y - 30.0).abs() < 0.01, "{:?}", first(&r));
    }

    #[test]
    fn letters_rest_on_a_shadow_ride_it_up_and_fall_when_it_leaves() {
        let mut r = rain("");
        place(&mut r, 'O', 50.0, 0.0, 60.0);
        let block = |top: u32| {
            Gray::from_fn(W, H, |x, y| {
                if (40..80).contains(&x) && y >= top {
                    255
                } else {
                    0
                }
            })
        };
        run(&mut r, 3, None, &block(100));
        assert!(first(&r).resting && first(&r).y == 79.0, "{:?}", first(&r));
        // A shadow holds a letter as long as it is there.
        run(&mut r, 8, None, &block(100));
        assert!(first(&r).resting && first(&r).y == 79.0);
        // It rises thirty rows: the letter rides up on it.
        for _ in 0..15 {
            r.step(1.0 / 30.0, None, &block(70));
        }
        assert!(first(&r).resting && first(&r).y == 49.0, "{:?}", first(&r));
        // It leaves: the letter falls again.
        let none = Gray::new(W, H);
        run(&mut r, 1, None, &none);
        assert!(!first(&r).resting && first(&r).y > 100.0, "{:?}", first(&r));
    }

    #[test]
    fn a_letter_waits_on_a_ledge_then_slips_off_and_lands_on_the_next() {
        let mut r = rain("");
        place(&mut r, 'L', 50.0, 60.0, 60.0);
        r.drops[0].patience = 1.0;
        let none = Gray::new(W, H);
        let mut room = Gray::new(W, H);
        for x in 40..80 {
            // A ledge two rows thick, and a thin one below it.
            room.set(x, 100, 255);
            room.set(x, 101, 255);
            room.set(x, 200, 255);
        }
        run(&mut r, 1, Some(&room), &none);
        assert!(first(&r).resting && first(&r).y == 79.0, "{:?}", first(&r));
        // A second later it has slipped off, through both rows of the ledge.
        run(&mut r, 1, Some(&room), &none);
        assert!(!first(&r).resting && first(&r).y > 102.0, "{:?}", first(&r));
        // The next ledge catches it, and lets it go in its turn.
        let mut landed = false;
        for _ in 0..90 {
            r.step(1.0 / 30.0, Some(&room), &none);
            landed |= first(&r).resting && first(&r).y == 179.0;
        }
        assert!(landed);
        assert!(!first(&r).resting && first(&r).y > 200.0, "{:?}", first(&r));
        // And it falls out of the frame.
        run(&mut r, 3, Some(&room), &none);
        assert!(r.is_empty());
    }

    #[test]
    fn only_marks_with_a_shape_fall_and_they_start_inside_the_frame() {
        let none = Gray::new(W, H);
        let mut r = rain("A B");
        run(&mut r, 2, None, &none);
        let l: Vec<Letter> = r.letters().collect();
        // One every 0.12 s, and never a space among them.
        assert_eq!(l.len(), 16);
        for (i, d) in l.iter().enumerate() {
            assert_eq!(d.c, if i % 2 == 0 { 'A' } else { 'B' });
            assert!((0.0..=225.0).contains(&d.x), "{d:?}");
        }
        // A mark with no glyph of its own (the tilde) never falls.
        for nothing in ["", "   ", " ~ ~ "] {
            let mut r = rain(nothing);
            run(&mut r, 2, None, &none);
            assert!(r.is_empty(), "{nothing:?}");
            assert_eq!(r.len(), 0);
        }
        // A frame narrower than a letter still rains, from its left edge.
        let mut thin = LetterRain::new(8, H, "A", f32::NAN, 0);
        assert_eq!(thin.letter_size(), (5, 7));
        let mut thin3 = LetterRain::new(8, H, "A", 3.0, 0);
        let small = Gray::new(8, H);
        run(&mut thin, 1, None, &small);
        run(&mut thin3, 1, None, &small);
        assert!(thin.letters().all(|d| (0.0..=3.0).contains(&d.x)));
        assert!(thin3.len() == 8 && thin3.letters().all(|d| d.x == 0.0));
    }

    #[test]
    fn the_rain_holds_no_more_than_its_cap_and_draws_each_letter_s_dots() {
        let mut r = LetterRain::new(W, H, "", 2.0, 7);
        place(&mut r, 'I', 10.0, 20.0, 0.0);
        place(&mut r, 'I', -3.0, -5.0, 0.0);
        place(&mut r, 'I', 238.0, 355.0, 0.0);
        place(&mut r, '~', 100.0, 100.0, 0.0);
        let mut out = Rgba::default();
        r.render(&mut out, [1.0, 0.5, 0.0, 0.5]);
        assert_eq!((out.width, out.height), (W, H));
        let ink = [255, 127, 0, 127];
        // The top bar of the I is all five dots, two pixels each; its stem is the middle one.
        assert_eq!(out.get(10, 20), ink);
        assert_eq!(out.get(19, 21), ink);
        assert_eq!(out.get(20, 20), [0; 4]);
        assert_eq!(out.get(10, 22), [0; 4]);
        assert_eq!(out.get(14, 22), ink);
        assert_eq!(out.get(15, 31), ink);
        assert_eq!(out.get(10, 33), ink);
        assert_eq!(out.get(10, 34), [0; 4]);
        // The ones over the edges are clipped, and a mark without a glyph draws nothing.
        assert_eq!(out.get(1, 0), ink);
        assert_eq!(out.get(0, 0), [0; 4]);
        assert_eq!(out.get(0, 7), ink);
        assert_eq!(out.get(239, 356), ink);
        assert_eq!(out.get(100, 100), [0; 4]);
        // A floor of shadow keeps every letter: the oldest make way at the cap.
        let floor = Gray::from_fn(W, H, |_, y| if y >= 300 { 255 } else { 0 });
        let mut r = rain("RAIN");
        for _ in 0..140 {
            r.step(0.5, None, &floor);
        }
        assert_eq!(r.len(), MOST);
        assert!(r.letters().filter(|l| l.resting).count() > 400);
    }

    #[test]
    fn every_letter_and_digit_has_its_own_glyph() {
        let chars: Vec<char> = ('A'..='Z').chain('0'..='9').collect();
        let shapes: Vec<[u8; 7]> = chars.iter().map(|&c| glyph(c).unwrap()).collect();
        for (i, a) in shapes.iter().enumerate() {
            assert!(a.iter().any(|&row| row != 0), "{} is blank", chars[i]);
            assert!(
                a.iter().all(|&row| row < 32),
                "{} is wider than 5",
                chars[i]
            );
            for (j, b) in shapes.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{} and {} share a glyph", chars[i], chars[j]);
            }
        }
        // The default poem draws its W and G, not a stand-in.
        let two = glyph('2').unwrap();
        for c in "THE WALL IS LISTENING TO YOU TONIGHT"
            .chars()
            .filter(|c| *c != ' ')
        {
            assert_ne!(glyph(c).unwrap(), two, "{c} drew as 2");
        }
        assert_eq!(glyph('w'), glyph('W'));
        assert!(glyph('.').is_some() && glyph('?').is_some() && glyph('~').is_none());
    }
}
