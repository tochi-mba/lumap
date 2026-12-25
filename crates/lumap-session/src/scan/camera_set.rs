//! The camera is set for the scan: focus, exposure, gain and white balance, before the first
//! white, and handed back when the scan ends however it ends (see [`crate::camera::keep`]).
//!
//! In order: fine upright stripes light half of the wall while the camera settles by itself, and
//! black and white are photographed as it makes them alone. Then white balance is held, the gain
//! goes to its least and the exposure is held at the longest one that does not burn a white
//! wall, with gain added last if white is still dim. Exposure comes before focus so that every
//! picture of the focus walk can be compared. Focus is walked over its range by the stripes'
//! contrast and moved only when that is clearly sharper than autofocus was.
//!
//! The scan never gets a worse picture than the camera made by itself: exposure and gain go
//! back when white came out no better with lumap's, and focus when the stripes are less sharp.
//! Each projector lights another wall, so the camera is set anew for each, from its own values.
//!
//! What the camera says it did is not enough: its picture must darken with a shorter exposure
//! and come back with the first one, or everything goes back and the scan runs as it would
//! without this. The same happens when the camera has nothing to set, refuses, or takes too
//! long. The scan never fails for it.

use super::{
    camera, sync, thumbnail, CameraHub, Editor, Frame, Gray, Kind, Phase, ScanSession, WARM_UP,
};
use crate::camera::keep::{Answer, Keeper};
use lumap_sources::live_input::camera::{CameraStream, Control, ControlKind};
use lumap_vision::framing::{self, Framing};
use search::{ExposureWalk, FocusWalk, Focused, GainWalk, Lit, Wall, DIMMEST};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[path = "camera_search.rs"]
mod search;
#[path = "camera_told.rs"]
mod told;

/// How long the camera may take to say what it has: its helper starts first.
const LIST_WAIT: Duration = Duration::from_secs(8);
/// How long it may take over one change.
const SET_WAIT: Duration = Duration::from_secs(4);
/// The camera's lag while it has not been measured.
const UNKNOWN_LAG: Duration = Duration::from_millis(600);
/// How long after the lag a change has reached the picture whole.
const REACHED: Duration = Duration::from_millis(200);
/// How long the camera's own automatic gets before what it made is measured.
const BY_ITSELF: Duration = Duration::from_millis(1500);
/// The longest a picture is waited for to hold still.
const STILL_WAIT: Duration = Duration::from_millis(2500);
/// Pictures whose median is measured.
const PICTURES: usize = 3;
/// How long the focus walk may take.
const FOCUS_LIMIT: Duration = Duration::from_secs(8);
/// How long all of it may take once the camera has said what it has.
const LIMIT: Duration = Duration::from_secs(30);
/// Times the camera is set for one projector: at first, and once more when it was moved.
const RUNS: u8 = 2;
/// How much the wall's white may change from the first photo to the last with the camera held.
const HELD: f64 = 0.12;
/// The stripes up while the camera settles, projector pixels.
const FIRST_STRIPES: u32 = 16;

/// The longest the camera is waited for at one projector: to say what it has, to be set, and to
/// end a focus walk begun just before the time was up. A slow camera's last answers and pictures
/// add a few seconds, and a camera that was moved is set once more.
#[must_use]
pub fn longest_to_set_camera() -> Duration {
    LIST_WAIT + LIMIT + FOCUS_LIMIT
}

/// Why the camera was not set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unset {
    /// lumap cannot reach its settings, or it has none.
    Nothing,
    /// It refused, or said yes and its picture did not follow.
    Unheeded,
    /// It did not answer in time.
    Silent,
    /// Nothing the projector lights could be found: the scan itself says so next.
    Dark,
}

