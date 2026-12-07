//! The steady scan against cameras that run far behind: whole scans through simulated phone
//! streams, and the reader on its own against pictures that go missing.

#![allow(clippy::unwrap_used)]

use super::super::tests::{scan_timed, scan_watched, STEADY_ERROR};
use super::*;

/// What a stream does when it comes back from a freeze.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    /// Plays what it missed at twice the speed until it has caught up.
    Hurry,
    /// Drops what it missed and carries on from where a steady stream would be.
    Skip,
}

/// Where a phone's stream has got to, tick by tick (30 a second), on a computer too busy for
/// it: `behind` ticks behind at best, stopping for a few ticks every second or so and then
/// hurrying (a stream over Wi-Fi comes in fits), and frozen outright from tick `freeze.0` for
/// `freeze.1` ticks. `usize::MAX` is the time before the scan.
fn late_feed(ticks: usize, behind: usize, freeze: (usize, usize, Then)) -> Vec<usize> {
    let (start, length, then) = freeze;
    let mut at = -(behind as i64);
    let mut random = 0x2545_f491_u32;
    let mut stall = 0_u32;
    (0..ticks)
        .map(|n| {
            let steady = n as i64 - behind as i64;
            if stall == 0 {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if (random >> 16) % 40 == 0 {
                    stall = 3 + (random >> 8) % 10;
                }
            }
            if (start..start + length).contains(&n) {
                // Frozen.
            } else if n == start + length && then == Then::Skip {
                at = steady;
            } else if stall > 0 {
                stall -= 1;
            } else {
                at = (at + 2).min(steady);
            }
            usize::try_from(at).unwrap_or(usize::MAX)
        })
        .collect()
}

#[test]
fn a_camera_twenty_seconds_behind_is_scanned_in_under_two_minutes() {
    // Twenty seconds behind, in fits, and frozen for five seconds while the stripes arrive.
    let feed = late_feed(40_000, 600, (1_500, 150, Then::Hurry));
    let worst = feed
        .iter()
        .enumerate()
        .filter(|(_, at)| **at != usize::MAX)
        .map(|(n, at)| n - at)
        .max()
        .unwrap();
    assert!(worst > 24 * 30, "the feed falls {worst} ticks behind");
    let (session, _editor, error, read, took) =
        scan_timed("phone twenty seconds behind (scan test)", 255, move |n| {
            feed[n.min(feed.len() - 1)]
        });
    let lag = session.lag().unwrap();
    assert!(
        (Duration::from_secs(19)..Duration::from_secs(27)).contains(&lag),
        "measured lag {lag:?}"
    );
    println!("took {took:?} at {lag:?} behind: {:?}", session.tally);
    assert!(took < Duration::from_secs(120), "took {took:?}");
    assert_eq!(session.tally.missed, 0, "{:?}", session.tally);
    assert_eq!(session.tally.reshoots, 0, "{:?}", session.tally);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2} of the picture; {:?}",
        session.tally
    );
}

#[test]
fn a_stream_that_skips_what_it_missed_has_those_patterns_shown_again() {
    // Twenty seconds behind; then frozen for eight seconds, and what the projector showed in
    // those eight seconds never arrives.
    let feed = late_feed(40_000, 600, (1_500, 240, Then::Skip));
    let (session, _editor, error, read, took) =
        scan_timed("phone that skips (scan test)", 255, move |n| {
            feed[n.min(feed.len() - 1)]
        });
    println!("took {took:?}: {:?}", session.tally);
    assert!(session.tally.reshoots >= 1, "{:?}", session.tally);
    assert!(took < Duration::from_secs(120), "took {took:?}");
    assert_eq!(session.tally.missed, 0, "{:?}", session.tally);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2} of the picture; {:?}",
        session.tally
    );
}

