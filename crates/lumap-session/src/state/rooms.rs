//! Rooms: the bedroom and the living room each keep their own ambient scene.
//!
//! A room has an id and a name. Its scene is kept in `<settings>/rooms/<id>/ambient-room.toml`
//! and a show names its room (`room = "<id>"`), so the scene only carries between shows of the
//! same room. `rooms.toml` in the rooms folder lists the rooms and says which one is here. The
//! single `ambient-room.toml` an older lumap kept beside the settings becomes the first room,
//! once, and stays where it was under another name.
//!
//! (A phone link's *Room* role and *Room Mode* are other things with the same word.)

use super::{Editor, Snapshot};
use crate::scan::folders::is_plain_name;
use crate::settings::write_whole_bytes;
use lumap_core::project::Project;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the first room is called until its person names it.
pub const FIRST_ROOM: &str = "My room";
/// Said when a room is to be made with no name.
pub const NO_NAME: &str = "Give the room a name, for example Living room";
const INDEX: &str = "rooms.toml";
/// Where a list of rooms that makes no sense is put before a new one is written.
const UNREADABLE_INDEX: &str = "rooms.unreadable.toml";
const SCENE: &str = "ambient-room.toml";
/// What the single room file of an older lumap is called once it has become the first room.
const BEFORE_ROOMS: &str = "ambient-room.before-rooms.toml";
/// What else lies beside a room's scene and goes with it.
const BESIDE: [&str; 2] = ["ambient-room.last.toml", "ambient-override.toml"];

/// A room lumap has been used in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    /// The folder its scene is kept in, and what a show names it by.
    pub id: String,
    /// What its person calls it.
    pub name: String,
}

/// The rooms of this computer as an editor knows them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomsHere {
    /// The folder the rooms are kept in; `None` keeps none (tests, the CLI).
    pub dir: Option<PathBuf>,
    /// The room the open show is in.
    pub room: Option<Room>,
    /// The open show has no room chosen: it is a file that names none while there are several,
    /// or it names one this computer does not know (a friend's). Its ambient scene goes to no
    /// room's file. `room` is then only the room lumap is in.
    pub waits: bool,
    /// The room was chosen by hand and the show is not saved since: undoing the choice makes
    /// the show wait again.
    pub chosen: bool,
    /// The new room that could not be made (its name, and why), for the sheet that asked.
    pub refused: Option<(String, String)>,
}

/// `rooms.toml`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    /// The room lumap was last used in.
    here: Option<String>,
    #[serde(rename = "room")]
    rooms: Vec<Room>,
    /// Why the list that is there could not be read: it is not written over.
    #[serde(skip)]
    refused: Option<String>,
    /// The list that is there makes no sense: it is set aside before one is written.
    #[serde(skip)]
    broken: bool,
}

/// Where the rooms are kept: `rooms` beside `settings.toml`.
#[must_use]
pub fn default_dir() -> PathBuf {
    crate::settings::settings_path()
        .and_then(|p| p.parent().map(|d| d.join("rooms")))
        .unwrap_or_else(|| PathBuf::from("rooms"))
}

/// Where the room `id` keeps its ambient scene.
#[must_use]
pub fn scene_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(id).join(SCENE)
}

/// The start of a room's id, from its name: lower-case letters and digits with single dashes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(48);
    match out.trim_end_matches('-') {
        "" => "room".into(),
        out => out.into(),
    }
}

/// How many letters and digits at the end of an id make it this room's alone.
const OWN: usize = 6;

/// The end of a new room's id, so that two computers never call two rooms the same: letters
/// and digits from the system's randomness (what seeds the standard library's hash maps),
/// mixed with this process, the time and a count.
fn own_letters() -> String {
    const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut n = RandomState::new().hash_one(crate::autosave::writer_id());
    let mut out = String::with_capacity(OWN);
    for _ in 0..OWN {
        out.push(char::from(LETTERS[(n % 36) as usize]));
        n /= 36;
    }
    out
}

/// The part of `id` that came from the room's name.
fn named_part(id: &str) -> &str {
    match id.rsplit_once('-') {
        Some((name, own)) if own.len() == OWN => name,
        _ => id,
    }
}

/// True for an id lumap could have made. A show file is not trusted to name a folder: anything
/// else (`../elsewhere`) is no room at all.
fn valid_id(id: &str) -> bool {
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    id.len() <= 64 && id.bytes().all(plain) && !id.starts_with('-') && is_plain_name(id)
}

