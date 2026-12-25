//! The open show's side of what belongs to this computer ([`crate::this_computer`]): taking
//! tokens, home addresses and safety alert sources out of a show as it opens, asking about them,
//! and letting a rule's call go out only where a person at this computer said yes.
//!
//! The project never holds any of it while a show is open, so Undo, autosave, a recovered draft
//! and saving cannot put it back in a file. A call is decided here, once, for every way a rule's
//! action runs (`Editor::target_for_call`): a rule firing, a try, a test, a wall button.
//!
//! What counts as a yes: pressing Allow, or typing the address (or the Home Assistant service)
//! here. A change made another way (the file, Undo, an assistant, the lab adding a rule) is
//! asked about. A call that was held is never sent later: the yes is for the next time.
//!
//! What a show calls by itself, without a rule (its cameras at an address, a game's messages),
//! is asked about in the same place and kept for the whole computer (`addresses`).

mod addresses;
mod apps;
mod calls;
mod camera_passwords;
mod store;
mod words;

pub use addresses::AskedAddress;
pub use apps::AppManners;
pub use camera_passwords::use_this_computers_password_store;
pub use words::{plain_name, travels_in_clear};

use super::readiness::{Check, Fix};
use super::Editor;
use crate::this_computer::{OfferedToken, SharedHere, ShowHere, ThisComputer};
use lumap_control::webhook::address_of;
use lumap_core::private_parts::keeps_address_here;
use lumap_core::project::Project;
use lumap_core::smart_home::SmartHomeTarget;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long what was read of the file is trusted before a call reads it again, so a yes taken
/// back in another window counts here too.
const READ_AGAIN: Duration = Duration::from_secs(3);

/// How long after the last look at a field somebody types an address in no window opens over it.
const STILL_TYPING: Duration = Duration::from_secs(3);

/// The most safety alert sources and tokens taken from a show's file, and the longest of each.
const MOST_OFFERED: usize = 64;
const LONGEST_NAME: usize = 200;
const LONGEST_TOKEN: usize = 8192;

/// The most calls asked about at once: a show with more is asked about the rest afterwards.
const MOST_ASKED: usize = 40;

/// What the room file's safety alert sources, and a show never saved, are kept under beside the
/// shows (no show's full path is either).
const ROOM: &str = "ambient-room.toml";
const DRAFT: &str = "draft";

/// Stands for the safety alert sources among the answers of [`Editor::answer_here`].
pub const SAFETY: &str = "safety";

/// Why a show was not written: its file still holds something of this computer's that could not
/// be kept here first.
pub const NOT_SAFE_YET: &str =
    "this show's file holds an access token, a home address or safety alert sources that lumap \
     could not keep on this computer just now (this-computer.toml in the settings folder), so \
     the file was left as it was. Try again in a moment.";

/// The lasting notice of a show that started live with something to ask.
pub const WAITS_LIVE: &str =
    "This show waits for your say: some of what it wants to do on this computer stays off until \
     you answer. Press Escape twice to leave the show and lumap asks you.";

/// Said on opening a show whose file holds a token.
pub const TOKEN_IN_FILE: &str =
    "This show's file holds a smart home access token. lumap keeps tokens on this computer now, \
     never in a show, so it leaves the file the next time the show is saved. The file as it is now and every copy \
     already shared still hold it: make a new token in Home Assistant and delete the old one.";

/// A call one of the show's rules or wall buttons makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowCall {
    /// What it does, in plain words: "Tell Home: light turn off".
    pub does: String,
    /// What it acts on, or what it sends: "Acts on light.lamp".
    pub acts_on: String,
    /// This computer's access token for the address goes with it.
    pub uses_token: bool,
    /// That token travels where others can read it.
    pub in_clear: bool,
    /// The target's address.
    pub address: String,
    /// Where the call goes: scheme, host, port and path.
    pub call: String,
    /// What a yes or a no to it is kept under: where it goes and what it sends.
    pub key: String,
    /// The rules and wall buttons that make it.
    pub from: Vec<String>,
    /// What this computer says about it.
    pub say: Say,
}