#[test]
fn what_the_steady_scan_cannot_read_is_photographed_pattern_by_pattern() {
    // Two seconds behind, and every time the second block is shown one of its pictures goes
    // missing (taken out by hand here: three freezes on cue are more than a feed can promise).
    let mut spoiled = Vec::new();
    let mut handed_over = None;
    let (session, _editor, error, read, took) = scan_watched(
        "phone that keeps losing a picture (scan test)",
        255,
        |n| n.checked_sub(60).unwrap_or(usize::MAX),
        |session| {
            let frame = session.frame;
            if session.steady.plain && handed_over.is_none() {
                // What the steady scan read is not photographed again.
                handed_over = Some((frame, session.steady.have.clone()));
            }
            let Some(pipe) = session.steady.pipe.as_deref_mut() else {
                return;
            };
            let second = pipe.blocks.get(2).map(|b| b.stripes.clone());
            let now = pipe.blocks.get(pipe.next).map(|b| b.stripes.clone());
            if now == second && pipe.pending.len() == 3 && !spoiled.contains(&pipe.next) {
                spoiled.push(pipe.next);
                pipe.pending.pop();
            }
        },
    );
    println!("took {took:?}: {:?}", session.tally);
    assert_eq!(spoiled.len(), 3, "three showings: {spoiled:?}");
    assert_eq!(session.tally.reshoots, 2, "{:?}", session.tally);
    // The other two blocks were read at a steady pace; the second went pattern by pattern,
    // from its coarsest stripe on.
    let (frame, have) = handed_over.unwrap();
    assert_eq!(have.iter().filter(|h| **h).count(), 16);
    assert_eq!(
        have.iter().position(|h| !*h),
        Some(0),
        "white and black apart"
    );
    assert_eq!(Some(frame), (2..have.len()).find(|&at| !have[at]));
    assert!(!session.steady());
    assert_eq!(session.tally.missed, 0, "{:?}", session.tally);
    assert!(
        error < STEADY_ERROR && read > 0.5,
        "error {error:.2} px over {read:.2} of the picture; {:?}",
        session.tally
    );
    // And the picture on the scan sheet got every pair of both axes, each in its turn.
    let frames = GrayCode::new(PW, PH).frames().len();
    assert_eq!(session.steady.cursor, [2 + (frames - 2) / 2, frames]);
    assert!(session.steady.waiting.iter().all(Option::is_none));
}

/// A projector small enough to run through quickly, and the camera watching it.
const PW: u32 = 64;
const PH: u32 = 36;
const CW: u32 = 128;
const CH: u32 = 72;

/// What a camera at twice the projector's size sees of a pattern.
fn view(pattern: &Gray) -> Arc<Frame> {
    Arc::new(Frame::from_fn(CW, CH, |x, y| {
        let l = if pattern.get(x / 2, y / 2) > 0 {
            220
        } else {
            20
        };
        [l, l, l, 255]
    }))
}

fn flat(level: u8) -> Gray {
    Gray::from_fn(CW, CH, |_, _| level)
}

/// A steady run and a camera that shows the projector at once, except when told not to look.
struct Rig {
    code: GrayCode,
    frames: Vec<PatternFrame>,
    detail: Detail,
    white: Gray,
    black: Gray,
    pipe: Pipeline,
    start: Instant,
    now: Instant,
    /// What is on the projector, and how many times each thing has gone up.
    up: Option<Shown>,
    showings: std::collections::HashMap<usize, u32>,
    wall: Arc<Frame>,
    eye: Arc<Frame>,
    strict: bool,
}

impl Rig {
    fn new() -> Self {
        let code = GrayCode::new(PW, PH);
        let frames = code.frames().to_vec();
        let (white, black) = (flat(220), flat(20));
        let detail = Detail::new(&white, &black, &flat(255)).unwrap();
        let start = Instant::now();
        let lit = view(&code.render(&PatternFrame::White));
        Self {
            pipe: Pipeline::new(&frames, SLOT, start),
            code,
            frames,
            detail,
            white,
            black,
            start,
            now: start,
            up: None,
            showings: std::collections::HashMap::new(),
            wall: Arc::clone(&lit),
            eye: lit,
            strict: true,
        }
    }

