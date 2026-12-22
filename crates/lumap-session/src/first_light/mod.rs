//! First light: the guided first run, from lumap opened for the first time to something
//! beautiful on the real wall and a saved show, one question a page.
//!
//! [`FirstLight`] is which page is up and what every answer leads to. It is told what somebody
//! pressed ([`FirstLight::press`]), which displays there are ([`FirstLight::displays`]), how the
//! camera's look at the wall goes ([`FirstLight::looking`]) and whether the show was saved
//! ([`FirstLight::saved`], [`FirstLight::not_saved`]), and answers with what the app is to do
//! ([`Do`]). It draws nothing, opens nothing and has no clock of its own. The show it makes is
//! in [`wear`], the name that show gets in [`name`].

pub mod name;
pub mod wear;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wear::{pieces, Piece, Thing};

/// How long nothing may be going on on the page that waits for the camera before it says so:
/// between the check of the cameras and the scan there are a few frames with neither.
pub const QUIET: Duration = Duration::from_secs(3);

/// Said when the look at the wall ended and nothing says why.
pub const STOPPED: &str = "It stopped before it was done.";

/// A page. Each asks one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// There is no display for a projector: plug one in.
    Plug,
    /// There are several: which one is the projector?
    Which,
    /// The wall glows: does it?
    Glow,
    /// No light on the wall: what to try.
    NoLight,
    /// May the camera look at the wall?
    Look,
    /// The camera looks.
    Looking,
    /// No camera saw the light.
    NotSeen,
    /// The look at the wall did not work.
    Failed,
    /// Without a camera: drag the four corners.
    Fit,
    /// Pick something beautiful.
    Pick,
    /// It is saved.
    Kept,
}

impl Page {
    /// Every page.
    pub const ALL: [Self; 11] = [
        Self::Plug,
        Self::Which,
        Self::Glow,
        Self::NoLight,
        Self::Look,
        Self::Looking,
        Self::NotSeen,
        Self::Failed,
        Self::Fit,
        Self::Pick,
        Self::Kept,
    ];

    /// Which of the three steps (light, look, pick) it belongs to; 3 once all are done.
    #[must_use]
    pub const fn step(self) -> usize {
        match self {
            Self::Plug | Self::Which | Self::Glow | Self::NoLight => 0,
            Self::Look | Self::Looking | Self::NotSeen | Self::Failed | Self::Fit => 1,
            Self::Pick => 2,
            Self::Kept => 3,
        }
    }

    /// Whether **Back** comes here again: a page that only waits, or says what went wrong, is
    /// passed over.
    const fn worth_a_return(self) -> bool {
        matches!(
            self,
            Self::Which | Self::Glow | Self::Look | Self::Fit | Self::Pick
        )
    }

    /// Whether the page is about the light on a real wall, which goes with its display.
    const fn needs_the_light(self) -> bool {
        matches!(
            self,
            Self::Glow
                | Self::NoLight
                | Self::Look
                | Self::Looking
                | Self::NotSeen
                | Self::Failed
                | Self::Fit
        )
    }
}

/// How the camera's look at the wall stands, as the app sees it this frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Eye {
    /// Nothing is going on.
    #[default]
    Idle,
    /// The camera has not sent a picture yet, and what it said about that.
    Waking(Option<String>),
    /// The cameras are compared, to find the one that sees the light; how far, 0 to 1.
    Choosing(f32),
    /// The camera must be turned first. `blind` when it sees nothing of the light.
    Turn {
        /// What to do about it.
        advice: String,
        /// It sees nothing of the light, so going on as it is cannot work.
        blind: bool,
    },
    /// Patterns are photographed: how far, 0 to 1, and how long it still takes.
    Reading(f32, Option<Duration>),
    /// Every photo is taken and lumap works out what is where.
    Thinking,
    /// The wall shows what was found.
    Showing,
    /// The room is known.
    Ready,
    /// No camera sees the light.
    NotSeen,
    /// It did not work, and why.
    Failed(String),
}

/// What somebody pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Press {
    /// The wall glows.
    Glows,
    /// There is no light on the wall.
    NoLight,
    /// This display is the projector.
    Display(String),
    /// Every free display is a projector.
    Every,
    /// Another display than the one that glows.
    OtherDisplay,
    /// Go on without a projector, on the practice wall.
    Practice,
    /// Look at the wall with a camera, for the first time or again.
    Look,
    /// Go on without a camera.
    NoCamera,
    /// The camera stands well enough.
    GoodEnough,
    /// The picture fits the wall.
    Fits,
    /// Play this one, by its place in [`FirstLight::pieces`].
    Play(usize),
    /// Play on the whole wall (`None`) or on one thing the camera found.
    On(Option<Thing>),
    /// Keep what plays.
    Keep,
    /// Save it in a folder somebody picks.
    SaveElsewhere,
    /// Open the show in the editor.
    Open,
    /// One page back.
    Back,
    /// Not now.
    NotNow,
    /// I need help, or that is enough of it.
    Help,
    /// Escape: out of the help, else one page back, else not now.
    Escape,
}