/// What this computer says about a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    /// Nobody has said yes or no.
    Unanswered,
    /// It may go out.
    Yes,
    /// It may not, and is not asked about again.
    No,
}

/// A token the show's file held, as it is asked about. The token itself is not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedToken {
    /// What a yes to it is given by.
    pub key: String,
    /// The target's name.
    pub name: String,
    /// The address it is for.
    pub address: String,
    /// This computer has another token for that address, which a yes replaces.
    pub replaces: bool,
    /// It would travel there where others can read it.
    pub in_clear: bool,
}

/// What the person is asked about the open show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Questions {
    /// The tokens the file held.
    pub tokens: Vec<AskedToken>,
    /// The safety alert sources the file listed.
    pub safety: Vec<String>,
    /// The calls nobody has answered about.
    pub calls: Vec<ShowCall>,
    /// The cameras at an address, and where a game's messages go, nobody has answered about.
    pub addresses: Vec<AskedAddress>,
}

impl Questions {
    /// True when there is nothing to ask.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
            && self.safety.is_empty()
            && self.calls.is_empty()
            && self.addresses.is_empty()
    }
}

/// What a write of the show may do ([`Editor::settle_private`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Settled {
    /// Everything the file may hold that this computer keeps is on its disk: the file may be
    /// written without it.
    pub safe: bool,
    /// What was typed here is kept as well.
    pub kept: bool,
}

/// What an answer changes of what this computer keeps. Making it twice is making it once.
type Answer = Arc<dyn Fn(&mut ThisComputer) + Send + Sync>;

/// Said of an answer that could not be written.
const ONLY_NOW: &str = "Your answers count until you close this show. They could not be written \
                        to this computer's settings (this-computer.toml), so lumap may ask you \
                        again the next time you open it.";

/// What the editor holds of this computer's own, for the open show.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // separate facts, any of them true alone
pub struct Here {
    /// The settings folder (`None`: kept nowhere).
    dir: Option<PathBuf>,
    /// The name the open show is kept under; `None` until it has a file.
    key: Option<String>,
    /// The file as last read.
    book: ThisComputer,
    read_at: Option<Instant>,
    /// What is kept for a show with no file yet.
    unsaved: ShowHere,
    /// The home addresses of the open show's targets, by id.
    homes: BTreeMap<String, String>,
    /// Those typed or read here since they were last kept.
    homes_changed: BTreeSet<String>,
    /// The targets whose home address was cleared here, until the show is saved without it.
    homes_cleared: BTreeSet<String>,
    /// Addresses typed here that are not kept yet.
    typed_addresses: BTreeSet<String>,
    /// Calls typed here that are not kept yet, by their keys.
    typed: BTreeSet<String>,
    /// Targets whose address somebody is typing: the address each had before, and as it was
    /// typed last. An address changed another way meanwhile is nobody's typing.
    typing_address: BTreeMap<String, (String, String)>,
    /// When a field with an address in it last had the keyboard.
    typing_at: Option<Instant>,
    /// Tokens the file held, until the person answers.
    tokens: Vec<OfferedToken>,
    /// Safety alert sources the file listed, until the person answers.
    offered: Vec<String>,
    /// The list being typed on the Focus card until it is kept, after what it was before.
    typing: Option<(Vec<String>, Vec<String>)>,
    /// The show's own file still holds something that belongs to this computer.
    file_holds: bool,
    /// What is kept for the show, until the file has it under the name it was saved as.
    moving: Option<ShowHere>,
    held: Vec<calls::Made>,
    /// The held calls the status line has named.
    said: BTreeSet<String>,
    /// What the status line says on the next frame: said at once, the line about the
    /// notification that set the rule off would take its place.
    tell: Option<String>,
    /// The file could not be read yet: it is tried again every few seconds.
    unread: bool,
    /// A show is running: the file is tried once, not waited for.
    hurry: bool,
    /// The cameras the open show opens (`addresses`).
    cameras_scope: u64,
    /// The camera passwords the store is keeping or forgetting now.
    passwords_asked: Vec<camera_passwords::Asked>,
    /// Answers given here that could not be written: they count for as long as this show is open.
    unkept: Vec<Answer>,
    /// An answer was not written, and the person has not been told yet.
    not_kept: bool,
    /// The person asked to be asked later.
    later: bool,
    /// What opening the show said, once.
    opening: Vec<String>,
}

