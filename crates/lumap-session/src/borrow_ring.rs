//! Borrow a Colour in the editor: the ring on the wall that a thing is held in, and what the
//! wall is told of it.
//!
//! The ring goes up when somebody asks for it. lumap looks at the wall there with the ring dark,
//! then lit plain white (which finds the ring in the camera's picture, and what the bare wall
//! looks like in that light), and then waits. A thing held still in it fills it, and its colour
//! becomes the wall's in one undo step. `lumap_core::borrow_colour::ring` tells what is in the
//! ring; this says what follows from it, in words as well.
//!
//! It never waits for ever: with no camera it does not go up, and it says what to do instead;
//! with nobody there it goes down by itself. It gives way to a show, a blackout and a scan.
//!
//! The app hands it the camera's pictures ([`Editor::tick_borrow`]); everything else is here, so
//! a test needs no window. What the picture is told goes with what Last Light is
//! (`tell_borrow`).

#[doc(hidden)]
pub mod bench;
mod place;
mod sight;

use crate::Editor;
use lumap_core::borrow_colour::ring::{look, BareTrouble, BareWall, RingHold, RingView, Seen};
use lumap_core::borrow_colour::{
    name_colour, read_borrow_colour_state, write_borrow_colour_state, BorrowOrigin,
};
use lumap_core::project::{Project, SourceKind};
use lumap_sources::borrow_colour_src::{
    is_borrow_colour_source, lights_at, BorrowTold, RingShown, Spill, TwoLights,
};
use lumap_sources::{shown_aspect, Frame};
use place::{surface_of, Lie, Placed};
use sight::Spots;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Seconds the ring takes to come up or go.
const OPENS: f32 = 0.5;
/// How late a camera is taken to be while nobody has measured it: a phone over Wi-Fi.
const USUAL_LAG: Duration = Duration::from_millis(700);
/// What the projector and the camera's exposure need after a change, besides the lag.
const SETTLES: Duration = Duration::from_millis(300);
/// The longest a picture is waited for after a change, however late the camera was measured.
const LONGEST_LAG: Duration = Duration::from_secs(8);
/// How long the camera may take for its first picture: a phone's is up to ten seconds.
const CAMERA_STARTS: Duration = Duration::from_secs(25);
/// The same for a camera that says why it gives none: long enough for it to come back once.
const CAMERA_FAILS: Duration = Duration::from_secs(8);
/// A camera later than this is told of, or somebody takes the thing away too soon.
const LATE: Duration = Duration::from_millis(1500);
/// Pictures of the empty ring its bare wall is measured from.
const BARE_PICTURES: usize = 4;
/// How long the ring asks to be cleared before it takes what it sees for the wall itself.
const CLEAR_WAIT: Duration = Duration::from_secs(5);
/// How many times the ring is looked for before it says it cannot be found.
const LOOKS_FOR_IT: u8 = 3;
/// With nothing in it the ring goes away after this long.
const NOBODY: Duration = Duration::from_secs(90);
/// The disc's light, of all the projector has, and the least it comes down to for a camera that
/// is dazzled by it.
const LAMP: f32 = 0.85;
const LEAST_LAMP: f32 = 0.2;

/// What to do with the ring, while there is nothing else to say.
const HOW: &str = "Show the ring, then hold something with a colour in it, flat against the wall.";
/// Why the ring is not up, for each thing that keeps it down.
pub const SHOW_ON: &str =
    "A show is running, so no colour is borrowed until it ends. The colours on the wall stay as \
     they are.";
const DARK_WALL: &str = "The wall is blacked out: end the blackout, then show the ring.";
const WALL_TAKEN: &str = "A scan or a check is using the wall: wait for it to end.";
const NOT_SHOWN: &str = "Put Borrow a Colour on a surface first.";
/// What can be done without a camera.
pub const WITHOUT_CAMERA: &str =
    "Use Match object on the phone, or pick a colour here with Pick a colour.";

/// What the camera has to give in this frame.
#[derive(Debug, Clone)]
pub enum CameraNow {
    /// There is none, and why.
    Missing(String),
    /// It gives none yet, or for now, and why when that is known.
    Starts(Option<String>),
    /// Its latest picture.
    Picture {
        /// The key it was opened by.
        camera: String,
        /// The picture; the same one again when there is no new one.
        frame: Arc<Frame>,
    },
}

