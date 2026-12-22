//! A show's shared windows, offered again once when it opens.
//!
//! Opening a show never starts a capture, so every window that was on the wall waits. This keeps
//! which ones still wait since the show opened, finds the window each would use, and starts them
//! on one press of a person here.
//!
//! - **Known here.** A window is found by its program only when a person shared that program from
//!   this show on this computer (`this-computer.toml`, never the show's file). A show somebody
//!   sent says what it wants to show, not what may be shown: there the person picks each window.
//! - **One window or none.** When the program has several windows, or two sources want the same
//!   program, nothing is guessed: the person is asked which.
//! - **Quiet.** The computer's windows are listed only while a known one waits, for two minutes.
//!   Nothing is listed, offered or started in show mode.
//! - **Titles** are shown and forgotten: never in a message, a log or a file.

use super::Editor;
use lumap_core::project::{ScreenShare, ScreenShows, SourceKind};
use lumap_sources::live_input::screens::{ScreenCatalog, ScreenTarget, WindowEntry};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long the computer's windows are listed for the offer before it rests.
pub const LOOK_FOR: Duration = Duration::from_mins(2);
/// How long a list from before counts as old when nothing in it changes.
const OLD_LIST: Duration = Duration::from_secs(5);
/// How long an empty list counts as not there yet: the first one takes a few seconds.
const EMPTY_LIST: Duration = Duration::from_secs(15);

const ERR_SHOW_MODE: &str = "Leave show mode before sharing a window.";
const ERR_A_PERSON_SHARES: &str = "Only a person at this computer can share a window again.";

/// How a window that was on the wall can come back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// The windows are being listed.
    Looking,
    /// The one window it would use.
    Ready(WindowEntry),
    /// The one window it would use, minimised: it has no picture until it is open.
    Minimised(WindowEntry),
    /// Its program has several windows, or another one waits for the same program.
    Which,
    /// Its program has no window open.
    Closed,
    /// It was a web page lumap opened. Its address is not kept.
    Page,
    /// It was not shared from this show on this computer: the person chooses the window.
    NotKnown,
    /// It was a whole display: the person chooses it.
    Display,
    /// The windows cannot be listed here: the person chooses in the picker, which says why.
    NotListed,
    /// The looking has ended.
    Resting,
}

/// A window that was on the wall and still waits since the show opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingWindow {
    /// Its source.
    pub id: String,
    /// What the person called it, on one line.
    pub called: String,
    /// Its program in plain words.
    pub program: String,
    /// How it can come back.
    pub way: Way,
}

#[derive(Debug, Default)]
enum Listing {
    #[default]
    Off,
    On {
        since: Instant,
        /// The list as it was then, which may be from long ago.
        first: ScreenCatalog,
        fresh: bool,
    },
    Rested,
}

/// The windows offered again since the show opened.
#[derive(Debug, Default)]
pub struct WindowsBack {
    /// The show was looked at when it opened.
    looked: bool,
    /// The sources that wait since then. One that started, went off the wall or was left off
    /// never comes back in, so Undo offers nothing.
    waiting: Vec<String>,
    /// How many there were.
    had: usize,
    rows: Vec<WaitingWindow>,
    /// The rows of the frame before, which the last picture of the editor may still show.
    before: Vec<WaitingWindow>,
    list: Listing,
}

impl WindowsBack {
    /// The windows on offer, none in show mode.
    #[must_use]
    pub fn rows(&self) -> &[WaitingWindow] {
        &self.rows
    }

    /// How many windows the show had on the wall when it opened.
    #[must_use]
    pub const fn had(&self) -> usize {
        self.had
    }

    /// True while the computer's windows are listed for the offer.
    #[must_use]
    pub const fn is_listing(&self) -> bool {
        matches!(self.list, Listing::On { .. })
    }

    /// The titles on the screen now and a frame ago, which go nowhere else.
    pub fn titles(&self) -> impl Iterator<Item = &str> {
        let rows = self.rows.iter().chain(&self.before);
        rows.filter_map(|row| match &row.way {
            Way::Ready(w) | Way::Minimised(w) => Some(w.title.as_str()),
            _ => None,
        })
    }
}

fn target_of(w: &WindowEntry) -> ScreenTarget {
    ScreenTarget::Window {
        hwnd: w.hwnd,
        pid: w.pid,
    }
}

impl Editor {
    fn screen_share(&self, id: &str) -> Option<&ScreenShare> {
        match &self.project.source(id)?.kind {
            SourceKind::Screen(share) => Some(share),
            _ => None,
        }
    }

