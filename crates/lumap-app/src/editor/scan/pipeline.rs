//! A scan at a steady pace, for a camera whose picture runs seconds behind. Waiting for the
//! camera to show each pattern before the next goes up costs the camera's whole delay forty-six
//! times: a quarter of an hour through a phone twenty seconds behind, longer than a hot phone
//! lasts. So when white has been up a few seconds and the camera has yet to show it, the
//! patterns stop waiting. Black and then every stripe pattern go up about one a second, and
//! the scan reads them out of the camera's stream as they arrive, by their order: each pattern
//! the projector held is a picture the camera holds (`pictures`), however late it shows it and
//! however it freezes and hurries on the way.
//!
//! Order alone is not proof, so three things make it so. The stripes are shown coarse and fine
//! by turns: fine stripes look alike to a camera that cannot resolve them, and two alike in a
//! row would be one picture. Between every eight stripes goes a marker, one of four chequered
//! patterns shown once each at the start: eight pictures between the markers expected, each
//! clear pattern the opposite of its inverse, is a block read; anything else (the stream
//! skipped, a hand went through the light) is shown again after the rest. And what cannot be
//! read this way after three showings goes back to the pattern-by-pattern scan.

use super::super::detail::{Detail, FLIPPED};
use super::super::pictures::{Picture, Pictures};
use super::super::sync::{self, thumbnail, thumbnail_of};
use super::{gray_frame, ScanSession, PATIENCE};
use crate::editor::camera;
use crate::editor::Editor;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::graycode::{Axis, GrayCode, PatternFrame};
use lumap_vision::Gray;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// White that the camera has not shown after this long is not waited for with the projector
/// idle, and black stays up this long in its turn: as long as a photo can take once the camera
/// does show them (`STEADY_WAIT`), and a little more.
const HOLD: Duration = Duration::from_millis(3500);
/// A camera this far behind is not waited for pattern by pattern: from here a steady scan is
/// the quicker one.
const BEHIND: Duration = Duration::from_millis(1500);
/// The least and the most each pattern stays up: the time a phone takes to fade a pattern in,
/// and a dozen of the camera's frames to hold it for.
const SLOT: Duration = Duration::from_millis(1000);
const SLOT_MAX: Duration = Duration::from_millis(2000);
const FADE: Duration = Duration::from_millis(500);
const SLOT_FRAMES: u32 = 12;
/// Kinds of marker.
const MARKERS: usize = 4;
/// Stripe patterns between two markers.
const BLOCK: usize = 8;
/// Times a block is shown before its patterns are left to the pattern-by-pattern scan.
const SHOWINGS: u32 = 3;
/// A stripe pair this clear (see `sync::pair_contrast`) must be a pattern and its inverse.
const CLEAR: f64 = 0.3;
/// Photos of a pattern and its inverse are opposites: brightness in one against the other
/// falls on a line sloping down (correlation near -1). Two patterns that do not belong
/// together are unrelated (near 0).
const OPPOSED: f64 = -0.2;

/// What the projector shows for one step of a steady scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Black,
    /// A marker of this kind; the block it closes, when it closes one.
    Marker {
        kind: usize,
        closes: Option<usize>,
    },
    /// A stripe pattern, by its place in the code's frames.
    Stripe(usize),
}

/// The stripe patterns between two markers.
#[derive(Debug, Clone)]
struct Block {
    stripes: Vec<usize>,
    /// Which showing of these stripes this is, from 1.
    showing: u32,
    /// When the marker that closes it went up.
    closed: Option<Instant>,
}

/// What the reader made of the camera's newest frame.
#[derive(Debug)]
enum Found {
    /// A stripe pattern's photo, by its place in the code's frames.
    Photo(usize, Gray),
    /// How far behind the camera showed a marker.
    Behind(Duration),
    /// A block has to be shown again.
    Again,
    /// The white or the black photo is not of white or black.
    Baseline,
}

/// The photos stripes are judged against.
struct Base<'a> {
    white: &'a Gray,
    black: &'a Gray,
    footprint: &'a Gray,
    frames: &'a [PatternFrame],
    /// Whether a white or black that looks wrong is still worth photographing again.
    strict: bool,
}

