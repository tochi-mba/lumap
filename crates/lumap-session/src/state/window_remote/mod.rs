//! Web pages on a surface and shared windows worked from a phone: who may, what is asked at
//! the computer, and what is done. The routes and the state are described at the top of
//! `lumap_control::web::window_remote`.
//!
//! A yes is only ever given by [`Editor::answer_window_question`], which the question's own
//! buttons call and nothing else: no command, rule, OSC address, show file or companion tool
//! leads to it, and neither the lab's clicks nor those of a phone that has the pointer count.
//! A yes to pages opens pages; working a window is a yes of its own, for that one window, and
//! only for a phone lumap remembers. Every yes ends when lumap closes or another show is
//! opened. Only *always*, which opens pages and no more, is kept until somebody stops it.

mod pages;
mod pictures;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

use super::Editor;
use lumap_control::web::window_remote::{
    Who, WindowAct, WindowButton, WindowCommand, WindowRequest, ERR_PAIR_FIRST,
};
use lumap_control::web::ActionReply;
use lumap_core::couch_input::CouchKeyName;
use lumap_core::project::SourceKind;
use lumap_core::web_page::PageAddress;
use lumap_sources::live_input::input_inject::SpecialKey;
use lumap_sources::live_input::screens::{ScreenStatus, ScreenTarget};
use lumap_sources::live_input::web_page::{
    Act, ActOn, PageOpener, WindowHand, ERR_ADMIN, ERR_GONE,
};
pub use pages::FailedPage;
use std::collections::{BTreeMap, BTreeSet};

/// Seconds a question stays up before it counts as no answer.
const QUESTION_SECONDS: f64 = 60.0;
/// Seconds a phone that was told no has to wait before it may ask again.
const QUIET_SECONDS: f64 = 30.0;
/// Seconds a window stays with the phone that worked it last.
const HOLD_SECONDS: f64 = 1.5;
/// Seconds after a phone last moved the pointer, typed or worked a window in which no yes
/// counts: its click arrives like a person's.
const PHONE_HANDS: f64 = 1.0;
/// The most of that one step takes off, however long lumap was held up: the click waits in the
/// next frame for just as long.
const LONGEST_STEP: f64 = 0.1;
/// Phones whose last outcome is kept.
const MOST_SAID: usize = 16;

/// Said while the show runs.
pub const ERR_SHOW_RUNS: &str = "The show is running. Try again when it is over.";
/// Said in show mode.
pub const ERR_SHOW_MODE: &str = "lumap is in show mode. Leave it on the computer first.";
/// Said while the projectors are dark.
pub const ERR_BLACKOUT: &str = "The wall is blacked out, so nothing was pressed.";
/// Said of a covered screen.
pub const ERR_COVERED_SCREEN: &str = "That screen is covered. Uncover it on the computer first.";
/// Said of a screen that is gone.
pub const ERR_NOT_SHARED: &str = "That window is not on the wall any more.";
/// Said of a whole display.
pub const ERR_DISPLAY: &str = "A phone can work a window, but not a whole display.";
/// Said of a window on the projector's display.
pub const ERR_ON_PROJECTOR: &str =
    "That window is on the projector's display. Move it to another display first.";
/// Said before the first picture.
pub const ERR_NO_PICTURE: &str = "The window's picture has not come yet. Try again in a moment.";
/// Said without a yes.
pub const ERR_NO_YES: &str = "The computer has not said yes to this phone yet.";
/// Said while somebody else works the window.
pub const ERR_ANOTHER_PHONE: &str = "Another phone is using this window. Try again in a moment.";
/// Said while the computer asks about somebody else.
pub const ERR_ANOTHER_ASKS: &str =
    "The computer is already asking about another phone. Try again in a moment.";
/// Said when a phone asks for something else while its question is up.
pub const ERR_STILL_ASKING: &str =
    "The computer is still asking about the last thing you asked for. Answer that first.";
