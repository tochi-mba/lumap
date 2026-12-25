//! A webcam takes shorter pictures while a hand is followed through it, so that a quick hand is
//! a hand and not a smear.
//!
//! In a dim room a webcam exposes each picture for some 1/30 s by itself. Once a hand has been
//! in view for a moment, this holds the lens where autofocus has it and looks for the shortest
//! exposure, with as much gain as that needs, at which the hand is still found well
//! (`hand_shutter_search.rs`). That takes a second or two. Then the camera is left alone: only light that
//! stays different for [`LONG`] is a reason to look again, and never soon after the last time,
//! so a picture that changes on the wall does not make the camera's picture pump.
//!
//! The camera's own settings are kept in the same file as a scan's ([`crate::camera::keep`]) and
//! go back when hands are not followed any more, when no hand was seen for [`NOBODY`], when the
//! camera stops, when lumap closes, after a crash, and whenever somebody else needs the camera as
//! it is: [`leave_alone`] is the one rule for that. One camera is set at a time, because that
//! file has one lock.

use crate::camera::keep::{Answer, Keeper, Returned};
use crate::hand_look::Look;
use crate::vision::Seen;
use lumap_sources::camera_hub::User;
use lumap_sources::live_input::camera::{Control, ControlKind};
use search::{Known, Next, Nothing, Setting, Shown, Walk};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[path = "hand_shutter_search.rs"]
mod search;

/// How long a hand is in view before the camera is touched for it.
const STEADY: Duration = Duration::from_millis(400);
/// How long the camera may take to say what it has (its helper starts first), and over one
/// change.
const LIST_WAIT: Duration = Duration::from_secs(12);
const SET_WAIT: Duration = Duration::from_secs(4);
/// The camera's lag while it has not been measured, and how long after it a change has reached
/// the picture whole.
const UNKNOWN_LAG: Duration = Duration::from_millis(250);
const REACHED: Duration = Duration::from_millis(150);
/// How long the camera's own automatic gets once it has its settings back.
const BY_ITSELF: Duration = Duration::from_millis(1500);
/// Pictures that are looked at for one setting, the most of them when the hand is missing in
/// some, and the longest that they are waited for.
const PICTURES: usize = 3;
const MOST_PICTURES: usize = 8;
const LOOKED: Duration = Duration::from_secs(1);
/// A hand that is back this soon after the camera has its own settings again was there all the
/// time: the setting had lost it.
const RETURNS: Duration = Duration::from_secs(3);
/// Hands lost in the middle of a search before it is left for later.
const LOSSES: u32 = 4;
/// The camera has its own settings back once no hand was seen for this long.
pub const NOBODY: Duration = Duration::from_mins(1);
/// How long the light must be another before the camera is set anew.
pub const LONG: Duration = Duration::from_secs(10);
/// The least time from one search to the next, which doubles each time up to the most.
const PAUSE: Duration = Duration::from_secs(30);
const LONGEST_PAUSE: Duration = Duration::from_mins(5);
/// A setting that served this long ends the doubling.
const SERVED: Duration = Duration::from_mins(10);
/// How sharp the lens must stay when it is held, as a share of what autofocus had.
const AS_SHARP: f64 = 0.85;
/// Light has changed when a brightness is this many times what it was, or that much less...
const ANOTHER: f64 = 2.0;
/// ...or a hand is outside of these levels...
const READABLE: std::ops::RangeInclusive<f64> = 42.0..=235.0;
/// ...or, moving slower than this many palms a second, less than half as sharp.
const SLOW: f64 = 3.0;
/// A picture as dark as this has no brightness to compare.
const BLACK: f64 = 16.0;

/// Why a camera that follows hands keeps its own settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// The person switched this off.
    Off,
    /// A scan or a check measures the wall with it, and sets it itself.
    Scan,
    /// A film is made with it, or is about to be.
    Film,
    /// Its picture is on the wall.
    OnTheWall,
    /// Its picture is read for a colour.
    Colour,
    /// It keeps the projector's light out of people's eyes.
    Eyes,
}