/// The camera's settings during a scan.
#[derive(Default)]
pub(super) struct CameraSet {
    /// Where the camera's own values are kept; `None` leaves the camera alone.
    path: Option<PathBuf>,
    /// The search under way.
    run: Option<Run>,
    /// What holds the camera's settings, until they are handed back.
    keeper: Option<Keeper>,
    /// The projector it is set for, counted as the scan does.
    projector: usize,
    runs: u8,
    /// This look at the wall has had its turn.
    over: bool,
    held: Vec<ControlKind>,
    /// What was held for the projectors before this one.
    before: Vec<ControlKind>,
    /// What went back because the camera's own picture was no worse.
    left: Vec<ControlKind>,
    unset: Option<Unset>,
    /// The mains the camera is set for and those here, when they differ (1 is 50 Hz and 2 is
    /// 60 Hz).
    mains: Option<(i32, i32)>,
    /// The wall's white was brighter or dimmer at the end than at the start all the same.
    changed: bool,
    /// What the camera was set to when the search was done, for the photos that are kept.
    now: Vec<Control>,
}

impl CameraSet {
    /// What the camera is set to, by the name of each setting, and the settings it chooses by
    /// itself. Nothing when lumap did not get to set it.
    pub(super) fn values(&self) -> (BTreeMap<String, i32>, Vec<String>) {
        let key = |c: &Control| c.kind.key().to_string();
        (
            self.now.iter().map(|c| (key(c), c.value)).collect(),
            self.now.iter().filter(|c| c.auto).map(key).collect(),
        )
    }

    /// Hands the camera its own values back. Any number of times.
    pub(super) fn give_back(&mut self) {
        self.run = None;
        if let Some(keeper) = &mut self.keeper {
            keeper.give_back();
        }
    }

    /// The camera was moved: it is set once more from its own values.
    fn again(&mut self) {
        if matches!(self.unset, None | Some(Unset::Dark)) && self.runs < RUNS {
            (self.run, self.unset) = (None, None);
            self.held.clear();
            self.over = false;
        }
    }

    /// The scan is at `projector`. What suited the wall of the one before may burn this one's or
    /// leave it dim, so the camera is set anew; not one that has nothing to set or does not
    /// follow, which is no different here.
    fn at(&mut self, projector: usize) {
        if projector == self.projector {
            return;
        }
        (self.projector, self.runs, self.run) = (projector, 0, None);
        self.before.append(&mut self.held);
        if matches!(self.unset, None | Some(Unset::Dark)) {
            (self.unset, self.over) = (None, false);
        }
    }

    /// The camera is lent to another app: it goes as it was. It is set anew when it is back
    /// before the first photo.
    pub(super) fn lent(&mut self) {
        self.held.clear();
        self.now.clear();
        self.give_back();
    }

    /// The camera is not set in this scan, and why.
    fn stop(&mut self, why: Unset) {
        self.unset = Some(why);
        self.over = true;
        self.held.clear();
        self.now.clear();
        self.give_back();
    }
}

/// What the scan shows while the camera is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Nothing,
    Stripes(u32),
    Black,
    White,
}

/// Which photo is being waited for, and so what is being set.
#[derive(Debug)]
enum Step {
    /// The camera is asked what it has.
    Ask,
    /// It settles on the stripes by itself, and is asked where it is then.
    Settle,
    /// The room, with the projector black, as the camera makes it by itself.
    OwnBlack,
    /// White, as the camera makes it by itself.
    OwnWhite,
    /// The room at the first exposure, when the camera saw no light by itself.
    Black,
    /// White, at one exposure and gain after another.
    White,
    /// White a stop from the exposure that was kept: darker when true, else brighter.
    Probe(bool),
    /// White at the exposure that was kept, once more.
    Kept(bool),
    /// Black at the exposure that was kept.
    BlackAgain,
    /// The stripes as autofocus sees them.
    Autofocus,
    /// The stripes with the lens held at one place after another.
    Focus(FocusWalk, i32),
    /// The stripes with the lens at the place that was chosen.
    FocusKept(FocusWalk),
    /// The last changes are being made.
    Finish,
}

/// How the search stands.
enum Status {
    Busy,
    Done,
    Not(Unset),
}

/// One look: waits for a change to reach the picture and for that to hold still.
struct Look {
    since: Instant,
    wait: Duration,
    seen: u64,
    previous: Option<Vec<u8>>,
    still: u32,
    pictures: Vec<Arc<Frame>>,
}

impl Look {
    fn new(now: Instant, wait: Duration) -> Self {
        Self {
            since: now,
            wait,
            seen: 0,
            previous: None,
            still: 0,
            pictures: Vec::new(),
        }
    }