/// Said right after a no.
pub const ERR_SAID_NO: &str = "Somebody at the computer said no.";
/// Said when nobody answered.
pub const ERR_NO_ANSWER: &str = "Nobody answered at the computer. Try again.";
/// Said when the computer ends it.
pub const ERR_STOPPED: &str = "Somebody at the computer stopped it.";
/// Said when another show takes over.
pub const ERR_ANOTHER_SHOW: &str =
    "Another show was opened on the computer, which ends every yes. Ask again.";
/// Said of a button this window has not got.
pub const ERR_NO_BUTTON: &str = "This window does not have that button.";

/// What the computer is asked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// Open pages, this one first.
    Page { page: PageAddress, surface: String },
    /// See and work one window.
    Window { screen: String, window: Shown },
}

/// A window and its program. Windows gives a number out again once its window is gone, so the
/// number alone could be another window's.
type Shown = (u64, u32);

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedAbout {
    /// Opening a page.
    Page,
    /// Working a page lumap opened.
    OwnPage,
    /// Working any other window: a terminal or File Explorer reaches the whole computer.
    Window,
}

/// The question at the computer.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowQuestion {
    pub(crate) who: Who,
    pub(crate) asked: Asked,
    since: f64,
    /// Which question this is: no two have the same.
    pub serial: u64,
    /// The phone's name.
    pub phone: String,
    /// The page's whole site, or the window's name.
    pub what: String,
    /// What it is about.
    pub about: AskedAbout,
    /// It is a phone lumap remembers; else it is anybody who holds the full link, whose yes is
    /// for the one page asked about.
    pub paired: bool,
}

/// The answer to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAnswer {
    /// Not now.
    No,
    /// To what was asked, until lumap closes or another show is opened.
    Yes,
    /// The same for a page, and this phone may work that page too (paired phones only).
    YesAndWork,
    /// This phone may open pages from now on, in every show, until somebody stops it (paired
    /// phones only). It works none of them.
    Always,
}

/// What one phone was allowed.
#[derive(Debug, Clone, Default)]
struct Grant {
    pages: bool,
    /// Screens, each with the window it was then.
    windows: BTreeMap<String, Shown>,
}

/// A phone that may do something here now, for the line that says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedPhone {
    /// Its name.
    pub name: String,
    /// It may open web pages.
    pub pages: bool,
    /// It may work a window that is on the wall.
    pub windows: bool,
}

struct Waiting {
    ticket: u64,
    who: Who,
    reply: Option<ActionReply>,
}

/// Everything about pages and worked windows. Nothing of it is in the show file.
#[allow(clippy::struct_excessive_bools)] // each is a fact of its own
pub struct WindowRemote {
    /// Opens pages (a fake in tests).
    pub opener: PageOpener,
    /// Works windows (a fake in tests).
    pub hand: WindowHand,
    /// Phones that may always open pages, by id. The app keeps them in its settings.
    pub always: BTreeSet<String>,
    /// The app has read them from its settings.
    pub always_known: bool,
    /// The last click or key at the editor was the lab's, not a person's.
    pub lab_hands: bool,
    /// Seconds in which a click can still be a phone's, and how many of the pointer's moves
    /// and keys were over when that was last looked at.
    phone_hands: f64,
    hands_done: u64,
    /// A phone had this computer's pointer or keys, and since its second ended nobody here has
    /// moved the pointer or pressed it.
    left_by_a_phone: bool,
    question: Option<WindowQuestion>,
    asked_count: u64,
    grants: BTreeMap<Who, Grant>,
    refused: BTreeMap<Who, f64>,
    waiting: Vec<Waiting>,
    said: BTreeMap<Who, (u64, Result<String, String>)>,
    said_count: u64,
    held: BTreeMap<String, (Who, f64)>,
    pages: pages::Pages,
    pictures: pictures::Pictures,
    /// The screens that were covered, and whether blackout or a show was on, a frame ago.
    covered: BTreeSet<String>,
    barred: bool,
    clock: f64,
}

