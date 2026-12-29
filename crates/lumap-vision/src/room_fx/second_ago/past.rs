//! The last three seconds of the people in front of the wall, kept as a fixed ring of small
//! pictures in memory: for every fourth pixel how far the edge of the nearest person's shadow
//! is, and who that is. Never the camera's picture, never on disk; it goes with the effect.
//!
//! An edge that is known by its distance can be drawn sharp at any size, and between two
//! pictures of a slow camera it glides instead of jumping.

use crate::image::Gray;

/// Frame pixels to a cell of the small pictures, each way.
pub(super) const CELL: usize = 4;
/// The most people told apart.
pub(super) const MOST_PEOPLE: usize = 4;
/// How far back the ring reaches at any frame rate, in seconds.
pub(super) const KEEPS: f32 = 2.7;
/// The pictures in the ring.
const SLOTS: usize = 60;
/// The least time between two pictures (`SLOTS` of them are a little over [`KEEPS`]).
const TICK: f32 = 0.046;
/// The most: a picture is kept this often while nothing changes.
const STILL_TICK: f32 = 0.2;
/// Distances are kept up to this many cells.
const FAR: f32 = 15.0;
/// A cell, in the ring's whole numbers.
const UNIT: f32 = 256.0;
/// No person: in the ring's names.
const NOBODY: u8 = u8::MAX;
/// The smallest shadow taken for a person or a hand, as a share of the frame.
const SMALLEST: f32 = 0.0015;
/// Somebody who is gone from one picture to the next is believed gone after this long: a
/// picture the camera drops takes nobody off the wall.
const BELIEVE: f32 = 0.2;
/// The most separate shadows looked at in one picture.
const BLOBS: usize = 32;
/// The share of what moved, from the top down, that is the hand.
const HAND: f32 = 0.22;
/// Steps of the index into the ring's ages, a second.
const INDEX: f32 = 32.0;

/// Where one person was in one picture, in the frame's pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Stand {
    /// Seen in the last few seconds.
    pub known: bool,
    /// In this very picture.
    pub here: bool,
    /// The middle.
    pub x: f32,
    /// The lowest point, eased.
    pub foot: f32,
    /// The highest point.
    pub top: f32,
    /// How wide, eased.
    pub wide: f32,
    /// How high the hand that moves is, drawn a little larger than life.
    pub hand: f32,
    /// How much moves, 0 to 1.
    pub stir: f32,
    /// The middle height of that hand over some seconds.
    rest: f32,
    /// Seconds since last seen.
    gone: f32,
}

/// A moment of the past, between two pictures of the ring.
#[derive(Debug, Clone, Copy)]
pub(super) struct When {
    a: usize,
    b: usize,
    k: f32,
}

/// One connected shadow, or several that belong to one person.
#[derive(Debug, Clone, Copy, Default)]
struct Blob {
    cells: u32,
    sum_x: f32,
    x: [u32; 2],
    y: [u32; 2],
    /// The blob it was joined to; itself when none.
    into: usize,
}

/// The ring, and what making its next picture needs. Nothing is allocated once it is made.
#[derive(Debug, Clone)]
pub(super) struct Past {
    pub cols: usize,
    pub rows: usize,
    width: usize,
    height: usize,
    clock: f64,
    /// `SLOTS` pictures of distances, one after another.
    edges: Vec<i16>,
    /// The same of who is nearest.
    names: Vec<u8>,
    at: [f64; SLOTS],
    blank: [bool; SLOTS],
    stands: [[Stand; MOST_PEOPLE]; SLOTS],
    newest: usize,
    filled: usize,
    /// How long ago each picture was, the newest first.
    ages: [f32; SLOTS],
    /// The picture to start looking from, for each step of [`INDEX`].
    index: [u8; 96],
    /// How much of each cell is in shadow, 0 to 255.
    cover: Vec<u8>,
    /// Which blob each cell is of (0 none), then who.
    blob: Vec<u8>,
    /// The cells that were in shadow in the last picture.
    was: Vec<bool>,
    stack: Vec<u32>,
    /// Distances to the shadows and to the clear, with a cell of margin all round.
    out: Vec<f32>,
    inside: Vec<f32>,
    near: Vec<u8>,
    print: u64,
    changed: f64,
    doubt: f32,
    area: u32,
    /// How old the newest slice is: enough to glide over the camera's own pace.
    lag: f32,
}

