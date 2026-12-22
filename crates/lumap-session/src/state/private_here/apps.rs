//! What each app's notifications may put on the wall of this computer, and whether friends are
//! here. Both belong to the computer: a show somebody else made can neither widen what is shown
//! nor read who writes here. An app's name is all that is kept of it, never a word it sent.

use super::{plain_name, Here};
use crate::state::Editor;
use crate::this_computer::{NoticeApp, ThisComputer};
use lumap_core::notice_manners::{app_key, Shows};
use std::time::Duration;

/// The most apps kept: more than anybody has, and a script that makes up a name each time
/// cannot fill the file.
const MOST_APPS: usize = 200;

/// The hour *Friends are here* ends by itself, and the fewest hours it lasts.
const FRIENDS_END: f64 = 6.0;
const FRIENDS_LEAST: f64 = 3.0;
/// How many hours it lasts when the local time is not known.
const FRIENDS_NO_CLOCK: f64 = 12.0;

/// How old the choices may be when a notification comes: another window may have changed them.
/// Not nothing, so a program that posts in a loop does not read the file in one.
const FRESH: Duration = Duration::from_millis(200);

/// An app on the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppManners {
    /// What a choice for it is kept under.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What a person picked; `None` until somebody does, which shows its name only.
    pub shows: Option<Shows>,
}

/// Puts `name` on the list, once. A full list lets go of an app nobody picked for; one that is
/// all picks takes no more.
fn join(book: &mut ThisComputer, key: &str, name: &str) {
    if book.notice_apps.contains_key(key) {
        return;
    }
    if book.notice_apps.len() >= MOST_APPS {
        let open = book.notice_apps.iter().find(|(_, a)| a.shows.is_none());
        let Some(gone) = open.map(|(key, _)| key.clone()) else {
            return;
        };
        book.notice_apps.remove(&gone);
    }
    let app = NoticeApp {
        name: name.to_string(),
        shows: None,
    };
    book.notice_apps.insert(key.to_string(), app);
}

impl Here {
    /// True while this computer's own choices could not be read: nobody knows what an app may
    /// show.
    pub(in crate::state) fn choices_unread(&self) -> bool {
        self.unread
    }
}

impl Editor {
    /// Reads the choices again when they are old, or, with `now`, unless they were read this
    /// instant. True when another window asked for less on the wall since: friends came, or an
    /// app may show less.
    pub(in crate::state) fn here_says_less(&mut self, now: bool) -> bool {
        let stale = |at: std::time::Instant| at.elapsed() >= FRESH;
        // What waits to be written, or was never read, keeps its slower pace.
        let sooner = now && !self.here.unread && self.here.moving.is_none();
        let old = self.here.is_old() || (sooner && self.here.read_at.is_none_or(stale));
        if self.here.dir.is_none() || !old {
            return false;
        }
        let (friends, before) = (self.friends_here(), self.notice_apps());
        self.here.read_at = None;
        // A frame never waits for the file.
        self.here.hurry = true;
        self.here.read_again();
        self.here.hurry = self.show_mode;
        let less = |a: &AppManners| {
            let was = before.iter().find(|b| b.key == a.key);
            was.is_some_and(|b| {
                let was = b.shows.unwrap_or_default();
                a.shows.unwrap_or_default().is_less(was)
            })
        };
        (self.friends_here() && !friends) || self.notice_apps().iter().any(less)
    }

    /// Friends stay when another show opens, also when that they are here could not be written:
    /// the show that knew it goes with `old`.
    pub(in crate::state) fn carry_friends(&mut self, old: &Self) {
        if old.here.unkept.is_empty() || !old.friends_here() || self.friends_here() {
            return;
        }
        let until = old.here.book.friends_until;
        self.here.hurry = true;
        self.here.answer(move |c| c.friends_until = until);
        self.here.hurry = self.show_mode;
    }

