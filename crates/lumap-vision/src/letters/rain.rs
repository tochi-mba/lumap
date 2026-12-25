//! Letters: a poem that rains on the room. Its words come one after another, letter by letter,
//! each letter falling to its own place on one of the room's ledges, so a word stands there
//! whole and never on top of another. When its last letter lands the word flares up and lights
//! the ledge; after a while it lets go and falls away. Small far letters fall behind them all.
//!
//! Loose letters fall too, and land on anyone standing in the light: they shoulder each other
//! aside there, ride a shadow up and drop when it moves away. A lamp pushes letters about and
//! colours those near it; a pull of its trigger blows them away, and what stood on a ledge
//! finds its way back. On the beat every letter hops.
//!
//! Every sixteen to twenty-four seconds, on the bar when music plays, the letters in the air
//! are called: they fly together and write a whole line large across the wall, light runs
//! through it, and it bursts.

use super::face::{Draw, Face};
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};
use crate::room_fx::fx_kit::{light_edges_near, swell, Afterglow, BigMoments};
use crate::room_fx::light_kit::{unit, Drive, Rng};
use crate::room_fx::lines::{bit, dist, lamp_tone, mixed, room_lines, turned, Ears, Heard};
use crate::room_fx::{apply_clutter_mask, Lamps};
use crate::{Gray, Rgba};

/// The rain's step of time: a frame of any length is cut into steps this long.
const STEP: f32 = 1.0 / 120.0;
/// How tall a letter on a ledge is, as a share of the frame's height, and the small far ones as
/// a share of that.
const CAP: f32 = 1.0 / 16.0;
const FAR: f32 = 0.5;
/// The most letters at once, the far ones apart, and the most of those that are loose.
const MOST: usize = 200;
const MOST_FAR: usize = 46;
const MOST_LOOSE: usize = 40;
/// Seconds between one letter of a word and the next, one word and the next, one loose letter
/// and the next.
const LETTER_EVERY: f32 = 0.11;
const WORD_EVERY: f32 = 1.3;
const LOOSE_EVERY: f32 = 0.55;
/// How long a whole word stands before it lets go, in seconds: at least, and as much again at
/// most.
const STANDS: (f32, f32) = (5.0, 3.0);
/// Rows a rising shadow lifts a letter in one step.
const LIFT: usize = 2;
/// The least and most seconds between two calls, how long the line stands before it bursts,
/// and the most letters it has.
const CALL_EVERY: (f32, f32) = (16.0, 24.0);
const CALL_LASTS: f32 = 4.4;
const CALL_MOST: usize = 42;
/// How long the letters take to fly together, in seconds.
const CALL_FLIES: f32 = 1.35;

/// What a letter is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doing {
    /// Falling, by itself: anyone standing in the light catches it.
    Loose,
    /// Lying on somebody's shadow.
    Caught,
    /// On its way down to its place in a word.
    Sent,
    /// In its place on a ledge.
    Home,
    /// In the line written across the wall, or on its way there.
    Called,
    /// Falling out of the picture, going dark.
    Gone,
}

#[derive(Debug, Clone, Copy)]
struct Drop {
    letter: usize,
    /// The top left of its box, in pixels.
    p: [f32; 2],
    v: [f32; 2],
    /// How fast it falls by itself.
    fall: f32,
    cap: f32,
    tilt: f32,
    spin: f32,
    doing: Doing,
    /// Where it belongs, and how tall it is there.
    home: ([f32; 2], f32),
    /// The word it is a letter of.
    word: u32,
    /// Seconds until it sets off, for one that is called.
    wait: f32,
    /// How brightly it flares, dying away.
    flare: f32,
    /// How much light it still has.
    life: f32,
    tone: [f32; 3],
    /// How much of `tone`, a lamp's colour, is on it.
    tinted: f32,
    shade: f32,
}

/// A place level enough to stand a word on.
#[derive(Debug, Clone, Copy)]
struct Shelf {
    x0: f32,
    x1: f32,
    y: f32,
}

/// A word on its way to a ledge, or on it.
#[derive(Debug, Clone, Copy)]
struct Word {
    id: u32,
    x0: f32,
    x1: f32,
    letters: usize,
    /// How many have been let go so far.
    sent: usize,
    /// Which word of the text it is.
    of: usize,
    y: f32,
    next: f32,
    /// Seconds since it was whole; less than 0 before.
    whole: f32,
    stands: f32,
}

/// A small letter far behind.
#[derive(Debug, Clone, Copy)]
struct Speck {
    letter: usize,
    p: [f32; 2],
    fall: f32,
    sway: f32,
}