impl std::fmt::Debug for WindowRemote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowRemote").finish_non_exhaustive()
    }
}

impl WindowRemote {
    /// This computer's own; in a test build one that can open and press nothing.
    #[must_use]
    pub fn new() -> Self {
        if crate::folders::TEST_SANDBOX {
            Self::with(PageOpener::nowhere(), WindowHand::new(None))
        } else {
            let hand = WindowHand::new(lumap_sources::live_input::web_page::os_helper());
            Self::with(PageOpener::os(), hand)
        }
    }

    /// One with parts of its own.
    #[must_use]
    pub fn with(opener: PageOpener, hand: WindowHand) -> Self {
        Self {
            opener,
            hand,
            always: BTreeSet::new(),
            always_known: false,
            lab_hands: false,
            phone_hands: 0.0,
            hands_done: 0,
            left_by_a_phone: false,
            question: None,
            asked_count: 0,
            grants: BTreeMap::new(),
            refused: BTreeMap::new(),
            waiting: Vec::new(),
            said: BTreeMap::new(),
            said_count: 0,
            held: BTreeMap::new(),
            pages: pages::Pages::default(),
            pictures: pictures::Pictures::default(),
            covered: BTreeSet::new(),
            barred: false,
            clock: 0.0,
        }
    }

    fn may_open(&self, who: &Who) -> bool {
        self.grants.get(who).is_some_and(|g| g.pages)
            || who.as_ref().is_some_and(|id| self.always.contains(id))
    }

    /// A yes for a window is a yes for that window, not for the next one shared in its place,
    /// and a yes for pages is none for any window.
    fn may_work(&self, who: &Who, screen: &str, window: Shown) -> bool {
        self.grants
            .get(who)
            .is_some_and(|g| g.windows.get(screen) == Some(&window))
    }

    /// Ends every yes but the kept ones, what was being asked, what a phone had opening and
    /// every press that waits.
    fn end_every_yes(&mut self, why: &str) {
        let mut told: Vec<Who> = self.grants.keys().cloned().collect();
        told.extend(self.question.take().map(|q| q.who));
        self.grants.clear();
        self.held.clear();
        self.hand.call_off();
        self.stop_a_phones_opening();
        for who in &told {
            self.say(who, Err(why.into()));
        }
    }

    /// Another show takes over from the one `old` was in. The hand, the opener and the phones
    /// that are always allowed stay; every yes ends, and the old show's pages close by
    /// themselves because no show has them any more.
    pub(super) fn adopt(&mut self, old: &mut Self) {
        std::mem::swap(self, old);
        self.end_every_yes(ERR_ANOTHER_SHOW);
        let _ = self.give_up_opening();
        self.pages.forget_times();
        self.refused.clear();
        self.pictures = pictures::Pictures::default();
        self.clock = 0.0;
    }

    fn say(&mut self, who: &Who, how: Result<String, String>) {
        self.said_count += 1;
        self.said.insert(who.clone(), (self.said_count, how));
        while self.said.len() > MOST_SAID {
            let oldest = self.said.iter().min_by_key(|(_, s)| s.0);
            let Some(oldest) = oldest.map(|(w, _)| w.clone()) else {
                break;
            };
            self.said.remove(&oldest);
        }
    }
}

impl Default for WindowRemote {
    fn default() -> Self {
        Self::new()
    }
}

const fn key_code(key: CouchKeyName) -> u16 {
    match key {
        CouchKeyName::Enter => SpecialKey::Enter,
        CouchKeyName::Backspace => SpecialKey::Backspace,
        CouchKeyName::Tab => SpecialKey::Tab,
        CouchKeyName::Esc => SpecialKey::Esc,
        CouchKeyName::Space => SpecialKey::Space,
        CouchKeyName::Left => SpecialKey::Left,
        CouchKeyName::Right => SpecialKey::Right,
        CouchKeyName::Up => SpecialKey::Up,
        CouchKeyName::Down => SpecialKey::Down,
    }
    .win_vk()
}