/// What the app is to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Make a show with one projector on each of these displays, and light them.
    Light(Vec<String>),
    /// Make a show with one projector that is on no display.
    Practice,
    /// Look at the wall with the camera.
    Look,
    /// Check again what the camera sees, after it was turned.
    CheckAgain,
    /// Give the wall back: stop looking.
    StopLooking,
    /// Look with the camera as it stands.
    TakeAsIs,
    /// Put this on the wall.
    Wear(Piece, Option<Thing>),
    /// Save the show: over the file it was given, or as a new one.
    Save,
    /// Ask where to save it.
    SaveElsewhere,
    /// Close these pages and open the editor on the show.
    Open,
    /// Close these pages, with the wall dark, and keep the show that was saved if one was.
    Leave,
}

/// The guided first run.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct FirstLight {
    page: Page,
    /// The pages **Back** goes to, the last one first in line.
    before: Vec<Page>,
    /// The displays a projector could be on.
    free: Vec<String>,
    /// The displays that were lit.
    lit: Vec<String>,
    /// The page to come back to when the projector that went away is here again.
    waits: Option<Page>,
    practice: bool,
    known: bool,
    help: bool,
    eye: Eye,
    quiet: Option<Instant>,
    playing: usize,
    on: Option<Thing>,
    file: Option<PathBuf>,
    trouble: Option<String>,
    /// **Keep this one** was pressed and the save has not answered yet.
    keeping: bool,
}

impl FirstLight {
    /// The first page, and what comes with it, for these free displays: with one, its light is
    /// on at once.
    #[must_use]
    pub fn begin(free: &[String]) -> (Self, Vec<Do>) {
        let mut first = Self {
            page: Page::Plug,
            before: Vec::new(),
            free: free.to_vec(),
            lit: Vec::new(),
            waits: None,
            practice: false,
            known: false,
            help: false,
            eye: Eye::Idle,
            quiet: None,
            playing: 0,
            on: None,
            file: None,
            trouble: None,
            keeping: false,
        };
        let todo = first.meet_the_displays();
        (first, todo)
    }

    /// Back where somebody closed lumap: something plays already and was saved at `file`.
    #[must_use]
    pub fn again(free: &[String], file: PathBuf, lit: Vec<String>, known: bool) -> Self {
        let (mut first, _) = Self::begin(&[]);
        first.page = Page::Pick;
        first.practice = lit.is_empty();
        first.free = free.to_vec();
        first.lit = lit;
        first.known = known;
        first.file = Some(file);
        first
    }

    /// What plays in the show somebody came back to, found again in it.
    pub fn resume(&mut self, piece: Piece, on: Option<Thing>) {
        self.on = on;
        self.playing = self.pieces().iter().position(|p| *p == piece).unwrap_or(0);
    }

    /// The page that is up.
    #[must_use]
    pub const fn page(&self) -> Page {
        self.page
    }

    /// Whether the help for the page is open.
    #[must_use]
    pub const fn help(&self) -> bool {
        self.help
    }

    /// The displays that glow.
    #[must_use]
    pub fn lit(&self) -> &[String] {
        &self.lit
    }

    /// The displays a projector could be on.
    #[must_use]
    pub fn free(&self) -> &[String] {
        &self.free
    }

    /// Whether this goes on without a projector.
    #[must_use]
    pub const fn practice(&self) -> bool {
        self.practice
    }

    /// Whether the camera has seen the room.
    #[must_use]
    pub const fn known(&self) -> bool {
        self.known
    }

    /// Whether the projector went away: its page waits for it, or what plays has no wall.
    #[must_use]
    pub fn lost(&self) -> bool {
        !self.practice && !self.lit.is_empty() && !self.lit.iter().any(|d| self.free.contains(d))
    }

    /// Whether another display than the ones that glow could be the projector.
    #[must_use]
    pub fn has_other_display(&self) -> bool {
        self.free.iter().any(|d| !self.lit.contains(d))
    }

    /// Whether **Back** goes anywhere.
    #[must_use]
    pub fn can_go_back(&self) -> bool {
        !self.before.is_empty()
    }

    /// How the look at the wall stands.
    #[must_use]
    pub const fn eye(&self) -> &Eye {
        &self.eye
    }

