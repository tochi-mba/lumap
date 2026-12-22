//! What a notification may show, for the one road in [`super`]: the choice made for its app,
//! *Friends are here*, and a login code in it. And what did not reach the wall, counted.
//!
//! Decided before anything else reads the notification, so the rules, a toast's words, the
//! companion and the recent list only ever get what the wall may show. The choices are this
//! computer's (`super::super::private_here`); the counts are held in memory only.

use super::{Moment, NoticeGate, NoticeOrigin, Route};
use crate::state::quiet::draws_notices;
use crate::state::Editor;
use lumap_control::web::{friends_refusal, ERR_WORDS_FROM_A_LINK};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::rights::{may_say_yes, CompanionAsker};
use lumap_core::notice_manners::{
    app_key, holds_code, may_be_code, speaks_of_code, without_codes, Shows,
};
use lumap_core::params::ParamValue;
use lumap_core::rules::Notification;
use lumap_core::words::count;
use lumap_sources::live_input::notices::{self, Picture};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The most apps named beside the counts; the rest are only counted.
const MOST_NAMED: usize = 40;
/// Seconds after an app spoke of a code in which a number from it is taken for that code.
const CODE_FOLLOWS: f64 = 120.0;
/// The most apps remembered to have spoken of a code.
const MOST_CODES_NEAR: usize = 16;

/// What a link that may be a program is told of its words while nobody knows whether friends are
/// here: this computer's own choices cannot be read.
const ERR_WORDS_FRIENDS_UNKNOWN: &str = "lumap cannot read whether friends are here, so these \
     words stay off the wall: this link may be a program. Send them from a phone lumap knows by \
     name.";

/// What did not reach the wall as it is, until somebody has read it. Names and numbers, never
/// words.
#[derive(Debug, Clone, Default)]
pub(in crate::state) struct Missed {
    show: u32,
    blackout: u32,
    /// Held to a glow, or kept silent, in the quiet.
    quiet: u32,
    apps: BTreeMap<String, u32>,
    /// The status line has said it.
    said: bool,
}

/// A choice just changed, to put back.
#[derive(Debug, Clone)]
pub(in crate::state) struct LastChoice {
    key: String,
    name: String,
    before: Option<Shows>,
}

/// What a notification may show and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Manners {
    pub shows: Shows,
    /// A login code is in it.
    pub code: bool,
    /// It comes from a safety alert source: its words always come.
    pub safety: bool,
    /// Its name goes on the list of apps.
    pub joins: bool,
}

impl Manners {
    /// `notice` as the wall may show it: whole, or with nothing but its name. A safety alert
    /// keeps its words and loses the digits of a code.
    pub(super) fn dress(self, notice: &Notification) -> Notification {
        let mut shown = notice.clone();
        if self.shows != Shows::Words {
            shown.title.clear();
            shown.body.clear();
        } else if self.code {
            shown.title = without_codes(&notice.title);
            shown.body = without_codes(&notice.body);
        }
        shown
    }

    /// Hands `shown` to the banners and glows. A name alone goes up once, not as its own title.
    pub(super) fn put_up(self, shown: &Notification, picture: Option<Picture>) {
        if self.shows != Shows::Words {
            notices::push(&shown.topic, "", "");
            return;
        }
        let title = if shown.title.is_empty() {
            &shown.topic
        } else {
            &shown.title
        };
        // A picture may show the code that was struck out of the words.
        let picture = picture.filter(|_| !self.code);
        notices::push_picture(&shown.topic, title, &shown.body, picture);
    }
}

impl NoticeGate {
    /// Takes over from the editor this one replaces: what was missed is still to be read.
    pub(in crate::state) fn adopt(&mut self, old: &mut Self) {
        self.missed = std::mem::take(&mut old.missed);
        self.last_choice = old.last_choice.take();
        self.friends_were = old.friends_were;
    }

    /// Whether `notice` may hold the code its app spoke of a moment ago: "Your code:" and then
    /// "482 913 for Sam" in one of its own. Remembers who speaks of one at `now`, never what
    /// was said.
    fn follows_a_code(&mut self, notice: &Notification, now: f64) -> bool {
        let app = app_key(&notice.topic);
        self.code_near
            .retain(|(at, _)| *at <= now && now - *at < CODE_FOLLOWS);
        let follows = self.code_near.iter().any(|(_, a)| *a == app)
            && may_be_code(&notice.title, &notice.body);
        if speaks_of_code(&notice.title, &notice.body) {
            self.code_near.retain(|(_, a)| *a != app);
            self.code_near.push_back((now, app));
            while self.code_near.len() > MOST_CODES_NEAR {
                self.code_near.pop_front();
            }
        }
        follows
    }

