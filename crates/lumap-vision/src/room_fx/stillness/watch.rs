//! Who stands in the camera's picture, how long each has held still, and what just moved.
//!
//! The people's shadows are followed on a coarse grid, so breathing, a flickering outline and
//! the camera's noise are never movement: a cell has to go from empty to mostly covered. Only
//! somebody arriving in a cell counts, never the shadow leaving it, so light that eats into a
//! shadow does not read as a wave.

use crate::image::Gray;

/// The grid people are followed on, whatever the size of the picture.
const COLS: usize = 96;
const ROWS: usize = 54;
const CELLS: usize = COLS * ROWS;
/// The most people followed at once; more still keep the light off themselves.
pub(super) const PEOPLE: usize = 6;
/// The fewest cells a shadow needs to be somebody.
const SMALLEST: usize = 12;
/// The fewest cells that move at once for it to be a movement.
const MOVED: usize = 3;
/// How much a cell must fill for somebody to have arrived in it.
const ARRIVED: f32 = 0.42;
/// How far apart, in cells, one person may be from one frame to the next.
const STRIDE: f32 = 16.0;
/// How long somebody who is not seen is waited for, in seconds.
const WAITS: f32 = 0.7;
/// A distance no cell has.
const FAR: f32 = 1e3;
/// Nobody.
const NOBODY: u8 = u8::MAX;

/// One person, followed from frame to frame.
#[derive(Debug, Clone, Copy, Default)]
struct Person {
    here: bool,
    at: [f32; 2],
    /// Seconds of holding still.
    still: f32,
    /// Seconds since they were last seen.
    gone: f32,
}

/// A movement of somebody: the middle of what they just moved into, in shares of the picture,
/// and how many cells of it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Move {
    pub at: [f32; 2],
    pub cells: usize,
}

/// Follows the people in the camera's picture.
#[derive(Debug, Clone)]
pub(super) struct Watch {
    /// How covered each cell is, over a tenth of a second.
    now: Vec<f32>,
    /// The same over half a second, and where somebody was lately.
    lately: Vec<f32>,
    trail: Vec<f32>,
    /// How far each cell is from the nearest person, in cells, and who that is.
    near: Vec<f32>,
    who: Vec<u8>,
    stack: Vec<u16>,
    people: [Person; PEOPLE],
    /// What each person moved into this frame.
    moves: [Move; PEOPLE],
    /// Whether a picture has been taken in since the camera last came on.
    awake: bool,
}

/// The share of the way an average over `seconds` moves in `dt`.
pub(super) fn ease(dt: f32, seconds: f32) -> f32 {
    1.0 - (-dt / seconds).exp()
}

impl Watch {
    pub(super) fn new() -> Self {
        Self {
            now: vec![0.0; CELLS],
            lately: vec![0.0; CELLS],
            trail: vec![0.0; CELLS],
            near: vec![FAR; CELLS],
            who: vec![NOBODY; CELLS],
            stack: Vec::with_capacity(CELLS),
            people: [Person::default(); PEOPLE],
            moves: [Move::default(); PEOPLE],
            awake: false,
        }
    }

    /// Forgets everybody: no camera watches.
    pub(super) fn clear(&mut self) {
        self.now.fill(0.0);
        self.near.fill(FAR);
        self.who.fill(NOBODY);
        self.people = [Person::default(); PEOPLE];
        self.moves = [Move::default(); PEOPLE];
        self.awake = false;
    }

    /// The camera's picture stands still: nobody moves, and the first picture after it is
    /// taken as it is, however different.
    pub(super) fn hold(&mut self) {
        self.moves = [Move::default(); PEOPLE];
        self.awake = false;
    }