/// What the ring is doing.
enum Step {
    /// Waiting for the camera's first picture.
    Camera,
    /// Its disc is dark, to see the room without it.
    Dark,
    /// Its disc is lit, to find it by its light.
    Lit { dark: Arc<Frame> },
    /// Measuring the bare wall in it.
    Bare {
        spots: Spots,
        views: Vec<RingView>,
        /// Since when it has asked for the ring to be cleared.
        asked: Option<Instant>,
    },
    /// Waiting for a thing, or filling with one.
    Looks {
        spots: Spots,
        bare: Box<BareWall>,
        hold: RingHold,
        seen: Seen,
    },
}

/// A ring that is up.
struct Run {
    source: String,
    /// The colour taken replaces the last one, which was wrong.
    again: bool,
    step: Step,
    /// When the wall last changed for it, and how late the camera shows that.
    since: Instant,
    lag: Duration,
    lamp: f32,
    /// How often it has been looked for.
    looked: u8,
    /// The last picture taken in, and when it came.
    last: Option<(Arc<Frame>, Instant)>,
    /// When something was last in it.
    quiet: Instant,
}

/// One Borrow a Colour as the wall was last told of it.
struct Told {
    /// Its colours, to tell when they change: what was borrowed, or the source's own.
    of: Vec<String>,
    /// The lights it had in the last frame.
    showing: TwoLights,
    spill: Option<Spill>,
    placed: Option<Placed>,
}

/// The ring, and what the wall was told. The editor has one.
#[derive(Default)]
pub struct Borrow {
    run: Option<Run>,
    /// The ring as it is drawn, for the source it is on; it stays while it fades.
    shown: Option<(String, RingShown)>,
    /// When it was last moved on.
    ticked: Option<Instant>,
    /// What came of the last ring, or why there was none.
    said: Option<String>,
    told: HashMap<String, Told>,
    /// Why there is no camera, when there is none: the app keeps it up to date.
    pub no_camera: Option<String>,
}

impl Borrow {
    /// True while the ring is up.
    #[must_use]
    pub fn up(&self) -> bool {
        self.run.is_some()
    }

    /// True while the ring is up or fading.
    #[must_use]
    pub fn on_the_wall(&self) -> bool {
        self.run.is_some() || self.shown.is_some()
    }

    /// What is in the ring, once it looks.
    #[must_use]
    pub fn seen(&self) -> Option<Seen> {
        match &self.run.as_ref()?.step {
            Step::Looks { seen, .. } => Some(*seen),
            _ => None,
        }
    }

    /// How full the ring is, `0..=1`.
    #[must_use]
    pub fn filled(&self) -> f32 {
        match self.run.as_ref().map(|r| &r.step) {
            Some(Step::Looks { hold, .. }) => hold.filled(),
            _ => 0.0,
        }
    }

    /// What the ring sees and what to do now, or what came of the last one, as a sentence.
    #[must_use]
    pub fn words(&self) -> String {
        let Some(run) = &self.run else {
            return self.said.clone().unwrap_or_else(|| HOW.into());
        };
        match &run.step {
            Step::Camera => "Waiting for the camera's first picture.".into(),
            Step::Dark | Step::Lit { .. } => {
                "Looking for the ring. Keep it empty for a moment.".into()
            }
            Step::Bare { asked: Some(_), .. } => {
                "Something is in the ring already. Take it out for a moment, so lumap sees the \
                 bare wall."
                    .into()
            }
            Step::Bare { .. } => "Measuring the bare wall. Keep the ring empty.".into(),
            Step::Looks { seen, .. } => {
                let words = seen_words(seen);
                if run.lag < LATE || !matches!(seen, Seen::Wall | Seen::Colour { .. }) {
                    return words;
                }
                let late = run.lag.as_secs_f32().ceil() as u32;
                format!("{words} The camera is {late} seconds late, so give it time.")
            }
        }
    }
}

/// What to say of what is in the ring.
fn seen_words(seen: &Seen) -> String {
    match seen {
        Seen::Wall => "Hold something with a colour in the ring, flat against the wall.".into(),
        Seen::Skin { .. } => {
            "That looks like a hand. Hold something with a colour in it, or press Take it as it is."
                .into()
        }
        Seen::Grey { .. } => {
            "That is grey or white, or a shadow. Hold something with a colour, or press Take it \
             as it is."
                .into()
        }
        Seen::Dark => "That is black, which no light can show. Hold something lighter.".into(),
        Seen::Colour { rgb, .. } => format!("That is {}. Hold it still.", name_colour(*rgb)),
    }
}