/// Said on opening a show while the file cannot be read.
const UNREAD: &str = "This computer's smart home and safety settings (this-computer.toml) cannot \
                      be read just now. Nothing is called, no camera at an address is opened and \
                      no alert counts as a safety alert until they can be; lumap keeps trying.";

/// What a yes to `token` is given by, and a no is kept under.
fn token_key(token: &OfferedToken) -> String {
    let both = format!("{}\n{}", token.address, token.token);
    format!("token:{}", words::print(&both))
}

/// `name` on one line, with nothing hidden in it, as it is kept and compared.
fn one_line(name: &str) -> String {
    words::without_hidden(name).trim().to_string()
}

impl Editor {
    /// What opening the show said about what belongs to this computer.
    pub(super) fn here_opening(&mut self) -> Vec<String> {
        std::mem::take(&mut self.here.opening)
    }

    /// Takes out of `project`, a draft just read, what belongs to this computer.
    pub(super) fn take_in_private(&mut self, project: &mut Project) {
        // A show never saved has what is kept for it beside its draft.
        if self.here.key.is_none() {
            if let Some(kept) = self.here.book.shows.get(DRAFT).cloned() {
                self.here.unsaved = kept;
                self.here.bring_back();
            }
        }
        self.here.absorb(project.take_private(), true);
        self.here.try_to_keep_offers();
        self.apply_local_shortcut_and_hook_keys(project);
    }

    /// Takes in what `file`, a copy of the open show about to be written over, holds that is not
    /// known here.
    pub(super) fn take_in_file(&mut self, file: &Path) {
        if let Ok(mut show) = Project::load(file) {
            let mut found = show.take_private();
            // An address typed since is the newer one.
            found.homes.retain(|id, _| {
                let open = self.project.smart_home.target(id);
                open.is_some_and(|t| t.url.trim().is_empty())
            });
            self.here.absorb(found, false);
        }
    }

    /// True when only this user can read what is kept here, as far as can be told.
    #[must_use]
    pub fn here_is_private(&self) -> bool {
        let dir = self.here.dir.as_deref();
        dir.is_none_or(lumap_control::platform::folder_is_private)
    }

    /// Keeps what belongs to this computer from the settings folder `dir` from now on, for the
    /// show as it is open. A test gives each computer a folder of its own.
    pub fn use_this_computer_in(&mut self, dir: &Path) {
        self.here = Here::open(
            &mut self.project,
            self.path.as_deref(),
            Some(dir),
            self.cameras.scope(),
        );
    }

    /// The smart home target `id` as this computer calls it, with the address kept here and
    /// without its token.
    #[must_use]
    pub fn smart_home_target_here(&self, id: &str) -> Option<SmartHomeTarget> {
        let mut target = self.project.smart_home.target(id)?.clone();
        if target.url.trim().is_empty() {
            if let Some(home) = self.here.homes.get(id.trim()) {
                target.url.clone_from(home);
            }
        }
        Some(target)
    }

    /// `target` with this computer's token for its address, if it has one.
    #[must_use]
    pub fn with_token_here(&self, mut target: SmartHomeTarget) -> SmartHomeTarget {
        target.bearer_token = address_of(&target.url)
            .and_then(|a| self.here.book.token(&a).map(str::to_string))
            .unwrap_or_default();
        target
    }

