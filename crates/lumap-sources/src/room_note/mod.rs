//! What a look that is sung to hears: the note in the room, through this computer's
//! microphone, and who plucked it with a controller.
//!
//! The microphone is open only while somebody keeps asking ([`listen`]): the editor does, frame
//! by frame, while the show has a look on the wall that listens and the person at this computer
//! has said yes to it. A moment after the last ask it is closed again. The sound is turned into
//! a note on a thread of its own and forgotten; nothing is kept, written or sent.
//!
//! The editor tells and the look reads here, as with the sound of other programs
//! ([`crate::now_playing`]), because the look is drawn on another thread.

mod finder;

pub use finder::{Note, NoteFinder};

use crate::live_input::system_sound::{self, SoundState, SystemSound};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long after the last ask the microphone is closed.
const CLOSE_AFTER: Duration = Duration::from_millis(1500);
/// How long opening it may take before it counts as not there.
const OPENS_WITHIN: Duration = Duration::from_secs(12);

/// How the microphone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ear {
    /// Closed: nobody asked, or nobody said yes.
    #[default]
    Off,
    /// Being opened.
    Opening,
    /// Open.
    Open,
    /// This computer has no microphone, or lumap cannot open one here.
    Missing,
    /// The computer's own privacy settings, or another program, keep it from lumap.
    Refused,
}

/// A press of a controller on a surface: a string plucked there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pluck {
    /// Which pluck it is, counted up, so each is played once.
    pub count: u64,
    /// Where on the picture, `0..=1` across and down.
    pub at: [f32; 2],
    /// The colour of the controller's lamp, `0..=1`.
    pub ink: [f32; 3],
}

/// What a look is told before it draws a frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Told {
    /// How the microphone is.
    pub ear: Ear,
    /// The note that is held in the room.
    pub note: Option<Note>,
    /// The last pluck on it.
    pub pluck: Option<Pluck>,
    /// When it was last asked for its big moment, or is to have it.
    pub moment: Option<Instant>,
}

/// A controller as it points at one surface now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// Which controller.
    pub pad: usize,
    /// Where on the picture it points, `0..=1` across and down.
    pub at: [f32; 2],
    /// Its trigger is held.
    pub down: bool,
    /// The colour of its lamp.
    pub ink: [f32; 3],
}

/// What was last told about one look.
#[derive(Debug, Default)]
struct Wall {
    down: Vec<usize>,
    pluck: Option<Pluck>,
    moment: Option<Instant>,
}

#[derive(Debug, Default)]
struct Board {
    ear: Ear,
    note: Option<Note>,
    asked: Option<Instant>,
    /// A thread has the microphone.
    running: bool,
    plucks: u64,
    walls: HashMap<String, Wall>,
}

