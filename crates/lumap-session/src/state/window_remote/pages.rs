//! Pages lumap opened: on their way, on a surface, filling the picture, and closed again.

use super::{Editor, Shown, Who, WindowRemote, ERR_STOPPED};
use crate::displays::MonitorInfo;
use lumap_core::project::{IdKind, SourceKind};
use lumap_core::web_page::PageAddress;
use lumap_sources::live_input::screens::{ScreenRect, ScreenTarget};
use lumap_sources::live_input::web_page::{
    Act, ActOn, Coming, HandAnswer, OpenAsk, OpenedWindow, ERR_GONE,
};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Seconds a page may be on its way before lumap gives it up: longer than looking its address
/// up, waiting for the page before it and the browser's slowest start take together.
const OPEN_SECONDS: f64 = 120.0;
/// Seconds between two tries to close a window that is still there, and after [`CLOSE_SOON`]
/// tries (a page that asks whether to leave waits for a person).
const CLOSE_AGAIN: f64 = 1.0;
const CLOSE_LATER: f64 = 10.0;
const CLOSE_SOON: u32 = 5;
/// Seconds the list of windows may take to show the new one.
const LIST_SECONDS: f64 = 10.0;
/// Seconds a page gets before lumap presses full screen, and between two tries.
const FILL_AFTER: f64 = 3.0;
const FILL_AGAIN: f64 = 5.0;
/// Times lumap presses it.
const FILL_TRIES: u32 = 3;
/// Times it looks whether it can: somebody may be busy at the mouse for a while.
const FILL_LOOKS: u32 = 20;
/// How long lumap's own closing waits for its pages to close.
const CLOSE_WAIT: Duration = Duration::from_secs(3);

/// Said while another page is on its way.
pub const ERR_ONE_AT_A_TIME: &str = "Another page is still opening. Try again in a moment.";
/// Said when every display is a projector.
pub const ERR_NO_DISPLAY: &str = "Every display here has a projector on it, so there is nowhere \
     to open the page. Connect a screen without a projector.";
/// Said when nothing came of it.
pub const ERR_TOO_SLOW: &str = "The page took too long to open, so lumap gave it up. Try again.";
/// Said to the lab.
pub const ERR_A_PERSON_OPENS: &str =
    "Only a person at the computer can open a web page, not a script.";
/// Said when a film would not fill the picture.
pub const NOTE_NOT_FULL: &str = "The film does not fill the picture. The page may be asking \
     something first: look at its picture, answer it, then press Full screen.";
/// Said of a site with copy-protected films.
pub const NOTE_PROTECTED: &str = "Films on this site are usually copy-protected. Windows then \
     gives lumap a black picture, and there is no way round that.";

/// A page that could not be opened: the computer offers its address as a QR code.
#[derive(Debug, Clone, PartialEq)]
pub struct FailedPage {
    /// Why.
    pub why: String,
    pub(super) page: PageAddress,
    pub(super) surfaces: Vec<String>,
}

pub(super) struct Opening {
    /// Which phone asked, or `None` for the person at the computer.
    asker: Option<Who>,
    page: PageAddress,
    surfaces: Vec<String>,
    /// The yes was for working it too.
    work: bool,
    since: f64,
    coming: Option<Coming>,
    /// The window, and since when the list of windows is asked for it.
    found: Option<(OpenedWindow, f64)>,
}

/// A window lumap opened and wants gone. It is asked again until it is.
struct Closing {
    window: OpenedWindow,
    next: f64,
    tries: u32,
    ticket: Option<u64>,
}

#[derive(Clone, Copy)]
struct Fill {
    next: f64,
    looks: u32,
    /// Presses that reached the page. One that was refused changed nothing, so it is no try.
    tries: u32,
    ticket: Option<u64>,
}

struct Page {
    window: OpenedWindow,
    /// Which phone asked for it, or `None` for the person at the computer.
    asker: Option<Who>,
    session: u64,
    youtube: bool,
    fill: Option<Fill>,
    note: Option<String>,
}