/// What plays in a window, as far as its buttons go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Player {
    YouTube,
    Vlc,
    /// A page lumap opened: most players on the web take these keys.
    Page,
    Unknown,
}

impl Player {
    fn buttons(self) -> Vec<WindowButton> {
        use WindowButton as B;
        let own: &[B] = match self {
            Self::YouTube | Self::Vlc => &[B::Play, B::Back, B::Forward, B::Next, B::Full],
            Self::Page => &[B::Play, B::Back, B::Forward, B::Full],
            Self::Unknown => &[],
        };
        own.iter()
            .copied()
            .chain([B::Quieter, B::Louder, B::Mute])
            .collect()
    }

    /// The keys behind `button`. The sound is always the computer's own.
    fn act(self, button: WindowButton) -> Option<Act> {
        use WindowButton as B;
        const SHIFT: u16 = 0x10;
        const ALT: u16 = 0x12;
        const SPACE: u16 = 0x20;
        const LEFT: u16 = 0x25;
        const RIGHT: u16 = 0x27;
        let letter = |c: char| vec![c as u16];
        let keys = match (button, self) {
            (B::Mute, _) => return Some(Act::Volume(0xAD)),
            (B::Quieter, _) => return Some(Act::Volume(0xAE)),
            (B::Louder, _) => return Some(Act::Volume(0xAF)),
            (_, Self::Unknown) | (B::Next, Self::Page) => return None,
            (B::Play, Self::YouTube) => letter('K'),
            (B::Play, _) => vec![SPACE],
            (B::Back, Self::YouTube) => letter('J'),
            (B::Forward, Self::YouTube) => letter('L'),
            (B::Back, Self::Vlc) => vec![ALT, LEFT],
            (B::Forward, Self::Vlc) => vec![ALT, RIGHT],
            (B::Back, Self::Page) => vec![LEFT],
            (B::Forward, Self::Page) => vec![RIGHT],
            (B::Next, Self::YouTube) => vec![SHIFT, 'N' as u16],
            (B::Next, Self::Vlc) => letter('N'),
            (B::Full, _) => letter('F'),
        };
        Some(Act::Keys(vec![keys]))
    }
}

impl Editor {
    /// Does what a phone asked. `reply` is answered when it is known how it went, which for a
    /// tap is only after the computer looked.
    pub(super) fn run_window_request(
        &mut self,
        req: WindowRequest,
        reply: Option<ActionReply>,
    ) -> Result<bool, String> {
        let WindowRequest { who, command } = req;
        if let WindowCommand::Look { screen } = command {
            let shown = self.shared_window(&screen);
            if shown.is_ok_and(|w| self.phone_may_work(&who, &screen, w)) {
                self.window_remote.look_at(&screen);
            }
            return Ok(false);
        }
        self.remote_dirty = true;
        let done = match command {
            WindowCommand::Open { page, surface } => self.phone_opens_page(&who, page, surface),
            WindowCommand::Close { screen } => self.phone_closes_page(&who, &screen),
            WindowCommand::Ask { screen } => self.phone_asks_for_window(&who, screen),
            WindowCommand::Act { screen, act } => match self.phone_works_window(&who, &screen, act)
            {
                Ok(ticket) => {
                    self.window_remote
                        .waiting
                        .push(Waiting { ticket, who, reply });
                    return Ok(true);
                }
                Err(why) => Err(why),
            },
            WindowCommand::Look { .. } => Ok(None),
        };
        match &done {
            Ok(Some(text)) => self.window_remote.say(&who, Ok(text.clone())),
            Ok(None) => {}
            Err(why) => self.window_remote.say(&who, Err(why.clone())),
        }
        if let Some(reply) = reply {
            reply.finish(done.clone().map(|_| ()));
        }
        done.map(|_| true)
    }

    /// A phone lumap remembers, now.
    fn paired(&self, who: &Who) -> bool {
        who.as_ref()
            .is_some_and(|id| self.phones_view().0.iter().any(|p| p.id == *id))
    }

