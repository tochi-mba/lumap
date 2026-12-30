//! Keeping what belongs to this computer on its disk, beside other windows that do the same.
//!
//! Two windows may have one show open. So nothing here writes what this window believes the file
//! to say: each change is put on the file as it is at that moment ([`Mine::put_on`]), and only
//! ever adds to it. Something goes from the file when a person answers about it, or when the show
//! that needed it is saved without it. And "it is kept" always means the disk was looked at.

use super::{
    one_line, token_key, Answer, Here, Say, Settled, DRAFT, LONGEST_NAME, LONGEST_TOKEN,
    MOST_OFFERED, ONLY_NOW, READ_AGAIN, ROOM, TOKEN_IN_FILE, UNREAD,
};
use crate::consents::show_key;
use crate::state::Editor;
use crate::this_computer::{OfferedToken, ShowHere, ThisComputer, NOT_NOW};
use lumap_control::webhook::address_of;
use lumap_core::private_parts::PrivateParts;
use lumap_core::project::Project;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// True when `name` is on `list`, however it is written.
pub(super) fn listed(list: &[String], name: &str) -> bool {
    list.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// What this window holds for a show, to be put on what the file says of it.
#[derive(Clone, Default)]
struct Mine {
    /// All that is kept for a show with no file yet.
    unsaved: ShowHere,
    /// The home addresses of the show's targets, by id.
    homes: BTreeMap<String, String>,
    /// Those of them typed or read here since they were last kept: they replace the file's.
    changed: BTreeSet<String>,
    addresses: BTreeSet<String>,
    calls: BTreeSet<String>,
    tokens: Vec<OfferedToken>,
    offered: Vec<String>,
}

impl Mine {
    /// Puts it on what `book` keeps under `key`. Nothing another window kept there goes.
    fn put_on(&self, book: &mut ThisComputer, key: &str) {
        let mut show = book.shows.remove(key).unwrap_or_default();
        self.put_on_show(&mut show, &book.tokens, &book.safety_sources);
        book.shows.insert(key.to_string(), show);
    }

    /// [`Self::put_on`], where this computer has `tokens` and `safety` already.
    fn put_on_show(
        &self,
        show: &mut ShowHere,
        tokens: &BTreeMap<String, String>,
        safety: &[String],
    ) {
        let unsaved = &self.unsaved;
        show.homes.extend(unsaved.homes.clone());
        show.addresses.extend(unsaved.addresses.iter().cloned());
        show.calls.retain(|key| !unsaved.refused.contains(key));
        show.refused.extend(unsaved.refused.iter().cloned());
        for key in unsaved.calls.iter().chain(&self.calls) {
            show.refused.remove(key);
            show.calls.insert(key.clone());
        }
        show.tokens_refused
            .extend(unsaved.tokens_refused.iter().cloned());
        show.safety_answered |= unsaved.safety_answered;
        show.windows.extend(unsaved.windows.clone());
        for (id, url) in &self.homes {
            if self.changed.contains(id) {
                show.homes.insert(id.clone(), url.clone());
            } else {
                show.homes.entry(id.clone()).or_insert_with(|| url.clone());
            }
        }
        show.addresses.extend(self.addresses.iter().cloned());
        for token in &self.tokens {
            let there = |t: &OfferedToken| (&t.address, &t.token) == (&token.address, &token.token);
            if !show.tokens_offered.iter().any(there) {
                show.tokens_offered.push(token.clone());
            }
        }
        // Answered, here or in another window: no longer a question.
        let refused = &show.tokens_refused;
        show.tokens_offered.retain(|t| {
            tokens.get(&t.address) != Some(&t.token) && !refused.contains(&token_key(t))
        });
        if !show.safety_answered {
            for name in &self.offered {
                if !listed(safety, name) && !listed(&show.safety_offered, name) {
                    show.safety_offered.push(name.clone());
                }
            }
        }
    }
}

/// Makes of the list `now` what the person made of `before`, so a name another window added
/// meanwhile stays.
fn change_list(now: &mut Vec<String>, before: &[String], list: &[String]) {
    if now.as_slice() == before {
        *now = list.to_vec();
        return;
    }
    now.retain(|n| listed(list, n) || !listed(before, n));
    for name in list {
        if !listed(before, name) && !listed(now, name) {
            now.push(name.clone());
        }
    }
}

impl Here {
    /// What this computer keeps for `project`, just read from `path`, taking out of it what
    /// belongs here. From here on only the addresses this computer allows are called for the
    /// cameras of `cameras_scope`, so this comes before anything of the show opens.
    pub(in crate::state) fn open(
        project: &mut Project,
        path: Option<&Path>,
        dir: Option<&Path>,
        cameras_scope: u64,
    ) -> Self {
        let mut here = Self {
            cameras_scope,
            dir: dir.map(Path::to_path_buf),
            key: path.filter(|_| dir.is_some()).map(show_key),
            ..Self::default()
        };
        match dir.map(ThisComputer::open) {
            Some(Ok((book, trouble))) => {
                here.book = book;
                here.opening.extend(trouble);
            }
            Some(Err(why)) => {
                log::warn!("this computer's own settings could not be read: {why}");
                here.unread = true;
                here.opening.push(UNREAD.into());
            }
            None => {}
        }
        here.bring_back();
        here.absorb(project.take_private(), true);
        here.try_to_keep_offers();
        here.open_gate();
        here
    }

    /// Takes up what is kept for the open show.
    pub(super) fn bring_back(&mut self) {
        let kept = self.show().clone();
        self.homes.extend(kept.homes);
        for token in kept.tokens_offered {
            self.add_token(token);
        }
        self.add_offered(&kept.safety_offered);
    }

    pub(super) fn show(&self) -> &ShowHere {
        static NONE: std::sync::OnceLock<ShowHere> = std::sync::OnceLock::new();
        match &self.key {
            Some(key) => self
                .book
                .shows
                .get(key)
                .unwrap_or_else(|| NONE.get_or_init(ShowHere::default)),
            None => &self.unsaved,
        }
    }

    /// The home address of the target `id` is `url` from now on.
    pub(super) fn set_home(&mut self, id: String, url: String) {
        self.homes_cleared.remove(&id);
        if self.homes.get(&id) != Some(&url) {
            self.homes_changed.insert(id.clone());
            self.homes.insert(id, url);
        }
    }

    /// Takes in what a show's file held. `newest` is false for a file older than what is open:
    /// its home addresses only fill gaps.
    pub(super) fn absorb(&mut self, found: PrivateParts, newest: bool) {
        self.file_holds |= !found.is_empty();
        if newest && !found.tokens.is_empty() {
            self.opening.push(TOKEN_IN_FILE.into());
        }
        for (id, url) in found.homes {
            if newest || !self.homes.contains_key(&id) {
                self.set_home(id, url);
            }
        }
        for token in found.tokens {
            // One for an address that makes no sense is offered too: it may be all there is.
            let address = address_of(&token.url).unwrap_or_else(|| super::plain_name(&token.url));
            self.add_token(OfferedToken {
                name: super::plain_name(&token.name),
                address,
                token: token.token,
            });
        }
        if !self.show().safety_answered {
            self.add_offered(&found.safety_sources);
        }
        if newest && !found.shortcut_keys.is_empty() {
            self.opening.push(
                "This show's file held room shortcut keys, which lumap keeps on this computer \
                 now. Make a new link for each shortcut you want to use here."
                    .into(),
            );
        }
        if newest && !found.hook_secrets.is_empty() {
            self.opening.push(
                "This show's file held inbound webhook secrets, which lumap keeps on this \
                 computer now. Make a new secret for each webhook you want to use here."
                    .into(),
            );
        }
    }

    /// Writes down what is still to be answered, for a show just opened. What cannot be kept now
    /// is tried again before anything is written ([`Editor::settle_private`]).
    pub(super) fn try_to_keep_offers(&mut self) {
        if self.tokens.is_empty() && self.offered.is_empty() {
            return;
        }
        let mine = Mine {
            tokens: self.tokens.clone(),
            offered: self.offered.clone(),
            ..Mine::default()
        };
        if let Err(why) = self.keep(&mine) {
            log::warn!("what the show's file held is not kept yet: {why}");
        }
    }

    /// True while nobody has answered about `token`, as far as is known here.
    fn is_open(&self, token: &OfferedToken) -> bool {
        self.book.token(&token.address) != Some(token.token.as_str())
            && !self.show().tokens_refused.contains(&token_key(token))
    }

    fn add_token(&mut self, token: OfferedToken) {
        let known = self
            .tokens
            .iter()
            .any(|t| (&t.address, &t.token) == (&token.address, &token.token));
        if !known
            && self.is_open(&token)
            && token.token.len() <= LONGEST_TOKEN
            && self.tokens.len() < MOST_OFFERED
        {
            self.tokens.push(token);
        }
    }

    fn add_offered(&mut self, names: &[String]) {
        for name in names.iter().map(|n| one_line(n)) {
            if self.new_source(&name, &self.offered) && self.offered.len() < MOST_OFFERED {
                self.offered.push(name);
            }
        }
    }

    /// True when `name` is on neither this computer's list nor `list`.
    fn new_source(&self, name: &str, list: &[String]) -> bool {
        !name.is_empty()
            && name.len() <= LONGEST_NAME
            && !listed(&self.book.safety_sources, name)
            && !listed(list, name)
    }

    /// Returns the persisted phone remote, notify-only, and MCP keys, if any.
    pub(super) fn remote_keys(&self) -> Option<lumap_control::web::auth::PersistedRemoteKeys> {
        self.book.remote_keys.clone()
    }

    /// Takes `book`, just read or written, as what the file says. What was answered in another
    /// window is no question here any more.
    fn adopt(&mut self, book: ThisComputer) {
        self.book = book;
        self.put_unkept();
        let mut tokens = std::mem::take(&mut self.tokens);
        tokens.retain(|t| self.is_open(t));
        self.tokens = tokens;
        let mut offered = std::mem::take(&mut self.offered);
        let show = self.show();
        offered.retain(|name| {
            !listed(&self.book.safety_sources, name)
                && (!show.safety_answered || listed(&show.safety_offered, name))
        });
        self.offered = offered;
        self.open_gate();
    }

    /// Puts the answers that could not be written on what was read of the file.
    fn put_unkept(&mut self) {
        for answer in &self.unkept {
            answer(&mut self.book);
        }
    }

    /// Takes the person's answer `change`. One that cannot be written counts all the same for as
    /// long as this show is open, and is written with the next change that can be: then
    /// [`Editor::answers_kept`] says so. `change` says what is so from now on, however often it is
    /// made.
    pub(super) fn answer(&mut self, change: impl Fn(&mut ThisComputer) + Send + Sync + 'static) {
        let answer: Answer = Arc::new(change);
        let now = Arc::clone(&answer);
        // One wait for the file is enough: what failed a moment ago would wait again.
        let hurry = self.hurry;
        self.hurry |= self.not_kept;
        let done = self.change(move |c| now(c));
        self.hurry = hurry;
        if let Err(why) = done {
            log::warn!("an answer counts until this show is closed: {why}");
            self.not_kept = true;
            self.unkept.push(answer);
            self.adopt(self.book.clone());
        }
    }

    /// [`Self::answer`] about the open show alone.
    pub(super) fn answer_show(&mut self, change: impl Fn(&mut ShowHere) + Send + Sync + 'static) {
        match self.key.clone() {
            Some(key) => self.answer(move |c| change(c.shows.entry(key.clone()).or_default())),
            None => change(&mut self.unsaved),
        }
    }

    /// Puts `mine` on what is kept for the open show.
    fn keep(&mut self, mine: &Mine) -> Result<(), String> {
        if let Some(key) = self.key.clone() {
            return self.keep_under(&key, mine);
        }
        mine.put_on_show(
            &mut self.unsaved,
            &self.book.tokens,
            &self.book.safety_sources,
        );
        Ok(())
    }

    /// Puts `mine` on what the file keeps under `key`. `Ok` only when the file on the disk holds
    /// it, whatever was read of it before.
    fn keep_under(&mut self, key: &str, mine: &Mine) -> Result<(), String> {
        if self.unread {
            self.finish_reading();
        }
        if self.on_disk_already(key, mine) {
            return Ok(());
        }
        let (key, mine) = (key.to_string(), mine.clone());
        self.change(move |c| mine.put_on(c, &key))
    }

    /// True when the disk holds `mine` under `key` now, and everything else read of the file, or
    /// there is nothing to hold.
    fn on_disk_already(&mut self, key: &str, mine: &Mine) -> bool {
        if self.moving.is_some() || !self.unkept.is_empty() {
            return false;
        }
        let Some(dir) = self.dir.as_deref() else {
            return false;
        };
        let now = match ThisComputer::on_disk(dir) {
            Some(now) => now,
            None if self.book == ThisComputer::default() => ThisComputer::default(),
            None => return false,
        };
        let mut want = now.clone();
        mine.put_on(&mut want, key);
        want.drop_empty();
        if want != now {
            return false;
        }
        self.adopt(now);
        true
    }

    /// Changes the file, or only what is held here when there is no settings folder.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut ThisComputer)) -> Result<(), String> {
        if self.unread {
            self.finish_reading();
            if self.unread {
                return Err(NOT_NOW.into());
            }
        }
        let Some(dir) = &self.dir else {
            change(&mut self.book);
            return Ok(());
        };
        // Never a stop in the picture of a running show.
        let wait = if self.hurry {
            Duration::ZERO
        } else {
            crate::consents::LOCK_WAIT
        };
        let moved = self.key.clone().zip(self.moving.clone());
        let unkept = self.unkept.clone();
        let (book, said) = ThisComputer::change_from(dir, &self.book, wait, |c| {
            c.shows.extend(moved);
            for answer in &unkept {
                answer(c);
            }
            change(c);
        })?;
        self.moving = None;
        self.unkept.clear();
        self.adopt(book);
        self.tell = said.or(self.tell.take());
        self.read_at = Some(Instant::now());
        Ok(())
    }

    pub(super) fn change_show(&mut self, change: impl FnOnce(&mut ShowHere)) -> Result<(), String> {
        if let Some(key) = self.key.clone() {
            return self.change(|c| change(c.shows.entry(key).or_default()));
        }
        change(&mut self.unsaved);
        Ok(())
    }

    /// True when what was read of the file is old.
    pub(super) fn is_old(&self) -> bool {
        self.read_at.is_none_or(|at| at.elapsed() >= READ_AGAIN)
    }

    /// Reads the file again when what was read is old. What was read before stays when it cannot
    /// be read: a file held by another program for a moment never takes a yes, or the smoke
    /// alarm, out of a running show.
    pub(super) fn read_again(&mut self) {
        if !self.is_old() {
            return;
        }
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        if self.unread {
            self.finish_reading();
            return;
        }
        self.read_at = Some(Instant::now());
        if self.moving.is_some() {
            // Written before anything is read over it.
            if let Err(why) = self.change(|_| {}) {
                log::warn!("what is kept for the show is not under its new name yet: {why}");
            }
            return;
        }
        let mut book = self.book.clone();
        let said = book.refresh(dir);
        self.adopt(book);
        self.tell = said.or(self.tell.take());
    }

    /// The first reading of a file that could not be read when the show was opened: what is kept
    /// for the show comes up now, beside what the show's own file held.
    fn finish_reading(&mut self) {
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        self.read_at = Some(Instant::now());
        let Ok((book, said)) = ThisComputer::open(dir) else {
            return;
        };
        self.book = book;
        let moved = self.key.clone().zip(self.moving.clone());
        self.book.shows.extend(moved);
        self.put_unkept();
        self.tell = said.or(self.tell.take());
        self.unread = false;
        let homes = std::mem::take(&mut self.homes);
        let tokens = std::mem::take(&mut self.tokens);
        let offered = std::mem::take(&mut self.offered);
        self.bring_back();
        // What was typed or read since is the newer one.
        self.homes.extend(homes);
        for token in tokens {
            self.add_token(token);
        }
        if !self.show().safety_answered {
            self.add_offered(&offered);
        }
        self.open_gate();
    }

    pub(super) fn address_ok(&self, address: &str) -> bool {
        self.typed_addresses.contains(address) || self.show().addresses.contains(address)
    }

    /// What this computer says of the call kept under `key` to a target at `address`.
    pub(super) fn say(&self, address: &str, key: &str) -> Say {
        let show = self.show();
        let typed = self.typed.contains(key);
        if show.refused.contains(key) && !typed {
            return Say::No;
        }
        if self.address_ok(address) && (typed || show.calls.contains(key)) {
            Say::Yes
        } else {
            Say::Unanswered
        }
    }

    /// Everything still to be answered about safety alert sources: the show's, and the room
    /// file's that an older lumap wrote.
    pub(super) fn safety_asked(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let room = self.book.shows.get(ROOM).into_iter();
        for name in self
            .offered
            .iter()
            .chain(room.flat_map(|r| &r.safety_offered))
        {
            if self.new_source(name, &out) {
                out.push(name.clone());
            }
        }
        out
    }
}