    fn surfaces_showing(&self, id: &str) -> Vec<String> {
        let on = self.project.surfaces.iter().filter(|s| s.source == id);
        on.map(|s| s.id.clone()).collect()
    }

    /// On the wall and never started since the show opened.
    fn still_waits(&self, id: &str) -> bool {
        self.screen_share(id).is_some()
            && self.project.surfaces.iter().any(|s| s.source == id)
            && self.sources.screens().info(id).target.is_none()
    }

    /// The program lumap may look for by itself to bring `id` back.
    fn program_to_find(&self, id: &str) -> Option<&str> {
        let share = self.screen_share(id)?;
        let here = self.shared_here(id, &share.app)?;
        (share.shows == ScreenShows::Window && !here.page).then_some(share.app.as_str())
    }

    /// True while the list of this computer's windows is needed.
    pub(super) const fn lists_windows(&self) -> bool {
        self.screens.picker.open || self.screens.back.is_listing()
    }

    /// Keeps the offer up to date, each frame. It starts nothing.
    pub(super) fn tick_windows_back(&mut self, now: Instant) {
        if !self.screens.back.looked {
            self.screens.back.looked = true;
            if self.sources.screens().supported() {
                let mut waiting: Vec<String> = Vec::new();
                for surface in &self.project.surfaces {
                    if !waiting.contains(&surface.source) && self.still_waits(&surface.source) {
                        waiting.push(surface.source.clone());
                    }
                }
                self.screens.back.had = waiting.len();
                self.screens.back.waiting = waiting;
            }
        }
        let mut waiting = std::mem::take(&mut self.screens.back.waiting);
        waiting.retain(|id| self.still_waits(id));
        self.screens.back.waiting = waiting;
        let back = &self.screens.back;
        let look = !self.show_mode
            && back
                .waiting
                .iter()
                .any(|id| self.program_to_find(id).is_some());
        self.keep_listing(look, now);
        let rows = self.windows_waiting();
        let back = &mut self.screens.back;
        back.before = std::mem::replace(&mut back.rows, rows);
    }

    fn keep_listing(&mut self, look: bool, now: Instant) {
        let screens = Arc::clone(self.sources.screens());
        let was = self.screens.back.is_listing();
        let list = &mut self.screens.back.list;
        if look {
            match list {
                Listing::Off => {
                    *list = Listing::On {
                        since: now,
                        first: screens.catalog(),
                        fresh: false,
                    };
                }
                Listing::On {
                    since,
                    first,
                    fresh,
                } => {
                    let up = now.saturating_duration_since(*since);
                    if up >= LOOK_FOR {
                        *list = Listing::Rested;
                    } else if !*fresh {
                        let catalog = screens.catalog();
                        let nothing_yet = catalog.windows.is_empty() && catalog.error.is_none();
                        let wait = if nothing_yet { EMPTY_LIST } else { OLD_LIST };
                        *fresh = up >= wait || (!nothing_yet && catalog != *first);
                    }
                }
                Listing::Rested => {}
            }
        } else {
            *list = Listing::Off;
        }
        if self.screens.back.is_listing() != was {
            screens.set_picker_open(self.lists_windows());
        }
    }

    fn windows_waiting(&self) -> Vec<WaitingWindow> {
        if self.show_mode || self.screens.back.waiting.is_empty() {
            return Vec::new();
        }
        let catalog = self.sources.screens().catalog();
        let row = |id: &String| {
            let share = self.screen_share(id)?;
            Some(WaitingWindow {
                id: id.clone(),
                called: share
                    .called
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                program: ScreenShare::default_called_from_app(&share.app),
                way: self.way_back(id, share, &catalog),
            })
        };
        self.screens.back.waiting.iter().filter_map(row).collect()
    }