    /// The photo, once there is one.
    fn photo(&mut self, stream: &dyn CameraStream, now: Instant) -> Option<Gray> {
        let waited = now.saturating_duration_since(self.since);
        let seen = stream.frames_seen();
        if waited < self.wait || seen == self.seen {
            return None;
        }
        self.seen = seen;
        let fresh = stream.latest()?;
        if self.pictures.is_empty() {
            let small = thumbnail(&fresh);
            let still = self
                .previous
                .as_ref()
                .is_some_and(|before| sync::still(before, &small, None));
            self.still = if still { self.still + 1 } else { 0 };
            self.previous = Some(small);
            if self.still < 2 && waited < self.wait + STILL_WAIT {
                return None;
            }
        }
        self.pictures.push(fresh);
        if self.pictures.len() < PICTURES {
            return None;
        }
        camera::median(&self.pictures).map(|photo| Gray::from_rgba(&photo))
    }
}

/// What the camera made by itself.
struct Own {
    black: Gray,
    white: Gray,
    wall: Wall,
}

/// One change to make: what, to which value, and whether the camera chooses it itself.
type Change = (ControlKind, i32, bool);

/// The search for the camera's settings.
struct Run {
    step: Step,
    shown: Shown,
    look: Look,
    /// When the camera said what it has.
    began: Option<Instant>,
    focus_began: Instant,
    /// Since when an answer is due, and the change it is about (none: what the camera has).
    asked: Option<Instant>,
    change: Option<Change>,
    /// Changes still to make before the next look.
    changes: VecDeque<Change>,
    /// What the camera has, as it last said.
    has: Vec<Control>,
    /// The same with every change made since.
    now: Vec<Control>,
    /// What it had before lumap changed anything.
    had: Vec<Control>,
    held: Vec<ControlKind>,
    /// What went back to how it was, because the camera's own picture was no worse.
    left: Vec<ControlKind>,
    /// The camera refused to have its lens moved.
    stiff: bool,
    lag: Option<Duration>,
    exposure: Option<ExposureWalk>,
    gain: Option<GainWalk>,
    own: Option<Own>,
    black: Option<Gray>,
    white: Option<Gray>,
    /// White a stop from the exposure that was kept.
    probed: Option<Gray>,
    framing: Option<Framing>,
    /// How sharp the stripes were with autofocus.
    sharp: f64,
    /// How many pixels wide the projector is.
    across: u32,
}

impl Run {
    fn new(now: Instant, across: u32, lag: Option<Duration>) -> Self {
        Self {
            step: Step::Ask,
            shown: Shown::Nothing,
            look: Look::new(now, UNKNOWN_LAG),
            began: None,
            focus_began: now,
            asked: Some(now),
            change: None,
            changes: VecDeque::new(),
            has: Vec::new(),
            now: Vec::new(),
            had: Vec::new(),
            held: Vec::new(),
            left: Vec::new(),
            stiff: false,
            lag,
            exposure: None,
            gain: None,
            own: None,
            black: None,
            white: None,
            probed: None,
            framing: None,
            sharp: 0.0,
            across,
        }
    }

    /// What this step needs on the wall.
    fn wanted(&self) -> Shown {
        match self.step {
            Step::Ask | Step::Settle => Shown::Stripes(FIRST_STRIPES),
            Step::OwnBlack | Step::Black | Step::BlackAgain => Shown::Black,
            Step::OwnWhite | Step::White | Step::Probe(_) | Step::Kept(_) => Shown::White,
            Step::Autofocus | Step::Focus(..) | Step::FocusKept(_) => Shown::Stripes(self.stripe()),
            Step::Finish => self.shown,
        }
    }

    /// The control `kind`, when it can be set by hand.
    fn by_hand(&self, kind: ControlKind) -> Option<Control> {
        self.has
            .iter()
            .copied()
            .find(|c| c.kind == kind && c.can_manual && c.max > c.min)
    }

    /// How many camera pixels wide the projector's light is.
    fn seen_across(&self) -> u32 {
        self.framing
            .as_ref()
            .and_then(|f| f.bounds)
            .map_or(0, |[left, _, right, _]| right.saturating_sub(left))
    }