    fn phone_may_open(&self, who: &Who) -> bool {
        self.window_remote.may_open(who) && self.paired(who)
    }

    fn phone_may_work(&self, who: &Who, screen: &str, window: Shown) -> bool {
        self.window_remote.may_work(who, screen, window) && self.paired(who)
    }

    /// Why nothing new may come up, and nothing may be pressed, now: a show is on.
    fn no_show_on(&self) -> Result<(), String> {
        if self.show_mode {
            return Err(ERR_SHOW_MODE.into());
        }
        if self.show_running() || self.show_is_on() {
            return Err(ERR_SHOW_RUNS.into());
        }
        Ok(())
    }

    fn phone_opens_page(
        &mut self,
        who: &Who,
        page: PageAddress,
        surface: String,
    ) -> Result<Option<String>, String> {
        self.may_open_on(std::slice::from_ref(&surface))?;
        if self.phone_may_open(who) {
            self.start_page(Some(who.clone()), page, vec![surface], false)?;
            return Ok(None);
        }
        let what = page.site().to_string();
        self.put_question(who, Asked::Page { page, surface }, what, AskedAbout::Page)
    }

    fn phone_asks_for_window(
        &mut self,
        who: &Who,
        screen: String,
    ) -> Result<Option<String>, String> {
        if !self.paired(who) {
            return Err(ERR_PAIR_FIRST.into());
        }
        self.no_show_on()?;
        let window = self.shared_window(&screen)?;
        if self.phone_may_work(who, &screen, window) {
            return Ok(None);
        }
        let what = self.screen_name(&screen);
        let about = if self.window_remote.pages.is_page(&screen, window.0) {
            AskedAbout::OwnPage
        } else {
            AskedAbout::Window
        };
        self.put_question(who, Asked::Window { screen, window }, what, about)
    }

    fn put_question(
        &mut self,
        who: &Who,
        asked: Asked,
        what: String,
        about: AskedAbout,
    ) -> Result<Option<String>, String> {
        let known = who
            .as_ref()
            .and_then(|id| self.phones_view().0.into_iter().find(|p| p.id == *id));
        let w = &mut self.window_remote;
        // A question that is up never changes: the person must answer the one they read.
        if let Some(up) = &w.question {
            return if up.who != *who {
                Err(ERR_ANOTHER_ASKS.into())
            } else if up.asked == asked {
                Ok(Some("Say yes on the computer.".into()))
            } else {
                Err(ERR_STILL_ASKING.into())
            };
        }
        if let Some(at) = w.refused.get(who) {
            if w.clock - at < QUIET_SECONDS {
                return Err(ERR_SAID_NO.into());
            }
        }
        w.asked_count += 1;
        w.question = Some(WindowQuestion {
            who: who.clone(),
            asked,
            since: w.clock,
            serial: w.asked_count,
            paired: known.is_some(),
            phone: known.map_or_else(|| "A phone with the full link".into(), |p| p.name),
            what,
            about,
        });
        Ok(Some("Say yes on the computer.".into()))
    }

    /// The question the computer has to answer, if one is up.
    #[must_use]
    pub const fn window_question(&self) -> Option<&WindowQuestion> {
        self.window_remote.question.as_ref()
    }