    /// What can be picked now.
    #[must_use]
    pub fn pieces(&self) -> [Piece; 6] {
        pieces(self.known, self.on.is_some())
    }

    /// Which of [`Self::pieces`] plays.
    #[must_use]
    pub const fn playing(&self) -> usize {
        self.playing
    }

    /// The thing it plays on; `None` for the whole wall.
    #[must_use]
    pub const fn on(&self) -> Option<&Thing> {
        self.on.as_ref()
    }

    /// The file the show is in.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// Why the show is not saved.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    /// Takes the free displays there are now. One that comes while none was there is lit; the
    /// projector that goes away is waited for, and its page comes back with it.
    pub fn displays(&mut self, free: &[String]) -> Vec<Do> {
        if self.free == free {
            return Vec::new();
        }
        self.free = free.to_vec();
        if self.page == Page::Plug {
            let back = self.lit.iter().any(|d| self.free.contains(d));
            if let Some(page) = self.waits.filter(|_| back) {
                self.waits = None;
                self.show(page);
                return Vec::new();
            }
            return self.meet_the_displays();
        }
        if self.page == Page::Which && self.free.is_empty() {
            self.show(Page::Plug);
            return Vec::new();
        }
        if !(self.lost() && self.page.needs_the_light()) {
            return Vec::new();
        }
        // What was under way with the camera begins again from its own page.
        let looked = self.page == Page::Looking;
        self.waits = Some(match self.page {
            Page::Glow | Page::NoLight => Page::Glow,
            Page::Fit => Page::Fit,
            _ => Page::Look,
        });
        self.show(Page::Plug);
        if looked {
            vec![Do::StopLooking]
        } else {
            Vec::new()
        }
    }

    /// The first page there is something to ask on, for the displays there are.
    fn meet_the_displays(&mut self) -> Vec<Do> {
        match self.free.as_slice() {
            [] => Vec::new(),
            [one] => {
                let one = one.clone();
                self.light(vec![one])
            }
            _ => {
                self.show(Page::Which);
                Vec::new()
            }
        }
    }

    fn light(&mut self, displays: Vec<String>) -> Vec<Do> {
        self.waits = None;
        self.practice = false;
        // A new show is made for them: what the camera knew was about another picture.
        self.known = false;
        self.on = None;
        self.playing = 0;
        self.lit.clone_from(&displays);
        self.go(Page::Glow);
        vec![Do::Light(displays)]
    }

    /// Goes on to `page`, with a way back.
    fn go(&mut self, page: Page) {
        if self.page.worth_a_return() && self.before.last() != Some(&self.page) {
            self.before.push(self.page);
        }
        self.show(page);
    }

    fn show(&mut self, page: Page) {
        self.page = page;
        self.help = false;
        self.quiet = None;
        if page != Page::Looking && page != Page::Failed {
            self.eye = Eye::Idle;
        }
    }

    /// Takes what somebody pressed. A press that belongs to no button of the page that is up
    /// (one meant for the page before) does nothing.
    pub fn press(&mut self, press: Press) -> Vec<Do> {
        match press {
            Press::Help => {
                self.help = !self.help;
                Vec::new()
            }
            Press::Escape if self.help => {
                self.help = false;
                Vec::new()
            }
            Press::Escape if self.can_go_back() => self.back(),
            Press::Back => self.back(),
            Press::Escape | Press::NotNow => vec![Do::Leave],
            other => match self.page {
                Page::Plug | Page::Which | Page::Glow | Page::NoLight => self.press_light(other),
                Page::Pick | Page::Kept => self.press_pick(other),
                _ => self.press_look(other),
            },
        }
    }