    fn stripe(&self) -> u32 {
        search::stripe_for(self.across, self.seen_across())
    }

    /// Goes to `step`. Its photo is taken once its picture is up and the changes are made.
    fn go(&mut self, step: Step, now: Instant) -> Status {
        self.step = step;
        self.look_anew(now);
        Status::Busy
    }

    /// Starts a fresh look, for once the camera shows what is new and has settled on it.
    fn look_anew(&mut self, now: Instant) {
        let least = if matches!(self.step, Step::OwnWhite | Step::Autofocus) {
            BY_ITSELF
        } else {
            Duration::ZERO
        };
        let shows = self.lag.unwrap_or(UNKNOWN_LAG) + REACHED;
        self.look = Look::new(now, least.max(shows));
    }

    /// Advances the search by a frame. `warm` once the camera has run for a while.
    fn tick(
        &mut self,
        keeper: &mut Keeper,
        stream: &dyn CameraStream,
        warm: bool,
        now: Instant,
    ) -> Status {
        if let Some(since) = self.asked {
            let Some(answer) = keeper.poll() else {
                let limit = if matches!(self.step, Step::Ask) {
                    LIST_WAIT
                } else {
                    SET_WAIT
                };
                if now.saturating_duration_since(since) >= limit {
                    return Status::Not(Unset::Silent);
                }
                return Status::Busy;
            };
            self.asked = None;
            let status = match self.change.take() {
                Some(change) => self.made(change, answer, now),
                None => self.listed(answer, now),
            };
            if !matches!(status, Status::Busy) {
                return status;
            }
        }
        if let Some((kind, value, auto)) = self.changes.pop_front() {
            keeper.set(kind, value, auto);
            (self.asked, self.change) = (Some(now), Some((kind, value, auto)));
            return Status::Busy;
        }
        if matches!(self.step, Step::Finish) {
            return Status::Done;
        }
        let long = |t: Instant| now.saturating_duration_since(t) >= LIMIT;
        if self.began.is_some_and(long) {
            match self.step {
                Step::Focus(..) | Step::FocusKept(_) => {}
                // The exposure is found; the focus stays the camera's.
                Step::BlackAgain | Step::Autofocus => return self.finish(),
                _ => return Status::Not(Unset::Silent),
            }
        }
        if matches!(self.step, Step::Settle) && !warm {
            self.look_anew(now);
        }
        self.time_white(stream, now);
        let Some(photo) = self.look.photo(stream, now) else {
            return Status::Busy;
        };
        if matches!(self.step, Step::Autofocus) {
            let Some(sharp) = self.sharpness(&photo) else {
                return self.finish();
            };
            self.sharp = sharp;
        } else if !matches!(self.step, Step::Settle) {
            return self.think(photo, now);
        }
        // Where the camera has everything by itself, now that it has settled.
        keeper.list();
        self.asked = Some(now);
        Status::Busy
    }

    /// Measures the camera's lag by white arriving after black.
    fn time_white(&mut self, stream: &dyn CameraStream, now: Instant) {
        if !matches!(self.step, Step::OwnWhite | Step::White) || self.lag.is_some() {
            return;
        }
        let (Some(black), Some(fresh)) = (&self.black, stream.latest()) else {
            return;
        };
        if sync::lit(&sync::thumbnail_of(black), &thumbnail(&fresh)) == Some(true) {
            self.lag = Some(now.saturating_duration_since(self.look.since));
        }
    }

    /// The camera said what it has: at first, once it has settled, and with where autofocus
    /// stands.
    fn listed(&mut self, answer: Answer, now: Instant) -> Status {
        let Ok(has) = answer else {
            let at_first = matches!(self.step, Step::Ask);
            return Status::Not(if at_first {
                Unset::Nothing
            } else {
                Unset::Silent
            });
        };
        self.now.clone_from(&has);
        self.has = has;
        match self.step {
            Step::Autofocus => return self.walk_focus(now),
            Step::Settle => {
                self.had.clone_from(&self.has);
                return self.go(Step::OwnBlack, now);
            }
            _ => {}
        }
        self.began = Some(now);
        let nothing = self.by_hand(ControlKind::Exposure).is_none()
            && self.by_hand(ControlKind::Focus).is_none();
        if nothing {
            return Status::Not(Unset::Nothing);
        }
        self.go(Step::Settle, now)
    }