/// One steady run through a projector's patterns.
#[derive(Debug)]
pub(super) struct Pipeline {
    /// What goes up next, and for how long.
    queue: VecDeque<(Shown, Duration)>,
    /// When what is up has had its time.
    until: Instant,
    /// Since when everything has been shown and the last marker stays up.
    idle: Option<Instant>,
    slot: Duration,
    /// When black went up.
    black_at: Instant,
    /// Every block shown or to show, by number; block 0 is the opening run of markers.
    blocks: Vec<Block>,
    pictures: Pictures,
    /// The markers as the camera shows them, once the opening run has been seen.
    markers: Option<Vec<Vec<u8>>>,
    /// Before that: the last pictures seen, as their watched pixels and a thumbnail.
    opening: VecDeque<(Vec<u8>, Vec<u8>)>,
    /// The block whose closing marker is looked for next.
    next: usize,
    /// Photos of the pictures seen since the last marker.
    pending: Vec<Gray>,
    /// Those pictures cannot be the next block, whatever their number.
    spoiled: bool,
    /// The picture last dealt with as a marker, by when the camera first held it.
    answered: Option<Instant>,
    /// The picture last looked at while the camera still held it.
    glanced: Option<Instant>,
    /// Patterns that three showings did not get a photo of.
    left: Vec<usize>,
    /// The faintest stripe pair read so far on each axis (X, Y).
    faintest: [Option<f64>; 2],
}

/// The stripe patterns of a code in the order a steady scan shows them, a block at a time.
/// The pairs are sorted coarsest first and cut in half; then a coarse pattern, a fine one, the
/// inverse of each, so no two patterns a camera might not tell apart ever follow one another,
/// and a pattern and its inverse always fall in the same block.
fn order(frames: &[PatternFrame]) -> Vec<Vec<usize>> {
    let mut pairs: Vec<(u32, usize)> = frames
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f {
            PatternFrame::Bit {
                bit,
                inverted: false,
                ..
            } => Some((*bit, i)),
            _ => None,
        })
        .collect();
    pairs.sort_by_key(|(bit, _)| std::cmp::Reverse(*bit));
    let (coarse, fine) = pairs.split_at(pairs.len().div_ceil(2));
    let mut fours = Vec::new();
    for (n, (_, c)) in coarse.iter().enumerate() {
        match fine.get(n) {
            Some((_, f)) => fours.push(vec![*c, *f, c + 1, f + 1]),
            None => fours.push(vec![*c, c + 1]),
        }
    }
    fours.chunks(BLOCK / 4).map(<[_]>::concat).collect()
}

/// The stripes of each axis, coarsest first, as their bits.
fn bits(frames: &[PatternFrame], of: Axis) -> Vec<u32> {
    frames
        .iter()
        .filter_map(|f| match f {
            PatternFrame::Bit {
                axis,
                bit,
                inverted: false,
            } if *axis == of => Some(*bit),
            _ => None,
        })
        .collect()
}

/// True when a code has stripes enough to make markers from.
fn markable(frames: &[PatternFrame]) -> bool {
    bits(frames, Axis::X).len() >= 3 && bits(frames, Axis::Y).len() >= 3
}

/// A marker: broad stripes across laid over broad stripes down, lit where exactly one of them
/// is. Half lit like any stripe pattern, so the camera's exposure stays where it is; coarse,
/// so any camera resolves it; and unlike every stripe pattern and every other marker over half
/// the projection.
fn marker(code: &GrayCode, frames: &[PatternFrame], kind: usize) -> Option<Gray> {
    let stripe = |axis, at: usize| {
        let bit = *bits(frames, axis).get(at)?;
        Some(code.render(&PatternFrame::Bit {
            axis,
            bit,
            inverted: false,
        }))
    };
    // The coarsest stripe of an axis may light a sliver only; the next two never do.
    let (across, down) = (
        stripe(Axis::X, 1 + kind / 2)?,
        stripe(Axis::Y, 1 + kind % 2)?,
    );
    Some(Gray::from_fn(across.width, across.height, |x, y| {
        if (across.get(x, y) > 0) == (down.get(x, y) > 0) {
            0
        } else {
            255
        }
    }))
}