/// What to say of a colour that was borrowed, wherever it came from.
fn borrowed_words(rgb: [f32; 3]) -> String {
    format!("Borrowed {}.", name_colour(rgb))
}

/// What to say when the bare wall cannot be measured.
fn trouble_words(why: BareTrouble) -> &'static str {
    match why {
        BareTrouble::TooBright => {
            "The ring dazzles the camera. Turn on a light in the room, or turn the camera's \
             brightness down, then show the ring again."
        }
        BareTrouble::TooDark => {
            "The camera hardly sees the ring's light. Point it at the wall, or put the ring on a \
             lighter wall, then show the ring again."
        }
        BareTrouble::NotSeen => {
            "The camera does not see the whole ring. Turn it to the wall, or choose the other \
             side for the ring, then show it again."
        }
    }
}

/// Puts `rgb` into the show as a borrowed colour. The sources' own colour goes with it, so that
/// what reads only that (a list, an older lumap) shows the same.
fn lend(p: &mut Project, rgb: [f32; 3], origin: BorrowOrigin, again: bool) {
    let mut state = read_borrow_colour_state(p);
    let swatch = if again {
        state.replace_borrow(rgb, origin)
    } else {
        state.record_borrow(rgb, origin)
    };
    write_borrow_colour_state(p, &state);
    own_colour(p, swatch.rgb);
}

/// Gives every Borrow a Colour `rgb` for its own colour.
pub(crate) fn own_colour(p: &mut Project, [r, g, b]: [f32; 3]) {
    let ids: Vec<String> = borrow_sources(p);
    for source in p.sources.iter_mut().filter(|s| ids.contains(&s.id)) {
        if let SourceKind::Solid { color } = &mut source.kind {
            *color = [r, g, b, 1.0];
        }
    }
}

fn borrow_sources(p: &Project) -> Vec<String> {
    p.sources
        .iter()
        .filter(|s| is_borrow_colour_source(p, &s.id))
        .map(|s| s.id.clone())
        .collect()
}

/// What tells one state of a wall's colours from another. Boost and the seam are not in it: they
/// change a colour that is there, and no new one runs over the wall for them.
fn colours_of(p: &Project, source: &str) -> Vec<String> {
    let state = read_borrow_colour_state(p);
    if state.primary.is_some() {
        let both = state.primary.iter().chain(&state.secondary);
        return both.map(|s| s.hex.clone()).collect();
    }
    match p.source(source).map(|s| &s.kind) {
        Some(SourceKind::Solid { color }) if color[..3].iter().any(|v| *v > 0.0) => {
            vec![format!("own {color:?}")]
        }
        _ => Vec::new(),
    }
}

/// What a step of the ring leads to.
enum Next {
    /// It goes on.
    On,
    /// It is over, and why.
    Ends(String),
    /// A thing was held long enough.
    Takes([f32; 3]),
}

impl Run {
    /// Goes to `step`, for which the wall has changed.
    fn go(&mut self, step: Step, now: Instant) {
        self.step = step;
        self.since = now;
    }

    /// True once the camera shows the wall as it is since its last change.
    fn settled(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.lag + SETTLES
    }

    /// The ring as it is drawn, but for how far it has come up.
    fn drawn(&self) -> RingShown {
        let lamp = match self.step {
            Step::Camera | Step::Dark => 0.0,
            _ => self.lamp,
        };
        let (filled, colour) = match &self.step {
            Step::Looks { hold, .. } => (hold.filled(), hold.colour()),
            _ => (0.0, None),
        };
        RingShown {
            open: 1.0,
            lamp,
            filled,
            colour,
        }
    }