    /// The camera said what became of a change.
    fn made(&mut self, (kind, value, auto): Change, answer: Answer, now: Instant) -> Status {
        let step = self.by_hand(kind).map_or(1, |c| c.step.max(1));
        let is = answer.ok().and_then(|list| list.first().copied());
        if let Some(is) = is {
            self.now.retain(|c| c.kind != is.kind);
            self.now.push(is);
        }
        let made = is.is_some_and(|c| {
            c.auto == auto && (auto || c.value.abs_diff(value) < step.unsigned_abs())
        });
        self.held.retain(|k| *k != kind);
        if made && !auto && !self.left.contains(&kind) {
            self.held.push(kind);
        }
        // The picture follows from now on.
        self.look_anew(now);
        if made {
            return Status::Busy;
        }
        match kind {
            ControlKind::Focus if matches!(self.step, Step::Focus(..) | Step::FocusKept(_)) => {
                self.stiff = true;
                self.leave_focus()
            }
            // Without these the scan is no worse off than before.
            ControlKind::Focus | ControlKind::WhiteBalance | ControlKind::PowerLine => Status::Busy,
            ControlKind::Exposure | ControlKind::Gain => Status::Not(Unset::Unheeded),
        }
    }

    /// Takes in a photo and says what comes next.
    fn think(&mut self, photo: Gray, now: Instant) -> Status {
        match self.step {
            Step::OwnBlack => {
                self.black = Some(photo);
                self.go(Step::OwnWhite, now)
            }
            Step::OwnWhite => self.own_seen(photo, now),
            Step::Black => {
                self.black = Some(photo);
                self.go(Step::White, now)
            }
            Step::White => self.white_seen(photo, now),
            Step::Probe(darker) => {
                self.probed = Some(photo);
                if let Some(walk) = &self.exposure {
                    let change = (ControlKind::Exposure, walk.at(), false);
                    self.changes.push_back(change);
                }
                self.go(Step::Kept(darker), now)
            }
            Step::Kept(darker) => self.kept_seen(photo, darker, now),
            Step::BlackAgain => {
                self.black = Some(photo);
                self.go(Step::Autofocus, now)
            }
            Step::Focus(..) => self.focus_seen(&photo, now),
            Step::FocusKept(ref walk) => {
                // A lens that comes from elsewhere may stop beside the place it was sent to.
                let sharp = self.sharpness(&photo).unwrap_or(0.0);
                if walk.as_sharp(sharp) {
                    self.finish()
                } else {
                    self.leave_focus()
                }
            }
            Step::Ask | Step::Settle | Step::Autofocus | Step::Finish => Status::Busy,
        }
    }

    /// White as the camera makes it by itself: what lumap's has to be better than.
    fn own_seen(&mut self, white: Gray, now: Instant) -> Status {
        if let Some(black) = self.black.clone() {
            let framing = framing::check(&white, &black);
            if framing.bounds.is_some() {
                let wall = Wall::of(&white, &framing.footprint);
                self.white = Some(white.clone());
                self.framing = Some(framing);
                self.own = Some(Own { black, white, wall });
            }
        }
        self.hold(now)
    }

    /// Holds white balance where the camera has it, the gain at its least and the exposure
    /// where the walk starts. A camera without an exposure that will do keeps its own.
    fn hold(&mut self, now: Instant) -> Status {
        if let Some(white) = self.by_hand(ControlKind::WhiteBalance).filter(|c| c.auto) {
            let value = white.nearest(white.value);
            self.changes.push_back((white.kind, value, false));
        }
        let exposure = self.by_hand(ControlKind::Exposure);
        let Some(walk) = exposure.as_ref().and_then(ExposureWalk::new) else {
            return if self.own.is_some() {
                self.go_to_focus(Step::Autofocus, now)
            } else {
                Status::Not(Unset::Dark)
            };
        };
        if let Some(gain) = self.by_hand(ControlKind::Gain) {
            self.changes.push_back((gain.kind, gain.min, false));
        }
        self.changes
            .push_back((ControlKind::Exposure, walk.at(), false));
        self.exposure = Some(walk);
        let first = if self.own.is_some() {
            Step::White
        } else {
            Step::Black
        };
        self.go(first, now)
    }