    /// True while a rule set off by an app that is kept off the wall runs: what would name it
    /// there stays off too.
    pub(in crate::state) fn keeps_off_the_wall(&self) -> bool {
        self.off_the_wall
    }
}

impl Editor {
    /// What `notice` from `origin` may show.
    ///
    /// What programs send joins the list and shows its name until somebody picks. What was
    /// written for the wall (a rule, OSC, a test, the phone's own form) shows its words, unless
    /// somebody picked for that name.
    pub(super) fn manners_of(
        &mut self,
        origin: NoticeOrigin,
        notice: &Notification,
        now_s: f64,
    ) -> Manners {
        if self.here_says_less(true) {
            self.take_notices_down();
        }
        let follows = self.notices.follows_a_code(notice, now_s);
        let code = holds_code(&notice.title, &notice.body);
        if self.focus_config().is_safety_source(&notice.topic) {
            return Manners {
                shows: Shows::Words,
                code,
                safety: true,
                joins: false,
            };
        }
        let code = code || follows;
        let program = matches!(origin, NoticeOrigin::System | NoticeOrigin::Web);
        let picked = self.notice_choice(&notice.topic);
        let mut shows = match picked {
            Some(shows) => shows,
            None if program => Shows::Name,
            None => Shows::Words,
        };
        if self.here.choices_unread() {
            // Nobody knows what was picked, or whether friends are here.
            if program {
                shows = Shows::Hidden;
            } else if origin != NoticeOrigin::Phone {
                shows = shows.at_most(Shows::Name);
            }
        }
        // Words just typed on the phone are meant for the friends in the room.
        if code || (self.friends_here() && origin != NoticeOrigin::Phone) {
            shows = shows.at_most(Shows::Name);
        }
        // Whoever posts a notification names it as they like. The name of one of the computer's
        // own is an id no message can change, and some of those are long numbers (Firefox's).
        let name_is_code = origin != NoticeOrigin::System && holds_code(&notice.topic, "");
        if name_is_code {
            shows = Shows::Hidden;
        }
        Manners {
            shows,
            code,
            safety: false,
            joins: program && !name_is_code,
        }
    }

    /// *Keep personal on phone*: the whole notification goes to the phone that asked for them,
    /// and the wall gets a count at most.
    pub(super) fn keep_notice_on_phone(&mut self, notice: &Notification, route: Route, now_s: f64) {
        let title = if notice.title.is_empty() {
            &notice.topic
        } else {
            &notice.title
        };
        self.record_private_phone_note(
            crate::state::companion_runtime::PhonePrivateKind::Notification,
            &notice.topic,
            title,
            &notice.body,
            now_s.max(0.0) as u64,
        );
        if self.is_focus_active() {
            self.rules.wall_toast = None;
        } else if route.wall {
            if let Some(badge) = self.wall_private_badge() {
                let until = Instant::now() + Duration::from_secs(6);
                self.rules.wall_toast = Some((badge, [140, 148, 142], Instant::now(), until));
            }
        }
        self.status = self
            .wall_private_badge()
            .unwrap_or_else(|| "Private note routed to phone.".into());
    }

    /// Picks what the app under `key` may put on the wall. What is up now comes down when it
    /// shows less than before. Belongs to this computer, so there is no step in Undo:
    /// [`Self::put_back_notice_choice`] takes it back.
    pub fn choose_notice_app(&mut self, key: &str, shows: Shows) -> bool {
        let Some(app) = self.notice_apps().into_iter().find(|a| a.key == key) else {
            return false;
        };
        if app.shows == Some(shows) {
            return false;
        }
        self.keep_notice_choice(key, Some(shows));
        if shows.is_less(app.shows.unwrap_or_default()) {
            self.take_notices_down();
        }
        if self.answers_kept() {
            self.status = match shows {
                Shows::Words => format!("{}: its words go on the wall.", app.name),
                Shows::Name => format!("{}: only its name goes on the wall.", app.name),
                Shows::Hidden => format!("{}: nothing of it goes on the wall.", app.name),
            };
        }
        self.notices.last_choice = Some(LastChoice {
            key: app.key,
            name: app.name,
            before: app.shows,
        });
        true
    }