/// A name for a room known only by its folder (the list of rooms was lost).
fn name_of(id: &str) -> String {
    let words = named_part(id).replace('-', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

impl Index {
    /// The list in `dir`, with every room folder that it does not name: a list that was lost
    /// or damaged loses names, never rooms.
    fn load(dir: &Path) -> Self {
        let mut index = match std::fs::read(dir.join(INDEX)) {
            Ok(bytes) => String::from_utf8(bytes)
                .ok()
                .and_then(|raw| toml::from_str::<Self>(&raw).ok())
                .unwrap_or_else(|| Self {
                    broken: true,
                    ..Self::default()
                }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => Self {
                refused: Some(e.to_string()),
                ..Self::default()
            },
        };
        index.rooms.retain(|r| valid_id(&r.id));
        let mut found: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|id| valid_id(id))
            .collect();
        found.sort();
        for id in found {
            if index.room(&id).is_none() {
                let name = name_of(&id);
                index.rooms.push(Room { id, name });
            }
        }
        index
    }

    fn save(&self, dir: &Path) -> Result<(), String> {
        if let Some(why) = &self.refused {
            return Err(why.clone());
        }
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        if self.broken {
            std::fs::rename(dir.join(INDEX), dir.join(UNREADABLE_INDEX))
                .map_err(|e| e.to_string())?;
        }
        crate::settings::write_whole(&dir.join(INDEX), &raw)
    }

    fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }

    fn named(&self, name: &str) -> Option<&Room> {
        let name = name.trim().to_lowercase();
        self.rooms.iter().find(|r| r.name.to_lowercase() == name)
    }

    /// A new room called `name`, with an id no other room has, here or on another computer.
    fn add(&mut self, name: &str) -> Room {
        let base = slug(name);
        let mut id = format!("{base}-{}", own_letters());
        while self.room(&id).is_some() {
            id = format!("{base}-{}", own_letters());
        }
        let room = Room {
            id,
            name: name.trim().to_string(),
        };
        self.rooms.push(room.clone());
        room
    }

    /// The room that is here, else the first, else a first room made now.
    fn room_here(&mut self) -> Room {
        let here = self.here.as_deref().and_then(|id| self.room(id));
        match here.or_else(|| self.rooms.first()) {
            Some(room) => room.clone(),
            None => self.add(FIRST_ROOM),
        }
    }
}

/// True when `home` holds a room's scene, or the last good copy of one. A folder without them
/// (made, and then the power went) holds nothing.
fn holds_scene(home: &Path) -> Result<bool, String> {
    for name in [SCENE, BESIDE[0]] {
        let file = home.join(name);
        if file
            .try_exists()
            .map_err(|e| format!("{}: {e}", file.display()))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A name no file has yet for an old room file in `beside`: one set aside is never written over.
fn free_name(beside: &Path) -> PathBuf {
    let mut path = beside.join(BEFORE_ROOMS);
    let mut n = 2;
    while path.symlink_metadata().is_ok() {
        path = beside.join(format!("ambient-room.before-rooms-{n}.toml"));
        n += 1;
    }
    path
}

/// The one-time move: the single room file an older lumap kept beside the settings becomes the
/// first room. Each step leaves something whole to start from, and a start that finds the move
/// half done finishes it:
///
/// 1. nothing is copied over a scene any room already has;
/// 2. the old file is copied into the first room's folder, whole or not at all (a folder an
///    earlier try left empty is used again, so its id stays);
/// 3. what lies beside it is copied where the room has none;
/// 4. only then is the old file renamed where it lies, to a name nothing has. It is never
///    deleted, and nothing in the rooms folder is.
///
/// An old file whose scene is not the first room's (an older lumap ran after the move) is not
/// used: the rooms stay as they are, and the name it was set aside under comes back to be said.
fn bring_old_file(dir: &Path) -> Result<Option<PathBuf>, String> {
    let Some(beside) = dir.parent() else {
        return Ok(None);
    };
    let old = beside.join(SCENE);
    // Looked at once: another lumap started in the same moment may move it at any time, and
    // then there is nothing left to do here.
    let read = match std::fs::read(&old) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        read => read,
    };
    // Rooms that cannot be looked at are not taken for no rooms.
    match std::fs::read_dir(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {e}", dir.display()));
        }
        _ => {}
    }
    let mut index = Index::load(dir);
    let mut kept = false;
    for room in &index.rooms {
        kept |= holds_scene(&dir.join(&room.id))?;
    }
    let bytes = match read {
        Ok(bytes) => bytes,
        Err(e) if kept => {
            log::warn!("rooms: {}: {e}", old.display());
            return Ok(None);
        }
        Err(e) => return Err(format!("{}: {e}", old.display())),
    };
    if !kept {
        let first = slug(FIRST_ROOM);
        let begun = index.rooms.iter().find(|r| named_part(&r.id) == first);
        let id = match begun {
            Some(room) => room.id.clone(),
            None => index.add(FIRST_ROOM).id,
        };
        write_whole_bytes(&scene_file(dir, &id), &bytes)?;
    }
    // The room it became, by what is in it: its id is not known beforehand.
    let holds_it =
        |r: &&Room| std::fs::read(scene_file(dir, &r.id)).is_ok_and(|there| there == bytes);
    let became = index.rooms.iter().find(holds_it);
    if let Some(room) = became {
        let home = dir.join(&room.id);
        for name in BESIDE {
            let (from, to) = (beside.join(name), home.join(name));
            if !from.is_file() || to.exists() {
                continue;
            }
            let copied = std::fs::read(&from)
                .map_err(|e| e.to_string())
                .and_then(|bytes| write_whole_bytes(&to, &bytes));
            if let Err(e) = copied {
                log::warn!("rooms: {}: {e}", from.display());
            }
        }
    }
    let aside = free_name(beside);
    if let Err(e) = std::fs::rename(&old, &aside) {
        // Tried again at the next start; the room is safe either way.
        log::warn!("rooms: the old room file stays as it is: {e}");
        return Ok(None);
    }
    Ok(became.is_none().then_some(aside))
}

impl Editor {
    /// Keeps the rooms of this computer in `dir` from now on, finds the room this show is in
    /// and takes that room's ambient scene into the show when it has none of its own (see
    /// [`Self::use_room_file`]). The app calls it once at start. The first time, the single room
    /// file of an older lumap (beside `dir`) becomes the first room.
    pub fn use_rooms(&mut self, dir: PathBuf) -> bool {
        let set_aside = match bring_old_file(&dir) {
            Ok(set_aside) => set_aside,
            Err(e) => {
                // Nothing is lost: the room stays in its old file, as before rooms, and the
                // move is tried again at the next start.
                log::warn!("rooms: {e}");
                let old = dir.with_file_name(SCENE);
                let taken = self.use_room_file(old);
                self.say_as_well(&format!(
                    "The room's ambient scene could not be moved to its room: {e}"
                ));
                return taken;
            }
        };
        let mut index = Index::load(&dir);
        let named = self.project.room.as_deref();
        let known = named.and_then(|id| index.room(id)).cloned();
        let room = known.unwrap_or_else(|| index.room_here());
        index.here = Some(room.id.clone());
        self.keep_rooms_list(&index, &dir);
        // The folder too: a list that is lost then loses the room's name, not the room.
        if let Err(e) = std::fs::create_dir_all(dir.join(&room.id)) {
            log::warn!("rooms: {}: {e}", dir.join(&room.id).display());
        }
        let file = scene_file(&dir, &room.id);
        self.rooms = RoomsHere {
            dir: Some(dir),
            room: Some(room),
            ..RoomsHere::default()
        };
        // Sees to a show that names a room this computer does not know.
        self.go_to_the_shows_room();
        let taken = !self.rooms.waits && self.use_room_file(file);
        self.wait_for_a_room();
        self.say_it_waits();
        if let Some(aside) = set_aside {
            self.say_as_well(&format!(
                "An older lumap left a room's scene beside the settings. Your rooms stay as they \
                 are, and that scene is kept as {}.",
                aside.display()
            ));
        }
        taken
    }

    /// Holds a show that may be another room's away from every room's file: one that has a file
    /// and names no room, when more than one room is known.
    fn wait_for_a_room(&mut self) {
        let named = self.project.room.as_deref().is_some_and(valid_id);
        let Some(dir) = self.rooms.dir.as_deref().filter(|_| !named) else {
            return;
        };
        if self.path.is_some() && Index::load(dir).rooms.len() > 1 {
            self.rooms.waits = true;
            self.room_file = None;
        }
    }

    /// Tells the person that this show waits for a room, and what ends it.
    pub(super) fn say_it_waits(&mut self) {
        if !self.rooms.waits {
            return;
        }
        let name = self.room().map(|r| r.name.clone()).unwrap_or_default();
        let says = if self.from_elsewhere() {
            format!(
                "This show is from a room this computer does not know, so no room is chosen and \
                 changes to its ambient scene are kept in the show only. To choose one: Menu > \
                 Put this show in {name}."
            )
        } else {
            format!(
                "This show names no room yet: changes to its ambient scene are not kept for \
                 {name} until you save it here."
            )
        };
        self.say_as_well(&says);
    }

    /// True when this show names a room this computer does not know: saving it keeps that name,
    /// and only [`Self::put_show_in`] gives it a room here.
    pub(super) fn from_elsewhere(&self) -> bool {
        let named = self.project.room.as_deref().filter(|id| valid_id(id));
        self.rooms.waits && named.is_some_and(|id| self.room().is_none_or(|r| r.id != id))
    }

    /// The person's choice for a show with no room chosen: it is in the known room `id` from
    /// now on, takes that room's scene in when it has none, and its changes are kept there.
    /// False for a room this computer does not know, and during a live show.
    pub fn put_show_in(&mut self, id: &str) -> bool {
        let Some(dir) = self.rooms.dir.as_deref().filter(|_| !self.show_mode) else {
            return false;
        };
        let Some(room) = Index::load(dir).room(id).cloned() else {
            return false;
        };
        self.stop_trying();
        let before = Arc::new(self.project.clone());
        self.project.room = Some(room.id);
        self.go_to_the_shows_room();
        self.rooms.chosen = true;
        self.status.clear();
        if let Some(file) = self.scene_here() {
            self.use_room_file(file);
        }
        // The choice and the scene that came in with it are one step to undo.
        self.history.commit();
        self.history.push_applied(
            Some(format!("Put this show in {}", room.name)),
            Box::new(Snapshot {
                before,
                after: Arc::new(self.project.clone()),
            }),
        );
        self.history.commit();
        self.dirty = true;
        self.say_as_well(&format!("This show is in {} now.", room.name));
        true
    }

    /// The scene file of the room this show is in.
    pub(super) fn scene_here(&self) -> Option<PathBuf> {
        Some(scene_file(self.rooms.dir.as_deref()?, &self.room()?.id))
    }

    /// Goes to the room the show names, when it names one: its file is the one written from
    /// now on. One this computer does not know is never made from a show's word: the show then
    /// has no room chosen, and writes no room's file. Nothing is read.
    pub(super) fn go_to_the_shows_room(&mut self) {
        let Some(dir) = self.rooms.dir.clone() else {
            return;
        };
        let Some(id) = self.project.room.clone().filter(|id| valid_id(id)) else {
            return;
        };
        if self.room().is_some_and(|r| r.id == id) {
            if std::mem::take(&mut self.rooms.waits) {
                self.room_file = self.scene_here();
            }
            return;
        }
        let mut index = Index::load(&dir);
        let Some(room) = index.room(&id).cloned() else {
            self.rooms.waits = true;
            self.room_file = None;
            return;
        };
        index.here = Some(room.id.clone());
        self.keep_rooms_list(&index, &dir);
        self.room_file = Some(scene_file(&dir, &room.id));
        self.rooms.room = Some(room);
        self.rooms.waits = false;
    }

    /// A draft brought back, an earlier version put back or an undo may be another room's than
    /// `prev` was: its changes then go to that room's file, never to the one that was open.
    pub(super) fn follow_the_shows_room(&mut self, prev: &Project) {
        if prev.room == self.project.room {
            return;
        }
        let was = self.rooms.room.clone();
        let waited = self.rooms.waits;
        self.go_to_the_shows_room();
        // The choice of a room for a show that names none was undone: it waits as before. (A
        // show that was saved here stays, whatever step of it is undone.)
        if self.rooms.chosen {
            self.wait_for_a_room();
        }
        if self.from_elsewhere() || (self.rooms.waits && !waited) {
            self.say_it_waits();
        }
        if self.rooms.room == was {
            return;
        }
        self.look_at_the_room_file();
    }

    /// Reads the room's file for its trouble only, before a show that has a scene of its own
    /// goes on writing it: a damaged one is set aside, a good one is copied as the last good one.
    pub(super) fn look_at_the_room_file(&mut self) {
        if let Some(file) = self.room_file.clone() {
            let (_, free) = self.read_room_file(&file);
            self.room_file = free.then_some(file);
        }
    }

    fn keep_rooms_list(&mut self, index: &Index, dir: &Path) {
        if let Err(e) = index.save(dir) {
            log::warn!("rooms: {e}");
            self.say_as_well(&format!("The list of rooms could not be kept: {e}"));
        }
    }

    /// The room the open show is in, when rooms are kept.
    #[must_use]
    pub fn room(&self) -> Option<&Room> {
        self.rooms.room.as_ref()
    }

    /// Every room this computer knows, the one that is here first.
    #[must_use]
    pub fn known_rooms(&self) -> Vec<Room> {
        let Some(dir) = &self.rooms.dir else {
            return Vec::new();
        };
        let mut rooms = Index::load(dir).rooms;
        let here = self.room().map(|r| r.id.clone());
        rooms.sort_by_key(|r| Some(&r.id) != here.as_ref());
        rooms
    }

    /// This editor replaces `old` (New, Open): it knows the same rooms. A show that names
    /// another room than `old` was in is in that room, with that room's file; any other show
    /// is in the room that was open (and waits there, see [`RoomsHere::waits`], when it may be
    /// another room's). Nothing is read or merged here.
    pub(super) fn join_rooms_of(&mut self, old: &Self) {
        if self.rooms.dir.is_some() {
            return;
        }
        let Some(dir) = old.rooms.dir.clone() else {
            return;
        };
        self.rooms = RoomsHere {
            dir: Some(dir),
            room: old.rooms.room.clone(),
            ..RoomsHere::default()
        };
        if old.rooms.waits {
            self.room_file = self.scene_here();
        }
        self.go_to_the_shows_room();
        self.wait_for_a_room();
    }

    /// True when this show is in another room than `previous` was.
    pub(super) fn in_another_room_than(&self, previous: &Self) -> bool {
        match (self.room(), previous.room()) {
            (Some(mine), Some(theirs)) => mine.id != theirs.id,
            _ => false,
        }
    }

    /// A show that is saved names the room it was saved in, if it named none (or something that
    /// is no room).
    pub(super) fn name_the_room(&mut self) {
        let named = self.project.room.as_deref().is_some_and(valid_id);
        if let Some(room) = self.room().filter(|_| !named) {
            self.project.room = Some(room.id.clone());
        }
    }

    /// Says `words` after what the status line already says about this show being opened:
    /// nothing said at opening replaces another.
    pub(super) fn say_as_well(&mut self, words: &str) {
        // `ready` is what an opening with nothing to say leaves there.
        if self.status == "ready" {
            self.status.clear();
        } else if !self.status.is_empty() {
            self.status.push(' ');
        }
        self.status.push_str(words);
    }

    /// Why a new room cannot be called `name`; `None` when it can.
    #[must_use]
    pub fn room_name_problem(&self, name: &str) -> Option<String> {
        let dir = self.rooms.dir.as_ref()?;
        let name = name.trim();
        if name.is_empty() {
            return Some(NO_NAME.into());
        }
        Index::load(dir)
            .named(name)
            .map(|room| format!("There is already a room called {}.", room.name))
    }

    /// Makes a room called `name` with nothing in it. This show stays in the room it is in:
    /// when the room cannot be made, nothing has changed. Not during a live show.
    pub fn make_room(&self, name: &str) -> Result<Room, String> {
        let Some(dir) = self.rooms.dir.as_deref() else {
            return Err("This lumap keeps no rooms.".into());
        };
        if self.show_mode {
            return Err("Stop the show first: the room does not change while it is live.".into());
        }
        if let Some(problem) = self.room_name_problem(name) {
            return Err(problem);
        }
        let mut index = Index::load(dir);
        let room = index.add(name);
        let home = dir.join(&room.id);
        let made = std::fs::create_dir_all(&home)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                index.save(dir).inspect_err(|_| {
                    // Only ever the empty folder made just now.
                    let _ = std::fs::remove_dir(&home);
                })
            });
        made.map_err(|e| format!("The new room could not be kept: {e}"))?;
        Ok(room)
    }

    /// Puts this show in `room`, which [`Self::make_room`] has just made. The room that was
    /// open keeps its scene and its file as they are; the new one's file is written at the
    /// first change to the ambient scene.
    pub fn enter_new_room(&mut self, room: &Room) {
        let before = self.rooms.room.clone();
        // What was wrong with the other room's file is not this room's trouble.
        self.rules.watch.room_note = None;
        self.project.room = Some(room.id.clone());
        self.status.clear();
        self.go_to_the_shows_room();
        if self.path.is_some() {
            self.dirty = true;
        }
        let says = match before {
            Some(before) => format!(
                "{} starts empty. {} keeps its scene.",
                room.name, before.name
            ),
            None => format!("{} starts empty.", room.name),
        };
        self.say_as_well(&says);
    }
}