    /// Before a target goes in the project: its token never does, and an address that says
    /// which home it is stays here.
    pub(super) fn split_private_target(&mut self, target: &mut SmartHomeTarget) {
        target.bearer_token.clear();
        let id = target.id.trim().to_string();
        // With an address in the show the one kept here is not used, but Undo may need it.
        if keeps_address_here(target) {
            self.here.set_home(id, std::mem::take(&mut target.url));
        }
    }

    /// Adds a target a person made with the card's own button: its address counts as typed.
    pub fn add_typed_smart_home_target(&mut self, target: SmartHomeTarget) -> Option<String> {
        let address = address_of(&target.url);
        let id = self.add_smart_home_target(target)?;
        self.here.typed_addresses.extend(address);
        Some(id)
    }

    /// What the card's fields say of a target ([`Self::smart_home_target_here`], edited). An
    /// address typed here counts as a yes to it once the field is left (`commit`), never letter
    /// by letter; a change of its name or kind does not.
    pub fn type_smart_home_target(&mut self, commit: bool, target: SmartHomeTarget) -> bool {
        let Some(before) = self.smart_home_target_here(&target.id) else {
            return false;
        };
        let (id, url) = (target.id.trim().to_string(), target.url.clone());
        let moved = before.url != url;
        if moved {
            let first = self.here.typing_address.entry(id.clone());
            let typed = first.or_insert((before.url, String::new()));
            typed.1.clone_from(&url);
            if url.trim().is_empty() && self.here.homes.remove(&id).is_some() {
                self.here.homes_cleared.insert(id.clone());
            }
            self.typing_an_address();
        }
        let changed = self.update_smart_home_target_live(commit, target);
        if moved {
            self.dirty = true;
        }
        if commit {
            let was = self.here.typing_address.remove(&id);
            let theirs = was.is_some_and(|(before, typed)| typed == url && before != url);
            if let Some(address) = address_of(&url).filter(|_| theirs) {
                self.grant_address(address);
            }
            self.keep_here();
        }
        changed || moved
    }

    /// A field with an address in it has the keyboard: no window opens over it.
    pub fn typing_an_address(&mut self) {
        self.here.typing_at = Some(Instant::now());
    }

    /// Says what is to be said of this computer's own settings on the status line: a call held
    /// during the show, once for each, or a file that could not be read.
    pub(super) fn say_held_call(&mut self) {
        self.here.hurry = self.show_mode;
        self.hear_passwords();
        // A yes to a camera taken back in another window stops the camera here too.
        let old = || self.here.is_old() && !self.show_addresses().is_empty();
        if self.here.unread || self.here.moving.is_some() || old() {
            self.here.read_again();
        }
        if let Some(why) = self.here.tell.take() {
            self.status = why;
        }
    }

    /// What to ask the person now: nothing during a show, nor after they asked to be asked
    /// later (until a new call is held).
    #[must_use]
    pub fn here_questions(&self) -> Questions {
        let typing = self
            .here
            .typing_at
            .is_some_and(|at| at.elapsed() < STILL_TYPING);
        if self.show_mode || self.here.later || typing {
            return Questions::default();
        }
        self.unanswered()
    }

    /// Everything about the open show nobody has answered, whether or not now is the time.
    #[must_use]
    pub fn unanswered(&self) -> Questions {
        Questions {
            tokens: self
                .here
                .tokens
                .iter()
                .map(|t| AskedToken {
                    key: token_key(t),
                    name: t.name.clone(),
                    address: t.address.clone(),
                    replaces: self.here.book.token(&t.address).is_some(),
                    in_clear: travels_in_clear(&t.address),
                })
                .collect(),
            safety: self.here.safety_asked(),
            calls: self
                .show_calls()
                .into_iter()
                .filter(|c| c.say == Say::Unanswered)
                .take(MOST_ASKED)
                .collect(),
            addresses: self
                .show_addresses()
                .into_iter()
                .filter(|a| a.say == Say::Unanswered)
                .take(MOST_ASKED)
                .collect(),
        }
    }