    /// Takes in the shadows of `mask`, `dt` real seconds after the last; stillness counts
    /// `grown` seconds more, on the effect's own clock.
    pub(super) fn see(&mut self, mask: &Gray, dt: f32, grown: f32) {
        self.moves = [Move::default(); PEOPLE];
        let (now, lately) = (ease(dt, 0.10), ease(dt, 0.5));
        let (rise, fall) = (ease(dt, 0.8), ease(dt, 6.0));
        let (mut arrived, mut covered) = (0, 0);
        for i in 0..CELLS {
            let cover = cover(mask, i);
            covered += usize::from(cover > 0.5);
            if !self.awake {
                (self.now[i], self.lately[i], self.trail[i]) = (cover, cover, cover);
                continue;
            }
            self.now[i] += (cover - self.now[i]) * now;
            self.lately[i] += (self.now[i] - self.lately[i]) * lately;
            let ahead = self.now[i] - self.trail[i];
            self.trail[i] += ahead * if ahead > 0.0 { rise } else { fall };
            arrived += usize::from(self.now[i] - self.trail[i] > ARRIVED);
        }
        // A lamp switched on or off covers or clears the whole picture: nobody did that.
        if covered * 10 > CELLS * 7 {
            self.clear();
            return;
        }
        if arrived * 10 > CELLS * 4 {
            self.trail.copy_from_slice(&self.now);
            self.lately.copy_from_slice(&self.now);
        }
        let first = !self.awake;
        self.awake = true;
        self.find_people(dt);
        self.reach_out();
        if !first {
            self.find_moves(dt);
        }
        for p in self.people.iter_mut().filter(|p| p.here) {
            p.still += grown;
        }
    }

    /// Tells the shadows apart and matches each to somebody already followed.
    fn find_people(&mut self, dt: f32) {
        self.who.fill(NOBODY);
        let mut taken = [false; PEOPLE];
        for start in 0..CELLS {
            if self.now[start] <= 0.5 || self.who[start] != NOBODY {
                continue;
            }
            // Painted as nobody known yet, then with the name it turns out to have.
            let (n, middle) = self.flood(start, NOBODY, NOBODY - 1);
            if n < SMALLEST {
                continue;
            }
            let far = |p: &Person| (p.at[0] - middle[0]).hypot(p.at[1] - middle[1]);
            let known = (0..PEOPLE)
                .filter(|i| self.people[*i].here && !taken[*i])
                .map(|i| (i, far(&self.people[i])))
                .filter(|(_, d)| *d < STRIDE)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let free = || (0..PEOPLE).find(|i| !self.people[*i].here && !taken[*i]);
            let Some(i) = known.map(|(i, _)| i).or_else(free) else {
                continue;
            };
            taken[i] = true;
            self.people[i] = Person {
                here: true,
                at: middle,
                gone: 0.0,
                still: self.people[i].still,
            };
            self.flood(start, NOBODY - 1, i as u8);
        }
        for (p, seen) in self.people.iter_mut().zip(taken) {
            if p.here && !seen {
                p.gone += dt;
                if p.gone > WAITS {
                    *p = Person::default();
                }
            }
        }
    }

    /// Names every covered cell joined to `start` that is named `from` with `to`: how many
    /// there are and their middle.
    fn flood(&mut self, start: usize, from: u8, to: u8) -> (usize, [f32; 2]) {
        let (mut n, mut sum) = (0usize, [0.0f32; 2]);
        self.stack.clear();
        self.stack.push(start as u16);
        self.who[start] = to;
        while let Some(i) = self.stack.pop() {
            let i = usize::from(i);
            let (x, y) = (i % COLS, i / COLS);
            n += 1;
            sum = [sum[0] + x as f32 + 0.5, sum[1] + y as f32 + 0.5];
            let beside = [
                (x > 0).then(|| i - 1),
                (x + 1 < COLS).then_some(i + 1),
                (y > 0).then(|| i - COLS),
                (y + 1 < ROWS).then_some(i + COLS),
            ];
            for j in beside.into_iter().flatten() {
                if self.now[j] > 0.5 && self.who[j] == from {
                    self.who[j] = to;
                    self.stack.push(j as u16);
                }
            }
        }
        (n, [sum[0] / n as f32, sum[1] / n as f32])
    }

    /// Works out how far every cell is from the nearest person, and who that is.
    fn reach_out(&mut self) {
        for (near, who) in self.near.iter_mut().zip(&mut self.who) {
            if *who >= PEOPLE as u8 {
                *who = NOBODY;
            }
            *near = if *who == NOBODY { FAR } else { 0.0 };
        }
        let mut from = |i: usize, j: usize, far: f32| {
            if self.near[j] + far < self.near[i] {
                self.near[i] = self.near[j] + far;
                self.who[i] = self.who[j];
            }
        };
        let slant = std::f32::consts::SQRT_2;
        for i in 0..CELLS {
            let (x, y) = (i % COLS, i / COLS);
            if x > 0 {
                from(i, i - 1, 1.0);
            }
            if y > 0 {
                from(i, i - COLS, 1.0);
                if x > 0 {
                    from(i, i - COLS - 1, slant);
                }
                if x + 1 < COLS {
                    from(i, i - COLS + 1, slant);
                }
            }
        }
        for i in (0..CELLS).rev() {
            let (x, y) = (i % COLS, i / COLS);
            if x + 1 < COLS {
                from(i, i + 1, 1.0);
            }
            if y + 1 < ROWS {
                from(i, i + COLS, 1.0);
                if x + 1 < COLS {
                    from(i, i + COLS + 1, slant);
                }
                if x > 0 {
                    from(i, i + COLS - 1, slant);
                }
            }
        }
    }