impl Editor {
    /// Says why a change was not kept, when it was not.
    pub(super) fn told(&mut self, done: Result<(), String>) -> bool {
        match done {
            Ok(()) => true,
            Err(why) => {
                self.status = why;
                false
            }
        }
    }

    /// True when the answers given since this was asked last are on this computer's disk. When
    /// they are not the status line says how long they count.
    pub(in crate::state) fn answers_kept(&mut self) -> bool {
        let kept = !std::mem::take(&mut self.here.not_kept);
        if !kept {
            self.status = ONLY_NOW.into();
        }
        kept
    }

    /// What this window holds for the open show.
    fn mine(&self) -> Mine {
        let typed = &self.here.typed_addresses;
        let targets = self.project.smart_home.targets.iter();
        let unsaved = match &self.here.key {
            Some(_) => ShowHere::default(),
            None => self.here.unsaved.clone(),
        };
        Mine {
            unsaved,
            homes: self.homes_in_use(),
            changed: self.here.homes_changed.clone(),
            addresses: targets
                .filter_map(|t| address_of(&self.smart_home_target_here(&t.id)?.url))
                .filter(|a| typed.contains(a))
                .collect(),
            calls: self
                .show_calls()
                .into_iter()
                .map(|c| c.key)
                .filter(|key| self.here.typed.contains(key))
                .collect(),
            tokens: self.here.tokens.clone(),
            offered: self.here.offered.clone(),
        }
    }

