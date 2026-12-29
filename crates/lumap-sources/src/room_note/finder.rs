//! Finds the note in a live sound: a voice, a whistle, a string, the tune of a song.
//!
//! The sound is brought down to about 12 kHz and, about ninety times a second, compared with
//! itself a little later (the normalised square difference of `McLeod` and Wyvill). The first
//! delay at which it is almost itself again is one turn of the note. Speech slides, noise is
//! never itself again and a fan's hum is there all the time, so a note counts only when it is
//! clear, louder than what the room always sounds like, and has held still for a moment.
//!
//! Nothing here reads a clock, and nothing is allocated once it is made. No sound is kept
//! longer than the twentieth of a second it takes to compare.

/// The rate the sound is compared at, about, in samples a second.
const RATE: u32 = 12_000;
/// How many samples are compared: 50 ms, four turns of the lowest note.
const WINDOW: usize = 600;
/// How far on the next comparison starts: about 11 ms.
const HOP: usize = 128;
/// The lowest and highest notes looked for, in hertz. A higher whistle is heard as the same
/// note one or two octaves down.
const LOWEST: f32 = 72.0;
const HIGHEST: f32 = 1_600.0;
/// How much like itself the sound must be for a note to start, and to go on.
const CLEAR: f32 = 0.82;
/// Average clarity required across the confirming window before locking a new note.
const CLEAR_MEAN: f32 = 0.85;
const GOES_ON: f32 = 0.62;
/// The first delay this close to the best one is the note; a later one is an octave under it.
const FIRST_ENOUGH: f32 = 0.90;
/// How many comparisons in a row must agree on a new note, and on one that is an octave or a
/// twelfth from the note that holds, which is most often a slip and not a leap.
const AGREE: u32 = 8;
const AGREE_LEAP: u32 = 11;
/// Maximum total pitch span (in semitones) allowed across a candidate run while a new note is
/// being confirmed. Holds a sung vibrato (`+/- 0.33` semitones) while rejecting gliding speech.
const STEADY_SPAN: f32 = 0.72;
/// How far from the middle of a held note, in semitones, a voice may waver.
const WAVER: f32 = 0.85;
/// How many comparisons a note outlives its sound: a breath, a consonant.
const BREATH: u32 = 11;
/// The room's own sound is never taken for louder than this (root mean square).
const LOUDEST_ROOM: f32 = 0.05;
/// A note must be this many times louder than the room, and at least this loud.
const OVER_ROOM: f32 = 2.2;
const FAINTEST: f32 = 0.004;

/// What is heard now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Note {
    /// The note as a keyboard numbers it (69 is the A of 440 Hz), nearest semitone.
    pub key: i32,
    /// Its pitch in hertz.
    pub hz: f32,
    /// How loud it is over the room, `0..=1`.
    pub loud: f32,
}

impl Note {
    /// Its name as musicians say it: `A4`, `C#5`.
    #[must_use]
    pub fn name(&self) -> String {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let at = self.key.rem_euclid(12) as usize;
        format!("{}{}", NAMES[at], self.key.div_euclid(12) - 1)
    }
}

/// The key, with its fraction, of a pitch in hertz.
fn key_of(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// The pitch in hertz of a key.
fn hz_of(key: f32) -> f32 {
    440.0 * ((key - 69.0) / 12.0).exp2()
}

/// A note that is being held.
#[derive(Debug, Clone, Copy)]
struct Held {
    key: i32,
    /// The middle the voice wavers round, in keys: someone who sings between two notes is not
    /// thrown from one to the other.
    middle: f32,
}

/// A candidate note being confirmed without drifting its anchor across gliding speech.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    min_key: f32,
    max_key: f32,
    sum_key: f32,
    sum_clear: f32,
    times: u32,
}

impl Candidate {
    const fn start(key: f32, clear: f32) -> Self {
        Self {
            min_key: key,
            max_key: key,
            sum_key: key,
            sum_clear: clear,
            times: 1,
        }
    }