    /// Finds what each person just moved into, and how that ends their stillness.
    fn find_moves(&mut self, dt: f32) {
        let mut sums = [[0.0f32; 2]; PEOPLE];
        let mut restless = [0usize; PEOPLE];
        for i in 0..CELLS {
            let who = usize::from(self.who[i]);
            if who >= PEOPLE {
                continue;
            }
            // Waving on where a hand has already been is no new gust, but no stillness.
            restless[who] += usize::from(self.now[i] - self.lately[i] > ARRIVED);
            if self.now[i] - self.trail[i] > ARRIVED {
                self.moves[who].cells += 1;
                sums[who][0] += (i % COLS) as f32 + 0.5;
                sums[who][1] += (i / COLS) as f32 + 0.5;
            }
        }
        let each = self.moves.iter_mut().zip(&mut self.people);
        for ((m, person), (sum, restless)) in each.zip(sums.into_iter().zip(restless)) {
            let n = m.cells;
            if n < MOVED {
                m.cells = 0;
            } else {
                let middle = [sum[0] / n as f32, sum[1] / n as f32];
                m.at = [middle[0] / COLS as f32, middle[1] / ROWS as f32];
            }
            let most = restless.max(n);
            if most >= MOVED {
                person.still *= (-dt * 9.0 * (most - MOVED + 1) as f32).exp();
            }
        }
    }

    /// How long person `i` has held still, in seconds; `None` when there is no such person.
    pub(super) fn still(&self, i: usize) -> Option<f32> {
        self.people.get(i).filter(|p| p.here).map(|p| p.still)
    }

    /// How many people are there.
    pub(super) fn count(&self) -> usize {
        self.people.iter().filter(|p| p.here).count()
    }

    /// What each person just moved into, those who moved.
    pub(super) fn moves(&self) -> impl Iterator<Item = (usize, Move)> + '_ {
        let moved = |(_, m): &(usize, Move)| m.cells > 0;
        self.moves.iter().copied().enumerate().filter(moved)
    }

    /// The cell at `at`, in shares of the picture.
    fn cell(at: [f32; 2]) -> usize {
        let on = |v: f32, n: usize| ((v * n as f32).max(0.0) as usize).min(n - 1);
        on(at[1], ROWS) * COLS + on(at[0], COLS)
    }

    /// How far `at` (in shares of the picture) is from the nearest person, as a share of the
    /// picture's height, and who that is.
    pub(super) fn nearest(&self, at: [f32; 2]) -> Option<(usize, f32)> {
        let i = Self::cell(at);
        let who = usize::from(self.who[i]);
        (who < PEOPLE).then(|| (who, self.near[i] / ROWS as f32))
    }

    /// The place, in shares of the picture, of the cell a number from 0 to 1 picks, moved
    /// `off` within it.
    pub(super) fn somewhere(pick: f32, off: [f32; 2]) -> [f32; 2] {
        let i = ((pick * CELLS as f32) as usize).min(CELLS - 1);
        [
            ((i % COLS) as f32 + off[0]) / COLS as f32,
            ((i / COLS) as f32 + off[1]) / ROWS as f32,
        ]
    }

    /// How covered by somebody the picture is at `at` (in shares of it), 0 to 1, smoothly.
    pub(super) fn covered(&self, at: [f32; 2]) -> f32 {
        let place = |v: f32, n: usize| {
            let v = (v * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let i = (v as usize).min(n - 2);
            (i, v - i as f32)
        };
        let ((x, a), (y, b)) = (place(at[0], COLS), place(at[1], ROWS));
        let i = y * COLS + x;
        let row = |i: usize| self.now[i] + (self.now[i + 1] - self.now[i]) * a;
        row(i) + (row(i + COLS) - row(i)) * b
    }

    /// The numbers its buffers have room for: unchanged once made.
    pub(super) fn capacity(&self) -> usize {
        let numbers = [&self.now, &self.lately, &self.trail, &self.near];
        numbers.iter().map(|v| v.capacity()).sum::<usize>()
            + self.who.capacity()
            + self.stack.capacity()
    }
}

