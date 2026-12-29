//! What a notification may show, for the one road in [`super`]: the choice made for its app,
//! *Friends are here*, and a login code in it. And what did not reach the wall, counted.
//!
//! Decided before anything else reads the notification, so the rules, a toast's words, the
//! companion and the recent list only ever get what the wall may show. The choices are this
//! computer's (`super::super::private_here`); the counts are held in memory only.

use super::{Moment, NoticeGate, NoticeOrigin, Route};
use crate::state::quiet::draws_notices;
use crate::state::Editor;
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

    /// `/ambient/friends` from a rule, a fader or a program: 1 turns it on. Only a person at
    /// this computer or on a paired Full/Room phone turns it off (D12), so nothing automatic
    /// puts words back on a wall with people in front of it.
    pub(in crate::state) fn friends_control(&mut self, value: &ParamValue) -> bool {
        use lumap_core::command::Actor;
        use lumap_core::friends_guard::{
            check_friends_param, CallerContext, GuardDecision, HumanCheckPolicy,
        };
        match value.as_bool() {
            Some(true) => {
                let _ = self.set_friends_here(true);
                true
            }
            // A button that is let go says 0 as well, so only refuse while it is on.
            Some(false) if self.friends_here() => {
                let caller = CallerContext::program(Actor::Osc, false);
                if let GuardDecision::Deny { message, .. } =
                    check_friends_param(0.0, &caller, HumanCheckPolicy::PairedPhoneOrLocal)
                {
                    self.status = message.into();
                }
                false
            }
            Some(false) => true,
            None => false,
        }
    }

    /// Handles `/ambient/friends` from the phone remote under D12: any Full or Room link may
    /// turn it on, while ending it requires a paired Full or Room phone.
    pub(in crate::state) fn friends_from_remote(
        &mut self,
        value: &ParamValue,
        asker: lumap_core::companion::rights::CompanionAsker,
        who: Option<&str>,
    ) -> Result<bool, String> {
        use lumap_core::companion::rights::CompanionAsker;
        use lumap_core::friends_guard::{
            check_friends_param, CallerContext, GuardDecision, HumanCheckPolicy, PhoneProof,
        };
        use lumap_core::recording_consent::PhoneLinkRole;

        let (role, proof) = if matches!(asker, CompanionAsker::Phone) && who.is_some() {
            (PhoneLinkRole::Full, PhoneProof::PairedPhone)
        } else if matches!(asker, CompanionAsker::GuestPhone) {
            (PhoneLinkRole::Guest, PhoneProof::OneTapLink)
        } else {
            (PhoneLinkRole::Full, PhoneProof::OneTapLink)
        };
        let numeric = if value.as_bool() == Some(true) {
            1.0
        } else {
            0.0
        };
        let caller = CallerContext::phone(role, proof);
        match check_friends_param(numeric, &caller, HumanCheckPolicy::PairedPhoneOrLocal) {
            GuardDecision::Allow => {
                let here = value.as_bool().unwrap_or(true);
                if proof == PhoneProof::PairedPhone {
                    self.person_touched();
                }
                Ok(self.set_friends_here(here))
            }
            GuardDecision::Deny { message, .. } => {
                self.status = message.into();
                Err(message.into())
            }
            GuardDecision::AskAtComputer { prompt } => {
                self.status = prompt.into();
                Err(prompt.into())
            }
        }
    }

    /// Handles `POST /api/notify` under D12: `written: true` is trusted as a person's words
    /// for the wall only when it arrived from a paired Full or Room phone without a custom color.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::state) fn notify_from_remote(
        &mut self,
        topic: String,
        title: String,
        body: String,
        color: Option<[u8; 3]>,
        written: bool,
        asker: lumap_core::companion::rights::CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Result<bool, String> {
        use lumap_core::companion::rights::CompanionAsker;
        use lumap_core::friends_guard::{is_paired_host_phone, CallerContext, PhoneProof};
        use lumap_core::recording_consent::PhoneLinkRole;

        let (role, proof) = if matches!(asker, CompanionAsker::Phone) && who.is_some() {
            (PhoneLinkRole::Full, PhoneProof::PairedPhone)
        } else if matches!(asker, CompanionAsker::GuestPhone) {
            (PhoneLinkRole::Guest, PhoneProof::OneTapLink)
        } else {
            (PhoneLinkRole::Full, PhoneProof::OneTapLink)
        };
        let caller = CallerContext::phone(role, proof);
        if color.is_some() || !written || !is_paired_host_phone(&caller) {
            // A program or unpaired link: never trusted as words typed for the room.
            let mut n = Notification::new(&topic, &title, &body);
            n.color = color;
            self.receive_notice(NoticeOrigin::Web, n, None, now);
            Ok(true)
        } else {
            self.dispatch(
                lumap_core::command::CommandEnvelope::new(
                    lumap_core::command::Actor::PhoneRemote,
                    lumap_core::command::Command::DispatchNotification { topic, title, body },
                ),
                now,
            )
            .map(|o| o.changed)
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

/// File in the settings folder holding per-computer companion hush, go-away, and talk policy.
pub const COMPANION_MANNERS_FILE: &str = "companion-manners.toml";

struct MannersEntry {
    manners: lumap_core::companion::manners::CompanionManners,
    saved: lumap_core::companion_hush::CompanionHushState,
    path: Option<std::path::PathBuf>,
    loaded: bool,
}

impl Default for MannersEntry {
    fn default() -> Self {
        Self {
            manners: lumap_core::companion::manners::CompanionManners::default(),
            saved: lumap_core::companion_hush::CompanionHushState::default_open(),
            path: None,
            loaded: false,
        }
    }
}

fn companion_manners_store(
) -> &'static std::sync::Mutex<std::collections::HashMap<u64, MannersEntry>> {
    static STORE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<u64, MannersEntry>>,
    > = std::sync::OnceLock::new();
    STORE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn default_manners_path() -> Option<std::path::PathBuf> {
    if crate::folders::TEST_SANDBOX {
        return None;
    }
    let dir = crate::state::ambient_room::RoomAmbient::settings_dir();
    (!dir.as_os_str().is_empty()).then(|| dir.join(COMPANION_MANNERS_FILE))
}

pub(super) fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().min(i64::MAX as u64) as i64)
        .unwrap_or(0)
}