/// The rain of one text in one room. Made once per scan and text.
#[derive(Debug, Clone)]
pub struct LetterRain {
    w: u32,
    h: u32,
    face: Face,
    lines: RoomFields,
    /// Where light is allowed: the line across the wall is written clear of the clutter.
    keep: Field,
    /// The text's words, as letters of the face.
    words: Vec<Vec<usize>>,
    shelves: Vec<Shelf>,
    /// The shelves are its own: the room has no ledge.
    floating: bool,
    drops: Vec<Drop>,
    standing: Vec<Word>,
    specks: Vec<Speck>,
    next_word: usize,
    next_id: u32,
    /// Where the next line across the wall starts, in words.
    next_line: usize,
    word_wait: f32,
    loose_wait: f32,
    carry: f32,
    /// Seconds since the letters were called; more than [`CALL_LASTS`] when they are free.
    called: f32,
    clock: f32,
    ears: Ears,
    moments: BigMoments,
    smear: Afterglow,
    bloom: Bloom,
    strikes: u32,
    rng: Rng,
}

/// How tall the capitals are in a frame `h` pixels tall: far, on a ledge, and in the line
/// across the wall at most.
fn caps(h: u32) -> [f32; 3] {
    let cap = (h as f32 * CAP).max(7.0);
    [cap * FAR, cap, cap * 2.6]
}

impl LetterRain {
    /// A rain of `text` over the room of `fields`, its letters drawn by `draw`, landing on the
    /// ledges in `room` (anything above zero is solid; `None` for a room not scanned), seeded
    /// with `seed`. Marks without a shape are left out.
    #[must_use]
    pub fn new(
        fields: &RoomFields,
        room: Option<&Gray>,
        text: &str,
        draw: Draw<'_>,
        seed: u32,
    ) -> Self {
        let (w, h) = (fields.width, fields.height);
        let text = text.to_uppercase();
        let sizes = caps(h);
        let face = Face::new(&text, &sizes, draw);
        let words: Vec<Vec<usize>> = text
            .split_whitespace()
            .map(|word| word.chars().filter_map(|c| face.find(c)).collect())
            .filter(|word: &Vec<usize>| !word.is_empty())
            .collect();
        let fits = |g: &&Gray| g.width == w && g.height == h && g.is_consistent();
        let mut shelves = room
            .filter(fits)
            .map_or_else(Vec::new, |g| shelves_in(g, sizes[1]));
        let floating = shelves.is_empty();
        if floating {
            shelves = [0.36, 0.52, 0.68, 0.84]
                .map(|y| Shelf {
                    x0: w as f32 * 0.08,
                    x1: w as f32 * 0.92,
                    y: h as f32 * y,
                })
                .to_vec();
        }
        let mut rng = Rng::new(seed);
        let count: usize = words.iter().map(Vec::len).sum();
        let mut specks = Vec::new();
        for _ in 0..if count > 0 { MOST_FAR } else { 0 } {
            let word = &words[rng.below(words.len())];
            specks.push(Speck {
                letter: word[rng.below(word.len())],
                p: [rng.unit() * w as f32, rng.unit() * h as f32],
                fall: h as f32 * (0.05 + 0.06 * rng.unit()),
                sway: rng.unit() * 6.3,
            });
        }
        Self {
            w,
            h,
            face,
            lines: room_lines(fields, |w, h, _| Gray::new(w, h), seed).0,
            keep: fields.clutter_keep.clone(),
            words,
            shelves,
            floating,
            drops: Vec::with_capacity(MOST),
            standing: Vec::new(),
            specks,
            next_word: 0,
            next_id: 1,
            next_line: 0,
            word_wait: 0.0,
            loose_wait: 0.0,
            carry: 0.0,
            called: f32::INFINITY,
            clock: 0.0,
            ears: Ears::default(),
            moments: BigMoments::new(u64::from(seed) + 0x1e7, CALL_EVERY.0, CALL_EVERY.1),
            smear: Afterglow::new(w, h),
            bloom: Bloom::default(),
            strikes: 0,
            rng,
        }
    }

    /// How many letters are falling, standing or lying, the far ones left out.
    #[must_use]
    pub fn len(&self) -> usize {
        self.drops.len()
    }