/// How much of cell `i` the shadows of `mask` cover, averaged evenly over the pixels it spans.
fn cover(mask: &Gray, i: usize) -> f32 {
    let (w, h) = (mask.width as usize, mask.height as usize);
    if w == 0 || h == 0 || mask.data.len() != w * h {
        return 0.0;
    }
    let (x, y) = (i % COLS, i / COLS);
    let span = |c: usize, n: usize, size: usize| {
        let from = (c * size / n).min(size - 1);
        let to = ((c + 1) * size / n).max(from + 1).min(size);
        from..to
    };
    let (xs, ys) = (span(x, COLS, w), span(y, ROWS, h));
    let mut on = 0u32;
    let mut total = 0u32;
    for py in ys {
        let row = py * w;
        for px in xs.clone() {
            on += u32::from(mask.data[row + px] > 0);
            total += 1;
        }
    }
    on as f32 / total.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A person of `w` by `h` at the middle bottom of a 192 by 108 picture, with one arm out
    /// `arm` pixels.
    fn person(x: u32, w: u32, h: u32, arm: u32) -> Gray {
        Gray::from_fn(192, 108, |px, py| {
            let body = px >= x && px < x + w && py >= 108 - h;
            let out = px >= x + w && px < x + w + arm && (108 - h + 8..108 - h + 16).contains(&py);
            if body || out {
                255
            } else {
                0
            }
        })
    }

    fn run(watch: &mut Watch, mask: &Gray, frames: usize) -> usize {
        (0..frames)
            .map(|_| {
                watch.see(mask, 1.0 / 30.0, 1.0 / 30.0);
                watch.moves().map(|(_, m)| m.cells).sum::<usize>()
            })
            .sum()
    }

    #[test]
    fn still_people_are_still_breathing_is_and_a_wave_is_not() {
        let mut watch = Watch::new();
        assert_eq!(run(&mut watch, &person(80, 20, 70, 0), 60), 0);
        assert_eq!(watch.count(), 1);
        assert!(watch.still(0).is_some_and(|s| s > 1.9));
        // A pixel of breathing each way for two seconds.
        for i in 0..60 {
            let mask = person(80 - (i / 8) % 2, 20 + (i / 8) % 2, 70, 0);
            assert_eq!(run(&mut watch, &mask, 1), 0, "frame {i}");
        }
        assert!(watch.still(0).is_some_and(|s| s > 3.8));
        let moved = run(&mut watch, &person(80, 20, 70, 30), 10);
        assert!(moved > 10, "{moved}");
        assert!(watch.still(0).is_some_and(|s| s < 0.4));
        // The arm coming down again covers nothing new.
        assert_eq!(run(&mut watch, &person(80, 20, 70, 0), 30), 0);
    }

    #[test]
    fn people_are_told_apart_and_a_child_counts() {
        let mut watch = Watch::new();
        let mut both = person(30, 20, 70, 0);
        let child = person(130, 9, 26, 0);
        for (b, c) in both.data.iter_mut().zip(&child.data) {
            *b = (*b).max(*c);
        }
        run(&mut watch, &both, 40);
        assert_eq!(watch.count(), 2);
        let (left, right) = (watch.nearest([0.1, 0.9]), watch.nearest([0.9, 0.9]));
        assert_ne!(left.map(|p| p.0), right.map(|p| p.0));
        // One leaves; the other has not moved.
        run(&mut watch, &child, 40);
        assert_eq!(watch.count(), 1);
        let left = (0..PEOPLE).find_map(|i| watch.still(i));
        assert!(left.is_some_and(|s| s > 2.0));
    }

    #[test]
    fn light_switched_or_a_camera_thawing_is_nobody_moving() {
        let mut watch = Watch::new();
        run(&mut watch, &person(80, 20, 70, 0), 30);
        assert_eq!(run(&mut watch, &Gray::from_fn(192, 108, |_, _| 255), 30), 0);
        assert_eq!(watch.count(), 0);
        assert!(watch.covered([0.5, 0.5]) < 0.01, "and flowers may grow");
        run(&mut watch, &person(80, 20, 70, 0), 30);
        watch.hold();
        assert_eq!(run(&mut watch, &person(20, 20, 70, 30), 5), 0);
        // No picture at all is nobody.
        assert_eq!(run(&mut watch, &Gray::new(0, 0), 60), 0);
        assert_eq!(watch.count(), 0);
    }
}