fn board() -> MutexGuard<'static, Board> {
    static BOARD: OnceLock<Mutex<Board>> = OnceLock::new();
    BOARD
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Asks for the microphone, opening it when it is closed. Call it every frame while it is
/// wanted and allowed.
pub fn listen() {
    let start = {
        let mut b = board();
        b.asked = Some(Instant::now());
        !std::mem::replace(&mut b.running, true)
    };
    if !start {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("lumap-room-note".into())
        .spawn(|| {
            let mut sound = system_sound::open_microphone();
            hear(&mut *sound);
        });
    if spawned.is_err() {
        let mut b = board();
        (b.running, b.ear) = (false, Ear::Missing);
    }
}

/// Closes the microphone now: the yes was taken back, or nothing listens any more.
pub fn stop() {
    let mut b = board();
    b.asked = None;
    b.note = None;
    if !b.running {
        b.ear = Ear::Off;
    }
}

/// How the microphone is and what it hears, for the editor's own window.
#[must_use]
pub fn heard() -> (Ear, Option<Note>) {
    let b = board();
    (b.ear, b.note)
}

/// Reads the microphone until nobody has asked for a while.
fn hear(sound: &mut dyn SystemSound) {
    let mut finder = NoteFinder::new(sound.sample_rate());
    let mut buf = Vec::with_capacity(8192);
    let opened = Instant::now();
    let mut heard_any = false;
    loop {
        let state = sound.read(&mut buf);
        if sound.sample_rate() != finder.sample_rate() {
            finder = NoteFinder::new(sound.sample_rate());
        }
        heard_any |= !buf.is_empty();
        if buf.is_empty() {
            if matches!(state, SoundState::NoDevice | SoundState::Refused) {
                finder.silence();
            }
        } else {
            finder.push(&buf);
        }
        let mut b = board();
        if b.asked.is_none_or(|at| at.elapsed() > CLOSE_AFTER) {
            (b.running, b.ear, b.note) = (false, Ear::Off, None);
            return;
        }
        b.ear = ear_of(state, heard_any, opened.elapsed());
        b.note = finder.note();
        drop(b);
        std::thread::sleep(Duration::from_millis(8));
    }
}

/// How the microphone is, from what its stream says, whether it ever gave a sample, and how
/// long ago it was asked to open.
fn ear_of(state: SoundState, heard_any: bool, since: Duration) -> Ear {
    match state {
        SoundState::Refused => Ear::Refused,
        SoundState::NoDevice => Ear::Missing,
        SoundState::Playing | SoundState::Silent if heard_any => Ear::Open,
        _ if since > OPENS_WITHIN => Ear::Missing,
        _ => Ear::Opening,
    }
}

/// Tells the look of source `id` where the controllers point on it and when it was last asked
/// for its big moment. A trigger that has just been pulled is a pluck, one for each pull; one
/// already held when it comes over the surface is not.
pub fn tell(id: &str, pointers: &[Pointer], held_elsewhere: &[usize], moment: Option<Instant>) {
    let mut b = board();
    let mut count = b.plucks;
    let wall = b.walls.entry(id.to_string()).or_default();
    wall.moment = moment;
    for p in pointers {
        let was = wall.down.contains(&p.pad);
        if p.down && !was {
            count += 1;
            wall.pluck = Some(Pluck {
                count,
                at: p.at,
                ink: p.ink,
            });
        }
    }
    wall.down.clear();
    wall.down
        .extend(pointers.iter().filter(|p| p.down).map(|p| p.pad));
    wall.down.extend(held_elsewhere);
    b.plucks = count;
}

/// Forgets the looks that `keep` says no to.
pub fn forget_others(keep: impl Fn(&str) -> bool) {
    board().walls.retain(|id, _| keep(id));
}

/// What the look of source `id` is told now.
#[must_use]
pub fn told(id: &str) -> Told {
    let b = board();
    let wall = b.walls.get(id);
    Told {
        ear: b.ear,
        note: b.note,
        pluck: wall.and_then(|w| w.pluck),
        moment: wall.and_then(|w| w.moment),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live_input::system_sound::FakeSystemSound;

    fn pointer(pad: usize, down: bool) -> Pointer {
        Pointer {
            pad,
            at: [0.25, 0.75],
            down,
            ink: [0.0, 0.5, 1.0],
        }
    }

    #[test]
    fn a_pull_of_the_trigger_is_one_pluck_and_one_carried_in_is_none() {
        let id = "room-note-pluck-test";
        tell(id, &[pointer(0, false)], &[], None);
        assert_eq!(told(id).pluck, None);
        tell(id, &[pointer(0, true)], &[], None);
        let first = told(id).pluck.unwrap();
        assert_eq!((first.at, first.ink), ([0.25, 0.75], [0.0, 0.5, 1.0]));
        // Held down for a while: still the same pluck.
        tell(id, &[pointer(0, true)], &[], None);
        assert_eq!(told(id).pluck.unwrap().count, first.count);
        tell(id, &[pointer(0, false)], &[], None);
        tell(id, &[pointer(0, true)], &[], None);
        let second = told(id).pluck.unwrap();
        assert!(second.count > first.count);
        // A second controller, its trigger held before it came over the surface.
        tell(id, &[pointer(0, true)], &[1], None);
        tell(id, &[pointer(0, true), pointer(1, true)], &[], None);
        assert_eq!(told(id).pluck.unwrap().count, second.count);
        forget_others(|other| other != id);
        assert_eq!(told(id).pluck, None);
    }

    #[test]
    fn nobody_asking_closes_the_microphone_and_leaves_no_note() {
        // Never through `listen`, which would open a real one.
        let fake = FakeSystemSound::new(48_000);
        fake.push(&vec![0.1; 4800], SoundState::Playing);
        stop();
        hear(&mut fake.clone());
        assert_eq!(heard(), (Ear::Off, None));
    }

    #[test]
    fn the_ear_says_when_there_is_no_microphone_and_when_it_is_refused() {
        let now = Duration::ZERO;
        assert_eq!(ear_of(SoundState::Silent, false, now), Ear::Opening);
        assert_eq!(ear_of(SoundState::Playing, true, now), Ear::Open);
        assert_eq!(
            ear_of(SoundState::Silent, true, Duration::from_mins(5)),
            Ear::Open,
            "a quiet room is no missing microphone"
        );
        assert_eq!(ear_of(SoundState::NoDevice, true, now), Ear::Missing);
        assert_eq!(ear_of(SoundState::Refused, false, now), Ear::Refused);
        assert_eq!(
            ear_of(SoundState::Silent, false, Duration::from_mins(1)),
            Ear::Missing
        );
    }
}