#[derive(Default)]
pub(super) struct Pages {
    opening: Option<Opening>,
    open: BTreeMap<String, Page>,
    /// The surfaces each page's screen was put on last, and in which show. Only in memory.
    was_on: BTreeMap<String, (u64, Vec<String>)>,
    closing: Vec<Closing>,
    failed: Option<FailedPage>,
}

impl Pages {
    pub(super) fn is_page(&self, screen: &str, hwnd: u64) -> bool {
        self.open.get(screen).is_some_and(|p| p.window.hwnd == hwnd)
    }

    pub(super) fn is_youtube(&self, screen: &str) -> bool {
        self.open.get(screen).is_some_and(|p| p.youtube)
    }

    pub(super) fn note(&self, screen: &str) -> Option<String> {
        self.open.get(screen)?.note.clone()
    }

    pub(super) fn opening(&self) -> Option<&str> {
        Some(self.opening.as_ref()?.page.site())
    }

    /// What came of a press or a close of lumap's own: a full-screen key that reached its
    /// page, or a window that is gone.
    pub(super) fn answered(&mut self, done: &HandAnswer) {
        let ticket = Some(done.ticket);
        if done.result.is_ok() {
            for f in self.open.values_mut().filter_map(|p| p.fill.as_mut()) {
                if f.ticket == ticket {
                    f.tries += 1;
                }
            }
        } else if done.result.as_ref().is_err_and(|why| why == ERR_GONE) {
            self.closing.retain(|c| c.ticket != ticket);
        }
    }

    /// The clock starts again from nought.
    pub(super) fn forget_times(&mut self) {
        self.failed = None;
        for c in &mut self.closing {
            c.next = 0.0;
        }
    }

    pub(super) fn leave_alone(&mut self, screen: &str) {
        if let Some(p) = self.open.get_mut(screen) {
            p.fill = None;
        }
    }
}

fn close_of(w: OpenedWindow) -> ActOn {
    ActOn {
        hwnd: w.hwnd,
        pid: w.pid,
        frame: (0, 0),
        act: Act::Close,
    }
}

impl WindowRemote {
    /// Closes a window lumap opened. Never any other: only [`Page`] and [`Opening`] hold one.
    fn close_window(&mut self, window: OpenedWindow) {
        if self.pages.closing.iter().all(|c| c.window != window) {
            self.pages.closing.push(Closing {
                window,
                next: f64::NEG_INFINITY,
                tries: 0,
                ticket: None,
            });
        }
    }

    /// Asks each window that should be gone to close, again and again until it is.
    fn tick_closing(&mut self) {
        let now = self.clock;
        for c in self.pages.closing.iter_mut().filter(|c| now >= c.next) {
            c.ticket = self.hand.ask(close_of(c.window)).ok();
            c.tries += 1;
            let wait = if c.tries < CLOSE_SOON {
                CLOSE_AGAIN
            } else {
                CLOSE_LATER
            };
            c.next = now + wait;
        }
    }

    /// Lets the page that is on its way go, at once whatever it hangs on: the next one can be
    /// opened, and its own window is closed whenever it comes.
    pub(super) fn give_up_opening(&mut self) -> Option<Opening> {
        let o = self.pages.opening.take()?;
        let came = o.coming.as_ref().and_then(Coming::stop);
        for window in came.into_iter().chain(o.found.map(|(w, _)| w)) {
            self.close_window(window);
        }
        Some(o)
    }

    pub(super) fn stop_a_phones_opening(&mut self) {
        let a_phones = self
            .pages
            .opening
            .as_ref()
            .is_some_and(|o| o.asker.is_some());
        if a_phones {
            self.give_up_opening();
        }
    }
}