    fn way_back(&self, id: &str, share: &ScreenShare, catalog: &ScreenCatalog) -> Way {
        if share.shows == ScreenShows::Display {
            return Way::Display;
        }
        match self.shared_here(id, &share.app) {
            None => return Way::NotKnown,
            Some(here) if here.page => return Way::Page,
            Some(_) => {}
        }
        match self.screens.back.list {
            Listing::Off | Listing::Rested => return Way::Resting,
            Listing::On { fresh: false, .. } => return Way::Looking,
            Listing::On { .. } if catalog.error.is_some() => return Way::NotListed,
            Listing::On { .. } => {}
        }
        let same = |app: &str| app.eq_ignore_ascii_case(&share.app);
        // A window that is on the wall already is not the one that is missing.
        let screens = self.sources.screens();
        let taken: Vec<ScreenTarget> = self
            .project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Screen(_)))
            .filter_map(|s| screens.info(&s.id).target)
            .collect();
        let mut free = catalog
            .windows
            .iter()
            .filter(|w| same(&w.app) && !taken.contains(&target_of(w)));
        let Some(first) = free.next() else {
            return Way::Closed;
        };
        let rivals = self
            .screens
            .back
            .waiting
            .iter()
            .any(|other| other != id && self.program_to_find(other).is_some_and(same));
        if rivals || free.next().is_some() {
            Way::Which
        } else if first.minimised || first.rect.width == 0 || first.rect.height == 0 {
            Way::Minimised(first.clone())
        } else {
            Way::Ready(first.clone())
        }
    }

    /// **Show them again**: starts every window that was named on the screen, and only that
    /// one. Returns how many started.
    ///
    /// # Errors
    /// In show mode, for the lab's hands, and when a window could not be shown.
    pub fn show_windows_again(&mut self) -> Result<usize, String> {
        if self.show_mode {
            return Err(ERR_SHOW_MODE.into());
        }
        if self.window_remote.lab_hands {
            return Err(ERR_A_PERSON_SHARES.into());
        }
        let named = std::mem::take(&mut self.screens.back.rows);
        // What was named may have closed, or got a second window, since.
        let now = self.windows_waiting();
        let monitors = self.screens.monitors.clone();
        let own = self.screens.editor_monitor.clone();
        let mut started: Vec<String> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for row in named {
            let Way::Ready(window) = &row.way else {
                continue;
            };
            let target = target_of(window);
            let same = now.iter().any(|n| {
                n.id == row.id && matches!(&n.way, Way::Ready(w) if target_of(w) == target)
            });
            let done = if same {
                self.retarget_screen_source(&row.id, target, None, &monitors, own.as_deref())
            } else {
                Err("Its window changed just now. Look again.".into())
            };
            match done {
                Ok(()) => started.push(row.called),
                Err(why) => failed.push(format!("{} is not shown. {why}", row.called)),
            }
        }
        self.screens.back.rows = self.windows_waiting();
        if !failed.is_empty() {
            return Err(failed.join(" "));
        }
        match started.as_slice() {
            [] => {}
            [one] => self.status = format!("{one} is live."),
            many => self.status = format!("{} windows are live.", many.len()),
        }
        Ok(started.len())
    }

    /// Opens the picker for the waiting window `id`, on its program's windows when it is
    /// known and has some. The name the person gave it stays.
    pub fn choose_waiting_window(&mut self, id: &str) {
        let Some(row) = self.screens.back.rows.iter().find(|r| r.id == id).cloned() else {
            return;
        };
        let only = self.screen_share(id).map(|share| share.app.clone());
        let only = only.filter(|_| row.way == Way::Which);
        let surfaces = self.surfaces_showing(id);
        self.open_screen_picker(surfaces, only, Some(row.id));
        if !row.called.is_empty() {
            self.screens.picker.custom_name = row.called;
            self.screens.picker.name_edited = true;
        }
    }

    /// Opens the picker for the link of the waiting web page `id`, on the surfaces it was on.
    pub fn paste_waiting_page(&mut self, id: &str) {
        let surfaces = self.surfaces_showing(id);
        for (at, surface) in surfaces.iter().enumerate() {
            self.select_surface(surface, at > 0);
        }
        self.open_screen_picker(surfaces, None, None);
    }

    /// Opens the minimised window that `id` would use. It is not shared by that.
    ///
    /// # Errors
    /// When Windows does not open it.
    pub fn open_waiting_window(&self, id: &str) -> Result<(), String> {
        let rows = &self.screens.back.rows;
        match rows.iter().find(|r| r.id == id).map(|r| &r.way) {
            Some(Way::Minimised(w)) => self.sources.screens().restore_window(w.hwnd),
            _ => Ok(()),
        }
    }

    /// Looks for the waiting windows for another while.
    pub fn look_for_windows_again(&mut self) {
        if matches!(self.screens.back.list, Listing::Rested) {
            self.screens.back.list = Listing::Off;
        }
    }

    /// The person wants them left off: not said again until the show is opened again. Each can
    /// still be shown from its own surface.
    pub fn leave_windows_off(&mut self) {
        let back = &mut self.screens.back;
        back.waiting.clear();
        back.before = std::mem::take(&mut back.rows);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "screens_back_tests.rs"]
mod tests;
