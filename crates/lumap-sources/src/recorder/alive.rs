//! Telling a film that takes long to finish from a disk that stopped answering.
//!
//! When a film is written it is copied into an ordinary video, which for a long one on a slow
//! drive takes minutes. The time that has passed says nothing about which of the two it is, so
//! the thread that writes gives signs of life ([`Alive`]): one each time a step that touches the
//! disk comes back, and, while the film is copied, one each time the copy is seen to have
//! grown or to have been written to. The recorder looks at the signs on every frame, and only a
//! writer that gives none for fifteen seconds is given up.
//!
//! It always ends: the copy cannot grow past its film, there are only so many steps, and the
//! quiet that is allowed on top of that is a length of time set beforehand.
//!
//! A writer that was given up may be stuck in the disk still, and come back when the disk does.
//! Giving it up and going on to the next step are decided under one lock, so once it is given up
//! it takes no further step ([`Alive::step`]): it writes, renames and removes nothing more.
//! Only the one step it was allowed before that, if it hangs in it, cannot be called back.

use super::writer::{lock, Shared};
use super::HANG;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the copy of a film is looked at while it is made.
const LOOK: Duration = Duration::from_millis(200);
/// The slowest disk a film is waited for, in bytes a second: what [`crate::record`] allows a
/// copy too.
const PACE: u64 = 2_000_000;
/// The time a copy that nobody can look at is allowed, on top of its size at [`PACE`]: what
/// [`crate::record`] allows it as well.
const UNSEEN: Duration = Duration::from_secs(30);

/// The most that one look at a writer adds to how long it has been quiet. The recorder looks on
/// every frame, so a longer time between two looks is one in which nobody looked: a computer that
/// slept, where the writer did nothing either.
const GLANCE: Duration = Duration::from_secs(1);

/// The signs of life one writer gives.
#[derive(Debug, Default)]
pub struct Alive(Mutex<Signs>);

#[derive(Debug, Default)]
struct Signs {
    /// How many it has given.
    given: u64,
    /// The step it is at, by number.
    step: u64,
    /// How much longer than [`HANG`] the step may go without one.
    room: Duration,
    /// The recorder gave it up: it may touch nothing more.
    given_up: bool,
}

impl Alive {
    /// The step before came back and the next begins. False when the writer was given up
    /// meanwhile: it must then leave every file as it is.
    #[must_use]
    pub fn step(&self) -> bool {
        self.step_for(Duration::ZERO)
    }

    /// [`Alive::step`] for a step that ends by itself after `room` and may show no sign until then.
    #[must_use]
    pub fn step_for(&self, room: Duration) -> bool {
        let mut signs = lock(&self.0);
        if signs.given_up {
            return false;
        }
        signs.given += 1;
        signs.step += 1;
        signs.room = room;
        true
    }

    /// True once the recorder has given the writer up.
    pub fn given_up(&self) -> bool {
        lock(&self.0).given_up
    }

    /// Looks at `film`, which the step that begins copies out of `part`, until that step is
    /// over, and gives a sign each time it was written to. On a thread of its own, since a disk
    /// that stopped answering holds up whoever looks at it as well: then there is no sign.
    pub fn watch(self: &Arc<Self>, part: &Path, film: &Path) {
        let step = lock(&self.0).step;
        let me = Arc::clone(self);
        let (from, to) = (part.to_path_buf(), film.to_path_buf());
        let looking = std::thread::Builder::new()
            .name("lumap-record-watch".into())
            .spawn(move || me.follow(step, &from, &to));
        if let Err(why) = looking {
            log::warn!("nobody can look at {} grow: {why}", film.display());
            let whole = std::fs::metadata(part).map_or(0, |m| m.len());
            self.wrote(step, UNSEEN + at_pace(whole));
        }
    }

    fn follow(&self, step: u64, part: &Path, film: &Path) {
        let whole = std::fs::metadata(part).map_or(0, |m| m.len());
        let look = || {
            let meta = std::fs::metadata(film).ok()?;
            Some((meta.len(), meta.modified().ok()))
        };
        let mut was = look();
        while self.is_at(step) {
            std::thread::sleep(LOOK);
            let now = look();
            if let Some((len, _)) = now.filter(|_| now != was) {
                self.wrote(step, room_for(whole, len));
                was = now;
            }
        }
    }