fn load_entry(entry: &mut MannersEntry, now_secs: f64, now_unix: i64, local_secs: Option<u32>) {
    if entry.loaded {
        return;
    }
    entry.loaded = true;
    let path = entry.path.clone().or_else(default_manners_path);
    entry.path.clone_from(&path);
    let Some(path) = path else {
        return;
    };
    let saved = match std::fs::read_to_string(&path) {
        Ok(text) => {
            lumap_core::companion_hush::CompanionHushState::load_optional(Some(Ok(&text)), now_unix)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            lumap_core::companion_hush::CompanionHushState::load_optional(None, now_unix)
        }
        Err(e) => {
            let msg = e.to_string();
            log::warn!("companion manners file could not be read: {msg}");
            lumap_core::companion_hush::CompanionHushState::load_optional(Some(Err(&msg)), now_unix)
        }
    };
    if saved.failed_quiet_on_read {
        log::warn!("{}", lumap_core::companion_hush::CORRUPT_QUIET_NOTE);
    }
    entry.saved = saved;
    entry
        .manners
        .apply_hush_state(&entry.saved, now_secs, now_unix);
    let rem = entry.saved.remaining_hush_secs(now_unix);
    entry.manners.hush_until_wall_mins = if rem > 0 {
        local_secs.map(|ls| (((u64::from(ls) + rem) / 60) % 1440) as u16)
    } else {
        None
    };
}

fn save_entry(entry: &MannersEntry) {
    let Some(path) = &entry.path else {
        return;
    };
    match entry.saved.to_toml() {
        Ok(text) => {
            if let Err(why) = crate::settings::write_whole(path, &text) {
                log::warn!("companion manners were not saved: {why}");
            }
        }
        Err(why) => {
            log::warn!("companion manners could not be serialized: {why}");
        }
    }
}