impl Pipeline {
    fn new(frames: &[PatternFrame], slot: Duration, now: Instant) -> Self {
        let mut queue = VecDeque::from([(Shown::Black, HOLD)]);
        for kind in 0..MARKERS {
            // The first follows black: the camera's exposure has that slot to come back in.
            let hold = if kind == 0 { slot * 2 } else { slot };
            queue.push_back((Shown::Marker { kind, closes: None }, hold));
        }
        let first = Shown::Marker {
            kind: 0,
            closes: Some(0),
        };
        queue.push_back((first, slot));
        let mut pipeline = Self {
            queue,
            until: now,
            idle: None,
            slot,
            black_at: now,
            blocks: vec![Block {
                stripes: Vec::new(),
                showing: 1,
                closed: None,
            }],
            pictures: Pictures::default(),
            markers: None,
            opening: VecDeque::new(),
            next: 0,
            pending: Vec::new(),
            spoiled: false,
            answered: None,
            glanced: None,
            left: Vec::new(),
            faintest: [None; 2],
        };
        for stripes in order(frames) {
            pipeline.add(stripes, 1);
        }
        pipeline
    }

    /// Queues a block and the marker that closes it.
    fn add(&mut self, stripes: Vec<usize>, showing: u32) {
        let number = self.blocks.len();
        // Shown again, each pattern stays up half as long again, then twice as long.
        let hold = (self.slot * (showing + 1) / 2).min(SLOT_MAX.max(self.slot));
        self.queue
            .extend(stripes.iter().map(|&s| (Shown::Stripe(s), hold)));
        let closing = Shown::Marker {
            kind: number % MARKERS,
            closes: Some(number),
        };
        self.queue.push_back((closing, self.slot));
        self.blocks.push(Block {
            stripes,
            showing,
            closed: None,
        });
        self.idle = None;
    }

    /// What goes up now, when the pattern that is up has had its time.
    fn play(&mut self, now: Instant) -> Option<Shown> {
        if now < self.until {
            return None;
        }
        let Some((shown, hold)) = self.queue.pop_front() else {
            self.idle.get_or_insert(now);
            return None;
        };
        self.until = now + hold;
        if let Shown::Marker {
            closes: Some(block),
            ..
        } = shown
        {
            self.blocks[block].closed = Some(now);
        }
        Some(shown)
    }

    /// How long until everything queued has been shown.
    fn to_show(&self, now: Instant) -> Duration {
        let queued: Duration = self.queue.iter().map(|(_, hold)| *hold).sum();
        queued + self.until.saturating_duration_since(now)
    }

    /// True once every block shown has been answered: read, queued again or given up on.
    fn done(&self) -> bool {
        self.markers.is_some() && self.next == self.blocks.len()
    }

    /// True when the camera should long have shown what it is waited for: the opening run of
    /// markers, or the marker that stays up once everything has been shown.
    fn lost(&self, now: Instant, limit: Duration) -> bool {
        let since = match self.markers {
            None => self.blocks[0].closed,
            Some(_) => self.idle,
        };
        since.is_some_and(|t| now.duration_since(t) > limit)
    }

    /// Takes the camera's newest frame and reports what it settles.
    fn read(
        &mut self,
        detail: &Detail,
        base: &Base<'_>,
        fresh: &Arc<Frame>,
        now: Instant,
        found: &mut Vec<Found>,
    ) {
        if let Some(over) = self.pictures.see(detail, fresh, now) {
            self.picture(detail, base, &over, true, found);
        }
        // A marker is known as soon as the camera holds it: the last one stays up for good.
        let held = self
            .pictures
            .lasting(now)
            .filter(|p| Some(p.since) != self.glanced)
            .cloned();
        if let Some(held) = held {
            self.glanced = Some(held.since);
            self.picture(detail, base, &held, false, found);
        }
    }