    /// The apps that sent notifications here, by name.
    #[must_use]
    pub fn notice_apps(&self) -> Vec<AppManners> {
        let apps = self.here.book.notice_apps.iter();
        let mut list: Vec<AppManners> = apps
            .map(|(key, app)| AppManners {
                key: key.clone(),
                name: plain_name(&app.name),
                shows: app.shows,
            })
            .collect();
        list.sort_by_key(|a| a.name.to_lowercase());
        list
    }

    /// What a person picked for `app`, under whichever of its names; `None` when nobody did.
    #[must_use]
    pub fn notice_choice(&self, app: &str) -> Option<Shows> {
        self.here.book.notice_apps.get(&app_key(app))?.shows
    }

    /// Puts `app` on the list the first time it sends something. True when it was not there.
    /// Never waits for the file: a notification may come in the middle of a show.
    pub(in crate::state) fn meet_notice_app(&mut self, app: &str) -> bool {
        let (key, name) = (app_key(app), plain_name(app));
        if key.is_empty() || name.is_empty() || self.here.book.notice_apps.contains_key(&key) {
            return false;
        }
        self.here.hurry = true;
        let done = self.here.change(|c| join(c, &key, &name));
        self.here.hurry = self.show_mode;
        if let Err(why) = done {
            log::warn!("an app that sent a notification is not on the list on disk yet: {why}");
            join(&mut self.here.book, &key, &name);
        }
        self.here.book.notice_apps.contains_key(&key)
    }

    /// Keeps `shows` for the app under `key`; `None` is nobody's pick again.
    pub(in crate::state) fn keep_notice_choice(&mut self, key: &str, shows: Option<Shows>) {
        let Some(mut app) = self.here.book.notice_apps.get(key).cloned() else {
            return;
        };
        app.shows = shows;
        self.here.hurry = self.show_mode;
        let key = key.to_string();
        self.here.answer(move |c| {
            c.notice_apps.insert(key.clone(), app.clone());
        });
    }

    /// Whether *Friends are here* is on: only names go on the wall.
    #[must_use]
    pub fn friends_here(&self) -> bool {
        self.friends_left().is_some()
    }

    /// The seconds *Friends are here* still lasts. The night the clocks go back is an hour
    /// longer than it looked the evening before: it holds until the clock says six.
    fn friends_left(&self) -> Option<f64> {
        let until = self.here.book.friends_until? as f64;
        let left = until - self.wall_utc_secs();
        if left > 0.0 {
            return Some(left);
        }
        let to_go = self.known_hour().map(|hour| FRIENDS_END - hour);
        to_go
            .filter(|h| left > -3600.0 && *h > 0.0 && *h <= 1.0)
            .map(|h| h * 3600.0)
    }

    /// When *Friends are here* ends by itself: `until 6:00`, or `for 12 more hours` when the
    /// local time is not known.
    #[must_use]
    pub fn friends_until_words(&self) -> Option<String> {
        let left = self.friends_left()? / 3600.0;
        Some(match self.known_hour() {
            Some(hour) => {
                let minutes = ((hour + left) * 60.0).round().max(0.0) as u32;
                format!("until {}:{:02}", (minutes / 60) % 24, minutes % 60)
            }
            None => {
                let hours = left.ceil().max(1.0) as usize;
                format!("for {}", lumap_core::words::count(hours, "more hour"))
            }
        })
    }

    /// Keeps that friends are here, until the next morning at the latest, or that they left.
    pub(in crate::state) fn keep_friends(&mut self, here: bool) {
        let hours = self.known_hour().map_or(FRIENDS_NO_CLOCK, |hour| {
            let left = (FRIENDS_END - hour).rem_euclid(24.0);
            if left < FRIENDS_LEAST {
                left + 24.0
            } else {
                left
            }
        });
        let until = here.then(|| (self.wall_utc_secs() + hours * 3600.0).round() as i64);
        self.here.hurry = self.show_mode;
        self.here.answer(move |c| c.friends_until = until);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "apps_tests.rs"]
mod tests;