    fn press_light(&mut self, press: Press) -> Vec<Do> {
        match (self.page, press) {
            (Page::Plug, Press::Practice) => {
                self.practice = true;
                self.known = false;
                self.waits = None;
                self.lit.clear();
                self.before.clear();
                let mut todo = vec![Do::Practice];
                todo.extend(self.pick());
                todo
            }
            (Page::Which, Press::Display(name)) if self.free.contains(&name) => {
                self.light(vec![name])
            }
            (Page::Which, Press::Every) if self.free.len() > 1 => {
                let every = self.free.clone();
                self.light(every)
            }
            (Page::Glow | Page::NoLight, Press::Glows) => {
                self.go(Page::Look);
                Vec::new()
            }
            (Page::Glow, Press::NoLight) => {
                self.go(Page::NoLight);
                Vec::new()
            }
            (Page::NoLight | Page::Plug, Press::OtherDisplay) if self.has_other_display() => {
                self.before.clear();
                self.show(Page::Which);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn press_look(&mut self, press: Press) -> Vec<Do> {
        match (self.page, press) {
            (Page::Look | Page::NotSeen | Page::Failed, Press::Look) => {
                self.go(Page::Looking);
                self.eye = Eye::Idle;
                vec![Do::Look]
            }
            (Page::Looking, Press::Look) => match self.eye {
                Eye::Turn { .. } => vec![Do::CheckAgain],
                _ => Vec::new(),
            },
            (Page::Looking, Press::GoodEnough) => match self.eye {
                Eye::Turn { blind: false, .. } => vec![Do::TakeAsIs],
                _ => Vec::new(),
            },
            (Page::Look | Page::NotSeen | Page::Failed | Page::Looking, Press::NoCamera) => {
                let mut todo = Vec::new();
                if self.page != Page::Look {
                    todo.push(Do::StopLooking);
                }
                // Corners are dragged for one picture; several projectors go as they are.
                if self.lit.len() == 1 {
                    self.go(Page::Fit);
                } else {
                    todo.extend(self.pick());
                }
                todo
            }
            (Page::Fit, Press::Fits) => self.pick(),
            _ => Vec::new(),
        }
    }

    fn press_pick(&mut self, press: Press) -> Vec<Do> {
        match (self.page, press) {
            (Page::Pick, Press::Play(i)) if i < self.pieces().len() => {
                self.playing = i;
                self.wear()
            }
            (Page::Pick, Press::On(thing))
                if thing != self.on && (thing.is_none() || self.known) =>
            {
                let was = self.pieces()[self.playing];
                self.on = thing;
                // What needs the whole wall cannot go on one thing: another plays there.
                self.playing = self.pieces().iter().position(|p| *p == was).unwrap_or(0);
                self.wear()
            }
            (Page::Pick, Press::Keep) => {
                self.keeping = true;
                vec![Do::Save]
            }
            (Page::Pick, Press::SaveElsewhere) if self.trouble.is_some() => {
                self.keeping = true;
                vec![Do::SaveElsewhere]
            }
            (Page::Kept, Press::Open) => vec![Do::Open],
            // The projector came while this went on without one.
            (Page::Pick | Page::Kept, Press::Display(name))
                if self.practice && self.free.contains(&name) =>
            {
                self.before.clear();
                self.page = Page::Plug;
                self.light(vec![name])
            }
            _ => Vec::new(),
        }
    }

    /// The page to pick on, with something playing on the wall from its first moment.
    fn pick(&mut self) -> Vec<Do> {
        self.go(Page::Pick);
        self.on = None;
        self.playing = 0;
        self.wear()
    }

    /// Puts what is picked on the wall, and saves: whoever closes lumap now has it.
    fn wear(&mut self) -> Vec<Do> {
        self.keeping = false;
        let piece = self.pieces()[self.playing];
        vec![Do::Wear(piece, self.on.clone()), Do::Save]
    }

    fn back(&mut self) -> Vec<Do> {
        let Some(page) = self.before.pop() else {
            return Vec::new();
        };
        let looked = matches!(self.page, Page::Looking | Page::NotSeen | Page::Failed);
        self.keeping = false;
        self.show(page);
        if looked {
            vec![Do::StopLooking]
        } else {
            Vec::new()
        }
    }

    /// Takes how the look at the wall stands. Only the page that waits for it listens.
    pub fn looking(&mut self, eye: Eye, now: Instant) -> Vec<Do> {
        if self.page != Page::Looking {
            return Vec::new();
        }
        if eye == Eye::Idle {
            let since = *self.quiet.get_or_insert(now);
            if now.saturating_duration_since(since) >= QUIET {
                self.show(Page::Failed);
                self.eye = Eye::Failed(STOPPED.into());
            }
            return Vec::new();
        }
        self.quiet = None;
        self.eye = eye;
        match &self.eye {
            Eye::Ready => {
                self.known = true;
                self.pick()
            }
            Eye::NotSeen => {
                self.show(Page::NotSeen);
                Vec::new()
            }
            Eye::Failed(_) => {
                self.show(Page::Failed);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The show was saved at `file`.
    pub fn saved(&mut self, file: PathBuf) {
        self.file = Some(file);
        self.trouble = None;
        if std::mem::take(&mut self.keeping) && self.page == Page::Pick {
            self.go(Page::Kept);
        }
    }

    /// The show could not be saved, and why. What plays goes on playing.
    pub fn not_saved(&mut self, why: impl Into<String>) {
        self.keeping = false;
        self.trouble = Some(why.into());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "tests.rs"]
mod tests;