    /// The person at the computer answered the question `serial`. Only the question's own
    /// buttons call this. An answer to a question that is not up any more is none, and the
    /// lab, or a phone that has the pointer, can say no and nothing else.
    pub fn answer_window_question(&mut self, serial: u64, answer: WindowAnswer) {
        self.notice_phone_hands();
        let not_a_persons = self.window_remote.lab_hands || self.phone_hands_on();
        if not_a_persons && answer != WindowAnswer::No {
            return;
        }
        let w = &mut self.window_remote;
        let Some(q) = w.question.take_if(|q| q.serial == serial) else {
            return;
        };
        self.remote_dirty = true;
        if answer == WindowAnswer::No {
            let w = &mut self.window_remote;
            w.refused.insert(q.who.clone(), w.clock);
            w.say(&q.who, Err(ERR_SAID_NO.into()));
            return;
        }
        let paired = self.paired(&q.who);
        match q.asked {
            // Forgotten while it was being asked about.
            Asked::Window { .. } if !paired => {
                self.window_remote.say(&q.who, Err(ERR_PAIR_FIRST.into()));
            }
            Asked::Window { screen, window } => {
                let w = &mut self.window_remote;
                let grant = w.grants.entry(q.who.clone()).or_default();
                grant.windows.insert(screen, window);
                w.say(&q.who, Ok(format!("You can use {} now.", q.what)));
            }
            Asked::Page { page, surface } => {
                let w = &mut self.window_remote;
                // A phone lumap does not know gets this one page, and nothing is remembered.
                if paired {
                    w.grants.entry(q.who.clone()).or_default().pages = true;
                    if answer == WindowAnswer::Always {
                        w.always.extend(q.who.clone());
                    }
                }
                let work = paired && answer == WindowAnswer::YesAndWork;
                let opened = self
                    .may_open_on(std::slice::from_ref(&surface))
                    .and_then(|()| self.start_page(Some(q.who.clone()), page, vec![surface], work));
                if let Err(why) = opened {
                    self.window_remote.say(&q.who, Err(why));
                }
            }
        }
    }

    /// A click or a key at the editor can be a phone's: one has moved the pointer, typed or
    /// worked a window a moment ago, or is about to.
    #[must_use]
    pub fn phone_hands_on(&self) -> bool {
        self.window_remote.phone_hands > 0.0
    }

    /// [`Self::phone_hands_on`], looked at this moment: for a yes that would count for more than
    /// this phone's own question.
    pub fn look_for_phone_hands(&mut self) -> bool {
        self.notice_phone_hands();
        self.phone_hands_on()
    }

    /// Looks whether a phone's hands are on this computer. What it asked for is done on
    /// another thread, seconds later when the helper has to start first, so it counts from
    /// when it was done and not from when it was asked for.
    fn notice_phone_hands(&mut self) {
        let (waiting, done) = self.input_injector.injections();
        let w = &mut self.window_remote;
        if waiting > 0 || done != w.hands_done || !w.waiting.is_empty() {
            w.hands_done = done;
            w.phone_hands = PHONE_HANDS;
            w.left_by_a_phone = true;
        }
    }

    /// The computer's own pointer `moved` or `pressed` this frame. The computer has one pointer:
    /// a press made before anybody here has moved it lands where a phone left it, so it counts
    /// as the phone's. It costs the owner that one press: the next is their own.
    pub fn pointer_used_here(&mut self, moved: bool, pressed: bool) {
        let w = &mut self.window_remote;
        if !w.left_by_a_phone || w.phone_hands > 0.0 || !(moved || pressed) {
            return;
        }
        w.left_by_a_phone = false;
        if !moved {
            w.phone_hands = PHONE_HANDS;
        }
    }

    /// Takes the kept phones out of the settings, once: only those lumap still remembers.
    pub fn always_allow_pages(&mut self, kept: &[String]) {
        self.window_remote.always_known = true;
        self.window_remote.always.extend(kept.iter().cloned());
        self.forget_gone_phones();
    }

    /// A phone that was removed, here or from another phone, takes what it was allowed with
    /// it.
    pub(super) fn forget_gone_phones(&mut self) {
        let w = &self.window_remote;
        if w.always.is_empty() && w.grants.is_empty() {
            return;
        }
        let known = self.phones_view().0;
        let here = |id: &String| known.iter().any(|p| p.id == *id);
        let w = &mut self.window_remote;
        w.always.retain(here);
        w.grants.retain(|who, _| who.as_ref().is_some_and(here));
    }