    /// Whether there is no letter but the far ones.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.drops.is_empty()
    }

    /// Whether the room gave no ledge, so words stand on rows of their own.
    #[must_use]
    pub fn floating(&self) -> bool {
        self.floating
    }

    /// The words that stand whole, with the left, the right and the foot of each in pixels.
    #[must_use]
    pub fn whole_words(&self) -> Vec<(String, [f32; 3])> {
        let whole = self.standing.iter().filter(|w| w.whole >= 0.0);
        whole
            .map(|w| {
                let letters = self.words[w.of].iter();
                let text = letters.filter_map(|l| self.face.char_of(*l)).collect();
                (text, [w.x0, w.x1, w.y])
            })
            .collect()
    }

    /// The letters lying on somebody's shadow: the left and the foot of each, in pixels.
    pub fn caught(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let lying = self.drops.iter().filter(|d| d.doing == Doing::Caught);
        lying.map(|d| [d.p[0], d.p[1] + d.cap])
    }

    /// Whether the letters are writing a line across the wall.
    #[must_use]
    pub fn writing(&self) -> bool {
        self.called < CALL_LASTS
    }

    /// Which lamps blew letters away since this was last asked, cleared by asking: bit `n` is
    /// the lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    fn cap(&self) -> f32 {
        caps(self.h)[1]
    }

    /// How wide `word` is with capitals `cap` pixels tall.
    fn width(&self, word: &[usize], cap: f32) -> f32 {
        word.iter().map(|l| self.face.advance(*l, cap)).sum()
    }

    /// A letter above the picture at `x`, about to fall.
    fn fresh(&mut self, letter: usize, x: f32, doing: Doing) -> Drop {
        let cap = self.cap();
        let tall = self.h as f32;
        Drop {
            letter,
            p: [x, -cap * 1.4],
            v: [0.0, tall * 0.2],
            fall: tall * (0.3 + 0.12 * self.rng.unit()),
            cap,
            tilt: 0.5 * self.rng.signed(),
            spin: 0.8 * self.rng.signed(),
            doing,
            home: ([x, 0.0], cap),
            word: 0,
            wait: 0.0,
            flare: 0.0,
            life: 1.0,
            tone: [1.0; 3],
            tinted: 0.0,
            shade: 0.03 * self.rng.signed(),
        }
    }

    /// Finds the next word a free place on a ledge and starts it.
    fn start_word(&mut self) {
        let of = self.next_word % self.words.len();
        let cap = self.cap();
        let wide = self.width(&self.words[of], cap);
        let gap = cap * 0.6;
        for _ in 0..10 {
            let shelf = self.shelves[self.rng.below(self.shelves.len())];
            let room = shelf.x1 - shelf.x0 - wide;
            if room < 0.0 {
                continue;
            }
            let x0 = shelf.x0 + room * self.rng.unit();
            let free = self.standing.iter().all(|w| {
                let level = (w.y - shelf.y).abs() < cap * 1.3;
                !level || w.x1 + gap < x0 || w.x0 - gap > x0 + wide
            });
            if free {
                self.standing.push(Word {
                    id: self.next_id,
                    x0,
                    x1: x0 + wide,
                    letters: self.words[of].len(),
                    sent: 0,
                    of,
                    y: shelf.y,
                    next: 0.0,
                    whole: -1.0,
                    stands: STANDS.0 + STANDS.1 * self.rng.unit(),
                });
                self.next_id = self.next_id.wrapping_add(1).max(1);
                self.next_word = self.next_word.wrapping_add(1);
                return;
            }
        }
        // A word no ledge has room for waits for the next line across the wall.
        let widest = self.shelves.iter().map(|s| s.x1 - s.x0).fold(0.0, f32::max);
        if wide > widest {
            self.next_word = self.next_word.wrapping_add(1);
        }
    }

    /// Lets letters go: words, then loose ones, while nothing is being written.
    fn let_go(&mut self, dt: f32, busy: f32) {
        if self.words.is_empty() || self.writing() {
            return;
        }
        self.word_wait -= dt * busy;
        if self.word_wait <= 0.0 {
            self.word_wait = WORD_EVERY;
            self.start_word();
        }
        for k in 0..self.standing.len() {
            let mut word = self.standing[k];
            word.next -= dt;
            if word.sent < word.letters && word.next <= 0.0 && self.drops.len() < MOST {
                let letter = self.words[word.of][word.sent];
                let before = self.width(&self.words[word.of][..word.sent], self.cap());
                let x = word.x0 + before;
                let mut d = self.fresh(letter, x, Doing::Sent);
                d.home = ([x, word.y - d.cap], d.cap);
                d.word = word.id;
                self.drops.push(d);
                word.sent += 1;
                word.next = LETTER_EVERY * (0.7 + 0.6 * self.rng.unit());
            }
            self.standing[k] = word;
        }
        self.loose_wait -= dt * busy;
        let loose = |d: &&Drop| matches!(d.doing, Doing::Loose | Doing::Caught);
        if self.loose_wait <= 0.0 && self.drops.iter().filter(loose).count() < MOST_LOOSE {
            self.loose_wait = LOOSE_EVERY * (0.6 + 0.8 * self.rng.unit());
            let word = self.rng.below(self.words.len());
            let letter = self.words[word][self.rng.below(self.words[word].len())];
            let room = (self.w as f32 - self.cap()).max(0.0);
            let x = self.rng.unit() * room;
            let d = self.fresh(letter, x, Doing::Loose);
            self.drops.push(d);
        }
    }

    /// Keeps count of the words: one flares when its last letter lands, and lets go in time.
    fn mind_words(&mut self, dt: f32) {
        for k in 0..self.standing.len() {
            let mut word = self.standing[k];
            let own = |d: &&Drop| d.word == word.id;
            let here = self.drops.iter().filter(own);
            let landed = here.filter(|d| d.doing == Doing::Home).count();
            if word.whole < 0.0 {
                if word.sent == word.letters && landed == word.letters {
                    word.whole = 0.0;
                    for d in self.drops.iter_mut().filter(|d| d.word == word.id) {
                        d.flare = 1.0;
                    }
                }
            } else {
                word.whole += dt;
                if word.whole > word.stands {
                    for d in self.drops.iter_mut().filter(|d| d.word == word.id) {
                        d.doing = Doing::Gone;
                        d.word = 0;
                        d.v = [
                            self.h as f32 * 0.06 * self.rng.signed(),
                            -(self.h as f32) * 0.08 * self.rng.unit(),
                        ];
                        d.spin = 3.0 * self.rng.signed();
                    }
                }
            }
            self.standing[k] = word;
        }
        self.standing.retain(|w| w.whole <= w.stands);
    }

    /// The big moment: calls the letters together to write a line across the wall.
    fn call(&mut self) {
        if self.words.is_empty() {
            return;
        }
        // As many whole words, from where the last line stopped, as can be read at a glance.
        let first = self.next_line % self.words.len();
        let mut line: Vec<usize> = Vec::new();
        let mut letters = 0;
        for of in first..self.words.len() {
            letters += self.words[of].len();
            if letters > CALL_MOST && !line.is_empty() {
                break;
            }
            line.push(of);
        }
        self.next_line = (first + line.len()) % self.words.len();
        self.standing.clear();
        self.called = 0.0;
        for d in &mut self.drops {
            d.word = 0;
            if d.doing != Doing::Gone {
                d.doing = Doing::Loose;
            }
        }
        let homes = self.lay_out(&line);
        let count = homes.len().max(1) as f32;
        for (k, (letter, at, cap)) in homes.into_iter().enumerate() {
            // One of its kind already about, else one from out of the dark.
            let free = |d: &Drop| d.letter == letter && d.doing == Doing::Loose;
            let near = |a: &usize, b: &usize| {
                let far = |i: usize| dist(self.drops[i].p, at);
                far(*a).total_cmp(&far(*b))
            };
            let found = (0..self.drops.len())
                .filter(|i| free(&self.drops[*i]))
                .min_by(near);
            let i = if let Some(i) = found {
                i
            } else {
                if self.drops.len() >= MOST {
                    break;
                }
                let x = self.rng.unit() * self.w as f32;
                let mut d = self.fresh(letter, x, Doing::Called);
                d.p[1] = self.rng.unit() * self.h as f32;
                d.life = 0.0;
                self.drops.push(d);
                self.drops.len() - 1
            };
            let turn = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let fast = self.h as f32 * 0.5;
            let d = &mut self.drops[i];
            d.doing = Doing::Called;
            d.home = (at, cap);
            d.wait = 0.45 * k as f32 / count;
            // Off to the side first, so they swirl together.
            let to = [at[0] - d.p[0], at[1] - d.p[1]];
            let far = to[0].hypot(to[1]).max(1.0);
            d.v = [-to[1] / far * fast * turn, to[0] / far * fast * turn];
        }
        for d in &mut self.drops {
            if d.doing == Doing::Loose {
                d.doing = Doing::Gone;
            }
        }
    }

    /// Where every letter of the words `line` stands across the middle of the wall: on as many
    /// rows, and as large, as fills it best.
    fn lay_out(&self, line: &[usize]) -> Vec<(usize, [f32; 2], f32)> {
        let (w, h) = (self.w as f32, self.h as f32);
        let most = caps(self.h)[2];
        let space = |cap: f32| cap * 0.42;
        let rows_at = |cap: f32| {
            let mut rows: Vec<(Vec<usize>, f32)> = Vec::new();
            for &of in line {
                let wide = self.width(&self.words[of], cap);
                match rows.last_mut() {
                    Some((row, long)) if *long + space(cap) + wide <= w * 0.84 => {
                        row.push(of);
                        *long += space(cap) + wide;
                    }
                    _ => rows.push((vec![of], wide)),
                }
            }
            rows
        };
        let mut cap = most;
        let mut rows = rows_at(cap);
        while cap > self.cap() * 0.6 {
            let long = rows.iter().map(|r| r.1).fold(0.0, f32::max);
            if long <= w * 0.84 && rows.len() as f32 * cap * 1.5 <= h * 0.62 {
                break;
            }
            cap *= 0.94;
            rows = rows_at(cap);
        }
        let mut out = Vec::new();
        let step = cap * 1.5;
        for (r, (row, long)) in rows.iter().enumerate() {
            let mut x = (w - long) / 2.0;
            for &of in row {
                for &l in &self.words[of] {
                    out.push((l, [x, r as f32 * step], cap));
                    x += self.face.advance(l, cap);
                }
                x += space(cap);
            }
        }
        let tall = (rows.len() as f32 - 1.0) * step + cap;
        let top = self.clearest(&out, h - tall);
        for (_, at, _) in &mut out {
            at[1] += top;
        }
        out
    }

    /// How far down to write `line` with `room` pixels to spare above and below it: the middle,
    /// or the nearest to it that keeps it off the clutter best.
    fn clearest(&self, line: &[(usize, [f32; 2], f32)], room: f32) -> f32 {
        let dark = |x: f32, y: f32| {
            let (x, y) = (x.max(0.0) as u32, y.max(0.0) as u32);
            let inside = x < self.keep.width && y < self.keep.height;
            inside && self.keep.get(x, y) < 0.5
        };
        let hidden = |top: f32| {
            let of = |(letter, at, cap): &(usize, [f32; 2], f32)| {
                let wide = self.face.advance(*letter, *cap);
                let spots = [(0.2, 0.1), (0.8, 0.1), (0.5, 0.5), (0.2, 0.9), (0.8, 0.9)];
                let hit = |s: &&(f32, f32)| dark(at[0] + wide * s.0, top + at[1] + cap * s.1);
                spots.iter().filter(hit).count()
            };
            line.iter().map(of).sum::<usize>()
        };
        // From the middle outward, up and down in turn; the first of the best wins.
        let tops = (0..9).map(|k: i32| {
            let off = (k + 1) / 2 * if k % 2 == 0 { 1 } else { -1 };
            room.max(0.0) * (0.5 + 0.1 * off as f32)
        });
        tops.min_by_key(|top| hidden(*top)).unwrap_or(room / 2.0)
    }

    /// Lets the line across the wall burst.
    fn burst(&mut self) {
        let (cx, cy) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        for d in &mut self.drops {
            if d.doing != Doing::Called {
                continue;
            }
            let out = [d.p[0] - cx, (d.p[1] - cy) * 1.5];
            let far = out[0].hypot(out[1]).max(1.0);
            let fast = self.h as f32 * (0.5 + 0.7 * self.rng.unit());
            d.v = [out[0] / far * fast, out[1] / far * fast - fast * 0.35];
            d.spin = 6.0 * self.rng.signed();
            d.doing = Doing::Gone;
            d.flare = 1.0;
        }
        self.word_wait = 0.4;
    }

    /// What the lamps do to every letter this frame: colour, and a blow on a pull.
    fn blow(&mut self, lamps: &Lamps, heard: Heard, spare: [f32; 3], dt: f32) {
        let short = self.w.min(self.h) as f32;
        for lamp in lamps.iter() {
            let pulled = heard.from(lamp.number);
            if pulled {
                self.strikes |= bit(lamp.number);
            }
            let rgb = lamp_tone(lamp.rgb, spare);
            for d in &mut self.drops {
                let mid = [d.p[0] + d.cap * 0.35, d.p[1] + d.cap * 0.5];
                let far = dist(mid, lamp.pos);
                let away = if far > 1.0 {
                    [(mid[0] - lamp.pos[0]) / far, (mid[1] - lamp.pos[1]) / far]
                } else {
                    [0.0, -1.0]
                };
                let near = unit(1.0 - far / (short * 0.42));
                if near > 0.0 {
                    if near > d.tinted {
                        d.tone = rgb;
                    }
                    d.tinted = d.tinted.max(unit(near * 1.8));
                    // One on its way to its place leans aside, and still gets there.
                    let light = if d.doing == Doing::Sent { 0.22 } else { 1.0 };
                    let push = light * short * (4.2 + 4.0 * unit(lamp.held)) * near * near * dt;
                    d.v = [d.v[0] + away[0] * push, d.v[1] + away[1] * push];
                }
                let blown = unit(1.0 - far / (short * 0.75));
                if pulled && blown > 0.0 {
                    let push = short * (0.5 + 1.6 * blown);
                    d.v = [
                        d.v[0] + away[0] * push,
                        d.v[1] + away[1] * push - short * 0.3 * blown,
                    ];
                    d.spin += 5.0 * blown * away[0];
                    (d.tone, d.tinted, d.flare) = (rgb, 1.0, d.flare.max(blown));
                    if d.doing == Doing::Caught {
                        d.doing = Doing::Loose;
                    } else if d.doing == Doing::Home {
                        d.doing = Doing::Sent;
                    }
                }
            }
        }
    }

    /// Letters that lie on the same shadow shoulder each other aside.
    fn shoulder(&mut self) {
        for i in 0..self.drops.len() {
            if self.drops[i].doing != Doing::Caught {
                continue;
            }
            for k in i + 1..self.drops.len() {
                let (a, b) = (self.drops[i], self.drops[k]);
                let level = (a.p[1] - b.p[1]).abs() < a.cap * 0.85;
                if b.doing != Doing::Caught || !level {
                    continue;
                }
                let left = if a.p[0] <= b.p[0] { a } else { b };
                let need = self.face.advance(left.letter, left.cap) - (a.p[0] - b.p[0]).abs();
                if need > 0.0 {
                    let by = need.min(1.0) * if a.p[0] <= b.p[0] { 0.5 } else { -0.5 };
                    self.drops[i].p[0] -= by;
                    self.drops[k].p[0] += by;
                }
            }
        }
    }

    /// One step of one letter.
    fn settle(&mut self, i: usize, people: Option<&Gray>) {
        let mut d = self.drops[i];
        let tall = self.h as f32;
        let wide = self.face.advance(d.letter, d.cap).max(1.0);
        let calm = |v: f32, rate: f32| v * (-rate * STEP).exp();
        match d.doing {
            Doing::Loose | Doing::Caught => {
                // A shadow over its foot lifts it, and whatever is under its foot holds it.
                let foot = |p: [f32; 2]| (p[1] + d.cap).floor() as i64;
                let (left, across) = (d.p[0].floor() as i64, wide as i64);
                let mut lifted = 0;
                while lifted < LIFT && under(people, left, across, foot(d.p) - 1) {
                    d.p[1] -= 1.0;
                    lifted += 1;
                }
                d.v[0] = calm(d.v[0], 1.6);
                d.p[0] += d.v[0] * STEP;
                if d.v[1] >= 0.0 && (lifted > 0 || under(people, left, across, foot(d.p))) {
                    if d.doing == Doing::Loose {
                        d.flare = d.flare.max(0.6);
                    }
                    d.doing = Doing::Caught;
                    d.v = [calm(d.v[0], 12.0), 0.0];
                    d.tilt = calm(d.tilt, 14.0);
                } else {
                    d.doing = Doing::Loose;
                    d.v[1] += (d.fall * 0.7 - d.v[1]) * 3.0 * STEP;
                    // A pixel at a time, so nothing thin is ever fallen through.
                    let mut left_to_go = d.v[1] * STEP;
                    while left_to_go > 0.0 && !under(people, left, across, foot(d.p)) {
                        d.p[1] += left_to_go.min(1.0);
                        left_to_go -= 1.0;
                    }
                    if d.v[1] < 0.0 {
                        d.p[1] += d.v[1] * STEP;
                    }
                }
            }
            Doing::Sent => {
                let left = d.p[0].floor() as i64;
                let foot = (d.p[1] + d.cap).floor() as i64;
                if d.v[1] >= 0.0 && under(people, left, wide as i64, foot) {
                    // Somebody stands in its way: it waits on them.
                    let inside = under(people, left, wide as i64, foot - 1);
                    d.p[1] -= if inside { 1.0 } else { 0.0 };
                    d.v[1] = 0.0;
                } else {
                    d.v[1] += (d.fall - d.v[1]) * 3.0 * STEP;
                    d.p[1] += d.v[1] * STEP;
                }
                let aside = d.home.0[0] - d.p[0];
                d.v[0] += (aside * 30.0 - d.v[0] * 9.0) * STEP;
                d.p[0] += d.v[0] * STEP;
                let low = d.p[1] - d.home.0[1];
                d.tilt = calm(d.tilt, if low > -tall * 0.2 { 9.0 } else { 0.5 });
                if low >= 0.0 && d.v[1] >= 0.0 && aside.abs() < d.cap {
                    d.doing = Doing::Home;
                    d.v[1] *= -0.22;
                    d.flare = d.flare.max(0.7);
                } else if low > d.cap * 2.0 {
                    // Blown below its ledge: back up to it.
                    d.v[1] -= d.fall * 6.0 * STEP;
                }
            }
            Doing::Home | Doing::Called => {
                d.wait -= STEP;
                if d.wait <= 0.0 {
                    let (stiff, damp) = if d.doing == Doing::Home {
                        (190.0, 15.0)
                    } else {
                        (26.0, 7.0)
                    };
                    for k in 0..2 {
                        let pull = (d.home.0[k] - d.p[k]) * stiff - d.v[k] * damp;
                        d.v[k] += pull * STEP;
                    }
                    d.cap += (d.home.1 - d.cap) * 3.5 * STEP;
                    d.tilt = calm(d.tilt, 7.0);
                    d.spin = calm(d.spin, 7.0);
                }
                d.p = [d.p[0] + d.v[0] * STEP, d.p[1] + d.v[1] * STEP];
                d.life = (d.life + 2.5 * STEP).min(1.0);
                if d.doing == Doing::Home && dist(d.p, d.home.0) > d.cap * 1.8 {
                    // Blown clean off: it falls back to its place from above.
                    d.doing = Doing::Sent;
                }
            }
            Doing::Gone => {
                d.v[0] = calm(d.v[0], 0.8);
                d.v[1] += tall * 1.1 * STEP;
                d.p = [d.p[0] + d.v[0] * STEP, d.p[1] + d.v[1] * STEP];
                d.life -= 0.85 * STEP;
            }
        }
        if !matches!(d.doing, Doing::Caught) {
            d.tilt += d.spin * STEP;
            d.spin = calm(d.spin, 0.8);
        }
        self.drops[i] = d;
    }

    /// Moves everything on by `dt` seconds.
    fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        let heard = self.ears.step(drive, dt);
        self.clock = (self.clock + dt) % 3600.0;
        self.smear.fade(dt, 0.16);
        let audio = unit(drive.audio);
        let was = self.called;
        self.called += dt;
        if was < CALL_LASTS && self.called >= CALL_LASTS {
            self.burst();
        }
        let due = self.moments.step(dt, drive.hit());
        let stray = heard.any && heard.pulled == 0;
        if (due || stray) && !self.writing() {
            self.call();
        }
        self.let_go(dt, 0.6 + 0.6 * unit(drive.intensity) + 0.5 * audio);
        if heard.beat {
            let hop = self.h as f32 * (0.16 + 0.34 * audio);
            for d in &mut self.drops {
                if matches!(d.doing, Doing::Home | Doing::Called | Doing::Caught) {
                    d.v[1] -= hop * (0.6 + 0.4 * (d.p[0] * 0.05).sin().abs());
                    d.flare = d.flare.max(0.25 + 0.6 * audio);
                }
            }
        }
        for d in &mut self.drops {
            d.flare *= (-dt / 0.7).exp();
            d.tinted *= (-dt / 0.9).exp();
        }
        let lamps = drive.lamps.within(self.w, self.h);
        self.blow(&lamps, heard, drive.rgb(), dt);
        let people = drive.people_at(self.w, self.h);
        self.carry += dt.min(0.5);
        while self.carry >= STEP {
            self.carry -= STEP;
            for i in 0..self.drops.len() {
                self.settle(i, people);
            }
            self.shoulder();
        }
        self.mind_words(dt);
        let (w, h) = (self.w as f32, self.h as f32);
        self.drops
            .retain(|d| d.life >= 0.0 && d.p[1] < h * 1.1 && d.p[0] > -w && d.p[0] < 2.0 * w);
        for s in &mut self.specks {
            s.p[1] += s.fall * dt;
            if s.p[1] > h {
                s.p = [self.rng.unit() * w, -h * CAP * FAR];
            }
        }
    }

    /// Draws one letter at full size, its flare toward white.
    fn draw(&self, out: &mut Rgba, d: &Drop, rgb: [f32; 3], strength: f32) {
        let own = mixed(turned(rgb, d.shade), d.tone, d.tinted);
        // Light runs along the line across the wall once it stands, and again.
        let along = d.p[0] / self.w.max(1) as f32;
        let run = |from: f32| swell(self.called - from - 0.7 * along, 0.08, 0.3);
        let (sweep, base) = match d.doing {
            Doing::Called => (run(CALL_FLIES).max(run(CALL_FLIES + 1.5)), 0.8),
            Doing::Home => (0.0, 0.84),
            Doing::Caught => (0.0, 0.8),
            Doing::Loose | Doing::Gone => (0.0, 0.45),
            Doing::Sent => (0.0, 0.7),
        };
        let hot = unit(d.flare.max(sweep));
        let a = strength * unit(d.life) * (base + (1.0 - base) * hot);
        let at = [d.p[0], d.p[1]];
        self.face.lay(out, d.letter, at, (d.cap, d.tilt), |k| {
            light::tint(own, a * k, 0.12 + 0.6 * hot)
        });
    }

    /// Moves one frame on and draws it into `out`. `fields` is the scan this was made from (its
    /// clutter is what stays dark).
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        light::begin(out, self.w, self.h);
        if self.w == 0 || self.h == 0 {
            return;
        }
        self.step(drive, drive.step());
        let (rgb, strength) = (drive.rgb(), drive.strength());
        let deep = turned(rgb, -0.08);
        let far = self.cap() * FAR;
        // The far letters hold back while a line is written.
        let back = if self.writing() { 0.09 } else { 0.17 };
        for s in &self.specks {
            let x = s.p[0] + 5.0 * (self.clock * 0.7 + s.sway).sin();
            let tilt = 0.3 * (self.clock * 0.9 + s.sway).sin();
            self.face.lay(out, s.letter, [x, s.p[1]], (far, tilt), |k| {
                light::tint(deep, strength * back * k, 0.0)
            });
        }
        let short = self.w.min(self.h) as f32;
        for d in &self.drops {
            let own = mixed(turned(rgb, d.shade), d.tone, d.tinted);
            if d.v[0].hypot(d.v[1]) > self.h as f32 * 0.12 {
                let a = 0.3 * strength * unit(d.life);
                let shape = (d.cap, d.tilt);
                // Where it is and where it was since the last frame, so the trail has no ribs.
                let far = d.v[0].hypot(d.v[1]) / 30.0;
                let steps = (far / 2.5).ceil().clamp(1.0, 5.0);
                for k in 0..steps as usize {
                    let back = k as f32 / steps / 30.0;
                    let at = [d.p[0] - d.v[0] * back, d.p[1] - d.v[1] * back];
                    self.face.lay(&mut self.smear, d.letter, at, shape, |k| {
                        light::tint(own, a * k, 0.0)
                    });
                }
            }
            if d.doing == Doing::Home && d.flare > 0.15 {
                let [r, g, b] = own;
                let foot = [d.p[0] + d.cap * 0.35, d.p[1] + d.cap];
                let lit = [r, g, b, strength * d.flare];
                light_edges_near(&mut self.smear, &self.lines, foot, lit, short * 0.09, 9.0);
            }
        }
        self.smear.draw(out);
        for d in &self.drops {
            self.draw(out, d, rgb, strength);
        }
        self.bloom.finish(out, 1.0);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }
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