    /// Runs for `seconds`. The camera shows the projector unless `blind` says it is frozen
    /// just now: it is asked with what is up and which showing of it this is.
    fn run(&mut self, seconds: u64, blind: impl Fn(Shown, u32) -> bool) -> Vec<Found> {
        let mut found = Vec::new();
        let end = self.now + Duration::from_secs(seconds);
        while self.now < end {
            if let Some(shown) = self.pipe.play(self.now) {
                let picture = match shown {
                    Shown::Black => self.code.render(&PatternFrame::Black),
                    Shown::Stripe(at) => self.code.render(&self.frames[at]),
                    Shown::Marker { kind, .. } => marker(&self.code, &self.frames, kind).unwrap(),
                };
                self.wall = view(&picture);
                self.up = Some(shown);
                if let Shown::Stripe(at) = shown {
                    *self.showings.entry(at).or_default() += 1;
                }
            }
            let showing = match self.up {
                Some(Shown::Stripe(at)) => self.showings[&at],
                _ => 1,
            };
            if !self.up.is_some_and(|up| blind(up, showing)) {
                self.eye = Arc::clone(&self.wall);
            }
            let base = Base {
                white: &self.white,
                black: &self.black,
                footprint: &flat(255),
                frames: &self.frames,
                strict: self.strict,
            };
            self.pipe
                .read(&self.detail, &base, &self.eye, self.now, &mut found);
            self.now += Duration::from_millis(33);
        }
        found
    }
}

fn photos(found: &[Found]) -> Vec<usize> {
    found
        .iter()
        .filter_map(|f| match f {
            Found::Photo(at, _) => Some(*at),
            _ => None,
        })
        .collect()
}

fn count(found: &[Found], what: impl Fn(&Found) -> bool) -> usize {
    found.iter().filter(|f| what(f)).count()
}

#[test]
fn stripes_go_up_coarse_and_fine_by_turns_with_each_inverse_in_the_same_block() {
    let frames = GrayCode::new(PW, PH).frames().to_vec();
    let blocks = order(&frames);
    assert_eq!(blocks.iter().map(Vec::len).collect::<Vec<_>>(), [8, 8, 8]);
    let mut all: Vec<usize> = blocks.concat();
    let shown = all.clone();
    all.sort_unstable();
    assert_eq!(all, (2..frames.len()).collect::<Vec<_>>(), "each once");
    let bit = |at: usize| match frames[at] {
        PatternFrame::Bit { bit, .. } => bit,
        _ => unreachable!(),
    };
    // Six bits an axis: the finer half is bits 0 to 2, and no two of them are neighbours.
    for pair in shown.windows(2) {
        assert!(bit(pair[0]) >= 3 || bit(pair[1]) >= 3, "{pair:?}");
    }
    for block in &blocks {
        for &at in block.iter().filter(|at| at.is_multiple_of(2)) {
            assert!(block.contains(&(at + 1)), "{at} without its inverse");
        }
    }
    // An odd number of pairs leaves the last coarse one on its own with its inverse.
    let odd = GrayCode::new(32, PH).frames().to_vec();
    let last = order(&odd).concat();
    assert_eq!(last.len(), odd.len() - 2);
    assert_eq!(last[last.len() - 1], last[last.len() - 2] + 1);
}

#[test]
fn markers_are_half_lit_and_unlike_every_stripe_and_each_other() {
    let code = GrayCode::new(PW, PH);
    let frames = code.frames().to_vec();
    let apart = |a: &Gray, b: &Gray| {
        let differ = a.data.iter().zip(&b.data).filter(|(x, y)| x != y).count();
        differ as f64 / a.data.len() as f64
    };
    let markers: Vec<Gray> = (0..MARKERS)
        .map(|kind| marker(&code, &frames, kind).unwrap())
        .collect();
    for (n, m) in markers.iter().enumerate() {
        let lit = m.data.iter().filter(|v| **v > 0).count() as f64 / m.data.len() as f64;
        assert!((0.35..0.65).contains(&lit), "marker {n} lights {lit:.2}");
        for other in &markers[..n] {
            assert!(apart(m, other) > 0.35, "marker {n} is like another");
        }
        for stripe in &frames[2..] {
            let unlike = apart(m, &code.render(stripe));
            assert!(unlike > 0.35, "marker {n} is like {stripe:?}: {unlike:.2}");
        }
    }
    assert!(markable(&frames));
    // A code with two stripes an axis has none to make markers from.
    let few = GrayCode::coarse(PW, PH, 2);
    assert!(!markable(few.frames()));
    assert!(marker(&few, few.frames(), 3).is_none());
}