pub(in crate::state) fn with_manners<R>(
    session_id: u64,
    f: impl FnOnce(&lumap_core::companion::manners::CompanionManners) -> R,
) -> R {
    let Ok(mut guard) = companion_manners_store().lock() else {
        return f(&lumap_core::companion::manners::CompanionManners::default());
    };
    let entry = guard.entry(session_id).or_default();
    load_entry(entry, 0.0, now_unix_secs(), None);
    f(&entry.manners)
}

pub(in crate::state) fn with_manners_mut<R>(
    session_id: u64,
    f: impl FnOnce(&mut lumap_core::companion::manners::CompanionManners) -> R,
) -> R {
    let Ok(mut guard) = companion_manners_store().lock() else {
        let mut fallback = lumap_core::companion::manners::CompanionManners::default();
        return f(&mut fallback);
    };
    let entry = guard.entry(session_id).or_default();
    load_entry(entry, 0.0, now_unix_secs(), None);
    f(&mut entry.manners)
}

pub(super) fn with_manners_saved<R>(
    session_id: u64,
    now_secs: f64,
    local_secs: Option<u32>,
    f: impl FnOnce(
        &mut lumap_core::companion::manners::CompanionManners,
        &mut lumap_core::companion_hush::CompanionHushState,
    ) -> R,
) -> R {
    let Ok(mut guard) = companion_manners_store().lock() else {
        let mut fallback = lumap_core::companion::manners::CompanionManners::default();
        let mut saved = lumap_core::companion_hush::CompanionHushState::default_open();
        return f(&mut fallback, &mut saved);
    };
    let entry = guard.entry(session_id).or_default();
    load_entry(entry, now_secs, now_unix_secs(), local_secs);
    let out = f(&mut entry.manners, &mut entry.saved);
    save_entry(entry);
    out
}

impl Editor {
    /// Loads this session's saved per-computer companion manners at its current clock.
    pub(super) fn ensure_manners_loaded(&self) {
        let Ok(mut guard) = companion_manners_store().lock() else {
            return;
        };
        let entry = guard.entry(self.session_id).or_default();
        load_entry(
            entry,
            self.companion.turn_clock,
            now_unix_secs(),
            self.local_secs_since_midnight(),
        );
    }

    /// Points this session's companion manners file at `dir/companion-manners.toml` and loads it.
    pub fn use_companion_manners_in(&mut self, dir: &std::path::Path) {
        self.use_companion_manners_in_at(dir, self.companion.turn_clock, now_unix_secs());
    }

    /// [`Self::use_companion_manners_in`] with explicit `(now_secs, now_unix)` for clock tests.
    pub fn use_companion_manners_in_at(
        &mut self,
        dir: &std::path::Path,
        now_secs: f64,
        now_unix: i64,
    ) {
        let local_secs = self.local_secs_since_midnight();
        let Ok(mut guard) = companion_manners_store().lock() else {
            return;
        };
        let entry = guard.entry(self.session_id).or_default();
        entry.path = Some(dir.join(COMPANION_MANNERS_FILE));
        entry.loaded = false;
        load_entry(entry, now_secs, now_unix, local_secs);
    }

    /// Hushes the companion at `(now_secs, now_unix)` and persists the wall-clock expiry.
    pub fn hush_companion_at_unix(
        &mut self,
        duration_secs: f64,
        now_secs: f64,
        local_secs_since_midnight: Option<u32>,
        source: lumap_core::companion::manners::HushSource,
        now_unix: i64,
    ) -> bool {
        let dur = if duration_secs.is_finite() {
            duration_secs.max(1.0)
        } else {
            lumap_core::companion::manners::DEFAULT_HUSH_SECS
        };
        let dur_u64 = dur.round() as u64;
        with_manners_saved(
            self.session_id,
            now_secs,
            local_secs_since_midnight,
            |m, saved| {
                m.hush_with_source(duration_secs, now_secs, local_secs_since_midnight, source);
                saved.hush_for_secs(now_unix, dur_u64);
            },
        );
        self.silence_companion_now(now_secs);
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "manners_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod restart_tests {
    use super::*;
    use lumap_core::companion::manners::{HushSource, TalkPolicy, UnpromptedReason};

    fn fresh_editor() -> Editor {
        Editor::new(lumap_core::project::demo_project(), None)
    }

    #[test]
    fn hush_holds_across_restart_and_ends_on_time() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = 1_766_800_000_i64;
        // 23:30 local time; 1-hour hush ends at 00:30 the next day.
        let local_2330 = 23 * 3600 + 30 * 60;
        let mut first = fresh_editor();
        first.use_companion_manners_in_at(dir.path(), 50.0, t0);
        first.hush_companion_at_unix(3600.0, 50.0, Some(local_2330), HushSource::CardButton, t0);
        assert!(first.companion_manners().is_hushed(50.0));

        // Restart 20 minutes later: session clock is back at 0.0, hush still holds for 2400 s.
        let mut restarted = fresh_editor();
        restarted.use_companion_manners_in_at(dir.path(), 0.0, t0 + 1200);
        let m = restarted.companion_manners();
        assert!(m.is_hushed(0.0));
        assert!(m.is_hushed(2399.0));
        assert!(!m.is_hushed(2400.0));
        assert!(!restarted
            .companion_can_speak_first(UnpromptedReason::OwnerTimer, 100.0)
            .may_speak());
    }