/// The places in `room` a word can stand: level runs of what is solid, long enough for a short
/// word, with room above them for letters `cap` pixels tall. The longest first, none in
/// another's way.
fn shelves_in(room: &Gray, cap: f32) -> Vec<Shelf> {
    const MOST_SHELVES: usize = 16;
    let (w, h) = (i64::from(room.width), i64::from(room.height));
    let solid =
        |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && room.data[(y * w + x) as usize] > 0;
    let least = cap * 1.6;
    let tall = cap.ceil() as i64;
    let mut found: Vec<Shelf> = Vec::new();
    for y in (tall + tall / 2)..h - tall / 4 {
        let (mut start, mut last) = (None, 0);
        for x in 0..=w {
            // A line is let wander a pixel up or down and break for three.
            let on = x < w && (-1..=1).any(|dy| solid(x, y + dy));
            if on {
                start = start.or(Some(x));
                last = x;
            } else if let Some(from) = start.filter(|_| x - last > 3 || x == w) {
                if (last - from) as f32 >= least {
                    found.push(Shelf {
                        x0: from as f32,
                        x1: last as f32 + 1.0,
                        y: y as f32,
                    });
                }
                start = None;
            }
        }
    }
    // Mostly open above: a letter there stands in front of the wall, not across another edge.
    found.retain(|s| {
        let (x0, x1) = (s.x0 as i64, s.x1 as i64);
        let (y0, y1) = (s.y as i64 - tall, s.y as i64 - 3);
        let crossed = (y0..y1)
            .filter(|y| {
                let on = (x0..x1).filter(|x| solid(*x, *y)).count() as f32;
                on > (x1 - x0) as f32 * 0.4
            })
            .count();
        crossed == 0
    });
    found.sort_by(|a, b| (b.x1 - b.x0).total_cmp(&(a.x1 - a.x0)));
    let mut out: Vec<Shelf> = Vec::new();
    for s in found {
        let clear = out
            .iter()
            .all(|o| (o.y - s.y).abs() >= cap * 1.35 || o.x1 <= s.x0 || o.x0 >= s.x1);
        if clear && out.len() < MOST_SHELVES {
            out.push(s);
        }
    }
    out
}

#[cfg(test)]
#[path = "rain_tests.rs"]
mod tests;