    /// Goes on with the focus, by way of `step`, when there is one to set.
    fn go_to_focus(&mut self, step: Step, now: Instant) -> Status {
        if self.by_hand(ControlKind::Focus).is_some() {
            self.go(step, now)
        } else {
            self.finish()
        }
    }

    /// White at the exposure and gain of now: on to the next ones, or to whether the camera
    /// really did as it said.
    fn white_seen(&mut self, photo: Gray, now: Instant) -> Status {
        let framing = match (self.framing.take(), &self.black) {
            (Some(framing), _) => framing,
            (None, Some(black)) => framing::check(&photo, black),
            (None, None) => return Status::Not(Unset::Dark),
        };
        if framing.bounds.is_none() {
            return Status::Not(Unset::Dark);
        }
        let bright = search::brightness(&photo, &framing.footprint);
        self.framing = Some(framing);
        self.white = Some(photo);
        let next = if let Some(walk) = &mut self.gain {
            walk.saw(bright).map(|gain| (ControlKind::Gain, gain))
        } else if let Some(walk) = &mut self.exposure {
            walk.saw(bright).map(|time| (ControlKind::Exposure, time))
        } else {
            None
        };
        if let Some((kind, value)) = next {
            return self.try_white(kind, value, now);
        }
        let dim = bright < DIMMEST && self.gain.is_none();
        if let Some(gain) = self.by_hand(ControlKind::Gain).filter(|_| dim) {
            let walk = GainWalk::new(&gain);
            let value = walk.at();
            self.gain = Some(walk);
            return self.try_white(gain.kind, value, now);
        }
        self.probe(now)
    }

    /// Moves the exposure a stop, to see the picture follow.
    fn probe(&mut self, now: Instant) -> Status {
        let exposure = self.by_hand(ControlKind::Exposure);
        let (Some(control), Some(walk)) = (exposure, &self.exposure) else {
            return Status::Not(Unset::Unheeded);
        };
        let (at, stop) = (walk.at(), control.step.max(1));
        let shorter = control.nearest(at.saturating_sub(stop));
        let darker = shorter < at;
        let other = if darker {
            shorter
        } else {
            control.nearest(at.saturating_add(stop))
        };
        self.changes
            .push_back((ControlKind::Exposure, other, false));
        self.go(Step::Probe(darker), now)
    }

    /// White at the kept exposure once more: whether the camera did as it said, and whether
    /// that is better than what it made by itself.
    fn kept_seen(&mut self, photo: Gray, darker: bool, now: Instant) -> Status {
        let (Some(kept), Some(probed), Some(framing)) = (&self.white, &self.probed, &self.framing)
        else {
            return Status::Not(Unset::Unheeded);
        };
        if !search::followed(kept, probed, &photo, darker) {
            return Status::Not(Unset::Unheeded);
        }
        let wall = Wall::of(&photo, &framing.footprint);
        log::info!(target: "lumap::scan", "white with lumap's exposure: {wall:?}, with the camera's own: {:?}", self.own.as_ref().map(|own| own.wall));
        self.white = Some(photo);
        if self.own.as_ref().is_none_or(|own| wall.beats(own.wall)) {
            return self.go_to_focus(Step::BlackAgain, now);
        }
        self.leave(ControlKind::Gain);
        self.leave(ControlKind::Exposure);
        if let Some(own) = self.own.take() {
            (self.black, self.white) = (Some(own.black), Some(own.white));
        }
        self.go_to_focus(Step::Autofocus, now)
    }

    /// Has `kind` go back to how the camera had it, if lumap holds it.
    fn leave(&mut self, kind: ControlKind) {
        let had = self.had.iter().copied().find(|c| c.kind == kind);
        if let Some(had) = had.filter(|_| self.held.contains(&kind)) {
            self.changes.push_back((kind, had.value, had.auto));
            self.left.push(kind);
        }
    }

