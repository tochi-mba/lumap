//! A week of helpers that die, hang and sleep, on a made-up clock.

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

const HOUR: Duration = Duration::from_hours(1);
const WEEK: Duration = Duration::from_hours(7 * 24);

/// A clock that only moves when somebody waits on it.
#[derive(Default)]
struct MadeUp(Cell<Duration>);

impl MadeUp {
    fn pass(&self, d: Duration) {
        self.0.set(self.0.get() + d);
    }
}

impl Pace for MadeUp {
    fn now(&self) -> Duration {
        self.0.get()
    }
    fn sleep(&self, wait: Duration) {
        self.pass(wait);
    }
}

/// What one start of the fake helper does.
#[derive(Clone, Copy)]
enum Fate {
    /// It will not start.
    Refuses,
    /// It says a line every 30 s and ends after this long.
    Dies(Duration),
    /// It says a line every 30 s and after this long it hangs, still running.
    Hangs(Duration),
}

struct Fake {
    clock: Rc<MadeUp>,
    fates: VecDeque<Fate>,
    /// What every start after those does.
    then: Fate,
    /// The computer sleeps for so long at this time.
    sleeps: Rc<RefCell<Vec<(Duration, Duration)>>>,
    starts: Rc<Cell<u32>>,
    /// Helpers that run now, and the most there ever were.
    alive: Rc<Cell<(u32, u32)>>,
}

struct FakeTalk {
    clock: Rc<MadeUp>,
    fate: Fate,
    /// Time awake since it started.
    ran: Duration,
    next_line: Duration,
    sleeps: Rc<RefCell<Vec<(Duration, Duration)>>>,
    alive: Rc<Cell<(u32, u32)>>,
}

impl Helper for Fake {
    fn start(&mut self) -> Option<Box<dyn Talk>> {
        self.starts.set(self.starts.get() + 1);
        let fate = self.fates.pop_front().unwrap_or(self.then);
        if matches!(fate, Fate::Refuses) {
            return None;
        }
        let (now, most) = self.alive.get();
        self.alive.set((now + 1, most.max(now + 1)));
        Some(Box::new(FakeTalk {
            clock: self.clock.clone(),
            fate,
            ran: Duration::ZERO,
            next_line: Duration::ZERO,
            sleeps: self.sleeps.clone(),
            alive: self.alive.clone(),
        }))
    }
}

impl Talk for FakeTalk {
    fn next(&mut self, wait: Duration) -> Said {
        let (ends, hangs) = match self.fate {
            Fate::Dies(after) => (Some(after), None),
            Fate::Hangs(after) => (None, Some(after)),
            Fate::Refuses => (None, None),
        };
        if ends.is_some_and(|at| self.ran >= at) {
            return Said::Ended;
        }
        let mute = hangs.is_some_and(|at| self.ran >= at);
        if !mute && self.ran >= self.next_line {
            self.next_line = self.ran + Duration::from_secs(30);
            return Said::Line(Line::Text("beat".into()));
        }
        self.ran += wait;
        self.clock.pass(wait);
        // The computer sleeps: the clock runs on, the helper does not.
        let now = self.clock.now();
        self.sleeps.borrow_mut().retain(|&(at, long)| {
            let slept = now >= at;
            if slept {
                self.clock.pass(long);
            }
            !slept
        });
        Said::Nothing
    }
}

impl Drop for FakeTalk {
    fn drop(&mut self) {
        let (now, most) = self.alive.get();
        self.alive.set((now - 1, most));
    }
}

/// What a week with one helper was like.
struct Week {
    starts: u32,
    /// Helpers left running at the end, and the most at once.
    alive: (u32, u32),
    /// Every change of its health, and when.
    health: Vec<(Duration, Health)>,
    lost: u32,
    lines: u32,
}

fn a_week_of(fates: Vec<Fate>, then: Fate, sleeps: Vec<(Duration, Duration)>) -> Week {
    let clock = Rc::new(MadeUp::default());
    let board = Board::new();
    let starts = Rc::new(Cell::new(0));
    let alive = Rc::new(Cell::new((0, 0)));
    let mut fake = Fake {
        clock: clock.clone(),
        fates: fates.into(),
        then,
        sleeps: Rc::new(RefCell::new(sleeps)),
        starts: starts.clone(),
        alive: alive.clone(),
    };
    let mut health: Vec<(Duration, Health)> = Vec::new();
    let (mut lost, mut lines) = (0, 0);
    watch(
        &Watched {
            reader: Reader::Notices,
            silence: Duration::from_mins(3),
            board: &board,
        },
        &mut fake,
        clock.as_ref(),
        &mut || {
            let now = board.health(Reader::Notices);
            if health.last().is_none_or(|(_, h)| *h != now) {
                health.push((clock.now(), now));
            }
            clock.now() < WEEK
        },
        &mut |heard| match heard {
            Heard::Line(_) => lines += 1,
            Heard::Lost => lost += 1,
        },
    );
    assert_eq!(
        board.health(Reader::Notices),
        Health::Idle,
        "nobody wants it after the week"
    );
    Week {
        starts: starts.get(),
        alive: alive.get(),
        health,
        lost,
        lines,
    }
}