    fn push(&mut self, key: f32, clear: f32) -> bool {
        let next_min = self.min_key.min(key);
        let next_max = self.max_key.max(key);
        if next_max - next_min > STEADY_SPAN {
            return false;
        }
        self.min_key = next_min;
        self.max_key = next_max;
        self.sum_key += key;
        self.sum_clear += clear;
        self.times += 1;
        true
    }

    fn mean_key(self) -> f32 {
        self.sum_key / self.times.max(1) as f32
    }

    fn mean_clear(self) -> f32 {
        self.sum_clear / self.times.max(1) as f32
    }
}

/// Listens to samples and says which note is held.
#[derive(Debug, Clone)]
pub struct NoteFinder {
    rate: u32,
    /// How many incoming samples make one that is compared.
    every: u32,
    sum: f32,
    summed: u32,
    /// The samples waiting to be compared, oldest first.
    buf: Vec<f32>,
    /// How like itself the window is at each delay.
    like: Vec<f32>,
    longest: usize,
    shortest: usize,
    /// How loud the room itself is.
    room: f32,
    /// Comparisons made, up to the first second.
    settled: u32,
    held: Option<Held>,
    /// A new note that is being agreed on, bounded by total pitch span (never drifting).
    new: Option<Candidate>,
    /// Comparisons since the held note was last heard.
    missing: u32,
    loud: f32,
}