/// Who comes before hands: the one place that decides whether a camera that follows hands may be
/// set for them. `on` is the person's switch, `scanning` any scan or check of the wall, `filming`
/// any recording (of whichever camera: the settings of all cameras are kept under one lock), and
/// `users` what else this camera is used for. Hands give the camera back in the same frame, and
/// whoever comes first waits for that by itself: `Keeper::start` does.
pub fn leave_alone(
    on: bool,
    scanning: bool,
    filming: bool,
    users: impl IntoIterator<Item = User>,
) -> Option<Leave> {
    if !on {
        return Some(Leave::Off);
    }
    if scanning {
        return Some(Leave::Scan);
    }
    if filming {
        return Some(Leave::Film);
    }
    users.into_iter().find_map(|user| match user {
        User::Scan | User::Studio => Some(Leave::Scan),
        User::Recording | User::RecordingSoon => Some(Leave::Film),
        User::Content => Some(Leave::OnTheWall),
        User::Borrow => Some(Leave::Colour),
        User::Beam => Some(Leave::Eyes),
        _ => None,
    })
}

/// The camera that hands are followed through now.
#[derive(Debug, Clone, Copy)]
pub struct Watched<'a> {
    /// What lumap opens it by.
    pub device: &'a str,
    /// Its worker's last report.
    pub seen: &'a Seen,
    /// How far behind its picture always is; zero when that is not known.
    pub delay: Duration,
}

/// How the camera stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HandCamera {
    /// No hand has come yet, or it is back at its own settings.
    #[default]
    Waiting,
    /// Its settings are being looked for.
    Setting,
    /// It is held at this power of two of a second.
    Held(i32),
    /// Others come first.
    Left(Leave),
    /// Its own pictures are as short.
    Same,
    /// It is too dark for shorter ones.
    Dark,
    /// lumap cannot set it.
    Cannot,
    /// It did not do as it was told.
    Refused,
}

/// One change to make: what, to which value, and whether the camera chooses it itself.
type Change = (ControlKind, i32, bool);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Step {
    /// A hand is waited for. The camera has its own settings.
    #[default]
    Idle,
    /// The camera is asked what it has.
    Ask,
    /// The hand as the camera shows it by itself.
    Own,
    /// The hand with the lens held.
    Lens,
    /// The hand at one setting after another.
    Walk,
    /// The hand was lost: the camera has its own settings back, to see whether it left.
    Back,
    /// The camera is left as it was set.
    Held,
}

/// The pictures of one setting, once it has reached them.
#[derive(Debug, Default)]
struct Pictures {
    /// None before this.
    from: Option<Instant>,
    looks: Vec<Look>,
}

impl Pictures {
    fn after(now: Instant, wait: Duration) -> Self {
        Self {
            from: Some(now + wait),
            looks: Vec::new(),
        }
    }

    /// Takes one in; gives what they show once they are enough.
    fn take(&mut self, look: Look, now: Instant) -> Option<Shown> {
        let from = self.from.filter(|from| now >= *from)?;
        self.looks.push(look);
        let shown = Shown::of(&self.looks);
        let clear = self.looks.len() >= PICTURES && shown.found().is_some();
        let over = self.looks.len() >= MOST_PICTURES || now - from >= LOOKED;
        (clear || over).then_some(shown)
    }
}

/// Sets the camera that hands are followed through, and gives it back.
#[derive(Default)]
pub struct HandShutter {
    device: String,
    keeper: Option<Keeper>,
    /// The one before, which may still be putting settings back.
    before: Option<Keeper>,
    step: Step,
    told: HandCamera,
    /// Since when an answer is due, and the change it is about (none: what the camera has).
    asked: Option<Instant>,
    change: Option<Change>,
    changes: VecDeque<Change>,
    has: Vec<Control>,
    pictures: Pictures,
    own: Option<Shown>,
    walk: Option<Walk>,
    known: Option<Known>,
    /// Whether the lens may be held, once that was tried.
    lens: Option<bool>,
    losses: u32,
    /// The picture as it was when the search ended, which tells when the light is another.
    usual: Option<Shown>,
    other_since: Option<Instant>,
    held_since: Option<Instant>,
    not_before: Option<Instant>,
    pause: Option<Duration>,
    /// The last picture that was taken in, and since when and when a hand was in view.
    picture: Option<Instant>,
    hand_since: Option<Instant>,
    hand_at: Option<Instant>,
    /// The hand's speed in the last picture, and the greatest it had in two in a row.
    speed: (f64, f64),
}