    /// One picture the camera held: `over` when it has ended, so its photo can be taken.
    fn picture(
        &mut self,
        detail: &Detail,
        base: &Base<'_>,
        picture: &Picture,
        over: bool,
        found: &mut Vec<Found>,
    ) {
        let same = |a: &[u8], b: &[u8]| detail.differs(a, b) <= FLIPPED;
        let Some(markers) = &self.markers else {
            // The opening run: four pictures, no two alike, and then the first again. What
            // came before it (black, or the end of a run that was stopped) slides out of view.
            let run: Vec<&Vec<u8>> = self.opening.iter().map(|(sample, _)| sample).collect();
            let opened = run.len() == MARKERS
                && same(run[0], &picture.sample)
                && (0..MARKERS).all(|i| (0..i).all(|j| !same(run[i], run[j])));
            if opened {
                let lit = |before: &[u8], after: &[u8]| sync::lit(before, after) == Some(true);
                let (white, black) = (thumbnail_of(base.white), thumbnail_of(base.black));
                // Every marker lights half of what white lights and black does not. A white
                // or a black photo that is neither was taken of something else: the stream
                // skipped over the real one.
                let sound = self
                    .opening
                    .iter()
                    .all(|(_, small)| lit(&black, small) && lit(small, &white));
                if base.strict && !sound {
                    self.opening.clear();
                    found.push(Found::Baseline);
                    return;
                }
                self.markers = Some(self.opening.drain(..).map(|(sample, _)| sample).collect());
                self.answer(0, picture.since, found);
            } else if over {
                let small = picture.frames.last().map(|f| thumbnail(f));
                self.opening
                    .push_back((picture.sample.clone(), small.unwrap_or_default()));
                if self.opening.len() > MARKERS {
                    self.opening.pop_front();
                }
            }
            return;
        };
        match markers.iter().position(|m| same(m, &picture.sample)) {
            Some(kind) if self.answered != Some(picture.since) => {
                self.answered = Some(picture.since);
                self.marker(kind, picture.since, base, found);
            }
            Some(_) => {}
            None if over && !self.spoiled => {
                match camera::median(&picture.frames) {
                    Some(photo) => self.pending.push(Gray::from_rgba(&photo)),
                    None => self.spoiled = true,
                }
                // Far more pictures than a block holds: not worth their photos.
                if self.pending.len() > 2 * BLOCK {
                    self.pending.clear();
                    self.spoiled = true;
                }
            }
            None => {}
        }
    }

    /// The camera shows a marker of this kind, first held at `since`.
    fn marker(&mut self, kind: usize, since: Instant, base: &Base<'_>, found: &mut Vec<Found>) {
        // The next block this kind of marker closes, of those whose marker has gone up.
        let shown = |b: &Block| b.closed.is_some_and(|t| t <= since);
        let number =
            (self.next..self.blocks.len()).find(|&n| n % MARKERS == kind && shown(&self.blocks[n]));
        let Some(number) = number else {
            // The marker before, once more: whatever came between was no block.
            self.spoiled |= !self.pending.is_empty();
            return;
        };
        let photos = std::mem::take(&mut self.pending);
        let whole = number == self.next
            && !self.spoiled
            && photos.len() == self.blocks[number].stripes.len();
        let from = self.next;
        self.answer(number, since, found);
        if !(whole && self.prove(number, photos, base, found)) {
            // Its own block was misread, and any before it the stream skipped altogether.
            for missed in from..=number {
                self.again(missed, found);
            }
        }
    }

    /// Block `number`'s marker has been seen: the next one is looked for from here.
    fn answer(&mut self, number: usize, since: Instant, found: &mut Vec<Found>) {
        if let Some(up) = self.blocks[number].closed {
            found.push(Found::Behind(since.saturating_duration_since(up)));
        }
        self.answered = Some(since);
        self.next = number + 1;
        self.spoiled = false;
        self.pending.clear();
    }

    /// Checks a block's photos pair by pair and hands them on; false when a pattern and its
    /// inverse turn out not to belong together.
    fn prove(
        &mut self,
        number: usize,
        photos: Vec<Gray>,
        base: &Base<'_>,
        found: &mut Vec<Found>,
    ) -> bool {
        let stripes = self.blocks[number].stripes.clone();
        let mut faintest = self.faintest;
        for (at, &pattern) in stripes.iter().enumerate() {
            // A pattern is followed in the code's frames by its inverse.
            let (Some(PatternFrame::Bit { axis, .. }), Some(inverse)) = (
                base.frames
                    .get(pattern)
                    .filter(|_| pattern.is_multiple_of(2)),
                stripes.iter().position(|&s| s == pattern + 1),
            ) else {
                continue;
            };
            let (a, b) = (&photos[at], &photos[inverse]);
            let Some(contrast) = sync::pair_contrast(a, b, base.white, base.black, base.footprint)
            else {
                continue;
            };
            if base.strict && sync::overshot(contrast) {
                found.push(Found::Baseline);
                return true;
            }
            let apart = sync::opposition(a, b, base.footprint);
            if contrast >= CLEAR && apart.is_some_and(|o| o > OPPOSED) {
                return false;
            }
            let faint = &mut faintest[usize::from(*axis == Axis::Y)];
            *faint = Some(faint.map_or(contrast, |f: f64| f.min(contrast)));
        }
        self.faintest = faintest;
        found.extend(
            stripes
                .into_iter()
                .zip(photos)
                .map(|(s, photo)| Found::Photo(s, photo)),
        );
        true
    }

