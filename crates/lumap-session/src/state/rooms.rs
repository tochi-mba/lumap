//! Rooms: the bedroom and the living room each keep their own ambient scene.
//!
//! A room has an id and a name. Its scene is kept in `<settings>/rooms/<id>/ambient-room.toml`
//! and a show names its room (`room = "<id>"`), so the scene only carries between shows of the
//! same room. `rooms.toml` in the rooms folder lists the rooms and says which one is here. The
//! single `ambient-room.toml` an older lumap kept beside the settings becomes the first room,
//! once, and stays where it was under another name.
//!
//! (A phone link's *Room* role and *Room Mode* are other things with the same word.)

use super::Editor;
use crate::scan::folders::is_plain_name;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What the first room is called until its person names it.
pub const FIRST_ROOM: &str = "My room";
/// Said when a room is to be made with no name.
pub const NO_NAME: &str = "Give the room a name, for example Living room";
const INDEX: &str = "rooms.toml";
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
}

/// `rooms.toml`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    /// The room lumap was last used in.
    here: Option<String>,
    #[serde(rename = "room")]
    rooms: Vec<Room>,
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

/// A folder name from a room's name: lower-case letters and digits with single dashes.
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
    let out = out.trim_end_matches('-');
    // `con` and its like are devices on Windows, never folders.
    if out.is_empty() || is_plain_name(out) {
        out.to_string()
    } else {
        format!("room-{out}")
    }
}

/// True for an id lumap could have made. A show file is not trusted to name a folder: anything
/// else (`../elsewhere`) is no room at all.
fn valid_id(id: &str) -> bool {
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    id.len() <= 64 && id.bytes().all(plain) && !id.starts_with('-') && is_plain_name(id)
}

/// A name for a room known only by its id (a show from another computer).
fn name_of(id: &str) -> String {
    let words = id.replace('-', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

impl Index {
    /// The list in `dir`, with every room folder that it does not name: a list that was lost
    /// or damaged loses names, never rooms.
    fn load(dir: &Path) -> Self {
        let mut index: Self = std::fs::read_to_string(dir.join(INDEX))
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_default();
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
                let name = if id == slug(FIRST_ROOM) {
                    FIRST_ROOM.to_string()
                } else {
                    name_of(&id)
                };
                index.rooms.push(Room { id, name });
            }
        }
        index
    }

    fn save(&self, dir: &Path) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(&dir.join(INDEX), &raw)
    }

    fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }

    fn named(&self, name: &str) -> Option<&Room> {
        let name = name.trim().to_lowercase();
        self.rooms.iter().find(|r| r.name.to_lowercase() == name)
    }

    /// A new room called `name`, with an id no other room has.
    fn add(&mut self, name: &str) -> Room {
        let base = Some(slug(name))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "room".into());
        let mut id = base.clone();
        let mut n = 2;
        while self.room(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        let room = Room {
            id,
            name: name.trim().to_string(),
        };
        self.rooms.push(room.clone());
        room
    }

    /// The room a show that names `named` is in: that room (known from now on when it was
    /// not), else the room that is here, else the first, else a first room made now.
    fn room_of_show(&mut self, named: Option<&str>) -> Room {
        if let Some(id) = named.filter(|id| valid_id(id)) {
            if let Some(room) = self.room(id) {
                return room.clone();
            }
            let room = Room {
                id: id.to_string(),
                name: name_of(id),
            };
            self.rooms.push(room.clone());
            return room;
        }
        let here = self.here.as_deref().and_then(|id| self.room(id));
        match here.or_else(|| self.rooms.first()) {
            Some(room) => room.clone(),
            None => self.add(FIRST_ROOM),
        }
    }
}

/// Copies `from` to `to` whole or not at all.
fn copy_whole(from: &Path, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    std::fs::copy(from, &part)
        .and_then(|_| std::fs::rename(&part, to))
        .map_err(|e| format!("{}: {e}", to.display()))
}