    #[test]
    fn hush_that_ended_while_closed_does_not_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = 1_766_800_000_i64;
        let mut first = fresh_editor();
        first.use_companion_manners_in_at(dir.path(), 10.0, t0);
        first.hush_companion_at_unix(600.0, 10.0, None, HushSource::TypedText, t0);

        // Restart two hours later (next day / well past expiry): hush is gone.
        let mut restarted = fresh_editor();
        restarted.use_companion_manners_in_at(dir.path(), 0.0, t0 + 7200);
        assert!(!restarted.companion_manners().is_hushed(0.0));
        assert!(restarted.companion_quiet_status().is_none());
    }

    #[test]
    fn go_away_persists_across_restart_and_fresh_show_until_called_back() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = 1_766_800_000_i64;
        let mut first = fresh_editor();
        first.use_companion_manners_in_at(dir.path(), 0.0, t0);
        first.companion_go_away();
        assert!(first.companion_manners().is_hidden());

        // Fresh show after a month: project.companion.hidden_until_called is false, yet
        // the computer-level go-away still keeps the companion hidden until called back.
        let mut restarted = fresh_editor();
        assert!(!restarted.project.companion.hidden_until_called);
        restarted.use_companion_manners_in_at(dir.path(), 0.0, t0 + 86_400 * 30);
        assert!(restarted.companion_manners().is_hidden());
        assert!(!restarted
            .companion_can_speak_first(UnpromptedReason::OwnerDoorbell, 0.0)
            .may_speak());

        restarted.call_companion_back();
        assert!(!restarted.companion_manners().is_hidden());
        let mut third = fresh_editor();
        third.use_companion_manners_in_at(dir.path(), 0.0, t0 + 86_400 * 31);
        assert!(!third.companion_manners().is_hidden());
    }

    #[test]
    fn talk_policy_and_corrupt_file_fail_quiet_share_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = 1_766_800_000_i64;
        let mut first = fresh_editor();
        first.use_companion_manners_in_at(dir.path(), 0.0, t0);
        first.set_companion_talk_policy(TalkPolicy::NowAndThen);

        let mut second = fresh_editor();
        second.use_companion_manners_in_at(dir.path(), 0.0, t0);
        assert_eq!(
            second.companion_manners().talk_policy,
            TalkPolicy::NowAndThen
        );

        // Corrupt file fails quiet instead of unexpectedly talking.
        std::fs::write(
            dir.path().join(COMPANION_MANNERS_FILE),
            "talk_policy = [bad",
        )
        .unwrap();
        let mut third = fresh_editor();
        third.use_companion_manners_in_at(dir.path(), 0.0, t0);
        assert!(third.companion_manners().is_hidden());
        assert_eq!(
            third.companion_manners().talk_policy,
            TalkPolicy::NeverSpeaks
        );
        third.call_companion_back();
        assert!(!third.companion_manners().is_hidden());
        assert_eq!(
            third.companion_manners().talk_policy,
            TalkPolicy::OnlyWhenAsked
        );
    }
}