    fn try_white(&mut self, kind: ControlKind, value: i32, now: Instant) -> Status {
        self.changes.push_back((kind, value, false));
        self.go(Step::White, now)
    }

    /// How sharp the stripes in `photo` are.
    fn sharpness(&self, photo: &Gray) -> Option<f64> {
        let on = Lit {
            white: self.white.as_ref()?,
            black: self.black.as_ref()?,
            footprint: &self.framing.as_ref()?.footprint,
            wide: (self.seen_across(), self.across),
        };
        search::sharpness(photo, &on, self.stripe())
    }

    /// Starts the focus walk from where autofocus has the lens.
    fn walk_focus(&mut self, now: Instant) -> Status {
        let Some(lens) = self.by_hand(ControlKind::Focus) else {
            return self.finish();
        };
        let mut walk = FocusWalk::new(&lens, self.sharp);
        let Some(place) = walk.next() else {
            return self.finish();
        };
        self.focus_began = now;
        self.changes.push_back((lens.kind, place, false));
        self.go(Step::Focus(walk, place), now)
    }

    /// The stripes with the lens held at one place: on to the next, or to the verdict.
    fn focus_seen(&mut self, photo: &Gray, now: Instant) -> Status {
        let sharp = self.sharpness(photo).unwrap_or(0.0);
        let late = now.saturating_duration_since(self.focus_began) >= FOCUS_LIMIT;
        let Step::Focus(walk, place) = &mut self.step else {
            return Status::Busy;
        };
        walk.saw(*place, sharp);
        let next = if late { None } else { walk.next() };
        if let Some(next) = next {
            *place = next;
            self.changes.push_back((ControlKind::Focus, next, false));
            self.look_anew(now);
            return Status::Busy;
        }
        match walk.verdict() {
            Focused::At(best) => {
                let walk = walk.clone();
                self.changes.push_back((ControlKind::Focus, best, false));
                self.go(Step::FocusKept(walk), now)
            }
            Focused::Itself => self.leave_focus(),
        }
    }

    /// Hands the focus back as it was before the walk, and is done.
    fn leave_focus(&mut self) -> Status {
        self.changes.clear();
        if let Some(lens) = self.by_hand(ControlKind::Focus) {
            self.changes.push_back((lens.kind, lens.value, lens.auto));
            self.left.push(lens.kind);
        }
        self.finish()
    }

    /// The mains the camera is set for and those `here`, when they differ.
    fn other_mains(&self, here: Option<i32>) -> Option<(i32, i32)> {
        let is = self.has.iter().find(|c| c.kind == ControlKind::PowerLine)?;
        here.filter(|here| (1..=2).contains(&is.value) && is.value != *here)
            .map(|here| (is.value, here))
    }

    /// Makes the changes that are left, and is done.
    fn finish(&mut self) -> Status {
        self.step = Step::Finish;
        Status::Busy
    }
}

/// The picture for the projector, `w` by `h` pixels.
fn picture(shown: Shown, w: u32, h: u32) -> Frame {
    match shown {
        Shown::Nothing | Shown::Black => Frame::solid(w, h, [0, 0, 0, 255]),
        Shown::White => Frame::solid(w, h, [255; 4]),
        Shown::Stripes(wide) => Frame::from_fn(w, h, |x, _| {
            if (x / wide.max(1)) % 2 == 0 {
                [255; 4]
            } else {
                [0, 0, 0, 255]
            }
        }),
    }
}

impl ScanSession {
    /// Has the camera set for the scan and handed back after it. Its own values are kept at
    /// `path` meanwhile; `None` leaves the camera alone.
    #[must_use]
    pub fn set_the_camera(mut self, path: Option<PathBuf>) -> Self {
        self.camera_set.path = path;
        self
    }