    /// The home addresses the show still needs: those of its targets that name none themselves.
    fn homes_in_use(&self) -> BTreeMap<String, String> {
        let needs = |id: &str| {
            let target = self.project.smart_home.target(id);
            target.is_some_and(|t| t.url.trim().is_empty())
        };
        let homes = self.here.homes.iter().filter(|(id, _)| needs(id));
        homes.map(|(id, url)| (id.clone(), url.clone())).collect()
    }

    /// Keeps the home addresses and what was typed here for the open show. What is kept counts
    /// as the file's from then on, so another window's *Stop allowing* holds here too.
    pub(super) fn keep_here(&mut self) -> bool {
        let mine = self.mine();
        let done = self.here.keep(&mine);
        let kept = self.told(done);
        if kept {
            let here = &mut self.here;
            here.typed.retain(|key| !mine.calls.contains(key));
            here.typed_addresses.retain(|a| !mine.addresses.contains(a));
            here.homes_changed.retain(|id| !mine.homes.contains_key(id));
        }
        kept
    }

    /// Before the open show is written anywhere: what was typed is kept, and what a file may
    /// hold that belongs here is put on this computer's disk first. The caller writes nothing
    /// unless the result is `safe`. A show with no file yet has it kept beside its draft.
    pub(in crate::state) fn settle_private(&mut self) -> Settled {
        self.here.hurry = self.show_mode;
        // Whatever put something private back in the project (a change made as data by an
        // assistant's undo) is moved here.
        let found = self.project.take_private();
        self.here.absorb(found, true);
        self.here.opening.clear();
        let typed = self.keep_typed_safety_sources();
        // One wait for the file is enough: what failed above would wait again.
        self.here.hurry |= !typed;
        let mut stored = self.keep_here();
        if stored && self.here.key.is_none() && self.here.dir.is_some() {
            let mine = self.mine();
            let done = self.here.keep_under(DRAFT, &mine);
            stored = self.told(done);
        }
        self.here.hurry = self.show_mode;
        let waits = !self.homes_in_use().is_empty()
            || !self.here.tokens.is_empty()
            || !self.here.offered.is_empty();
        let safe = if self.here.dir.is_some() {
            stored || !(waits || self.here.file_holds)
        } else {
            // Held in memory only: what a person said yes to would go with this window.
            let book = &self.here.book;
            let yes = !book.tokens.is_empty() || !book.safety_sources.is_empty();
            !(waits || self.here.file_holds && yes)
        };
        Settled {
            safe,
            kept: typed && stored,
        }
    }