    /// Takes in one new picture, `dt` seconds after the one before it.
    fn picture(
        &mut self,
        frame: &Arc<Frame>,
        dt: f64,
        now: Instant,
        mapped: impl FnOnce((u32, u32)) -> Option<Spots>,
    ) -> Next {
        // Told apart from the disc's light, a picture that is still on its way is no use to any
        // step but the one that looks, whose wall does not change.
        let settled = self.settled(now);
        match &mut self.step {
            Step::Camera => self.go(Step::Dark, now),
            Step::Dark if settled => {
                let dark = Arc::clone(frame);
                self.go(Step::Lit { dark }, now);
            }
            Step::Lit { dark } if settled => {
                let size = (frame.width, frame.height);
                let found = mapped(size)
                    .filter(|m| m.lit(dark, frame))
                    .or_else(|| Spots::found(dark, frame));
                match found {
                    Some(spots) => {
                        self.step = Step::Bare {
                            spots,
                            views: Vec::new(),
                            asked: None,
                        };
                    }
                    None => return self.look_again(now),
                }
            }
            Step::Bare { .. } if settled => return self.measure(frame, now),
            Step::Dark | Step::Lit { .. } | Step::Bare { .. } => {}
            Step::Looks {
                spots,
                bare,
                hold,
                seen,
            } => {
                let Some(view) = spots.read(frame) else {
                    // The camera was turned or changed its size: it is looked for again.
                    return self.look_again(now);
                };
                *seen = look(&view, bare);
                if *seen != Seen::Wall {
                    self.quiet = now;
                }
                if let Some(rgb) = hold.step(dt, seen) {
                    return Next::Takes(rgb);
                }
            }
        }
        Next::On
    }

    fn look_again(&mut self, now: Instant) -> Next {
        self.looked += 1;
        if self.looked >= LOOKS_FOR_IT {
            return Next::Ends(
                "The camera does not see the ring on the wall. Point the camera at it, or make \
                 the room a little darker, then show the ring again."
                    .into(),
            );
        }
        self.go(Step::Dark, now);
        Next::On
    }

    /// Takes one more picture of the empty ring, and measures from them when there are enough.
    fn measure(&mut self, frame: &Arc<Frame>, now: Instant) -> Next {
        let Step::Bare {
            spots,
            views,
            asked,
        } = &mut self.step
        else {
            return Next::On;
        };
        let Some(view) = spots.read(frame) else {
            return self.look_again(now);
        };
        views.push(view);
        if views.len() < BARE_PICTURES {
            return Next::On;
        }
        let taken = std::mem::take(views);
        match BareWall::from_views(&taken) {
            Ok(bare) => {
                let first = *asked.get_or_insert(now);
                if bare.plain() || now.saturating_duration_since(first) >= CLEAR_WAIT {
                    self.quiet = now;
                    self.step = Step::Looks {
                        spots: spots.clone(),
                        bare: Box::new(bare),
                        hold: RingHold::default(),
                        seen: Seen::Wall,
                    };
                }
                Next::On
            }
            Err(BareTrouble::TooBright) if self.lamp > LEAST_LAMP => {
                self.lamp = (self.lamp * 0.6).max(LEAST_LAMP);
                self.since = now;
                Next::On
            }
            Err(why) => Next::Ends(trouble_words(why).into()),
        }
    }
}