impl HandShutter {
    /// Runs for one frame. `watched` is the camera hands are followed through, if any; `leave`
    /// says who comes before them ([`leave_alone`]); `open` takes charge of the camera's
    /// settings, or gives `None` for one that cannot be set.
    pub fn tick(
        &mut self,
        watched: Option<Watched<'_>>,
        leave: Option<Leave>,
        open: impl FnOnce(&str) -> Option<Keeper>,
        now: Instant,
    ) {
        if let Some(why) = leave {
            self.let_go();
            if why == Leave::Off {
                // Switched on again, it tries at once.
                (self.not_before, self.pause) = (None, None);
            }
            self.hand_since = None;
            self.told = HandCamera::Left(why);
            return;
        }
        let Some(w) = watched.filter(|w| !w.seen.stale(now, w.delay)) else {
            self.let_go();
            self.hand_since = None;
            if !matches!(self.told, HandCamera::Same | HandCamera::Dark) {
                self.told = HandCamera::Waiting;
            }
            return;
        };
        if self.device != w.device {
            self.let_go();
            *self = Self {
                device: w.device.to_string(),
                before: self.before.take(),
                ..Self::default()
            };
        }
        if matches!(self.told, HandCamera::Left(_)) {
            self.told = HandCamera::Waiting;
        }
        let look = self.notice(w.seen, now);
        let lag = if w.delay.is_zero() {
            UNKNOWN_LAG
        } else {
            w.delay
        };
        if self.asking(lag + REACHED, now) {
            return;
        }
        match self.step {
            Step::Idle => self.wait_for_a_hand(look, open, now),
            Step::Ask => {}
            Step::Back => self.after_a_loss(now),
            Step::Held => self.watch_the_light(look, now),
            Step::Own | Step::Lens | Step::Walk => {
                let shown = look.and_then(|look| self.pictures.take(look, now));
                if let Some(shown) = shown {
                    self.seen(shown, now);
                }
            }
        }
    }

    /// How the camera stands.
    #[must_use]
    pub fn stands(&self) -> HandCamera {
        self.told
    }

    /// The camera that is held at settings of lumap's now, by what lumap opens it by.
    #[must_use]
    pub fn held(&self) -> Option<&str> {
        matches!(self.told, HandCamera::Held(_)).then_some(self.device.as_str())
    }

    /// Whether the room is too dark for a quick hand.
    #[must_use]
    pub fn too_dark(&self) -> bool {
        self.told == HandCamera::Dark
    }

    /// How putting the camera's own settings back went, the last time: `None` while lumap holds
    /// them, or while they go back.
    #[must_use]
    pub fn returned(&self) -> Option<Returned> {
        let gone = self.keeper.is_none().then_some(self.before.as_ref())?;
        gone.and_then(Keeper::returned)
    }

    /// What to tell the person, if there is anything.
    #[must_use]
    pub fn words(&self) -> Option<String> {
        if self.returned() == Some(Returned::Later) {
            return Some(
                "The camera has not taken its own settings back yet. lumap tries again when it \
                 next sets the camera, and when it next starts."
                    .into(),
            );
        }
        self.told.words()
    }

    /// Gives the camera its own settings back. Any number of times.
    pub fn let_go(&mut self) {
        if let Some(mut keeper) = self.keeper.take() {
            keeper.give_back();
            self.before = Some(keeper);
        }
        self.step = Step::Idle;
        (self.asked, self.change) = (None, None);
        self.changes.clear();
        (self.walk, self.own) = (None, None);
        (self.held_since, self.other_since) = (None, None);
    }

    /// Takes in the worker's report. Gives what it saw when it is of a new picture.
    fn notice(&mut self, seen: &Seen, now: Instant) -> Option<Look> {
        if seen.at.is_none() || seen.at == self.picture {
            return None;
        }
        self.picture = seen.at;
        if let Some(hand) = &seen.look.hand {
            self.hand_since.get_or_insert(now);
            self.hand_at = Some(now);
            // Points that jump for one picture are no quick hand.
            let (before, most) = self.speed;
            self.speed = (hand.speed, most.max(before.min(hand.speed)));
        } else if seen.hands.is_empty() {
            // One that is missed for a moment is carried on, and still in view.
            self.hand_since = None;
        }
        Some(seen.look)
    }

    fn hand_for(&self, long: Duration, now: Instant) -> bool {
        self.hand_since
            .is_some_and(|since| now.saturating_duration_since(since) >= long)
    }