    /// The line of the check before going live while something waits: it is not asked in a show.
    #[must_use]
    pub fn preflight_here(&self) -> Option<Check> {
        let n = {
            let asked = self.unanswered();
            asked.calls.len()
                + asked.addresses.len()
                + asked.tokens.len()
                + usize::from(!asked.safety.is_empty())
        };
        (n > 0).then(|| Check {
            ok: false,
            text: format!(
                "This show waits for your say on {n} {}: they stay off during the show",
                if n == 1 { "thing" } else { "things" }
            ),
            fix: Some(Fix::AnswerNow),
        })
    }

    /// After a start straight into the show: a notice that stays, when something waits.
    pub fn tell_what_waits_live(&mut self) {
        if self.show_mode && !self.unanswered().is_empty() {
            let what = self.what_waits_live();
            self.problem(what);
        }
    }

    /// [`WAITS_LIVE`], naming the cameras that wait, which leave a gap on the wall. Never their
    /// addresses: the room may read it.
    fn what_waits_live(&self) -> String {
        let asked = self.unanswered().addresses;
        let named: Vec<&str> = asked.iter().take(3).map(|a| a.does.as_str()).collect();
        if named.is_empty() {
            return WAITS_LIVE.to_string();
        }
        let more = if asked.len() > named.len() {
            ", and more"
        } else {
            ""
        };
        format!("{WAITS_LIVE} Not done yet: {}{more}.", named.join("; "))
    }

    /// Asks again what is still unanswered: the person pressed *Answer now*.
    pub fn ask_here_now(&mut self) {
        self.here.later = false;
    }

    /// The person's answers to everything in `asked` at once: yes to what `yes` holds (a token's
    /// key, a call's or an address's key, [`SAFETY`] for the list), no to the rest. False when
    /// they could not be written: they count until this show is closed.
    pub fn answer_here(&mut self, asked: &Questions, yes: &BTreeSet<String>) -> bool {
        // As asked about: an answer in another window does not take one from this answer.
        let offered = self.here.tokens.clone();
        for c in asked.calls.iter().filter(|c| !yes.contains(&c.key)) {
            self.here.typed.remove(&c.key);
        }
        if !asked.calls.is_empty() {
            let (calls, yes) = (asked.calls.clone(), yes.clone());
            self.here.answer_show(move |s| {
                for c in &calls {
                    if yes.contains(&c.key) {
                        s.refused.remove(&c.key);
                        s.addresses.insert(c.address.clone());
                        s.calls.insert(c.key.clone());
                    } else {
                        s.refused.insert(c.key.clone());
                    }
                }
            });
        }
        self.answer_asked_addresses(&asked.addresses, yes);
        let mut taken: BTreeSet<&str> = BTreeSet::new();
        for token in &asked.tokens {
            let keep = yes.contains(&token.key);
            // One address has one token: a second yes for it stays a question.
            if keep && !taken.insert(&token.address) {
                continue;
            }
            if let Some(t) = offered.iter().find(|t| token_key(t) == token.key) {
                self.take_token_answer(t.clone(), keep);
            }
        }
        if !asked.safety.is_empty() {
            self.take_safety_answer(yes.contains(SAFETY));
        }
        let kept = self.answers_kept();
        if kept {
            self.status =
                "Your answers are kept on this computer. Change them under Smart Home & Webhooks."
                    .into();
        }
        kept
    }

    /// The person asked to be asked later.
    pub fn ask_here_later(&mut self) {
        self.here.later = true;
    }

    /// The person's own yes to `call`, for this show on this computer. False when it counts only
    /// until this show is closed.
    pub fn allow_call(&mut self, call: &ShowCall) -> bool {
        let call = call.clone();
        self.here.answer_show(move |s| {
            s.refused.remove(&call.key);
            s.addresses.insert(call.address.clone());
            s.calls.insert(call.key.clone());
        });
        self.answers_kept()
    }