#[test]
fn a_helper_that_dies_and_hangs_in_a_week_is_back_each_time() {
    let week = a_week_of(
        vec![
            Fate::Dies(30 * HOUR),
            Fate::Hangs(20 * HOUR),
            Fate::Dies(40 * HOUR),
        ],
        Fate::Dies(WEEK * 2),
        vec![(10 * HOUR, 8 * HOUR), (60 * HOUR, 9 * HOUR)],
    );
    assert_eq!(week.starts, 4, "one start for each time it stopped");
    assert_eq!(week.alive, (0, 1), "never two at once, none left over");
    assert_eq!(week.lost, 0, "it was back at the first try every time");
    assert!(
        week.health.iter().all(|(_, h)| *h != Health::Missing),
        "{:?}",
        week.health
    );
    let returning = week
        .health
        .iter()
        .filter(|(_, h)| *h == Health::Returning)
        .count();
    assert_eq!(returning, 3, "each stop is said: {:?}", week.health);
    assert!(week.lines > 10_000, "{}", week.lines);
}

#[test]
fn a_night_asleep_does_not_end_a_sound_helper() {
    let nights = (0..7).map(|d| (HOUR * (24 * d + 1), 8 * HOUR)).collect();
    let week = a_week_of(Vec::new(), Fate::Dies(WEEK * 2), nights);
    assert_eq!(week.starts, 1, "{:?}", week.health);
}

#[test]
fn a_helper_that_can_never_run_is_tried_rarely_and_named() {
    for never in [Fate::Refuses, Fate::Dies(Duration::ZERO)] {
        let week = a_week_of(Vec::new(), never, Vec::new());
        // Every five minutes is 2016 times in a week, and a few more at the start.
        assert!((2000..2030).contains(&week.starts), "{}", week.starts);
        assert_eq!(week.alive.0, 0);
        let missing = week
            .health
            .iter()
            .find(|(_, h)| *h == Health::Missing)
            .unwrap();
        assert!(
            missing.0 < Duration::from_mins(1),
            "said within a minute: {missing:?}"
        );
        assert!(
            week.lost > 0,
            "what it said last is taken off the wall in time"
        );
    }
}

#[test]
fn the_waits_grow_to_five_minutes_and_start_again_after_a_good_run() {
    let mut r = Revive::default();
    let waits: Vec<u64> = (0..10)
        .map(|_| r.stopped(Duration::from_secs(1)).as_secs())
        .collect();
    assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
    assert_eq!(r.health(), Health::Missing);
    assert_eq!(r.stopped(SETTLED), FIRST_WAIT);
    assert_eq!((r.stops(), r.health()), (1, Health::Returning));
    let mut long = Revive { stops: u32::MAX };
    assert_eq!(long.stopped(Duration::ZERO), LONGEST_WAIT, "no overflow");
}

#[test]
fn a_line_too_long_is_skipped_and_the_ones_after_it_are_read() {
    let mut text = b"first\n".to_vec();
    text.extend(std::iter::repeat_n(b'x', 5000));
    text.extend_from_slice(b"\nsecond\r\nlast");
    // Read in small pieces, as a pipe gives them.
    let mut reader = BufReader::with_capacity(64, std::io::Cursor::new(text));
    let text = |s: &str| Some(Line::Text(s.into()));
    assert_eq!(bounded_line(&mut reader, 1000), text("first"));
    assert_eq!(bounded_line(&mut reader, 1000), Some(Line::TooLong));
    assert_eq!(bounded_line(&mut reader, 1000), text("second\r"));
    assert_eq!(bounded_line(&mut reader, 1000), text("last"));
    assert_eq!(bounded_line(&mut reader, 1000), None);
}

#[test]
fn a_real_program_is_heard_and_its_end_is_noticed() {
    // `git` is on every machine that builds lumap, and prints one line.
    let mut helper = Program {
        thread: "lumap-feed-test",
        most: 1000,
        make: || {
            let mut c = crate::live_input::background("git");
            c.arg("--version");
            c
        },
    };
    let mut talk = helper.start().unwrap();
    let Said::Line(Line::Text(line)) = talk.next(Duration::from_secs(30)) else {
        panic!("git says its version")
    };
    assert!(line.starts_with("git version"), "{line}");
    assert_eq!(talk.next(Duration::from_secs(30)), Said::Ended);
}