    /// The app whose choice was changed last, while that can be put back.
    #[must_use]
    pub fn last_notice_choice(&self) -> Option<&str> {
        self.notices.last_choice.as_ref().map(|l| l.name.as_str())
    }

    /// Puts the choice changed last back to what it was.
    pub fn put_back_notice_choice(&mut self) -> bool {
        let Some(last) = self.notices.last_choice.take() else {
            return false;
        };
        let now = self.here_choice(&last.key).unwrap_or_default();
        self.keep_notice_choice(&last.key, last.before);
        let before = last.before.unwrap_or_default();
        if before.is_less(now) {
            self.take_notices_down();
        }
        if self.answers_kept() {
            self.status = format!("{}: {} again.", last.name, before.label());
        }
        true
    }

    fn here_choice(&self, key: &str) -> Option<Shows> {
        self.notice_apps().into_iter().find(|a| a.key == key)?.shows
    }

    /// Friends are here: every notification shows its name at most, until somebody says they
    /// left or the next morning. What is up now comes down.
    pub fn set_friends_here(&mut self, here: bool) -> bool {
        if here == self.friends_here() {
            return false;
        }
        self.keep_friends(here);
        if here {
            self.take_notices_down();
        }
        self.notices.friends_were = here;
        if self.answers_kept() {
            self.status = match self.friends_until_words() {
                Some(until) => format!("Friends are here: only names go on the wall, {until}."),
                None => "Friends have gone: each app shows what you picked for it.".into(),
            };
        }
        self.remote_dirty = true;
        true
    }

    /// *Friends are here* set over a phone link by `asker`: anybody may turn it on, only a person
    /// off ([`friends_refusal`]). A refusal is for its sender: nothing changed, so the status
    /// line says nothing.
    pub(in crate::state) fn friends_from_a_phone(
        &mut self,
        value: &ParamValue,
        asker: CompanionAsker,
    ) -> Result<bool, String> {
        if let Some(why) = friends_refusal(value, asker) {
            return Err(why.into());
        }
        let here = value.as_bool().unwrap_or(!self.friends_here());
        self.person_touched();
        Ok(self.set_friends_here(here))
    }

    /// Words typed for the wall, sent over a phone link by `asker`. While friends are here, or
    /// nobody can tell whether they are, words that may be a program's go the way of every other
    /// program's: the name at most. A safety alert always keeps its words.
    pub(in crate::state) fn words_from_a_phone(
        &mut self,
        topic: String,
        title: String,
        body: String,
        asker: CompanionAsker,
        now: f64,
    ) -> Result<bool, String> {
        // Another window may have said a moment ago that friends came.
        if self.here_says_less(true) {
            self.take_notices_down();
        }
        let why = if self.friends_here() {
            Some(ERR_WORDS_FROM_A_LINK)
        } else {
            let unread = self.here.choices_unread();
            unread.then_some(ERR_WORDS_FRIENDS_UNKNOWN)
        };
        if let Some(why) =
            why.filter(|_| !may_say_yes(asker) && !self.focus_config().is_safety_source(&topic))
        {
            let notice = Notification::new(&topic, &title, &body);
            let _ = self.receive_notice(NoticeOrigin::Web, notice, None, now);
            self.remote_dirty = true;
            return Err(why.into());
        }
        let command = Command::DispatchNotification { topic, title, body };
        self.dispatch(CommandEnvelope::new(Actor::PhoneRemote, command), now)
            .map(|o| o.changed)
    }

    /// `/ambient/friends` from a rule, a fader or a program: 1 turns it on. Only a person at
    /// this computer or on a phone lumap knows turns it off, so nothing automatic puts words
    /// back on a wall with people in front of it.
    pub(in crate::state) fn friends_control(&mut self, value: &ParamValue) -> bool {
        match value.as_bool() {
            Some(true) => {
                let _ = self.set_friends_here(true);
                true
            }
            // A button that is let go says 0 as well, so this is said, not logged.
            Some(false) if self.friends_here() => {
                self.status = "Friends are here stays on: turn it off here or on the phone.".into();
                false
            }
            Some(false) => true,
            None => false,
        }
    }