    /// Queues a block's stripes once more, or gives them up after the last showing.
    fn again(&mut self, number: usize, found: &mut Vec<Found>) {
        let Block {
            stripes, showing, ..
        } = self.blocks[number].clone();
        if stripes.is_empty() {
            return;
        }
        if showing >= SHOWINGS {
            self.left.extend(stripes);
        } else {
            self.add(stripes, showing + 1);
            found.push(Found::Again);
        }
    }
}

/// A projector's steady scan, and what outlasts it.
#[derive(Debug, Default)]
pub(super) struct Steady {
    pipe: Option<Box<Pipeline>>,
    /// The patterns photographed at a steady pace, by their place in the code's frames.
    have: Vec<bool>,
    /// The steady scan gave up on this projector: pattern by pattern from here.
    plain: bool,
    /// Until when the camera may still be showing patterns of a run that was stopped.
    flush: Option<Instant>,
    /// When the scan last ran.
    now: Option<Instant>,
    /// The camera has shown something other than a flat picture since the run began: from
    /// then on a flat picture is a phone's paused screen, not the black the run began with.
    lively: bool,
    /// Stripe photos the preview has yet to read, by their place in the code's frames, and
    /// where it has got to on each axis (X, Y): it reads an axis coarsest first.
    waiting: Vec<Option<Gray>>,
    cursor: [usize; 2],
}

impl Steady {
    /// Ends the steady run, if there is one, and starts the projector afresh. The camera goes
    /// on showing what the projector already showed for as long as it runs behind, and stripes
    /// arriving late could pass for the next white: `flushing` says until when.
    pub(super) fn stop(&mut self, lag: Option<Duration>) {
        if self.pipe.take().is_some() {
            let behind = lag.unwrap_or(HOLD);
            self.flush = self
                .now
                .map(|t| t + behind * 5 / 4 + Duration::from_secs(1));
        }
        self.have.clear();
        self.waiting.clear();
        self.plain = false;
        self.lively = false;
    }

    /// True while the camera may still be showing a run that was stopped.
    pub(super) fn flushing(&mut self, now: Instant) -> bool {
        if self.flush.is_some_and(|t| now >= t) {
            self.flush = None;
        }
        self.flush.is_some()
    }

    /// The pattern to photograph after `frame`: the next one a steady scan did not get.
    pub(super) fn after(&self, frame: usize) -> usize {
        (frame + 1..)
            .find(|&i| !self.have.get(i).copied().unwrap_or(false))
            .unwrap_or(frame + 1)
    }
}

impl ScanSession {
    /// True while the patterns go up at a steady pace and are read as the camera shows them.
    pub fn steady(&self) -> bool {
        self.steady.pipe.is_some()
    }

    /// How long a steady scan still has to run: what is left to show, and the camera's delay
    /// before it has shown the last of it.
    pub fn steady_left(&self, now: Instant) -> Option<Duration> {
        let pipe = self.steady.pipe.as_ref()?;
        Some(pipe.to_show(now) + self.lag.unwrap_or_default())
    }

    /// True when this camera is not worth waiting for pattern by pattern: white went up a
    /// while ago and the camera has yet to show it, or white is photographed and showed late.
    /// (White that has just shown is left up until its photo is taken: black would be in the
    /// camera's picture before a slow exposure had settled on white.)
    fn behind(&self, frames: &[PatternFrame], now: Instant) -> bool {
        let late = match (self.frame, self.changed_at) {
            (0, None) => now.duration_since(self.shown_at) >= HOLD,
            (1, _) => self.lags.last().is_some_and(|lag| *lag >= BEHIND),
            _ => false,
        };
        late && !self.steady.plain && markable(frames)
    }

    /// Starts the steady run: black goes up now.
    fn set_pace(&mut self, id: &str, frames: &[PatternFrame], seen: u64, now: Instant) {
        // The camera's frames come this far apart, going by those it sent while white was up.
        let sent = u32::try_from(seen.saturating_sub(self.seen_at_show)).unwrap_or(u32::MAX);
        let apart = now.duration_since(self.shown_at) / sent.max(1);
        let slot = (FADE + apart * SLOT_FRAMES).clamp(SLOT, SLOT_MAX);
        log::info!(
            target: "lumap::scan",
            "{id}: the camera runs behind, so the patterns go up one every {} ms without \
             waiting for it",
            slot.as_millis()
        );
        self.steady.have = vec![false; frames.len()];
        self.steady.pipe = Some(Box::new(Pipeline::new(frames, slot, now)));
    }