#[test]
fn every_pattern_is_read_in_order_once_the_opening_markers_are_seen() {
    let mut rig = Rig::new();
    let shown = order(&rig.frames).concat();
    assert!(!rig.pipe.done());
    // Black, six seconds of markers, three blocks of eight and their markers.
    assert_eq!(rig.pipe.to_show(rig.start), Duration::from_millis(36_500));
    let found = rig.run(38, |_, _| false);
    assert_eq!(photos(&found), shown);
    assert_eq!(count(&found, |f| matches!(f, Found::Again)), 0);
    assert_eq!(count(&found, |f| matches!(f, Found::Baseline)), 0);
    // The delay is measured at the opening and at each block's marker.
    assert_eq!(count(&found, |f| matches!(f, Found::Behind(_))), 4);
    assert!(rig.pipe.done());
    assert!(rig.pipe.left.is_empty());
    assert_eq!(rig.pipe.to_show(rig.now), Duration::ZERO);
    assert!(rig.pipe.faintest.iter().all(|f| f.is_some_and(|c| c > 0.9)));
    // The last marker stays up, and the camera going on showing it means nothing.
    assert!(rig.run(5, |_, _| false).is_empty());
    assert!(rig.pipe.done());
}

#[test]
fn a_block_with_a_picture_missing_is_shown_again_for_longer() {
    let mut rig = Rig::new();
    let lost = order(&rig.frames)[1][3];
    // The camera freezes while one pattern is up, the first time it is shown.
    let found = rig.run(38, |up, showing| up == Shown::Stripe(lost) && showing == 1);
    assert_eq!(photos(&found).len(), 16, "the other two blocks");
    assert!(!photos(&found).contains(&lost));
    assert_eq!(count(&found, |f| matches!(f, Found::Again)), 1);
    assert!(!rig.pipe.done());
    // Its eight go up again, a second and a half each, and are read.
    let found = rig.run(18, |_, _| false);
    assert_eq!(photos(&found), order(&rig.frames)[1]);
    assert!(rig.pipe.done());
    assert!(rig.pipe.left.is_empty());
}

#[test]
fn blocks_the_stream_skipped_are_known_by_the_marker_that_follows() {
    let mut rig = Rig::new();
    let blocks = order(&rig.frames);
    // Frozen from the second block's first pattern until the third block is under way: the
    // second block's marker is never seen, and the third block arrives short.
    let skipped: Vec<usize> = blocks[1].iter().chain(&blocks[2][..2]).copied().collect();
    let found = rig.run(38, |up, showing| {
        showing == 1
            && match up {
                Shown::Stripe(at) => skipped.contains(&at),
                Shown::Marker { closes, .. } => closes == Some(2),
                Shown::Black => false,
            }
    });
    assert_eq!(photos(&found), blocks[0]);
    assert_eq!(count(&found, |f| matches!(f, Found::Again)), 2);
    let found = rig.run(36, |_, _| false);
    assert_eq!(photos(&found), [&blocks[1][..], &blocks[2][..]].concat());
    assert!(rig.pipe.done());
}

#[test]
fn what_three_showings_cannot_read_is_left_for_the_pattern_by_pattern_scan() {
    let mut rig = Rig::new();
    let blocks = order(&rig.frames);
    let never = blocks[0][2];
    // 38 s for the first showing, then 13 s and 17 s for the two after it.
    let found = rig.run(75, |up, _| up == Shown::Stripe(never));
    assert_eq!(count(&found, |f| matches!(f, Found::Again)), 2);
    assert_eq!(photos(&found).len(), 16);
    assert!(rig.pipe.done(), "nothing more to wait for");
    assert_eq!(rig.pipe.left, blocks[0]);
}