impl Past {
    pub fn new(width: u32, height: u32) -> Self {
        let (width, height) = (width as usize, height as usize);
        let (cols, rows) = (width.div_ceil(CELL), height.div_ceil(CELL));
        let (n, wide) = (cols * rows, (cols + 2) * (rows + 2));
        Self {
            cols,
            rows,
            width,
            height,
            clock: 0.0,
            edges: vec![(FAR * UNIT) as i16; n * SLOTS],
            names: vec![NOBODY; n * SLOTS],
            at: [0.0; SLOTS],
            blank: [true; SLOTS],
            stands: [[Stand::default(); MOST_PEOPLE]; SLOTS],
            newest: 0,
            filled: 0,
            ages: [0.0; SLOTS],
            index: [0; 96],
            cover: vec![0; n],
            blob: vec![0; n],
            was: vec![false; n],
            stack: Vec::with_capacity(n),
            out: vec![0.0; wide],
            inside: vec![0.0; wide],
            near: vec![NOBODY; wide],
            print: 0,
            changed: 0.0,
            doubt: 0.0,
            area: 0,
            lag: 0.1,
        }
    }

    /// How far behind now the newest slice is, in seconds.
    pub fn lag(&self) -> f32 {
        self.lag
    }

    /// The bytes it holds, the same for as long as it lives.
    pub fn capacity(&self) -> usize {
        self.edges.capacity() * 2
            + self.names.capacity()
            + self.cover.capacity()
            + self.blob.capacity()
            + self.was.capacity()
            + self.near.capacity()
            + (self.stack.capacity() + self.out.capacity() + self.inside.capacity()) * 4
    }

    /// Whether anybody is in any picture still kept within [`KEEPS`] seconds.
    pub fn anybody(&self) -> bool {
        (0..self.filled).any(|i| self.ages[i] <= KEEPS && !self.blank[self.slot(i)])
    }

    /// Whether anybody is in the newest one.
    pub fn company(&self) -> bool {
        self.filled > 0 && !self.blank[self.newest]
    }

    fn slot(&self, back: usize) -> usize {
        (self.newest + SLOTS - back) % SLOTS
    }

    /// Moves `dt` seconds on and takes in the shadows people cast now (`None`: no camera).
    pub fn take(&mut self, mask: Option<&Gray>, dt: f32) {
        self.clock += f64::from(dt);
        let area = self.read(mask);
        let since = (self.clock - self.at[self.newest]) as f32;
        let print = self.fingerprint();
        let moved = print != self.print;
        let vanished = area * 3 < self.area && self.doubt < BELIEVE;
        if vanished {
            self.doubt += dt.max(1e-3);
        } else {
            self.doubt = 0.0;
            if self.filled == 0 || (moved && since >= TICK) || since >= STILL_TICK {
                if moved {
                    let pace = (self.clock - self.changed) as f32;
                    if pace < 1.0 {
                        self.lag += ((pace * 1.25).clamp(0.08, 0.5) - self.lag) * 0.1;
                    }
                    self.changed = self.clock;
                }
                self.print = print;
                self.area = area;
                self.keep(area, since.clamp(0.0, 1.0));
            }
        }
        self.date();
    }

    /// Fills `cover` from `mask`; how many cells are in shadow.
    fn read(&mut self, mask: Option<&Gray>) -> u32 {
        let Some(mask) = mask else {
            self.cover.fill(0);
            return 0;
        };
        let mut area = 0;
        for row in 0..self.rows {
            let lines = row * CELL..((row + 1) * CELL).min(self.height);
            let mut counts = [0u8; 1024];
            let wide = self.cols.min(counts.len());
            for y in lines.clone() {
                let line = &mask.data[y * self.width..(y + 1) * self.width];
                for (count, px) in counts[..wide].iter_mut().zip(line.chunks(CELL)) {
                    *count += px.iter().map(|v| u8::from(*v > 0)).sum::<u8>();
                }
            }
            for (col, count) in counts[..wide].iter().enumerate() {
                let across = CELL.min(self.width - col * CELL);
                let full = (across * lines.len()).max(1) as u32;
                let share = (u32::from(*count) * 255 / full) as u8;
                self.cover[row * self.cols + col] = share;
                area += u32::from(share > 127);
            }
        }
        area
    }