    /// Puts up whatever the steady run shows next.
    fn play(&mut self, editor: &mut Editor, id: &str, frames: &[PatternFrame], now: Instant) {
        let (Some(pipe), Some(code)) = (&mut self.steady.pipe, &self.code) else {
            return;
        };
        let picture = match pipe.play(now) {
            None => return,
            Some(Shown::Black) => Some(code.render(&PatternFrame::Black)),
            Some(Shown::Stripe(at)) => frames.get(at).map(|f| code.render(f)),
            Some(Shown::Marker { kind, .. }) => marker(code, frames, kind),
        };
        if let Some(picture) = picture {
            editor.scan_pattern = Some((id.to_string(), Arc::new(gray_frame(&picture))));
        }
    }

    /// Puts the pattern to photograph next on the projector, and says when it went up. In a
    /// steady run the patterns go up on their own, and black went up a while ago.
    pub(super) fn put_up(
        &mut self,
        editor: &mut Editor,
        id: &str,
        frames: &[PatternFrame],
        seen: u64,
        now: Instant,
    ) -> Instant {
        if self.frame == 1 && self.steady.pipe.is_none() && self.behind(frames, now) {
            self.set_pace(id, frames, seen, now);
            self.play(editor, id, frames, now);
        }
        if let Some(pipe) = &self.steady.pipe {
            return pipe.black_at;
        }
        if let (Some(code), Some(pattern)) = (&self.code, frames.get(self.frame)) {
            editor.scan_pattern =
                Some((id.to_string(), Arc::new(gray_frame(&code.render(pattern)))));
        }
        now
    }

    /// Runs the steady scan for this frame of the editor. True when that is all there is to
    /// do; false when the pattern-by-pattern scan goes on: there is no steady run, or white and
    /// black are still to be photographed (as ever, only the projector does not wait).
    pub(super) fn keep_pace(
        &mut self,
        editor: &mut Editor,
        stream: &dyn CameraStream,
        id: &str,
        frames: &[PatternFrame],
        now: Instant,
    ) -> bool {
        self.steady.now = Some(now);
        let seen = stream.frames_seen();
        if self.steady.pipe.is_none() {
            if !(self.frame == 0 && self.shown && self.behind(frames, now)) {
                return false;
            }
            self.set_pace(id, frames, seen, now);
        }
        self.play(editor, id, frames, now);
        if self.frame < 2 {
            return false;
        }
        if seen > self.collected_seen {
            self.collected_seen = seen;
            if let Some(fresh) = stream.latest() {
                self.read_ahead(editor, id, frames, &fresh, now);
            }
        }
        true
    }

    /// Reads the stripes out of the camera's stream as it shows them.
    fn read_ahead(
        &mut self,
        editor: &mut Editor,
        id: &str,
        frames: &[PatternFrame],
        fresh: &Arc<Frame>,
        now: Instant,
    ) {
        // A phone's paused screen is no pattern; one that stays ends the scan. Until the
        // markers show, though, the camera is on the black the run began with, as flat as that.
        self.steady.lively = self.steady.lively
            || !lumap_vision::feed::is_blank(fresh.width, fresh.height, &fresh.rgba);
        let paused = self.steady.lively
            && frames
                .get(2)
                .is_some_and(|stripe| self.waiting_out_blank(editor, fresh, *stripe, now));
        if paused {
            return;
        }
        let limit = PATIENCE.max(self.lag.unwrap_or_default() * 5 / 2);
        let mut found = Vec::new();
        let mut over = true;
        if let (Some(pipe), Some(detail), Some(white), Some(black), Some(framing)) = (
            &mut self.steady.pipe,
            &self.detail,
            &self.white_gray,
            &self.black_gray,
            &self.framing,
        ) {
            let base = Base {
                white,
                black,
                footprint: &framing.footprint,
                frames,
                strict: self.visibility_retries < 2,
            };
            pipe.read(detail, &base, fresh, now, &mut found);
            if pipe.markers.is_none() && pipe.lost(now, limit) && base.strict {
                // The opening markers never came: the stream lost the start of the run.
                found.push(Found::Baseline);
            }
            over = pipe.done() || pipe.lost(now, limit);
        }
        // With too little of the picture lit to watch, there is nothing to read ahead by.
        let mut baseline = false;
        for find in found {
            match find {
                Found::Photo(at, photo) => self.keep_photo(id, at, photo),
                Found::Behind(lag) => {
                    self.lags.push(lag);
                    self.lag = sync::typical(&self.lags);
                }
                Found::Again => self.tally.reshoots += 1,
                Found::Baseline => baseline = true,
            }
        }
        if baseline {
            log::info!(target: "lumap::scan", "{id}: the steady scan cannot trust its white and black photos; photographing them again");
            self.visibility_retries += 1;
            self.retry_visibility(editor);
        } else if over {
            self.hand_over(editor, id, frames, now);
        }
    }