    /// The show was saved to `path`: what is kept for it is under that name from now on, and an
    /// address it no longer needs goes. False when that is not on the disk yet: it counts here
    /// all the same and is tried again every few seconds.
    pub(in crate::state) fn here_saved_as(&mut self, path: &Path) -> bool {
        if self.here.dir.is_none() {
            return true;
        }
        self.here.hurry = self.show_mode;
        self.here.file_holds = false;
        let key = show_key(path);
        if self.here.key.as_ref() == Some(&key) {
            self.drop_unneeded_homes();
            return true;
        }
        let mut entry = self.here.show().clone();
        entry.homes = self.homes_in_use();
        self.here.homes_cleared.clear();
        // Only now, with the file written: until then the name's entry was another show's.
        self.here.book.shows.insert(key.clone(), entry.clone());
        self.here.moving = Some(entry);
        let had_none = self.here.key.replace(key).is_none();
        let done = self.here.change(|_| {});
        let kept = self.told(done);
        if had_none && kept {
            self.here.unsaved = ShowHere::default();
            self.here_draft_gone();
        }
        kept
    }

    /// The show was saved without a target this window knew the home address of, or with
    /// another address for it: that address goes. One another window added stays.
    fn drop_unneeded_homes(&mut self) {
        let needed = self.homes_in_use();
        let gone: BTreeSet<String> = self
            .here
            .show()
            .homes
            .keys()
            .filter(|id| !needed.contains_key(*id))
            .filter(|id| self.here.homes.contains_key(*id) || self.here.homes_cleared.contains(*id))
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        let done = self
            .here
            .change_show(|s| s.homes.retain(|id, _| !gone.contains(id)));
        match done {
            Ok(()) => self.here.homes_cleared.clear(),
            Err(why) => log::warn!("an address the show no longer needs is still kept: {why}"),
        }
    }