    /// Sets the camera before the first photo of the scan. True while that has the projector
    /// `id`, which is `w` by `h` pixels.
    pub(super) fn setting_camera(
        &mut self,
        editor: &mut Editor,
        hub: &CameraHub,
        stream: &dyn CameraStream,
        (id, w, h): (&str, u32, u32),
        now: Instant,
    ) -> bool {
        let before_the_first =
            self.frame == 0 && !self.shown && self.story.verify.retaking_wb.is_none();
        let set = &mut self.camera_set;
        set.at(self.current);
        if set.over || self.kind == Kind::Drift || !before_the_first {
            return false;
        }
        let Some(path) = &set.path else {
            return false;
        };
        if set.run.is_none() {
            set.runs += 1;
            if let Some(keeper) = set.keeper.as_ref().filter(|k| k.serves()) {
                // It was set for the projector before, or from another place.
                keeper.afresh();
            } else {
                let Some(controls) = hub.controls()(&self.camera) else {
                    set.stop(Unset::Nothing);
                    return false;
                };
                set.keeper = Some(Keeper::start(controls, &self.camera, path.clone()));
            }
            set.run = Some(Run::new(now, w, self.lag));
        }
        let (Some(run), Some(keeper)) = (&mut set.run, &mut set.keeper) else {
            return false;
        };
        let warm = self
            .live_since
            .is_some_and(|t| now.saturating_duration_since(t) >= WARM_UP);
        match run.tick(keeper, stream, warm, now) {
            Status::Busy => {
                let wanted = run.wanted();
                if run.shown != wanted {
                    run.shown = wanted;
                    let frame = Arc::new(picture(wanted, w, h));
                    editor.scan_pattern = Some((id.to_string(), frame));
                }
                return true;
            }
            Status::Done => {
                set.held = std::mem::take(&mut run.held);
                set.now = std::mem::take(&mut run.now);
                if run.stiff {
                    // Nothing was compared: the lens could not be moved.
                    run.left.retain(|k| *k != ControlKind::Focus);
                }
                set.left.append(&mut run.left);
                set.mains = run.other_mains(keeper.mains()).or(set.mains);
                (set.run, set.over) = (None, true);
                log::info!(target: "lumap::scan", "the camera is set for the scan: {:?}", set.held);
            }
            Status::Not(why) => {
                log::info!(target: "lumap::scan", "the camera is not set for the scan: {why:?}");
                set.stop(why);
            }
        }
        // The scan starts now, with black.
        (self.led, self.reference, self.began) = (None, None, now);
        true
    }

    /// The camera was moved, so what suited it may not any more.
    pub(super) fn set_camera_again(&mut self) {
        self.camera_set.again();
    }

    /// Compares the last white of a projector with its first: with the camera held they are
    /// equally bright, unless the camera changed anyway or the room's light did.
    pub(super) fn compare_whites(&mut self, last: &Gray) {
        let (Some(first), Some(framing)) = (&self.white_gray, &self.framing) else {
            return;
        };
        // One that chooses its exposure itself may well make white another way.
        let held = self.camera_set.held.contains(&ControlKind::Exposure);
        if !held || first.data.len() != last.data.len() {
            return;
        }
        let total = |photo: &Gray| {
            let lit = photo.data.iter().zip(&framing.footprint.data);
            lit.filter(|(_, l)| **l > 0)
                .map(|(v, _)| f64::from(*v))
                .sum::<f64>()
        };
        let (was, is) = (total(first), total(last));
        if (is - was).abs() > HELD * was.max(1.0) {
            log::warn!(target: "lumap::scan", "white changed by {:.0} % with the camera held", (is / was.max(1.0) - 1.0) * 100.0);
            self.camera_set.changed = true;
        }
    }

    /// What is being set on the camera now, for the sheet's headline.
    pub fn camera_setting(&self) -> Option<&'static str> {
        let run = self.camera_set.run.as_ref()?;
        if self.phase != Phase::Showing {
            return None;
        }
        match run.step {
            Step::Ask => None,
            Step::Settle | Step::OwnBlack | Step::OwnWhite => Some("Setting the camera"),
            Step::Black | Step::White | Step::Probe(_) | Step::Kept(_) => {
                Some("Setting the camera: exposure")
            }
            Step::BlackAgain
            | Step::Autofocus
            | Step::Focus(..)
            | Step::FocusKept(_)
            | Step::Finish => Some("Setting the camera: focus"),
        }
    }
}

#[cfg(test)]
#[path = "camera_set_tests.rs"]
mod tests;