impl Editor {
    /// Why no colour can be taken now, for a button that is greyed and for whoever asks anyway.
    #[must_use]
    pub fn borrow_refused(&self) -> Option<&'static str> {
        if !self.wall_can_be_borrowed() {
            Some(SHOW_ON)
        } else if self.project.blackout {
            Some(DARK_WALL)
        } else if self.scan_pattern.is_some() {
            Some(WALL_TAKEN)
        } else {
            None
        }
    }

    /// What the ring's card says: [`Borrow::words`], but that a show runs only while one does.
    #[must_use]
    pub fn ring_words(&self) -> String {
        let words = self.borrow.words();
        if words == SHOW_ON && self.wall_can_be_borrowed() {
            return HOW.into();
        }
        words
    }

    /// The Borrow a Colour the ring would go on: the one on the selected surface, else the first
    /// one shown.
    #[must_use]
    pub fn borrow_on_the_wall(&self) -> Option<String> {
        let ids = borrow_sources(&self.project);
        let selected = self
            .selected_surfaces()
            .iter()
            .filter_map(|id| self.project.surface(id))
            .map(|s| s.source.clone())
            .find(|s| ids.contains(s));
        selected
            .into_iter()
            .chain(ids)
            .find(|id| surface_of(&self.project, id).is_some())
    }

    /// The projector the ring would be on.
    #[must_use]
    pub fn borrow_projector(&self) -> Option<String> {
        let source = self.borrow_on_the_wall()?;
        surface_of(&self.project, &source).map(|s| s.output.clone())
    }

    /// True when the room's edges are known where Borrow a Colour is, so that a colour runs
    /// along them.
    #[must_use]
    pub fn borrow_knows_edges(&self) -> bool {
        self.borrow_projector()
            .is_some_and(|p| self.scans.get(&p).is_some())
    }

    /// Puts the ring on the wall. With `again` the colour it takes replaces the last one.
    pub fn show_ring(&mut self, again: bool, now: Instant) -> Result<(), String> {
        let refused = self.borrow_refused();
        let source = self.borrow_on_the_wall();
        let (None, Some(source)) = (refused, source) else {
            let why = refused.unwrap_or(NOT_SHOWN);
            self.ring_said(why.into());
            return Err(why.into());
        };
        self.borrow.said = None;
        self.borrow.run = Some(Run {
            source,
            again,
            step: Step::Camera,
            since: now,
            lag: USUAL_LAG,
            lamp: LAMP,
            looked: 0,
            last: None,
            quiet: now,
        });
        Ok(())
    }

    /// Takes the ring down, and says `why` when there is something to say.
    pub fn stop_ring(&mut self, why: Option<String>) {
        if self.borrow.run.take().is_some() {
            if let Some(why) = why {
                self.ring_said(why);
            }
        }
    }

    /// Says what came of the ring, on the status line and where the ring's settings are.
    pub fn ring_said(&mut self, words: String) {
        self.status.clone_from(&words);
        self.borrow.said = Some(words);
    }

    /// Takes what is in the ring now though it does not take it by itself: a grey scarf, brown
    /// leather that looks like a hand.
    pub fn take_as_it_is(&mut self) -> bool {
        let Some(rgb) = self.borrow.seen().and_then(|s| s.taken_by_hand()) else {
            return false;
        };
        let again = self.borrow.run.as_ref().is_some_and(|r| r.again);
        self.borrow_colour(rgb, BorrowOrigin::CameraRing, again)
    }

    /// Lends the wall `rgb` (sRGB) in one undo step, in place of the last one with `again`.
    /// False, with the reason said, while a show runs.
    pub fn borrow_colour(&mut self, rgb: [f32; 3], origin: BorrowOrigin, again: bool) -> bool {
        if !self.wall_can_be_borrowed() {
            self.ring_said(SHOW_ON.into());
            return false;
        }
        let label = format!("Borrow {}", name_colour(rgb));
        if !self.edit_repair(label, |p| lend(p, rgb, origin, again)) {
            return false;
        }
        self.sync_live_sources();
        // With the new colour, not a frame after it: it runs in from the ring.
        self.tell_last_light();
        self.borrow.run = None;
        self.ring_said(borrowed_words(rgb));
        true
    }

    /// Says that a colour came from the phone, in the words the ring uses, when the show has a
    /// Borrow a Colour to show it. The ring has done its work then too.
    pub(crate) fn phone_borrowed(&mut self, rgb: [f32; 3]) {
        if !borrow_sources(&self.project).is_empty() {
            self.borrow.run = None;
            self.ring_said(borrowed_words(rgb));
            self.tell_last_light();
        }
    }

    /// Moves the ring on by a frame, with what the camera has. The status line says what it does
    /// for whoever does not look at its settings.
    pub fn tick_borrow(&mut self, camera: &CameraNow, now: Instant) {
        let before = self.borrow.up().then(|| self.borrow.words());
        self.move_ring(camera, now);
        if self.borrow.up() {
            let words = self.borrow.words();
            if before.is_some_and(|b| b != words) {
                self.status = words;
            }
        }
    }

    fn move_ring(&mut self, camera: &CameraNow, now: Instant) {
        let dt = self
            .borrow
            .ticked
            .replace(now)
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        if let Some(mut run) = self.borrow.run.take() {
            match self.step_ring(&mut run, camera, now) {
                Next::On => {
                    let open = match &self.borrow.shown {
                        Some((on, ring)) if *on == run.source => ring.open,
                        _ => 0.0,
                    };
                    let ring = RingShown {
                        open: (open + dt / OPENS).min(1.0),
                        ..run.drawn()
                    };
                    self.borrow.shown = Some((run.source.clone(), ring));
                    self.borrow.run = Some(run);
                    return;
                }
                Next::Ends(why) => self.ring_said(why),
                Next::Takes(rgb) => {
                    self.borrow_colour(rgb, BorrowOrigin::CameraRing, run.again);
                    // The colour runs out of the ring itself: nothing is left to fade.
                    self.borrow.shown = None;
                }
            }
        }
        if let Some((_, ring)) = &mut self.borrow.shown {
            ring.open -= dt / OPENS;
            if ring.open <= 0.0 {
                self.borrow.shown = None;
            }
        }
    }

    fn step_ring(&self, run: &mut Run, camera: &CameraNow, now: Instant) -> Next {
        if let Some(why) = self.borrow_refused() {
            return Next::Ends(why.into());
        }
        let Some(surface) = surface_of(&self.project, &run.source) else {
            return Next::Ends("The ring went with the surface it was on.".into());
        };
        let heard = run.last.as_ref().map_or(run.since, |(_, at)| *at);
        let waited = now.saturating_duration_since(heard);
        let (camera, frame) = match camera {
            CameraNow::Missing(why) => {
                return Next::Ends(format!("{why} {WITHOUT_CAMERA}"));
            }
            CameraNow::Starts(why) => {
                let long = why.as_ref().map_or(CAMERA_STARTS, |_| CAMERA_FAILS);
                if waited <= long {
                    return Next::On;
                }
                let why = why.as_deref().unwrap_or("The camera sends no picture.");
                return Next::Ends(format!("{why} {WITHOUT_CAMERA}"));
            }
            CameraNow::Picture { camera, frame } => (camera, frame),
        };
        if matches!(run.step, Step::Looks { .. })
            && now.saturating_duration_since(run.quiet) >= NOBODY
        {
            return Next::Ends(
                "Nobody held anything in the ring, so it went away. Show it again when you like."
                    .into(),
            );
        }
        let dt = match &run.last {
            Some((last, at)) if Arc::ptr_eq(last, frame) => {
                if now.saturating_duration_since(*at) > CAMERA_STARTS {
                    return Next::Ends(format!(
                        "The camera's picture stands still. {WITHOUT_CAMERA}"
                    ));
                }
                return Next::On;
            }
            Some((_, at)) => now.saturating_duration_since(*at).as_secs_f64(),
            None => 0.0,
        };
        run.last = Some((Arc::clone(frame), now));
        run.lag = self
            .seen_delay(camera)
            .or_else(|| self.scans.lag(camera))
            .unwrap_or(USUAL_LAG)
            .min(LONGEST_LAG);
        let source = run.source.clone();
        let mapped = |size: (u32, u32)| {
            let scan = self.scans.get(&surface.output)?;
            let eye = scan.eye(camera)?;
            let spot = self.borrow.told.get(&source)?.placed.as_ref()?.spot;
            let shape = shown_aspect(&self.project, &surface.source).unwrap_or(1.0) as f32;
            let shape = shape.clamp(0.25, 4.0);
            Spots::mapped(&Lie::of(surface)?, spot, shape, &eye, size)
        };
        run.picture(frame, dt, now, mapped)
    }

    /// What each Borrow a Colour of the show is told now: where the room's edges are, the ring
    /// while it is up, and when its colours last changed, whoever changed them.
    pub(crate) fn tell_borrow(&mut self) -> HashMap<String, BorrowTold> {
        let ids = borrow_sources(&self.project);
        self.borrow.told.retain(|id, _| ids.contains(id));
        let t = self.sources.time();
        let mut all = HashMap::new();
        for id in ids {
            let of = colours_of(&self.project, &id);
            let before = self.borrow.told.remove(&id);
            let (spill, placed) = match before {
                Some(b) if b.of != of => (
                    Some(Spill {
                        at: t,
                        was: b.showing,
                    }),
                    b.placed,
                ),
                Some(b) => (b.spill, b.placed),
                None => (None, None),
            };
            let scan = surface_of(&self.project, &id).and_then(|s| self.scans.get(&s.output));
            let placed = Placed::of(&self.project, &id, scan.as_ref(), placed);
            let ring = self.borrow.shown.as_ref().filter(|(on, _)| *on == id);
            all.insert(
                id.clone(),
                BorrowTold {
                    edges: placed.as_ref().and_then(|p| p.edges.clone()),
                    spot: placed.as_ref().map(|p| p.spot),
                    ring: ring.map(|(_, r)| *r),
                    spill,
                },
            );
            let told = Told {
                of,
                showing: lights_at(&self.project, &id, spill, t),
                spill,
                placed,
            };
            self.borrow.told.insert(id, told);
        }
        all
    }
}

#[cfg(test)]
#[path = "borrow_ring_tests.rs"]
mod tests;