/// The one-time move: the single room file an older lumap kept beside the settings becomes the
/// first room. It is copied into the room's folder, and only then renamed where it lies, so it
/// is never deleted. Nothing happens once any room exists. `Ok(true)` when it was moved now.
fn bring_old_file(dir: &Path) -> Result<bool, String> {
    let Some(beside) = dir.parent() else {
        return Ok(false);
    };
    let old = beside.join(SCENE);
    if !old.is_file() || !Index::load(dir).rooms.is_empty() {
        return Ok(false);
    }
    let mut index = Index::default();
    let room = index.add(FIRST_ROOM);
    let home = dir.join(&room.id);
    index.here = Some(room.id);
    let copied = std::fs::create_dir_all(&home)
        .map_err(|e| format!("{}: {e}", home.display()))
        .and_then(|()| copy_whole(&old, &home.join(SCENE)))
        .and_then(|()| index.save(dir));
    if let Err(e) = copied {
        // The folder was made here and holds copies only: without it the next start tries
        // again, and the old file is where it always was.
        let _ = std::fs::remove_dir_all(&home);
        return Err(e);
    }
    for name in BESIDE {
        let from = beside.join(name);
        if from.is_file() {
            if let Err(e) = copy_whole(&from, &home.join(name)) {
                log::warn!("rooms: {e}");
            }
        }
    }
    // The copy is in place: the old file stays, under a name no lumap reads as the room.
    if let Err(e) = std::fs::rename(&old, beside.join(BEFORE_ROOMS)) {
        log::warn!("rooms: the old room file stays as it is: {e}");
    }
    Ok(true)
}

impl Editor {
    /// Keeps the rooms of this computer in `dir` from now on, finds the room this show is in
    /// and takes that room's ambient scene into the show when it has none of its own (see
    /// [`Self::use_room_file`]). The app calls it once at start. The first time, the single room
    /// file of an older lumap (beside `dir`) becomes the first room.
    pub fn use_rooms(&mut self, dir: PathBuf) -> bool {
        if let Err(e) = bring_old_file(&dir) {
            // Nothing is lost and nothing is half done: the room stays in its old file, as
            // before rooms, and the move is tried again at the next start.
            log::warn!("rooms: {e}");
            let old = dir.with_file_name(SCENE);
            let taken = self.use_room_file(old);
            self.status = format!("The room's ambient scene could not be moved to its room: {e}");
            return taken;
        }
        let mut index = Index::load(&dir);
        let room = index.room_of_show(self.project.room.as_deref());
        index.here = Some(room.id.clone());
        self.keep_rooms_list(&index, &dir);
        let file = scene_file(&dir, &room.id);
        self.rooms = RoomsHere {
            dir: Some(dir),
            room: Some(room),
        };
        self.use_room_file(file)
    }

    fn keep_rooms_list(&mut self, index: &Index, dir: &Path) {
        if let Err(e) = index.save(dir) {
            log::warn!("rooms: {e}");
            self.status = format!("The list of rooms could not be kept: {e}");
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
    /// is in the room that was open. Nothing is read or merged here.
    pub(super) fn join_rooms_of(&mut self, old: &Self) {
        if self.rooms.dir.is_some() {
            return;
        }
        let Some(dir) = old.rooms.dir.clone() else {
            return;
        };
        let was = old.room().map(|r| r.id.as_str());
        let named = self.project.room.clone().filter(|id| valid_id(id));
        let room = match named {
            Some(id) if Some(id.as_str()) != was => {
                let mut index = Index::load(&dir);
                let room = index.room_of_show(Some(&id));
                index.here = Some(room.id.clone());
                self.keep_rooms_list(&index, &dir);
                self.room_file = Some(scene_file(&dir, &room.id));
                Some(room)
            }
            _ => old.rooms.room.clone(),
        };
        self.rooms = RoomsHere {
            dir: Some(dir),
            room,
        };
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

    /// *This is a new room*: makes a room called `name` and puts this show in it. The room
    /// that was open keeps its scene and its file as they are; the new one's file is written
    /// at the first change to the ambient scene. Call it on a show made for the new room (the
    /// app starts an empty one first): what is in this show's ambient scene becomes the new
    /// room's. Not during a live show.
    pub fn begin_new_room(&mut self, name: &str) -> Result<Room, String> {
        let Some(dir) = self.rooms.dir.clone() else {
            return Err("This lumap keeps no rooms.".into());
        };
        if self.show_mode {
            return Err("Stop the show first: the room does not change while it is live.".into());
        }
        if let Some(problem) = self.room_name_problem(name) {
            return Err(problem);
        }
        let mut index = Index::load(&dir);
        let room = index.add(name);
        index.here = Some(room.id.clone());
        index
            .save(&dir)
            .map_err(|e| format!("The new room could not be kept: {e}"))?;
        let before = self.rooms.room.replace(room.clone());
        self.room_file = Some(scene_file(&dir, &room.id));
        // What was wrong with the other room's file is not this room's trouble.
        self.rules.watch.room_note = None;
        self.project.room = Some(room.id.clone());
        if self.path.is_some() {
            self.dirty = true;
        }
        self.status = match before {
            Some(before) => format!(
                "{} starts empty. {} keeps its scene.",
                room.name, before.name
            ),
            None => format!("{} starts empty.", room.name),
        };
        Ok(room)
    }
}