    /// A sign from step `step`, which may stay quiet for `room` more from here. Nothing when
    /// that step is over.
    pub(super) fn wrote(&self, step: u64, room: Duration) {
        let mut signs = lock(&self.0);
        if signs.step == step && !signs.given_up {
            signs.given += 1;
            signs.room = room;
        }
    }

    fn is_at(&self, step: u64) -> bool {
        let signs = lock(&self.0);
        signs.step == step && !signs.given_up
    }

    /// How many signs it has given.
    pub(super) fn given(&self) -> u64 {
        lock(&self.0).given
    }

    /// Gives the writer up when it has been quiet for too long: `quiet` since the sign that made
    /// them `given`. True when it is given up.
    pub(super) fn give_up(&self, given: u64, quiet: Duration) -> bool {
        let mut signs = lock(&self.0);
        if signs.given == given && quiet >= HANG + signs.room {
            signs.given_up = true;
        }
        signs.given_up
    }
}

/// How long `bytes` take on the slowest disk that is waited for.
fn at_pace(bytes: u64) -> Duration {
    Duration::from_secs(bytes / PACE)
}

/// How much longer than [`HANG`] a copy that has grown to `len` bytes, of a film of `whole`, may
/// show no sign. None while it grows. Once all of it is there ffmpeg goes through it again to put
/// its index at the front: it does not grow then, and not every system says that it is written
/// to, so that gets the time it takes on a slow disk. The copy is a little smaller than the
/// film, which has an index for every second.
pub(super) fn room_for(whole: u64, len: u64) -> Duration {
    if len >= whole / 10 * 9 {
        at_pace(whole)
    } else {
        Duration::ZERO
    }
}

/// What the recorder has seen of one writer.
#[derive(Debug, Default)]
pub(super) struct Vital {
    /// How many signs it had given when it was last looked at, and when that was.
    given: u64,
    seen: Option<Instant>,
    /// How long it has been looked at without a new sign since it was told to stop.
    quiet: Duration,
    /// Its encoder was ended by force.
    killed: bool,
    /// It was given up.
    dead: bool,
}

impl Vital {
    /// Its encoder was ended by force: the last moments of its film may be missing.
    pub fn killed(&self) -> bool {
        self.killed
    }

    /// It gave no sign of life for too long and was given up. Its thread may never end and is
    /// not to be waited for.
    pub fn dead(&self) -> bool {
        self.dead
    }

    /// Looks at the writer at `now`. One still writing pictures long after it was told to stop
    /// is stuck in a write: ending its encoder frees it, and the file plays up to there. One that
    /// is finishing its film, or was not freed, is given up once it shows no sign of life.
    pub fn look(&mut self, shared: &Shared, now: Instant) {
        if self.dead || lock(&shared.report).outcome.is_some() {
            return;
        }
        let given = shared.alive.given();
        let stop = *lock(&shared.stop_at);
        // Pictures are no signs, so the quiet before it was told to stop says nothing.
        self.quiet = match self.seen {
            Some(seen) if given == self.given && stop.is_some_and(|at| seen >= at) => {
                self.quiet + now.saturating_duration_since(seen).min(GLANCE)
            }
            _ => Duration::ZERO,
        };
        (self.given, self.seen) = (given, Some(now));
        if stop.is_none_or(|at| now < at + HANG) {
            return;
        }
        if !self.killed {
            if let Some((opened, killer)) = lock(&shared.killer).as_ref() {
                // Told to stop before its file was even open, it has not been writing for long.
                if now >= *opened + HANG {
                    log::warn!("the recording does not finish: ending its encoder");
                    killer.kill();
                    self.killed = true;
                    self.quiet = Duration::ZERO;
                }
                return;
            }
        }
        self.dead = shared.alive.give_up(given, self.quiet);
        if self.dead {
            log::warn!("the recording's disk stopped answering: its film is left as it is");
        }
    }
}