    /// The person's own no to `call`, or taking a yes back. It is not asked about again. False
    /// as for [`Self::allow_call`].
    pub fn refuse_call(&mut self, call: &ShowCall) -> bool {
        self.here.typed.remove(&call.key);
        let key = call.key.clone();
        self.here.answer_show(move |s| {
            s.calls.remove(&key);
            s.refused.insert(key.clone());
        });
        self.answers_kept()
    }

    /// The person's answer about the token asked about under `key`. A yes takes the place of any
    /// other token for its address; a no deletes it from this computer.
    pub fn answer_token(&mut self, key: &str, keep: bool) -> bool {
        let token = self.here.tokens.iter().find(|t| token_key(t) == key);
        let Some(token) = token.cloned() else {
            return false;
        };
        self.take_token_answer(token, keep);
        self.answers_kept()
    }

    fn take_token_answer(&mut self, token: OfferedToken, keep: bool) {
        let key = token_key(&token);
        if keep {
            // Kept for good first: should the next step fail it is asked about again, not lost.
            self.here.answer(move |c| {
                c.tokens.insert(token.address.clone(), token.token.clone());
            });
        }
        let answered = key.clone();
        self.here.answer_show(move |s| {
            s.tokens_offered.retain(|t| token_key(t) != answered);
            if keep {
                s.tokens_refused.remove(&answered);
            } else {
                s.tokens_refused.insert(answered.clone());
            }
        });
        self.here.tokens.retain(|t| token_key(t) != key);
    }

    /// The person's answer about the safety alert sources the show and the room file listed.
    pub fn answer_safety(&mut self, keep: bool) -> bool {
        self.take_safety_answer(keep);
        self.answers_kept()
    }

    fn take_safety_answer(&mut self, keep: bool) {
        // Only what was asked about is answered: what another window found since is still asked.
        let asked = Arc::new(self.here.safety_asked());
        let shows = !self.here.offered.is_empty();
        if keep {
            let names = Arc::clone(&asked);
            self.here.answer(move |c| {
                for name in names.iter() {
                    if !store::listed(&c.safety_sources, name) {
                        c.safety_sources.push(name.clone());
                    }
                }
            });
        }
        let answered = Arc::clone(&asked);
        self.here.answer_show(move |s| {
            s.safety_offered.retain(|n| !store::listed(&answered, n));
            s.safety_answered |= shows;
        });
        self.here.answer(move |c| {
            if let Some(room) = c.shows.get_mut(ROOM) {
                room.safety_answered |= !room.safety_offered.is_empty();
                room.safety_offered.retain(|n| !store::listed(&asked, n));
            }
        });
        self.here.offered.clear();
    }

    /// Keeps `token` on this computer for the address of the target `id`, which the person at
    /// this computer pasted it for: that is a yes to the address too.
    pub fn keep_smart_home_token(&mut self, id: &str, token: &str) -> bool {
        let token = token.trim().to_string();
        let address = self
            .smart_home_target_here(id)
            .and_then(|t| address_of(&t.url));
        let Some(address) = address else {
            self.status = "Type the address first: a token is kept for one address only.".into();
            return false;
        };
        if token.is_empty() || token.chars().any(char::is_control) {
            self.status = "That is not an access token: copy it again from Home Assistant.".into();
            return false;
        }
        let done = self
            .here
            .change(|c| c.tokens.extend([(address.clone(), token)]));
        if !self.told(done) {
            return false;
        }
        // The one the show's file held for that address is no longer wanted.
        let older = self.here.tokens.iter().filter(|t| t.address == address);
        for key in older.map(token_key).collect::<Vec<_>>() {
            self.answer_token(&key, false);
        }
        self.grant_address(address);
        self.keep_here()
    }

    /// Takes the token for the address of the target `id` off this computer.
    pub fn forget_smart_home_token(&mut self, id: &str) -> bool {
        let address = self
            .smart_home_target_here(id)
            .and_then(|t| address_of(&t.url));
        let Some(address) = address else {
            return false;
        };
        let done = self.here.change(|c| c.tokens.retain(|a, _| *a != address));
        self.told(done)
    }