#[test]
fn a_black_photo_that_is_not_black_is_found_out_by_the_opening_markers() {
    // The stream skipped over black: the "black" photo shows the first marker.
    let mut rig = Rig::new();
    let first = marker(&rig.code, &rig.frames, 0).unwrap();
    rig.black = Gray::from_fn(
        CW,
        CH,
        |x, y| if first.get(x / 2, y / 2) > 0 { 220 } else { 20 },
    );
    let found = rig.run(11, |_, _| false);
    assert_eq!(count(&found, |f| matches!(f, Found::Baseline)), 1);
    assert!(rig.pipe.markers.is_none());
    // Once photographing them again has been tried twice, the scan goes on regardless.
    let mut rig = Rig::new();
    rig.black = Gray::from_fn(
        CW,
        CH,
        |x, y| if first.get(x / 2, y / 2) > 0 { 220 } else { 20 },
    );
    rig.strict = false;
    let found = rig.run(11, |_, _| false);
    assert_eq!(count(&found, |f| matches!(f, Found::Baseline)), 0);
    assert!(rig.pipe.markers.is_some());
}

#[test]
fn a_camera_that_never_shows_the_markers_is_given_up_on() {
    let mut rig = Rig::new();
    let limit = Duration::from_secs(20);
    // Frozen on black: the marker that ends the opening run goes up eight and a half seconds
    // in, and the camera has twenty seconds from then to show it.
    let found = rig.run(28, |up, _| up != Shown::Black);
    assert!(found.is_empty());
    assert!(!rig.pipe.lost(rig.now, limit));
    rig.run(1, |up, _| up != Shown::Black);
    assert!(rig.pipe.lost(rig.now, limit));
    assert!(!rig.pipe.done());
    // A camera that shows everything but the marker that stays up at the end.
    let mut rig = Rig::new();
    let found = rig.run(60, |up, _| {
        matches!(
            up,
            Shown::Marker {
                closes: Some(3),
                ..
            }
        )
    });
    assert_eq!(photos(&found).len(), 16);
    assert!(!rig.pipe.done());
    assert!(rig.pipe.lost(rig.now, limit));
    assert!(!rig.pipe.lost(rig.now, Duration::from_secs(40)));
}

#[test]
fn a_stopped_run_is_flushed_and_what_it_read_is_not_photographed_again() {
    let t0 = Instant::now();
    let mut steady = Steady::default();
    // No steady run: the next pattern is the next pattern, and nothing needs flushing.
    assert_eq!(steady.after(4), 5);
    steady.now = Some(t0);
    steady.stop(Some(Duration::from_secs(20)));
    assert!(!steady.flushing(t0));
    // A run that is stopped leaves its patterns in the camera's stream for as long as the
    // camera runs behind, and a while more.
    let frames = GrayCode::new(PW, PH).frames().to_vec();
    steady.pipe = Some(Box::new(Pipeline::new(&frames, SLOT, t0)));
    steady.have = vec![false; frames.len()];
    steady.have[5] = true;
    steady.have[6] = true;
    assert_eq!(steady.after(4), 7);
    assert_eq!(steady.after(frames.len() - 1), frames.len());
    steady.plain = true;
    steady.stop(Some(Duration::from_secs(20)));
    assert!(steady.pipe.is_none() && steady.have.is_empty() && !steady.plain);
    assert!(steady.flushing(t0 + Duration::from_secs(25)));
    assert!(!steady.flushing(t0 + Duration::from_secs(26)));
    assert!(!steady.flushing(t0), "once over, it stays over");
    // With the delay unknown, the time white and black were given.
    steady.pipe = Some(Box::new(Pipeline::new(&frames, SLOT, t0)));
    steady.stop(None);
    assert!(steady.flushing(t0 + Duration::from_secs(5)));
    assert!(!steady.flushing(t0 + Duration::from_secs(6)));
}