impl NoteFinder {
    /// A finder for sound sampled `rate` times a second.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(8_000);
        let every = ((f64::from(rate) / f64::from(RATE)).round() as u32).max(1);
        let per_second = rate as f32 / every as f32;
        let longest = (per_second / LOWEST) as usize + 2;
        Self {
            rate,
            every,
            sum: 0.0,
            summed: 0,
            buf: Vec::with_capacity(2 * (WINDOW + longest + 2)),
            like: vec![0.0; longest + 1],
            longest,
            shortest: (per_second / HIGHEST) as usize,
            room: 0.002,
            settled: 0,
            held: None,
            new: None,
            missing: 0,
            loud: 0.0,
        }
    }

    /// The rate it was made for.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// Takes in samples (`-1..=1`, one channel), oldest first.
    pub fn push(&mut self, samples: &[f32]) {
        let need = WINDOW + self.longest + 2;
        for &s in samples {
            self.sum += if s.is_finite() { s } else { 0.0 };
            self.summed += 1;
            if self.summed < self.every {
                continue;
            }
            self.buf.push(self.sum / self.every as f32);
            (self.sum, self.summed) = (0.0, 0);
            if self.buf.len() >= need {
                self.listen();
                self.buf.drain(..HOP);
            }
        }
    }

    /// Nothing arrives any more: the note ends and what was heard is forgotten.
    pub fn silence(&mut self) {
        self.buf.clear();
        (self.held, self.new, self.loud) = (None, None, 0.0);
    }

    /// The note that is held now.
    #[must_use]
    pub fn note(&self) -> Option<Note> {
        self.held.map(|h| Note {
            key: h.key,
            hz: hz_of(h.middle),
            loud: self.loud,
        })
    }

    /// Compares the window once and follows the note.
    fn listen(&mut self) {
        let window = &mut self.buf[..WINDOW + self.longest + 2];
        let mean = window.iter().sum::<f32>() / window.len() as f32;
        for s in window.iter_mut() {
            *s -= mean;
        }
        let rms = (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt();
        let loud_enough = rms > FAINTEST.max(OVER_ROOM * self.room);
        let found = if loud_enough { self.pitch() } else { None };
        self.know_the_room(rms, found.is_some_and(|(_, clear)| clear > CLEAR));
        let over = 20.0 * (rms / self.room.max(FAINTEST / OVER_ROOM)).max(1.0).log10();
        let loud = (over / 36.0).clamp(0.0, 1.0);
        self.loud += (loud - self.loud) * 0.3;
        self.follow(found);
    }

    /// Learns how loud the room is by itself: at once when it falls quiet, in its first second
    /// quickly, and later so slowly that a long held note is never taken for the room.
    fn know_the_room(&mut self, rms: f32, a_note: bool) {
        self.settled = (self.settled + 1).min(100);
        if rms < self.room {
            self.room += (rms - self.room) * 0.08;
        } else {
            let rise = if self.settled < 90 && !a_note {
                1.03
            } else {
                1.0013
            };
            self.room = (self.room * rise).min(LOUDEST_ROOM).min(rms);
        }
    }

    /// The pitch of the window as a key, and how clear it is.
    fn pitch(&mut self) -> Option<(f32, f32)> {
        let first = &self.buf[..WINDOW];
        let mut own = first.iter().map(|s| s * s).sum::<f32>();
        let whole = own;
        for delay in 0..=self.longest {
            let later = &self.buf[delay..delay + WINDOW];
            let same: f32 = first.iter().zip(later).map(|(a, b)| a * b).sum();
            let both = whole + own;
            self.like[delay] = if both > 1e-9 { 2.0 * same / both } else { 0.0 };
            // The later window moves on by one sample.
            own += self.buf[delay + WINDOW].powi(2) - self.buf[delay].powi(2);
        }
        let like = &self.like;
        // Past the hump at no delay at all, one best delay in each hump that follows.
        let mut at = like.iter().position(|l| *l <= 0.0)?;
        let mut best = 0.0_f32;
        // First the best of all humps, then the first hump nearly as good.
        for (delay, l) in like.iter().enumerate().take(self.longest).skip(at) {
            if delay >= self.shortest.max(1) && *l >= like[delay - 1] && *l >= like[delay + 1] {
                best = best.max(*l);
            }
        }
        if best <= 0.0 {
            return None;
        }
        at = at.max(self.shortest).max(1);
        let delay = (at..self.longest).find(|&d| {
            like[d] >= FIRST_ENOUGH * best && like[d] >= like[d - 1] && like[d] >= like[d + 1]
        })?;
        let (before, top, after) = (like[delay - 1], like[delay], like[delay + 1]);
        let bend = before - 2.0 * top + after;
        let shift = if bend < -1e-9 {
            0.5 * (before - after) / bend
        } else {
            0.0
        };
        let per_second = self.rate as f32 / self.every as f32;
        Some((key_of(per_second / (delay as f32 + shift)), top))
    }

    /// Holds the note, moves to a new one that has been agreed on, or lets it go.
    fn follow(&mut self, found: Option<(f32, f32)>) {
        let needed = if self.held.is_some() { GOES_ON } else { CLEAR };
        let Some((key, clear)) = found.filter(|(_, clear)| *clear > needed) else {
            self.new = None;
            self.missing += 1;
            if self.missing > BREATH {
                self.held = None;
            }
            return;
        };
        if let Some(held) = &mut self.held {
            if (key - held.middle).abs() < WAVER {
                held.middle += (key - held.middle) * 0.05;
                (self.missing, self.new) = (0, None);
                return;
            }
        }
        let cand = match self.new {
            Some(mut c) => {
                if c.push(key, clear) {
                    c
                } else {
                    Candidate::start(key, clear)
                }
            }
            None => Candidate::start(key, clear),
        };
        let near = cand.mean_key();
        let leap = self.held.is_some_and(|h| {
            let far = (near - h.middle).abs();
            [12.0, 19.0, 24.0].iter().any(|l| (far - l).abs() < 0.6)
        });
        let enough = if leap { AGREE_LEAP } else { AGREE };
        if cand.times >= enough && clear > CLEAR && cand.mean_clear() >= CLEAR_MEAN {
            self.held = Some(Held {
                key: near.round() as i32,
                middle: near,
            });
            (self.missing, self.new) = (0, None);
        } else {
            self.new = Some(cand);
        }
    }
}

#[cfg(test)]
#[path = "finder_tests.rs"]
mod tests;