    /// The apps and topics whose notifications are safety alerts on this computer.
    #[must_use]
    pub fn safety_sources(&self) -> &[String] {
        match &self.here.typing {
            Some((_, list)) => list,
            None => &self.here.book.safety_sources,
        }
    }

    /// Keeps that a person here put a window of the program `app` on the wall as the source
    /// `id`, a web page of lumap's own or not. What the lab shares is not a person's.
    pub(super) fn remember_shared(&mut self, id: &str, app: &str, page: bool) {
        let shared = SharedHere {
            app: app.to_string(),
            page,
        };
        let known = self.here.show().windows.get(id) == Some(&shared);
        if known || app.is_empty() || self.window_remote.lab_hands {
            return;
        }
        self.here.hurry = self.show_mode;
        let id = id.to_string();
        let done = self.here.change_show(|show| {
            show.windows.insert(id, shared);
        });
        // Nothing is lost now: the next opening asks which window it was.
        if let Err(why) = done {
            log::warn!("a shared window is not remembered: {why}");
        }
    }

    /// What is kept of the source `id`, when it is still the program that was shared here.
    pub(super) fn shared_here(&self, id: &str, app: &str) -> Option<&SharedHere> {
        let shared = self.here.show().windows.get(id)?;
        (!app.is_empty() && shared.app.eq_ignore_ascii_case(app)).then_some(shared)
    }

    /// Re-attaches this computer's room shortcut keys and inbound webhook secrets to `project`
    /// in memory (they are never written back to the `.lumap.toml` file).
    pub(super) fn apply_local_shortcut_and_hook_keys(&self, project: &mut Project) {
        let show = self.here.show();
        if !show.hook_secrets.is_empty() {
            for hook in &mut project.smart_home.inbound_hooks {
                if hook.secret.is_empty() {
                    if let Some(sec) = show.hook_secrets.get(hook.id.trim()) {
                        hook.secret.clone_from(sec);
                    }
                }
            }
        }
    }

    /// Returns the room shortcut secret kept on this computer for `id`, if any.
    pub(super) fn shortcut_key(&self, id: &str) -> Option<String> {
        self.here.show().shortcut_keys.get(id).cloned()
    }

    /// Saves a room shortcut's secret key on this computer only.
    pub(super) fn remember_shortcut_key(&mut self, id: &str, secret: &str) {
        let (id, secret) = (id.to_string(), secret.to_string());
        if let Err(why) = self.here.change_show(|show| {
            if secret.is_empty() {
                show.shortcut_keys.remove(&id);
            } else {
                show.shortcut_keys.insert(id, secret);
            }
        }) {
            log::warn!("room shortcut key was not saved on this computer: {why}");
        }
    }

    /// Saves an inbound webhook's secret on this computer only.
    pub(super) fn remember_hook_secret(&mut self, id: &str, secret: &str) {
        let (id, secret) = (id.trim().to_string(), secret.trim().to_string());
        if id.is_empty() {
            return;
        }
        if let Err(why) = self.here.change_show(|show| {
            if secret.is_empty() {
                show.hook_secrets.remove(&id);
            } else {
                show.hook_secrets.insert(id, secret);
            }
        }) {
            log::warn!("webhook secret was not saved on this computer: {why}");
        }
    }

    /// Persisted phone remote, notify-only, and MCP keys on this computer, if any.
    pub(super) fn saved_remote_keys(
        &self,
    ) -> Option<lumap_control::web::auth::PersistedRemoteKeys> {
        self.here.remote_keys()
    }

    /// Persists the phone remote, notify-only, and MCP keys on this computer.
    pub(super) fn save_remote_keys(&mut self, keys: lumap_control::web::auth::PersistedRemoteKeys) {
        if let Err(why) = self.here.change(|book| {
            book.remote_keys = Some(keys);
        }) {
            log::warn!("remote keys were not saved on this computer: {why}");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "private_here_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "private_here/keys_tests.rs"]
mod keys_tests;