    /// A number that is another one when the shadows are.
    fn fingerprint(&self) -> u64 {
        self.cover.iter().fold(0xcbf2_9ce4_8422_2325, |h, v| {
            (h ^ u64::from(*v)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// Makes the next picture of the ring from `cover`, `since` seconds after the last.
    fn keep(&mut self, area: u32, since: f32) {
        let last = self.stands[self.newest];
        self.newest = (self.newest + 1) % SLOTS;
        self.filled = (self.filled + 1).min(SLOTS);
        self.at[self.newest] = self.clock;
        let mut stands = last;
        for s in &mut stands {
            s.here = false;
            s.gone += since;
            s.stir *= (-since / 0.5).exp();
            s.known &= s.gone < KEEPS + 0.4;
        }
        let n = self.cols * self.rows;
        let own = self.newest * n..(self.newest + 1) * n;
        if area == 0 {
            if !self.blank[self.newest] {
                self.edges[own.clone()].fill((FAR * UNIT) as i16);
                self.names[own].fill(NOBODY);
            }
            self.blank[self.newest] = true;
            self.was.fill(false);
        } else {
            self.find_people(&mut stands, since);
            self.measure();
            self.settle_down();
            self.blank[self.newest] = false;
        }
        self.stands[self.newest] = stands;
    }

    /// Finds the shadows in `cover`, says whose each is in `blob`, and moves `stands` along.
    fn find_people(&mut self, stands: &mut [Stand; MOST_PEOPLE], since: f32) {
        let mut blobs = [Blob::default(); BLOBS];
        let count = self.label(&mut blobs);
        join(&mut blobs[..count]);
        let least = (SMALLEST * (self.cols * self.rows) as f32).max(2.0) as u32;
        let mut order: [usize; BLOBS] = std::array::from_fn(|i| i);
        order[..count].sort_unstable_by_key(|&i| std::cmp::Reverse(blobs[i].cells));
        let mut whose = [NOBODY; BLOBS];
        let mut taken = [false; MOST_PEOPLE];
        let big = |i: &&usize| blobs[**i].into == **i && blobs[**i].cells >= least;
        for &i in order[..count].iter().filter(big).take(MOST_PEOPLE) {
            let b = blobs[i];
            let x = (b.sum_x / b.cells as f32 + 0.5) * CELL as f32;
            let Some(who) = self.whose(stands, taken, x) else {
                continue;
            };
            taken[who] = true;
            whose[i] = who as u8;
            stand(&mut stands[who], &b, x, since);
        }
        for (i, b) in blobs[..count].iter().enumerate() {
            whose[i] = whose[b.into];
        }
        for cell in &mut self.blob {
            *cell = match *cell {
                0 => NOBODY,
                b => whose.get(usize::from(b) - 1).copied().unwrap_or(NOBODY),
            };
        }
        for (who, s) in stands.iter_mut().enumerate().filter(|(_, s)| s.here) {
            self.find_hand(who as u8, s, since);
        }
        for (was, v) in self.was.iter_mut().zip(&self.cover) {
            *was = *v > 127;
        }
    }

    /// Marks each connected shadow of `cover` in `blob`, from 1 on; how many there are.
    fn label(&mut self, blobs: &mut [Blob; BLOBS]) -> usize {
        let (cols, rows) = (self.cols, self.rows);
        self.blob.fill(0);
        let mut count = 0;
        for start in 0..cols * rows {
            if self.cover[start] <= 127 || self.blob[start] != 0 || count == BLOBS {
                continue;
            }
            let name = count as u8 + 1;
            let mut b = Blob {
                x: [u32::MAX, 0],
                y: [u32::MAX, 0],
                into: count,
                ..Blob::default()
            };
            self.stack.clear();
            self.stack.push(start as u32);
            self.blob[start] = name;
            while let Some(i) = self.stack.pop() {
                let i = i as usize;
                let (x, y) = (i % cols, i / cols);
                b.cells += 1;
                b.sum_x += x as f32;
                b.x = [b.x[0].min(x as u32), b.x[1].max(x as u32)];
                b.y = [b.y[0].min(y as u32), b.y[1].max(y as u32)];
                let beside = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < cols).then_some(i + 1),
                    (y > 0).then(|| i - cols),
                    (y + 1 < rows).then_some(i + cols),
                ];
                for j in beside.into_iter().flatten() {
                    if self.cover[j] > 127 && self.blob[j] == 0 {
                        self.blob[j] = name;
                        self.stack.push(j as u32);
                    }
                }
            }
            blobs[count] = b;
            count += 1;
        }
        count
    }

    /// Who the shadow in the middle of `x` is: the nearest person of the last picture, else a
    /// place nobody has had for as long as the ring remembers. `None` with none free.
    fn whose(&self, stands: &[Stand], taken: [bool; MOST_PEOPLE], x: f32) -> Option<usize> {
        let near = self.width as f32 * 0.25;
        let far = |i: &usize| (stands[*i].x - x).abs();
        (0..MOST_PEOPLE)
            .filter(|i| !taken[*i] && stands[*i].known && far(i) < near)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .or_else(|| (0..MOST_PEOPLE).find(|i| !taken[*i] && !stands[*i].known))
    }

    /// Where the highest thing of `who` that moved since the last picture is, and how much
    /// moved.
    fn find_hand(&self, who: u8, s: &mut Stand, since: f32) {
        let mut moved = [0u32; 512];
        let mut all = 0;
        for (row, count) in moved.iter_mut().enumerate().take(self.rows) {
            let at = row * self.cols;
            for i in at..at + self.cols {
                let now = self.blob[i] == who && self.cover[i] > 127;
                *count += u32::from(now && !self.was[i]);
            }
            all += *count;
        }
        let scale = (self.cols * self.rows) as f32;
        if all as f32 > scale * 0.0002 {
            let (mut seen, mut sum) = (0, 0.0);
            for (row, count) in moved.iter().enumerate().take(self.rows) {
                seen += count;
                sum += *count as f32 * (row as f32 + 0.5);
                if seen as f32 >= all as f32 * HAND {
                    break;
                }
            }
            let y = sum / seen.max(1) as f32 * CELL as f32;
            let tall = self.height as f32;
            // Before the first swing is over, the middle is not known: go with the hand.
            let rest = if s.rest > 0.0 { s.rest } else { y };
            s.rest = rest + (y - rest) * (1.0 - (-since / 2.0).exp());
            let wide = s.rest + (y - s.rest) * 1.7 - tall * 0.04;
            let to = wide.clamp(tall * 0.08, tall * 0.8);
            let k = 1.0 - (-since / 0.06).exp();
            s.hand = if s.hand > 0.0 {
                s.hand + (to - s.hand) * k
            } else {
                to
            };
            let much = (all as f32 / (scale * 0.0015)).min(1.0);
            s.stir += (much - s.stir).max(0.0) * (1.0 - (-since / 0.12).exp());
        }
        if s.hand <= 0.0 {
            s.hand = s.top;
        }
    }

    /// How far every cell is from the edge of a shadow, both ways, and whose is nearest.
    fn measure(&mut self) {
        let (cols, rows, pad) = (self.cols, self.rows, self.cols + 2);
        let big = (cols + rows) as f32;
        self.out.fill(big);
        self.inside.fill(big);
        self.near.fill(NOBODY);
        for y in 0..rows {
            for x in 0..cols {
                let (i, p) = (y * cols + x, (y + 1) * pad + x + 1);
                if self.cover[i] > 127 {
                    self.out[p] = 0.0;
                    self.near[p] = self.blob[i];
                } else {
                    self.inside[p] = 0.0;
                }
            }
        }
        spread(&mut self.out, Some(&mut self.near), cols, rows);
        spread(&mut self.inside, None, cols, rows);
        for y in 0..rows {
            for x in 0..cols {
                let (i, p) = (y * cols + x, (y + 1) * pad + x + 1);
                let far = if self.cover[i] > 127 {
                    0.5 - self.inside[p]
                } else {
                    self.out[p] - 0.5
                };
                // On the edge itself how much of the cell is covered says it best.
                self.out[p] = if far.abs() < 1.0 {
                    0.5 - f32::from(self.cover[i]) / 255.0
                } else {
                    far.clamp(-FAR, FAR)
                };
            }
        }
    }

    /// Smooths the distances into the newest picture, so an edge has no steps in it.
    fn settle_down(&mut self) {
        let (cols, rows, pad) = (self.cols, self.rows, self.cols + 2);
        let from = self.newest * cols * rows;
        for y in 0..rows {
            let line = |y: usize| (y + 1) * pad;
            let lines = [
                line(y.saturating_sub(1)),
                line(y),
                line((y + 1).min(rows - 1)),
            ];
            for x in 0..cols {
                let across = [x.saturating_sub(1) + 1, x + 1, (x + 1).min(cols - 1) + 1];
                let sum: f32 = lines
                    .iter()
                    .zip([1.0, 2.0, 1.0])
                    .map(|(l, k)| {
                        let v = |i: usize| self.out[l + across[i]];
                        k * (v(0) + 2.0 * v(1) + v(2))
                    })
                    .sum();
                let i = from + y * cols + x;
                self.edges[i] = (sum / 16.0 * UNIT) as i16;
                self.names[i] = self.near[lines[1] + across[1]];
            }
        }
    }

    /// Works out how long ago every picture was, and the index into that.
    fn date(&mut self) {
        for i in 0..self.filled {
            self.ages[i] = (self.clock - self.at[self.slot(i)]) as f32;
        }
        let mut i = 0;
        for (step, at) in self.index.iter_mut().enumerate() {
            while i + 1 < self.filled && self.ages[i + 1] <= step as f32 / INDEX {
                i += 1;
            }
            *at = i as u8;
        }
    }

    /// The moment `ago` seconds back: the newest picture for one still to come, the oldest for
    /// one before them all.
    #[inline]
    pub fn when(&self, ago: f32) -> When {
        let last = self.filled.saturating_sub(1);
        let step = ((ago * INDEX) as usize).min(self.index.len() - 1);
        let mut i = usize::from(self.index[step]);
        while i < last && self.ages[i + 1] < ago {
            i += 1;
        }
        let j = (i + 1).min(last);
        let span = self.ages[j] - self.ages[i];
        let k = if span > 1e-4 {
            ((ago - self.ages[i]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        When {
            a: self.slot(i),
            b: self.slot(j),
            k,
        }
    }

    /// How far, in pixels, `(x, y)` was from the edge of the nearest shadow then: less than 0
    /// inside one.
    #[inline]
    pub fn edge(&self, w: When, x: f32, y: f32) -> f32 {
        if self.cols < 2 || self.rows < 2 {
            return FAR * CELL as f32;
        }
        let cell = CELL as f32;
        let gx = (x / cell - 0.5).clamp(0.0, self.cols as f32 - 1.001);
        let gy = (y / cell - 0.5).clamp(0.0, self.rows as f32 - 1.001);
        let (i, j) = (gx as usize, gy as usize);
        let (fx, fy) = (gx - i as f32, gy - j as f32);
        let n = self.cols * self.rows;
        let at = |slot: usize| {
            let p = slot * n + j * self.cols + i;
            let v = |q: usize| f32::from(self.edges[q]);
            let top = v(p) + (v(p + 1) - v(p)) * fx;
            let q = p + self.cols;
            let low = v(q) + (v(q + 1) - v(q)) * fx;
            top + (low - top) * fy
        };
        let a = at(w.a);
        let v = if w.k > 0.0 {
            a + (at(w.b) - a) * w.k
        } else {
            a
        };
        // Off the picture a shadow does not go on for ever.
        let off = (-x).max(x - self.width as f32).max(0.0);
        v * (cell / UNIT) + off
    }

    /// Who was nearest `(x, y)` then.
    #[inline]
    pub fn name(&self, w: When, x: f32, y: f32) -> u8 {
        let slot = if w.k < 0.5 { w.a } else { w.b };
        let col = (x.max(0.0) as usize / CELL).min(self.cols.saturating_sub(1));
        let row = (y.max(0.0) as usize / CELL).min(self.rows.saturating_sub(1));
        self.names[slot * self.cols * self.rows + row * self.cols + col]
    }

    /// Where `who` was then: known in both pictures, it is between the two.
    pub fn stand(&self, w: When, who: usize) -> Stand {
        let (a, b) = (self.stands[w.a][who], self.stands[w.b][who]);
        if !a.known || !b.known {
            return if a.known { a } else { b };
        }
        let mix = |p: f32, q: f32| p + (q - p) * w.k;
        Stand {
            x: mix(a.x, b.x),
            foot: mix(a.foot, b.foot),
            top: mix(a.top, b.top),
            wide: mix(a.wide, b.wide),
            hand: mix(a.hand, b.hand),
            stir: mix(a.stir, b.stir),
            ..a
        }
    }

    /// Where the middle of `who` was then.
    #[inline]
    pub fn middle(&self, w: When, who: usize) -> f32 {
        let (a, b) = (&self.stands[w.a][who], &self.stands[w.b][who]);
        match (a.known, b.known) {
            (true, true) => a.x + (b.x - a.x) * w.k,
            (true, false) => a.x,
            _ => b.x,
        }
    }

    /// The highest `who` reached and the lowest, over all the ring keeps; `None` when they are
    /// in none of it.
    pub fn span(&self, who: usize) -> Option<(f32, f32)> {
        let here = (0..self.filled)
            .map(|i| self.stands[self.slot(i)][who])
            .filter(|s| s.here);
        here.fold(None, |span: Option<(f32, f32)>, s| {
            let (top, foot) = span.unwrap_or((s.top, s.foot));
            Some((top.min(s.top), foot.max(s.foot)))
        })
    }
}

/// Joins the shadows that stand over one another: an arm the camera sees apart from its body.
fn join(blobs: &mut [Blob]) {
    for i in 0..blobs.len() {
        for j in 0..i {
            let (a, b) = (blobs[i], blobs[j]);
            let root = blobs[j].into;
            if a.x[0] > b.x[1] + 1 || b.x[0] > a.x[1] + 1 || a.into == root {
                continue;
            }
            let (from, keep) = (blobs[a.into], blobs[root]);
            blobs[root] = Blob {
                cells: from.cells + keep.cells,
                sum_x: from.sum_x + keep.sum_x,
                x: [from.x[0].min(keep.x[0]), from.x[1].max(keep.x[1])],
                y: [from.y[0].min(keep.y[0]), from.y[1].max(keep.y[1])],
                into: root,
            };
            let old = a.into;
            for b in blobs.iter_mut().filter(|b| b.into == old) {
                b.into = root;
            }
        }
    }
}

/// Moves `s` to where the shadow `b` with its middle at `x` is.
fn stand(s: &mut Stand, b: &Blob, x: f32, since: f32) {
    let cell = CELL as f32;
    let wide = (b.x[1] - b.x[0] + 1) as f32 * cell;
    let foot = (b.y[1] + 1) as f32 * cell;
    let top = b.y[0] as f32 * cell;
    if s.known {
        let k = 1.0 - (-since / 0.6).exp();
        s.wide += (wide - s.wide) * k;
        s.foot += (foot - s.foot) * k;
        s.x += (x - s.x) * (1.0 - (-since / 0.05).exp());
    } else {
        *s = Stand {
            x,
            foot,
            wide,
            ..Stand::default()
        };
    }
    s.top = top;
    s.known = true;
    s.here = true;
    s.gone = 0.0;
}

/// Spreads distances outward from the zeros of `d` (a grid of `cols` by `rows` with a cell of
/// margin), and with them the names of what is nearest.
fn spread(d: &mut [f32], mut names: Option<&mut Vec<u8>>, cols: usize, rows: usize) {
    use std::f32::consts::SQRT_2;
    let pad = cols + 2;
    let mut visit = |p: usize, from: [(usize, f32); 4]| {
        for (q, step) in from {
            if d[q] + step < d[p] {
                d[p] = d[q] + step;
                if let Some(names) = names.as_deref_mut() {
                    names[p] = names[q];
                }
            }
        }
    };
    for y in 1..=rows {
        for x in 1..=cols {
            let p = y * pad + x;
            let up = p - pad;
            visit(
                p,
                [(p - 1, 1.0), (up, 1.0), (up - 1, SQRT_2), (up + 1, SQRT_2)],
            );
        }
    }
    for y in (1..=rows).rev() {
        for x in (1..=cols).rev() {
            let p = y * pad + x;
            let low = p + pad;
            visit(
                p,
                [
                    (p + 1, 1.0),
                    (low, 1.0),
                    (low - 1, SQRT_2),
                    (low + 1, SQRT_2),
                ],
            );
        }
    }
}