    /// Takes the camera's answer and sends it the next change. True while there is one of them
    /// to wait for. A change reaches the picture after `wait`.
    fn asking(&mut self, wait: Duration, now: Instant) -> bool {
        if let Some(since) = self.asked {
            let Some(answer) = self.keeper.as_mut().and_then(Keeper::poll) else {
                let limit = if self.change.is_some() {
                    SET_WAIT
                } else {
                    LIST_WAIT
                };
                if now.saturating_duration_since(since) >= limit {
                    self.refused(now);
                }
                return true;
            };
            self.asked = None;
            let heeded = match self.change.take() {
                Some(change) => self.made(change, answer),
                None => self.listed(answer),
            };
            if !heeded {
                self.refused(now);
                return true;
            }
            if self.keeper.is_none() {
                return true;
            }
            // One that chooses by itself again takes a while to settle.
            let wait = if self.step == Step::Own && self.usual.is_some() {
                wait.max(BY_ITSELF)
            } else {
                wait
            };
            self.pictures = Pictures::after(now, wait);
        }
        let Some((kind, value, auto)) = self.changes.pop_front() else {
            return false;
        };
        if let Some(keeper) = &self.keeper {
            keeper.set(kind, value, auto);
        }
        (self.asked, self.change) = (Some(now), Some((kind, value, auto)));
        true
    }

    /// The camera said what it has. False when it does not answer.
    fn listed(&mut self, answer: Answer) -> bool {
        let Ok(has) = answer else {
            return false;
        };
        self.has = has;
        if self.by_hand(ControlKind::Exposure).is_none() {
            self.let_go();
            self.told = HandCamera::Cannot;
        } else if self.step == Step::Ask {
            self.step = Step::Own;
        }
        true
    }

    /// The camera said what became of a change. False when it did not make it and the search
    /// is over.
    fn made(&mut self, (kind, value, auto): Change, answer: Answer) -> bool {
        let step = self.by_hand(kind).map_or(1, |c| c.step.max(1));
        let is = answer.ok().and_then(|list| list.first().copied());
        let made = is.is_some_and(|c| {
            c.auto == auto && (auto || c.value.abs_diff(value) < step.unsigned_abs())
        });
        if !made && kind == ControlKind::Focus {
            // The hand is followed without it too.
            self.lens = Some(false);
            return true;
        }
        made
    }

    /// The control `kind`, when it can be set by hand.
    fn by_hand(&self, kind: ControlKind) -> Option<Control> {
        self.has
            .iter()
            .copied()
            .find(|c| c.kind == kind && c.can_manual && c.max > c.min)
    }

    /// The camera did not do as it was told, or did not answer: it is left alone for a while.
    fn refused(&mut self, now: Instant) {
        self.let_go();
        self.told = HandCamera::Refused;
        self.rest(now);
    }

    /// Nothing is looked for until a while from now, and longer each time.
    fn rest(&mut self, now: Instant) {
        let pause = self.pause.unwrap_or(PAUSE);
        self.not_before = Some(now + pause);
        self.pause = Some((pause * 2).min(LONGEST_PAUSE));
    }

    /// The camera is at its own settings. Once a hand has been in view for a moment it is asked
    /// what it has, which changes nothing yet.
    fn wait_for_a_hand(
        &mut self,
        look: Option<Look>,
        open: impl FnOnce(&str) -> Option<Keeper>,
        now: Instant,
    ) {
        if self.told == HandCamera::Cannot {
            return;
        }
        if matches!(self.told, HandCamera::Same | HandCamera::Dark) {
            // More light is a reason not to wait for the rest of the pause.
            if look.is_some_and(|look| self.light_is_another(&look, now)) {
                self.not_before = None;
            }
        }
        let rests = self.not_before.is_some_and(|t| now < t);
        if rests || !self.hand_for(STEADY, now) {
            return;
        }
        let Some(keeper) = open(&self.device) else {
            self.told = HandCamera::Cannot;
            return;
        };
        self.keeper = Some(keeper);
        self.usual = None;
        self.ask(now);
    }

    /// Waits for what the camera has, which its keeper was asked for.
    fn ask(&mut self, now: Instant) {
        (self.asked, self.change) = (Some(now), None);
        self.other_since = None;
        self.step = Step::Ask;
        self.told = HandCamera::Setting;
    }