    /// Takes what notifications put on the wall off it: the banners and glows, a rule's toast
    /// and the dot of Focus.
    fn take_notices_down(&mut self) {
        notices::withdraw();
        self.rules.wall_toast = None;
        self.clear_focus_toast_indicator();
        self.invalidate_frame_scenes();
    }

    /// Whether anybody would have seen a notification here: something shows them, or a rule
    /// listens.
    fn notices_are_shown_here(&self) -> bool {
        self.project.sources.iter().any(|s| draws_notices(&s.kind)) || self.wants_system_notices()
    }

    /// Counts a notification from `app` that the wall did not show in this `moment`.
    pub(super) fn count_missed(&mut self, moment: Moment, app: &str) {
        if !self.notices_are_shown_here() {
            return;
        }
        let missed = &mut self.notices.missed;
        let of = if moment.blackout {
            &mut missed.blackout
        } else {
            &mut missed.show
        };
        *of = of.saturating_add(1);
        missed.name(app);
    }

    /// After a notification from `app` went by with `before` things held in the quiet until
    /// then: it counts once, however many rules were held with it. What else is held (a cast, a
    /// sound, a rule set off by the clock) is no notification and never counts here.
    pub(super) fn count_quiet(&mut self, before: u32, app: &str) {
        if self.held_in_the_quiet() > before {
            let missed = &mut self.notices.missed;
            missed.quiet = missed.quiet.saturating_add(1);
            missed.name(app);
        }
    }

    /// What did not reach the wall as it is, in a line, once the show, the blackout or the quiet
    /// is over. `None` when nothing did, or it still goes on.
    #[must_use]
    pub fn missed_notices_line(&self) -> Option<String> {
        let missed = &self.notices.missed;
        if missed.is_empty() || self.notices_are_held() {
            return None;
        }
        let parts = [
            (missed.show, "while the show ran"),
            (missed.blackout, "in the blackout"),
            (missed.quiet, "in the quiet hours"),
        ];
        let said: Vec<String> = parts
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, when)| format!("{n} {when}"))
            .collect();
        Some(format!("Not shown in full: {}.", said.join(", ")))
    }

    /// The apps behind [`Self::missed_notices_line`], one a line. Never one kept off the wall.
    #[must_use]
    pub fn missed_notices_from(&self) -> Vec<String> {
        let apps = self.notices.missed.apps.iter();
        apps.map(|(name, n)| format!("{name}: {}", count(*n as usize, "notification")))
            .collect()
    }

    /// Somebody has read what was missed.
    pub fn clear_missed_notices(&mut self) {
        self.notices.missed = Missed::default();
    }

    /// Something keeps notifications off the wall, or down to a glow, now.
    fn notices_are_held(&self) -> bool {
        let moment = self.notice_moment();
        moment.blackout || (moment.show_running && !moment.show_allows) || self.is_quiet()
    }

    /// Once a frame: says what was missed when it is over, once, and that *Friends are here*
    /// has ended by itself. What another window was told since counts here too.
    pub(in crate::state) fn tick_notice_manners(&mut self) {
        if self.notices_are_shown_here() && self.here_says_less(false) {
            self.take_notices_down();
        }
        let friends = self.friends_here();
        if self.notices.friends_were && !friends {
            self.status = "Friends are here has ended: each app shows what you picked.".into();
            self.remote_dirty = true;
        }
        self.notices.friends_were = friends;
        let missed = &self.notices.missed;
        // The quiet hours have a line of their own while they last, and their count waits under
        // the room's switch: said here it would take the place of what lifted them.
        if missed.said || (missed.show == 0 && missed.blackout == 0) {
            return;
        }
        if let Some(line) = self.missed_notices_line() {
            self.notices.missed.said = true;
            self.status = line;
        }
    }

    /// Says how a notification from an app nobody knew was shown, the first time.
    pub(super) fn say_new_app(&mut self, app: &str) {
        self.status = format!(
            "{app} is new here: only its name goes on the wall. Pick what it may show in Ambient, \
             under Notifications."
        );
    }
}

impl Missed {
    fn is_empty(&self) -> bool {
        self.show == 0 && self.blackout == 0 && self.quiet == 0
    }

    fn name(&mut self, app: &str) {
        self.said = false;
        if let Some(n) = self.apps.get_mut(app) {
            *n = n.saturating_add(1);
        } else if self.apps.len() < MOST_NAMED && !app_key(app).is_empty() {
            self.apps.insert(app.to_string(), 1);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "manners_tests.rs"]
mod tests;