    /// The draft of a show never saved is gone: so is what was kept beside it. While there is a
    /// draft it is another window's, and so is that.
    pub(in crate::state) fn here_draft_gone(&mut self) {
        let another = crate::autosave::draft_autosave_path().is_some_and(|p| p.is_file());
        if !another && self.here.book.shows.contains_key(DRAFT) {
            let done = self.here.change(|c| c.shows.retain(|key, _| key != DRAFT));
            if let Err(why) = done {
                log::warn!("what was kept beside the draft is still there: {why}");
            }
        }
    }

    /// Keeps the safety alert sources an older lumap wrote in the room file until the person
    /// answers. False when they are not on this computer's disk yet: the room file must not be
    /// written without them.
    pub(in crate::state) fn offer_safety_sources(&mut self, names: &[String]) -> bool {
        let offered: Vec<String> = names
            .iter()
            .map(|n| one_line(n))
            .filter(|n| !n.is_empty() && n.len() <= LONGEST_NAME)
            .take(MOST_OFFERED)
            .collect();
        if offered.is_empty() {
            return true;
        }
        let mine = Mine {
            offered,
            ..Mine::default()
        };
        let done = self.here.keep_under(ROOM, &mine);
        self.told(done) && self.here.dir.is_some()
    }

    /// The list as it is being typed: it counts at once and is kept by
    /// [`Self::keep_typed_safety_sources`].
    pub fn type_safety_sources(&mut self, list: Vec<String>) {
        let before = match self.here.typing.take() {
            Some((before, _)) => before,
            None => self.here.book.safety_sources.clone(),
        };
        self.here.typing = Some((before, list));
    }