    /// The phones that may open pages or work a window now, by name. Empty: none may.
    #[must_use]
    pub fn window_phones(&self) -> Vec<AllowedPhone> {
        let w = &self.window_remote;
        let on_the_wall = |g: &Grant| {
            g.windows
                .iter()
                .any(|(s, was)| self.shared_window(s).is_ok_and(|now| now == *was))
        };
        if w.grants.is_empty() && w.always.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<AllowedPhone> = self
            .phones_view()
            .0
            .into_iter()
            .map(|p| {
                let who = Some(p.id);
                AllowedPhone {
                    name: p.name,
                    pages: w.may_open(&who),
                    windows: w.grants.get(&who).is_some_and(on_the_wall),
                }
            })
            .filter(|p| p.pages || p.windows)
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Takes every yes back at once, the kept ones too, and stops what was being asked, what
    /// was opening and every press that waits.
    pub fn stop_window_phones(&mut self) {
        self.window_remote.always.clear();
        self.window_remote.end_every_yes(ERR_STOPPED);
        self.remote_dirty = true;
        self.status = "No phone can use a window or open a page now.".into();
    }

    /// A cover, blackout and a show that starts win at once, also over presses that already
    /// wait. The app calls this at the end of every frame, after everything that can start one.
    pub fn window_brakes(&mut self) {
        let barred = self.project.blackout || self.no_show_on().is_err();
        let covered: BTreeSet<String> = self
            .project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Screen(_)))
            .filter(|s| self.cover_screens.is_covered(&s.id))
            .map(|s| s.id.clone())
            .collect();
        let w = &mut self.window_remote;
        if (barred && !w.barred) || !covered.is_subset(&w.covered) {
            w.hand.call_off();
        }
        w.barred = barred;
        w.covered = covered;
    }

    fn screen_name(&self, screen: &str) -> String {
        match self.project.source(screen).map(|s| &s.kind) {
            Some(SourceKind::Screen(sc)) => sc.called.clone(),
            _ => screen.to_string(),
        }
    }

    /// The window `screen` shows on a surface now. Only this makes a window one that lumap may
    /// touch.
    fn shared_window(&self, screen: &str) -> Result<Shown, String> {
        let on_wall = matches!(
            self.project.source(screen).map(|s| &s.kind),
            Some(SourceKind::Screen(_))
        ) && self.project.surfaces.iter().any(|s| s.source == screen);
        if !on_wall {
            return Err(ERR_NOT_SHARED.into());
        }
        let info = self.sources.screens().info(screen);
        match info.target {
            Some(ScreenTarget::Window { .. }) if info.status == ScreenStatus::Closed => {
                Err(ERR_GONE.into())
            }
            Some(ScreenTarget::Window { hwnd, pid }) => Ok((hwnd, pid)),
            Some(ScreenTarget::Display { .. }) => Err(ERR_DISPLAY.into()),
            None => Err(ERR_NOT_SHARED.into()),
        }
    }

    /// The window behind `screen` and its picture's size, or why it cannot be worked now.
    fn workable(&self, screen: &str) -> Result<(u64, u32, (u32, u32)), String> {
        let (hwnd, pid) = self.shared_window(screen)?;
        self.no_show_on()?;
        if self.project.blackout {
            return Err(ERR_BLACKOUT.into());
        }
        if self.cover_screens.is_covered(screen) {
            return Err(ERR_COVERED_SCREEN.into());
        }
        let info = self.sources.screens().info(screen);
        if info.admin {
            return Err(ERR_ADMIN.into());
        }
        let display = self.window_display(hwnd).or(info.display);
        if display.is_some_and(|d| self.has_a_projector(&d)) {
            return Err(ERR_ON_PROJECTOR.into());
        }
        let frame = self
            .sources
            .frame(screen)
            .filter(|_| info.status != ScreenStatus::Starting)
            .ok_or(ERR_NO_PICTURE)?;
        Ok((hwnd, pid, (frame.width, frame.height)))
    }

    /// The display the window is on now.
    fn window_display(&self, hwnd: u64) -> Option<String> {
        let catalog = self.sources.screens().catalog();
        catalog.window(hwnd).map(|w| w.display.clone())
    }

    fn has_a_projector(&self, display: &str) -> bool {
        super::screens::is_projector_display(
            display,
            &self.project,
            &self.open_outputs,
            &self.screens.monitors,
        )
    }

    fn player(&self, screen: &str, hwnd: u64) -> Player {
        let catalog = self.sources.screens().catalog();
        let window = catalog.window(hwnd);
        if window.is_some_and(|w| w.title.contains(" - YouTube"))
            || self.window_remote.pages.is_youtube(screen)
        {
            Player::YouTube
        } else if window.is_some_and(|w| w.app.eq_ignore_ascii_case("vlc.exe")) {
            Player::Vlc
        } else if self.window_remote.pages.is_page(screen, hwnd) {
            Player::Page
        } else {
            Player::Unknown
        }
    }

    fn phone_works_window(
        &mut self,
        who: &Who,
        screen: &str,
        act: WindowAct,
    ) -> Result<u64, String> {
        if !self.paired(who) {
            return Err(ERR_PAIR_FIRST.into());
        }
        let window = self.shared_window(screen)?;
        if !self.phone_may_work(who, screen, window) {
            return Err(ERR_NO_YES.into());
        }
        let (hwnd, pid, frame) = self.workable(screen)?;
        let act = match act {
            WindowAct::Tap {
                x,
                y,
                right,
                double,
            } => Act::Tap {
                x,
                y,
                right,
                double,
            },
            WindowAct::Scroll { x, y, dx, dy } => Act::Scroll { x, y, dx, dy },
            WindowAct::Type(text) => Act::Text(text.0),
            WindowAct::Key(key) => Act::Keys(vec![vec![key_code(key)]]),
            WindowAct::Button(b) => self.player(screen, hwnd).act(b).ok_or(ERR_NO_BUTTON)?,
        };
        let w = &mut self.window_remote;
        if let Some((last, at)) = w.held.get(screen) {
            if last != who && w.clock - at < HOLD_SECONDS {
                return Err(ERR_ANOTHER_PHONE.into());
            }
        }
        // The phone has taken over: lumap stops trying to fill the picture by itself.
        w.pages.leave_alone(screen);
        let ticket = w.hand.ask(ActOn {
            hwnd,
            pid,
            frame,
            act,
        })?;
        w.held.insert(screen.to_string(), (who.clone(), w.clock));
        Ok(ticket)
    }

    /// One step of everything here: answers from the computer, a page on its way, a question
    /// nobody answers, windows to close and pictures to make.
    pub(super) fn tick_window_remote(&mut self, now: f64) {
        let w = &mut self.window_remote;
        let passed = (now - w.clock).clamp(0.0, LONGEST_STEP);
        w.phone_hands = (w.phone_hands - passed).max(0.0);
        w.clock = now;
        self.notice_phone_hands();
        self.forget_gone_phones();
        self.window_brakes();
        for done in self.window_remote.hand.poll() {
            let w = &mut self.window_remote;
            w.pages.answered(&done);
            let Some(at) = w.waiting.iter().position(|a| a.ticket == done.ticket) else {
                continue;
            };
            let Waiting { who, reply, .. } = w.waiting.remove(at);
            if let Err(why) = &done.result {
                w.say(&who, Err(why.clone()));
                self.remote_dirty = true;
            }
            if let Some(reply) = reply {
                reply.finish(done.result);
            }
        }
        if let Some(q) = &self.window_remote.question {
            let who = q.who.clone();
            let late = !(0.0..QUESTION_SECONDS).contains(&(now - q.since));
            let gone = match (self.no_show_on(), late) {
                (Err(why), _) => Some(why),
                (Ok(()), true) => Some(ERR_NO_ANSWER.into()),
                _ => None,
            };
            if let Some(why) = gone {
                self.window_remote.question = None;
                self.window_remote.say(&who, Err(why));
                self.remote_dirty = true;
            }
        }
        self.tick_pages();
        self.tick_window_pictures();
    }
}