    /// What the pictures at the setting of now show, and so what comes next.
    fn seen(&mut self, shown: Shown, now: Instant) {
        match self.step {
            Step::Own if shown.hand.is_none() => {
                // It left before anything was changed.
                self.let_go();
                self.told = HandCamera::Waiting;
            }
            Step::Own => {
                self.own = Some(shown);
                self.pictures = Pictures::after(now, Duration::ZERO);
                let lens = self.by_hand(ControlKind::Focus).filter(|c| c.auto);
                match lens.filter(|_| self.lens != Some(false)) {
                    Some(lens) => {
                        self.step = Step::Lens;
                        let here = lens.nearest(lens.value);
                        self.changes.push_back((lens.kind, here, false));
                    }
                    None => self.walk(now),
                }
            }
            Step::Lens => {
                let was = self.own.and_then(|own| own.hand).map_or(0.0, |h| h.sharp);
                let is = shown.found().map_or(0.0, |h| h.sharp);
                // What the camera says of its lens may not be where the lens is.
                let holds = self.lens != Some(false) && is >= was * AS_SHARP;
                self.lens = Some(holds);
                if !holds {
                    if let Some(lens) = self.by_hand(ControlKind::Focus) {
                        self.changes.push_back((lens.kind, lens.value, true));
                    }
                }
                self.walk(now);
            }
            Step::Walk => self.walked(&shown, now),
            Step::Idle | Step::Ask | Step::Back | Step::Held => {}
        }
    }

    /// Starts the walk over exposures and gains, where the last one ended if there was one.
    fn walk(&mut self, now: Instant) {
        let own = self.own.and_then(|own| Some((own, own.hand?)));
        let (Some(own), Some(exposure)) = (own, self.by_hand(ControlKind::Exposure)) else {
            self.let_go();
            return;
        };
        let gain = self.by_hand(ControlKind::Gain);
        let mains = self.keeper.as_ref().and_then(Keeper::mains);
        let mut walk = Walk::new((&exposure, gain.as_ref()), mains, own, self.speed.1);
        if let Some(known) = self.known {
            walk = walk.begin_with(known);
        }
        let first = walk.setting();
        self.walk = Some(walk);
        self.step = Step::Walk;
        self.to(first);
        self.pictures = Pictures::after(now, Duration::ZERO);
    }

    /// Has the camera set to `setting`, in one go.
    fn to(&mut self, setting: Setting) {
        if let Some(gain) = setting.gain {
            self.changes.push_back((ControlKind::Gain, gain, false));
        }
        let exposure = (ControlKind::Exposure, setting.exposure, false);
        self.changes.push_back(exposure);
    }

    fn walked(&mut self, shown: &Shown, now: Instant) {
        let Some(walk) = &mut self.walk else {
            self.let_go();
            return;
        };
        match walk.saw(shown) {
            Next::Try(setting) => {
                self.to(setting);
                self.pictures = Pictures::after(now, Duration::ZERO);
            }
            Next::Keep => {
                let at = walk.setting();
                log::info!(target: "lumap::hands", "the camera is held for hands at {at:?}, the lens too: {:?}", self.lens);
                self.known = walk.known();
                self.step = Step::Held;
                self.told = HandCamera::Held(at.exposure);
                (self.usual, self.held_since) = (Some(*shown), Some(now));
                self.losses = 0;
            }
            Next::Lost => {
                self.losses += 1;
                if let Some(keeper) = &self.keeper {
                    keeper.afresh();
                }
                self.ask(now);
                self.step = Step::Back;
                (self.hand_since, self.held_since) = (None, Some(now));
            }
            Next::Nothing(why) => self.nothing(why, now),
        }
    }

    /// The camera keeps its own settings.
    fn nothing(&mut self, why: Nothing, now: Instant) {
        log::info!(target: "lumap::hands", "the camera keeps its own exposure for hands: {why:?}");
        self.usual = self.own;
        self.known = None;
        self.let_go();
        self.told = match why {
            Nothing::Same => HandCamera::Same,
            Nothing::Dark => HandCamera::Dark,
        };
        self.rest(now);
    }

    /// The camera has its own settings back because the hand was lost. One that shows again
    /// soon was there all along, so the exposure was too short for it; one that does not has
    /// left, and the next one is looked at where this ended.
    fn after_a_loss(&mut self, now: Instant) {
        let waited = self
            .held_since
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        let here = self.hand_for(STEADY / 2, now);
        if self.losses >= LOSSES || (!here && waited >= RETURNS) {
            if self.losses >= LOSSES {
                self.losses = 0;
                self.rest(now);
            }
            self.known = self.walk.as_ref().and_then(Walk::known).or(self.known);
            self.let_go();
            self.told = HandCamera::Waiting;
            return;
        }
        if !here {
            return;
        }
        let Some(longer) = self.walk.as_mut().and_then(Walk::longer) else {
            self.nothing(Nothing::Dark, now);
            return;
        };
        if self.lens == Some(true) {
            if let Some(lens) = self.by_hand(ControlKind::Focus).filter(|c| c.auto) {
                let here = lens.nearest(lens.value);
                self.changes.push_back((lens.kind, here, false));
            }
        }
        self.step = Step::Walk;
        self.to(longer);
    }