    /// Keeps the list that was typed. It goes on counting, and is tried again, when it cannot
    /// be kept now.
    pub fn keep_typed_safety_sources(&mut self) -> bool {
        let Some((before, list)) = self.here.typing.clone() else {
            return true;
        };
        let done = self
            .here
            .change(|c| change_list(&mut c.safety_sources, &before, &list));
        let kept = self.told(done);
        if kept {
            self.here.typing = None;
        }
        kept
    }

    /// Makes `list` this computer's safety alert sources.
    pub fn set_safety_sources(&mut self, list: &[String]) -> bool {
        self.here.typing = None;
        let before = self.here.book.safety_sources.clone();
        let done = self
            .here
            .change(|c| change_list(&mut c.safety_sources, &before, list));
        self.told(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_changed_here_keeps_what_another_window_added() {
        let names = |list: &[&str]| {
            let owned = list.iter().map(|n| (*n).to_string());
            owned.collect::<Vec<String>>()
        };
        let before = names(&["Smoke alarm", "Bell"]);
        let mut now = names(&["Smoke alarm", "Bell", "Leak"]);
        change_list(&mut now, &before, &names(&["Smoke alarm", "Gas"]));
        assert_eq!(now, names(&["Smoke alarm", "Leak", "Gas"]));
        let mut same = before.clone();
        change_list(&mut same, &before, &names(&["Bell"]));
        assert_eq!(same, names(&["Bell"]));
    }
}