    /// A stripe pattern's photo from the steady run: to the decoder, and to the preview.
    fn keep_photo(&mut self, id: &str, at: usize, photo: Gray) {
        if std::env::var_os("LUMAP_SCAN_DEBUG").is_some() {
            let path = self.root.join(id).join("captures");
            let (w, h, data) = (photo.width, photo.height, photo.data.clone());
            std::thread::spawn(move || {
                let _ = std::fs::create_dir_all(&path);
                if let Some(img) = image::GrayImage::from_raw(w, h, data) {
                    let _ = img.save(path.join(format!("{at:02}.png")));
                }
            });
        }
        if let Some(decoder) = &mut self.decoder {
            decoder.add(at, &photo);
        }
        self.tally.seen += 1;
        if let Some(have) = self.steady.have.get_mut(at) {
            *have = true;
        }
        self.frame = 2 + self.steady.have.iter().filter(|h| **h).count();
        self.develop(at, photo);
    }

    /// A stripe photo for the preview. The preview reads each axis coarsest first, and a
    /// steady scan photographs the stripes in another order: each pair is handed on once the
    /// coarser pairs of its axis have been.
    pub(super) fn develop(&mut self, at: usize, photo: Gray) {
        let (Some(code), Some(preview), Some(white), Some(black)) = (
            &self.code,
            &mut self.preview,
            &self.white_gray,
            &self.black_gray,
        ) else {
            return;
        };
        let frames = code.frames();
        let Steady {
            waiting, cursor, ..
        } = &mut self.steady;
        if waiting.len() != frames.len() {
            *waiting = vec![None; frames.len()];
            *cursor = [2, 2 + 2 * bits(frames, Axis::X).len()];
        }
        if let Some(slot) = waiting.get_mut(at) {
            *slot = Some(photo);
        }
        for axis in [Axis::X, Axis::Y] {
            let next = &mut cursor[usize::from(axis == Axis::Y)];
            while matches!(frames.get(*next), Some(PatternFrame::Bit { axis: a, .. }) if *a == axis)
            {
                let (Some(Some(a)), Some(Some(b))) = (waiting.get(*next), waiting.get(*next + 1))
                else {
                    break;
                };
                preview.add(axis, a, b, white, black);
                waiting[*next] = None;
                waiting[*next + 1] = None;
                *next += 2;
            }
        }
    }

    /// The steady run is over. With every pattern photographed the projector is done;
    /// otherwise the ones it did not get are photographed pattern by pattern, a pattern
    /// always together with its inverse.
    fn hand_over(&mut self, editor: &mut Editor, id: &str, frames: &[PatternFrame], now: Instant) {
        let Some(pipe) = self.steady.pipe.take() else {
            return;
        };
        let have = &mut self.steady.have;
        for pattern in (2..frames.len().saturating_sub(1)).step_by(2) {
            let both = have[pattern] && have[pattern + 1];
            (have[pattern], have[pattern + 1]) = (both, both);
        }
        let read = have.iter().filter(|h| **h).count();
        log::info!(
            target: "lumap::scan",
            "{id}: {read} of {} stripe patterns read at a steady pace, {} block(s) shown again",
            frames.len().saturating_sub(2),
            self.tally.reshoots
        );
        self.frame = self.steady.after(1);
        if self.frame >= frames.len() {
            self.finish_projector(editor, id, frames.len(), now);
            return;
        }
        log::info!(target: "lumap::scan", "{id}: the rest pattern by pattern ({} could not be read at a steady pace)", pipe.left.len());
        self.steady.plain = true;
        self.shown = false;
        self.reshot = false;
        self.last_pattern = None;
        self.pair_contrast = pipe.faintest;
    }
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