    /// The camera is held. It goes back when nobody is there, and is set anew when the light
    /// has been another for long.
    fn watch_the_light(&mut self, look: Option<Look>, now: Instant) {
        let alone = self
            .hand_at
            .is_none_or(|t| now.saturating_duration_since(t) >= NOBODY);
        if alone {
            self.let_go();
            self.told = HandCamera::Waiting;
            return;
        }
        let another = look.is_some_and(|look| self.light_is_another(&look, now));
        if !another || self.not_before.is_some_and(|t| now < t) {
            return;
        }
        let served = self
            .held_since
            .is_some_and(|t| now.saturating_duration_since(t) >= SERVED);
        if served {
            self.pause = None;
        }
        self.rest(now);
        // What suited the other light is no place to start from.
        self.known = None;
        if let Some(keeper) = &self.keeper {
            keeper.afresh();
        }
        self.ask(now);
    }

    /// Whether the light has been another than it was when the search ended, for [`LONG`],
    /// without one picture as it was: a show that is dark for a moment, or flickers, is not.
    fn light_is_another(&mut self, look: &Look, now: Instant) -> bool {
        let Some(usual) = self.usual else {
            return false;
        };
        if as_usual(&usual, look) {
            self.other_since = None;
            return false;
        }
        let since = *self.other_since.get_or_insert(now);
        now.saturating_duration_since(since) >= LONG
    }
}

/// Whether a picture is as the `usual` ones were, as far as the camera's settings matter.
fn as_usual(usual: &Shown, look: &Look) -> bool {
    let alike = |is: f64, was: f64| {
        let times = is.max(1.0) / was.max(1.0);
        (1.0 / ANOTHER..=ANOTHER).contains(&times)
    };
    match (look.hand, usual.hand) {
        (Some(is), Some(was)) => {
            let soft = is.speed < SLOW && is.sharp < was.sharp * 0.5;
            READABLE.contains(&is.bright) && alike(is.bright, was.bright) && !soft
        }
        _ => look.level.max(usual.level) < BLACK || alike(look.level, usual.level),
    }
}

impl HandCamera {
    /// What to tell the person, if there is anything.
    #[must_use]
    pub fn words(self) -> Option<String> {
        let words = match self {
            Self::Waiting | Self::Left(Leave::Off) => return None,
            Self::Setting => "Setting the camera for your hand. Hold it still for a moment.",
            Self::Held(exposure) => {
                return Some(format!(
                    "The camera takes shorter pictures for your hand (1/{} of a second), so its \
                     picture can look darker or grainier. It gets its own settings back a minute \
                     after the last hand.",
                    1u32 << exposure.unsigned_abs().min(20)
                ))
            }
            Self::Left(Leave::Scan) => "The camera keeps its settings for the scan.",
            Self::Left(Leave::Film) => {
                "The show is being filmed, so the camera is not set for hands until the film ends."
            }
            Self::Left(Leave::OnTheWall) => {
                "This camera's picture is content in the show, so it stays as it is."
            }
            Self::Left(Leave::Colour) => {
                "lumap reads a colour through this camera now, so it stays as it is."
            }
            Self::Left(Leave::Eyes) => {
                "This camera keeps the projector's light out of people's eyes, so it stays as it \
                 is."
            }
            Self::Same => "The camera's own settings are as good for a quick hand.",
            Self::Dark => {
                "It is too dark for shorter pictures, so the camera keeps its own settings and a \
                 quick hand is lost. Turn on a light."
            }
            Self::Cannot => {
                "lumap cannot set this camera, so a quick hand may be a smear. It can set webcams \
                 on Windows. More light helps every camera."
            }
            Self::Refused => {
                "The camera did not do as lumap asked, so it keeps its own settings. More light \
                 helps with a quick hand."
            }
        };
        Some(words.into())
    }
}

#[cfg(test)]
#[path = "hand_shutter_tests.rs"]
mod tests;