impl Drop for WindowRemote {
    fn drop(&mut self) {
        let mut mine: Vec<OpenedWindow> = self.pages.open.values().map(|p| p.window).collect();
        mine.extend(self.pages.closing.iter().map(|c| c.window));
        if let Some(o) = self.pages.opening.take() {
            mine.extend(o.found.map(|(w, _)| w));
            if let Some(coming) = o.coming {
                if let Some(Ok(window)) = coming.wait(CLOSE_WAIT) {
                    mine.push(window);
                }
                mine.extend(coming.stop());
            }
        }
        if !self.hand.supported() {
            return;
        }
        self.hand.call_off();
        let until = Instant::now() + CLOSE_WAIT;
        while !mine.is_empty() {
            let asked: Vec<(u64, OpenedWindow)> = mine
                .iter()
                .filter_map(|w| Some((self.hand.ask(close_of(*w)).ok()?, *w)))
                .collect();
            let left = until.saturating_duration_since(Instant::now());
            let answers = self.hand.finish(asked.iter().map(|a| a.0).collect(), left);
            let gone = |ticket: u64| {
                answers
                    .iter()
                    .any(|a| a.ticket == ticket && a.result.as_ref().is_err_and(|w| w == ERR_GONE))
            };
            for (ticket, window) in asked {
                if gone(ticket) {
                    mine.retain(|w| *w != window);
                }
            }
            if mine.is_empty() || Instant::now() >= until {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Where a page's window goes on `m`: 16 by 9, in the middle, most of the display and never
/// more than a wall needs.
fn place_on(m: &MonitorInfo) -> (i32, i32, u32, u32) {
    let width = (m.width * 4 / 5).min(m.height * 4 / 5 * 16 / 9).min(1920);
    let height = width * 9 / 16;
    let mid = |start: i32, all: u32, part: u32| start + (all.saturating_sub(part) / 2) as i32;
    (
        mid(m.x, m.width, width),
        mid(m.y, m.height, height),
        width,
        height,
    )
}

/// `window` lies over the whole of `display`.
fn fills(window: ScreenRect, display: ScreenRect) -> bool {
    window.x <= display.x
        && window.y <= display.y
        && window.x + window.width as i32 >= display.x + display.width as i32
        && window.y + window.height as i32 >= display.y + display.height as i32
}

impl Editor {
    /// Whether a page can be opened at all now, and if not why.
    pub fn page_refusal(&self) -> Result<(), String> {
        self.no_show_on()?;
        self.window_remote.opener.ready()?;
        self.page_display().map(|_| ())?;
        if self.window_remote.pages.opening.is_some() {
            return Err(ERR_ONE_AT_A_TIME.into());
        }
        Ok(())
    }

    pub(super) fn may_open_on(&self, surfaces: &[String]) -> Result<(), String> {
        if surfaces.is_empty() {
            return Err("Choose a surface first.".into());
        }
        if surfaces.iter().any(|s| self.project.surface(s).is_none()) {
            return Err("That surface is not in this show.".into());
        }
        self.page_refusal()
    }

    /// The display a page opens on: one with no projector, and not the one lumap itself is on
    /// when there is another.
    fn page_display(&self) -> Result<&MonitorInfo, String> {
        let free = || {
            self.screens
                .monitors
                .iter()
                .filter(|m| !self.has_a_projector(&m.name))
        };
        let own = self.screens.editor_monitor.as_deref();
        free()
            .find(|m| Some(m.name.as_str()) != own)
            .or_else(|| free().next())
            .ok_or_else(|| ERR_NO_DISPLAY.into())
    }

    /// **Put web page on**, at the computer itself: nobody has to be asked, because a person
    /// is there. The lab's hands are nobody's.
    pub fn open_page_here(&mut self, address: &str, surfaces: &[String]) -> Result<(), String> {
        if self.window_remote.lab_hands {
            return Err(ERR_A_PERSON_OPENS.into());
        }
        let page = PageAddress::read(address)?;
        self.may_open_on(surfaces)?;
        self.start_page(None, page, surfaces.to_vec(), false)
    }

    pub(super) fn start_page(
        &mut self,
        asker: Option<Who>,
        page: PageAddress,
        surfaces: Vec<String>,
        work: bool,
    ) -> Result<(), String> {
        let place = place_on(self.page_display()?);
        let profile = crate::folders::local_data_dir()
            .ok_or("lumap found no folder to keep its browser's sign-ins in.")?
            .join("lumap")
            .join("browser");
        let coming = self.window_remote.opener.open(OpenAsk {
            page: page.clone(),
            place,
            profile,
        });
        self.status = format!("Opening {}...", page.site());
        self.window_remote.pages.failed = None;
        self.window_remote.pages.opening = Some(Opening {
            asker,
            page,
            surfaces,
            work,
            since: self.window_remote.clock,
            coming: Some(coming),
            found: None,
        });
        self.remote_dirty = true;
        Ok(())
    }

    /// The site of the page that is on its way.
    #[must_use]
    pub fn page_opening(&self) -> Option<&str> {
        self.window_remote.pages.opening()
    }

    /// Stops the page that is on its way, whatever it waits for. Another can be opened at once.
    pub fn cancel_page_opening(&mut self) {
        let Some(o) = self.window_remote.give_up_opening() else {
            return;
        };
        if let Some(who) = &o.asker {
            self.window_remote.say(who, Err(ERR_STOPPED.into()));
        }
        self.status = "Stopped opening the page.".into();
        self.remote_dirty = true;
    }

    /// The last page that could not be opened.
    #[must_use]
    pub const fn failed_page(&self) -> Option<&FailedPage> {
        self.window_remote.pages.failed.as_ref()
    }

    /// Forgets it.
    pub fn dismiss_failed_page(&mut self) {
        self.window_remote.pages.failed = None;
    }

    /// Shows the address of the page that could not be opened as a QR code on its surface.
    pub fn failed_page_as_qr(&mut self) -> Result<(), String> {
        let Some(failed) = self.window_remote.pages.failed.clone() else {
            return Ok(());
        };
        let surface = failed.surfaces.first().cloned().unwrap_or_default();
        let now_s = self.sources.time();
        self.cast_onto_surface(crate::state::cast::CastRequest {
            cast_id: None,
            kind: lumap_core::cast_rules::CastKind::Url,
            surface_id: surface,
            payload: failed.page.href().to_string(),
            title: None,
            // The person at the computer asked for it on this surface now: no queue, no question.
            policy_override: Some(lumap_core::cast_rules::ConflictPolicy::AutoReplaceExisting),
            now_s,
        })?;
        self.window_remote.pages.failed = None;
        self.status = "The link is on the wall as a QR code.".into();
        Ok(())
    }

    pub(super) fn phone_closes_page(
        &mut self,
        who: &Who,
        screen: &str,
    ) -> Result<Option<String>, String> {
        self.no_show_on()?;
        let page = self.window_remote.pages.open.get(screen);
        let page = page.ok_or(super::ERR_NOT_SHARED)?;
        let shown: Shown = (page.window.hwnd, page.window.pid);
        let its_own = page.asker.as_ref() == Some(who);
        if !(its_own || self.phone_may_open(who) || self.phone_may_work(who, screen, shown)) {
            return Err(super::ERR_NO_YES.into());
        }
        if !self.take_off_screen(screen) {
            return Err(super::ERR_NOT_SHARED.into());
        }
        Ok(Some("The page is off the wall.".into()))
    }

    pub(super) fn tick_pages(&mut self) {
        self.step_opening();
        self.fill_pictures();
        let gone: Vec<String> = self
            .window_remote
            .pages
            .open
            .iter()
            .filter(|(id, p)| !self.still_shown(id, p))
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            if let Some(page) = self.window_remote.pages.open.remove(&id) {
                self.window_remote.close_window(page.window);
                self.remote_dirty = true;
            }
        }
        self.window_remote.tick_closing();
    }

    /// The page is still what its source shows, in the show it was opened for.
    fn still_shown(&self, screen: &str, page: &Page) -> bool {
        page.session == self.session_id
            && self.project.surfaces.iter().any(|s| s.source == screen)
            && match self.sources.screens().info(screen).target {
                Some(ScreenTarget::Window { hwnd, .. }) => hwnd == page.window.hwnd,
                Some(ScreenTarget::Display { .. }) => false,
                None => true,
            }
    }

    /// The screen a page had on one of `surfaces` before, now that nothing in the show uses it,
    /// and the name a person gave it. It is known by where it was, never by its address: lumap
    /// keeps none.
    fn earlier_page(&self, surfaces: &[String]) -> Option<(String, Option<String>)> {
        self.project.sources.iter().find_map(|source| {
            let SourceKind::Screen(share) = &source.kind else {
                return None;
            };
            let (session, on) = self.window_remote.pages.was_on.get(&source.id)?;
            let mine = *session == self.session_id
                && on.iter().any(|s| surfaces.contains(s))
                && self
                    .shared_here(&source.id, &share.app)
                    .is_some_and(|h| h.page)
                && !self.show_names(&source.id);
            // A site's name is the one lumap gives, and says nothing of the next page.
            let site = PageAddress::read(&format!("https://{}", share.called));
            let by_hand = !share.called.is_empty() && !site.is_ok_and(|p| p.site() == share.called);
            mine.then(|| (source.id.clone(), by_hand.then(|| share.called.clone())))
        })
    }

    /// Anything in the show uses the source `id`: a surface, a picture made of others, an
    /// ambient piece, a cue, a rule, a controller. It is whatever deleting the source would
    /// change besides the list of content.
    fn show_names(&self, id: &str) -> bool {
        if self.project.source_in_use(id) {
            return true;
        }
        let mut without = self.project.clone();
        without.sources.retain(|s| s.id != id);
        let mut forgotten = self.project.clone();
        forgotten.forget_id(IdKind::Source, id);
        forgotten != without
    }

    fn step_opening(&mut self) {
        let now = self.window_remote.clock;
        let Some(mut o) = self.window_remote.pages.opening.take() else {
            return;
        };
        if let Some(coming) = &o.coming {
            match coming.take() {
                None if now - o.since < OPEN_SECONDS => {
                    self.window_remote.pages.opening = Some(o);
                    return;
                }
                None => {
                    if let Some(late) = coming.stop() {
                        self.window_remote.close_window(late);
                    }
                    return self.page_failed(o, ERR_TOO_SLOW.into());
                }
                Some(Ok(window)) => o.found = Some((window, now)),
                Some(Err(why)) => return self.page_failed(o, why),
            }
            o.coming = None;
        }
        let Some((window, since)) = o.found else {
            return;
        };
        // The show may have changed while the browser started.
        if let Err(why) = self.may_open_on(&o.surfaces) {
            self.window_remote.close_window(window);
            return self.page_failed(o, why);
        }
        let screens = std::sync::Arc::clone(self.sources.screens());
        screens.set_picker_open(true);
        if screens.catalog().window(window.hwnd).is_none() {
            if now - since < LIST_SECONDS {
                self.window_remote.pages.opening = Some(o);
                return;
            }
            screens.set_picker_open(self.lists_windows());
            self.window_remote.close_window(window);
            return self.page_failed(o, "The page's window closed again by itself.".into());
        }
        let (monitors, own) = (
            self.screens.monitors.clone(),
            self.screens.editor_monitor.clone(),
        );
        let (over, name) = self.earlier_page(&o.surfaces).unzip();
        let name = name.flatten();
        let put = self.put_screen_over(
            ScreenTarget::Window {
                hwnd: window.hwnd,
                pid: window.pid,
            },
            name.as_deref().unwrap_or_else(|| o.page.site()),
            &o.surfaces,
            &monitors,
            own.as_deref(),
            over.as_deref(),
        );
        screens.set_picker_open(self.lists_windows());
        match put {
            Ok(screen) => self.page_is_on(&o, &screen, window),
            Err(why) => {
                self.window_remote.close_window(window);
                self.page_failed(o, why);
            }
        }
    }

    fn page_is_on(&mut self, o: &Opening, screen: &str, window: OpenedWindow) {
        let now = self.window_remote.clock;
        let page = Page {
            window,
            asker: o.asker.clone(),
            session: self.session_id,
            youtube: o.page.is_youtube(),
            fill: o.page.is_youtube().then_some(Fill {
                next: now + FILL_AFTER,
                looks: 0,
                tries: 0,
                ticket: None,
            }),
            note: o.page.usually_protected().then(|| NOTE_PROTECTED.into()),
        };
        let w = &mut self.window_remote;
        if let (true, Some(who)) = (o.work, &o.asker) {
            let grant = w.grants.entry(who.clone()).or_default();
            grant
                .windows
                .insert(screen.to_string(), (window.hwnd, window.pid));
        }
        w.pages
            .was_on
            .insert(screen.to_string(), (self.session_id, o.surfaces.clone()));
        // Its earlier page may have left the wall only this moment, and is still to be closed.
        if let Some(old) = w.pages.open.insert(screen.to_string(), page) {
            w.close_window(old.window);
        }
        let app = match self.project.source(screen).map(|s| &s.kind) {
            Some(SourceKind::Screen(share)) => share.app.clone(),
            _ => String::new(),
        };
        self.remember_shared(screen, &app, true);
        let text = format!("{} is on the wall.", o.page.site());
        self.status.clone_from(&text);
        if o.page.usually_protected() {
            self.status = format!("{text} {NOTE_PROTECTED}");
        }
        if let Some(who) = &o.asker {
            self.window_remote.say(who, Ok(text));
        }
        self.remote_dirty = true;
    }

    fn page_failed(&mut self, o: Opening, why: String) {
        self.remote_dirty = true;
        if let Some(who) = &o.asker {
            // The phone still has the link, and is told there how to show it as a code.
            return self.window_remote.say(who, Err(why));
        }
        // The question that offers the QR code says why, and stays until it is answered. The
        // same words as a problem would lie over its buttons, and take the clicks on them.
        self.status.clear();
        self.window_remote.pages.failed = Some(FailedPage {
            why,
            page: o.page,
            surfaces: o.surfaces,
        });
    }

    /// Presses `YouTube`'s own full-screen key until the film fills its display, and says so
    /// when it will not (a page that asks about cookies, an advert).
    fn fill_pictures(&mut self) {
        let now = self.window_remote.clock;
        let due: Vec<String> = self
            .window_remote
            .pages
            .open
            .iter()
            .filter(|(_, p)| p.fill.as_ref().is_some_and(|f| now >= f.next))
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            let Some((window, fill)) = self
                .window_remote
                .pages
                .open
                .get(&id)
                .and_then(|p| Some((p.window, p.fill?)))
            else {
                continue;
            };
            let catalog = self.sources.screens().catalog();
            let seen = catalog.window(window.hwnd);
            let full = seen.is_some_and(|w| {
                catalog
                    .displays
                    .iter()
                    .any(|d| d.id == w.display && fills(w.rect, d.rect))
            });
            // Its title is the film's own only on the film's own page.
            let film = seen.is_some_and(|w| w.title.contains(" - YouTube"));
            let can = self.workable(&id);
            let mut note = None;
            let mut next = None;
            if full {
                // Done.
            } else if fill.tries >= FILL_TRIES || fill.looks >= FILL_LOOKS {
                note = Some(NOTE_NOT_FULL.to_string());
            } else {
                let mut ticket = None;
                if let (true, Ok((hwnd, pid, frame))) = (film, can) {
                    let press = self.window_remote.hand.ask(ActOn {
                        hwnd,
                        pid,
                        frame,
                        act: Act::Keys(vec![vec![u16::from(b'F')]]),
                    });
                    ticket = press.ok();
                }
                next = Some(Fill {
                    next: now + FILL_AGAIN,
                    looks: fill.looks + 1,
                    ticket,
                    ..fill
                });
            }
            if let Some(text) = &note {
                self.status.clone_from(text);
            }
            if let Some(p) = self.window_remote.pages.open.get_mut(&id) {
                p.fill = next;
                if note.is_some() {
                    p.note = note;
                    self.remote_dirty = true;
                }
            }
        }
    }
}
