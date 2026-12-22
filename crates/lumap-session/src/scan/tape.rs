//! The photos a scan was read from, kept beside it when the person asked for that.
//!
//! They are in the scan's own folder, in [`FOLDER`]: one PNG for every photo the scan took, the
//! ones it took again and never read included, and `tape.toml`, which says of each what the
//! projector showed, in which round (a scan starts over when its light is turned down or the
//! camera moved), how bright the projector was, how far the camera had moved and what the camera
//! was set to. A later lumap reads the same photos again (`scan::session`'s `read_again`) without
//! the projector or the camera.
//!
//! They are photos of somebody's room. Nothing is kept unless it is asked for, no copy of a scan
//! that lumap makes carries them (see `scan::home::copy_folder`), and [`delete`] removes every
//! one kept of a projector.
//!
//! `tape.toml` is written as the photos are and ends with an `[end]` table once the last one is on
//! the disk: without it the scan stopped, or the computer did, and the photos cannot be read.

use super::{folders, home, unused};
use lumap_core::camview::CameraView;
use lumap_core::project::Project;
use lumap_vision::graycode::{Axis, PatternFrame};
use lumap_vision::Rgba;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// The folder in a scan's folder that holds its photos.
pub const FOLDER: &str = "tape";
/// The file in it that says what each photo is.
const LIST: &str = "tape.toml";
/// The file in it that says how the scan was moved after it was taken.
const MOVES: &str = "moves.toml";
/// The first line of the table `tape.toml` ends with.
const END: &str = "[end]";
/// The newest layout of `tape.toml` this lumap reads.
const VERSION: u32 = 1;

/// Said of photos whose list never got its end.
pub const CUT_OFF: &str = "The photos stop part-way: lumap was closed, or the computer went off, \
     while they were being written. They cannot be read again. Delete them, and scan again to \
     keep new ones.";
/// Said of photos that are not what their list says.
pub const DAMAGED: &str = "Some of these photos are missing or damaged, so they cannot be read \
     again. Delete them, and scan again to keep new ones.";
/// Said of photos a newer lumap kept.
pub const NEWER: &str = "A newer lumap kept these photos: update lumap to read them again.";
/// Said when there are no photos to read.
pub const NONE: &str = "This scan has no photos kept. Tick Keep this scan's photos before the \
     next scan.";

/// What `tape.toml` begins with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Head {
    /// The layout of the file (see `VERSION`).
    pub version: u32,
    /// The lumap that took the photos.
    pub lumap: String,
    /// The projector.
    pub projector: String,
    /// Its size in pixels.
    pub projector_size: (u32, u32),
    /// The camera.
    pub camera: String,
    /// The size of the picture the camera itself sent, before it was cut and turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_size: Option<(u32, u32)>,
    /// How the camera's picture was set upright: the photos are in that picture.
    #[serde(default, skip_serializing_if = "CameraView::is_plain")]
    pub view: CameraView,
}

impl Head {
    /// The head of a scan of `projector` with `camera` that this lumap starts now.
    pub(super) fn new(projector: &str, projector_size: (u32, u32), camera: &str) -> Self {
        Self {
            version: VERSION,
            lumap: env!("CARGO_PKG_VERSION").to_string(),
            projector: projector.to_string(),
            projector_size,
            camera: camera.to_string(),
            view: lumap_sources::live_input::camera::view_of(camera),
            raw_size: None,
        }
    }
}

/// One photo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    /// Its file in [`FOLDER`].
    pub file: String,
    /// What the projector showed: `white`, `black`, `x3` (stripes across, the fourth finest) or
    /// `y0-inverted`.
    pub pattern: String,
    /// The round it was taken in, from 1: a scan that starts over begins the next.
    pub round: u32,
    /// How bright the projector's white was, 255 for its full light.
    pub light: u8,
    /// How long after the pattern went up it was taken, in milliseconds.
    pub shown_ms: u64,
    /// The camera pictures it is the median of.
    pub frames: usize,
    /// How far the camera had moved since the round began, in its pixels, across and down.
    #[serde(default)]
    pub moved: [f64; 2],
    /// A look at white and black after the stripes, which no reading is made from.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after: bool,
    /// The settings the camera chose by itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<String>,
    /// What the camera was set to, for the settings lumap could read.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, i32>,
}

/// What `tape.toml` ends with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct End {
    /// How many photos there are.
    pub photos: usize,
    /// When the scan was taken, in seconds since 1970.
    pub taken: u64,
    /// The scan was careful: its stripes and thresholds are the careful ones.
    pub careful: bool,
    /// It was laid over the projector's earlier scan.
    pub merged: bool,
    /// The files the scan was read from, one for each pattern in the order it shows them.
    pub read: Vec<String>,
}

/// `tape.toml` after its [`Head`].
#[derive(Deserialize)]
struct Body {
    #[serde(default)]
    photo: Vec<Photo>,
    end: End,
}

/// The words for `pattern` in [`Photo::pattern`].
pub(super) fn word(pattern: PatternFrame) -> String {
    match pattern {
        PatternFrame::White => "white".into(),
        PatternFrame::Black => "black".into(),
        PatternFrame::Bit {
            axis,
            bit,
            inverted,
        } => {
            let axis = match axis {
                Axis::X => 'x',
                Axis::Y => 'y',
            };
            format!("{axis}{bit}{}", if inverted { "-inverted" } else { "" })
        }
    }
}

/// The photos of one scan, whole.
#[derive(Debug, Clone)]
pub struct Tape {
    dir: PathBuf,
    /// What was scanned, and with what.
    pub head: Head,
    /// Every photo, in the order they were taken.
    pub photos: Vec<Photo>,
    /// What came of them.
    pub end: End,
}

impl Tape {
    /// The photos kept with the scan in folder `scan`, or why they cannot be read, in words.
    pub fn open(scan: &Path) -> Result<Self, String> {
        let dir = scan.join(FOLDER);
        let text = match std::fs::read_to_string(dir.join(LIST)) {
            Ok(text) => text,
            Err(_) if dir.is_dir() => return Err(CUT_OFF.into()),
            Err(_) => return Err(NONE.into()),
        };
        if version_of(&text).is_some_and(|v| v > VERSION) {
            return Err(NEWER.into());
        }
        if !text.lines().any(|line| line.trim() == END) {
            return Err(CUT_OFF.into());
        }
        let damaged = |e: toml::de::Error| {
            log::warn!(target: "lumap::scan", "{}: {e}", dir.join(LIST).display());
            DAMAGED.to_string()
        };
        let head: Head = toml::from_str(&text).map_err(damaged)?;
        let body: Body = toml::from_str(&text).map_err(damaged)?;
        let tape = Self {
            head,
            photos: body.photo,
            end: body.end,
            dir,
        };
        if tape.is_whole() {
            Ok(tape)
        } else {
            Err(DAMAGED.into())
        }
    }

    /// Every photo the list names is there, by a plain file name.
    fn is_whole(&self) -> bool {
        let there = |photo: &Photo| {
            is_photo_name(&photo.file)
                && std::fs::symlink_metadata(self.dir.join(&photo.file))
                    .is_ok_and(|m| m.is_file() && m.len() > 0)
        };
        !self.end.read.is_empty()
            && self.end.photos == self.photos.len()
            && self.photos.iter().all(there)
            && self.end.read.iter().all(|file| self.find(file).is_some())
    }

    /// The photo whose file is `file`.
    pub(super) fn find(&self, file: &str) -> Option<&Photo> {
        self.photos.iter().find(|p| p.file == file)
    }

    /// The pixels of `photo`.
    pub(super) fn load(&self, photo: &Photo) -> Result<Rgba, String> {
        super::store::load_rgba(&self.dir.join(&photo.file)).map_err(|e| {
            log::warn!(target: "lumap::scan", "{}: {e}", self.dir.join(&photo.file).display());
            DAMAGED.to_string()
        })
    }

    /// Puts these photos into the scan folder `scan` as well, which a new reading of them is
    /// being written to. The photos are the same files under a second name where the disk can do
    /// that, so they take no more room.
    pub(super) fn copy_to(&self, scan: &Path) -> std::io::Result<()> {
        let to = scan.join(FOLDER);
        std::fs::create_dir_all(&to)?;
        for photo in &self.photos {
            let (from, to) = (self.dir.join(&photo.file), to.join(&photo.file));
            if std::fs::hard_link(&from, &to).is_err() {
                std::fs::copy(&from, &to)?;
            }
        }
        if self.dir.join(MOVES).is_file() {
            std::fs::copy(self.dir.join(MOVES), to.join(MOVES))?;
        }
        std::fs::copy(self.dir.join(LIST), to.join(LIST)).map(|_| ())
    }

    /// How the scan was moved after it was taken, first to last.
    pub(super) fn moves(&self) -> Result<Vec<Move>, String> {
        match std::fs::read_to_string(self.dir.join(MOVES)) {
            Ok(text) => toml::from_str::<Moves>(&text)
                .map(|m| m.moves)
                .map_err(|_| DAMAGED.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(_) => Err(DAMAGED.into()),
        }
    }
}

/// The layout `text` says it has, however much of it is there.
fn version_of(text: &str) -> Option<u32> {
    let line = text.lines().find_map(|l| l.strip_prefix("version = "))?;
    line.trim().parse().ok()
}

/// A name the writer gives a photo, and nothing that leads out of the folder.
fn is_photo_name(name: &str) -> bool {
    name.strip_suffix(".png")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The file name of the `n`th photo, from 1.
pub(super) fn photo_name(n: usize) -> String {
    format!("{n:03}.png")
}

/// The start of `tape.toml`.
pub(super) fn head_text(head: &Head) -> Result<String, String> {
    toml::to_string(head).map_err(|e| e.to_string())
}

/// What `tape.toml` says of one photo.
pub(super) fn photo_text(photo: &Photo) -> Result<String, String> {
    #[derive(Serialize)]
    struct One<'a> {
        photo: [&'a Photo; 1],
    }
    let text = toml::to_string(&One { photo: [photo] }).map_err(|e| e.to_string())?;
    Ok(format!("\n{text}"))
}

/// The end of `tape.toml`.
pub(super) fn end_text(end: &End) -> Result<String, String> {
    let text = toml::to_string(end).map_err(|e| e.to_string())?;
    Ok(format!("\n{END}\n{text}"))
}

/// The list of the photos in `tape`, a scan's [`FOLDER`].
pub(super) fn list_in(tape: &Path) -> PathBuf {
    tape.join(LIST)
}

/// One step a scan was moved by after it was taken, so that it still fits a camera that was
/// nudged: the photos did not move with it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Move {
    /// How far, in the camera's pixels, across and down.
    pub by: [f64; 2],
    /// How the camera's picture was set upright then.
    #[serde(default, skip_serializing_if = "CameraView::is_plain")]
    pub view: CameraView,
}

/// `moves.toml` as it is read and written.
#[derive(Serialize, Deserialize)]
struct Moves {
    #[serde(default, rename = "move")]
    moves: Vec<Move>,
}

/// Notes that the scan in folder `scan` was moved by `dx`, `dy` camera pixels with the camera's
/// picture set upright as `view`, for when its photos are read again. A scan with no photos has
/// nothing to note.
pub(super) fn note_moved(scan: &Path, (dx, dy): (f64, f64), view: CameraView) {
    use std::io::Write as _;
    let dir = scan.join(FOLDER);
    if !dir.join(LIST).is_file() {
        return;
    }
    let step = Moves {
        moves: vec![Move { by: [dx, dy], view }],
    };
    let written = toml::to_string(&step)
        .map_err(std::io::Error::other)
        .and_then(|text| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join(MOVES))?
                .write_all(format!("{text}\n").as_bytes())
        });
    if let Err(e) = written {
        log::warn!(target: "lumap::scan", "{}: {e}", dir.join(MOVES).display());
    }
}

/// What there is to say of the photos kept with one scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// How many photos.
    pub photos: usize,
    /// What they take on the disk.
    pub bytes: u64,
    /// Why they cannot be read again, in words, when they cannot.
    pub trouble: Option<String>,
}

impl Kept {
    /// `46 photos, 31 MB`.
    #[must_use]
    pub fn size(&self) -> String {
        let photos = lumap_core::words::count(self.photos, "photo");
        format!("{photos}, {}", unused::size_words(self.bytes))
    }
}

/// The photos kept with the scan in folder `scan`, when there are any.
#[must_use]
pub fn kept_in(scan: &Path) -> Option<Kept> {
    let dir = scan.join(FOLDER);
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let photos = std::fs::read_dir(&dir).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|e| is_photo_name(&e.file_name().to_string_lossy()))
            .count()
    });
    Some(Kept {
        photos,
        bytes: unused::measure(&dir).map_or(0, |(bytes, _)| bytes),
        trouble: Tape::open(scan).err(),
    })
}

/// The folder of the scan `project` names for projector `id`, its names relative to `base`.
#[must_use]
pub fn scan_of(project: &Project, base: &Path, id: &str) -> Option<PathBuf> {
    let name = project.output(id)?.scan.as_deref()?;
    Some(lumap_sources::resolve(name, base))
}

/// Deletes every photo kept of projector `id`: with the scan the show uses (in folder `scan`),
/// with the ones before it in the scan folder `root`, and with those *Remove unused scans* put
/// aside there. The scans themselves stay. Returns how many bytes went, or which could not go, in
/// words.
pub fn delete(root: &Path, scan: Option<&Path>, id: &str) -> Result<u64, String> {
    let mut tapes: Vec<PathBuf> = Vec::new();
    let mut add = |scan: PathBuf| {
        let tape = scan.join(FOLDER);
        if tape.symlink_metadata().is_ok_and(|m| m.is_dir()) && !tapes.contains(&tape) {
            tapes.push(tape);
        }
    };
    if let Some(scan) = scan {
        add(scan.to_path_buf());
    }
    let mine = |name: &str| name == id || folders::take_of(name) == Some(id);
    for found in folders_in(root) {
        if mine(&name_of(&found)) {
            add(found);
        }
    }
    for hold in folders_in(&root.join(unused::REMOVED)) {
        for found in folders_in(&hold) {
            if mine(&name_of(&found)) {
                add(found);
            }
        }
    }
    let (mut gone, mut why) = (0, None);
    for tape in tapes {
        let bytes = unused::measure(&tape).map_or(0, |(bytes, _)| bytes);
        let within = tape.parent().unwrap_or(root);
        match folders::remove_inside(&tape, within) {
            Ok(()) => gone += bytes,
            Err(e) => why = Some(format!("{}: {e}", tape.display())),
        }
    }
    match why {
        None => Ok(gone),
        Some(why) => Err(format!(
            "Not every photo of {id} could be deleted ({why}). Close whatever has them open, \
             then press Delete again."
        )),
    }
}

/// The folders in `dir`, links left out.
fn folders_in(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.path())
                .collect()
        },
    )
}

fn name_of(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// What to say before a scan when the disk that holds the scan folder `root` has too little
/// room to keep its photos.
#[must_use]
pub fn too_little_room(root: &Path) -> Option<String> {
    let free = (lumap_sources::recorder::files::disk())(root)?;
    (free < super::tape_writer::ROOM).then(|| {
        format!(
            "The disk with this show on it has {} free. lumap keeps the photos only when there \
             are {}: free some space first.",
            unused::size_words(free),
            unused::size_words(super::tape_writer::ROOM)
        )
    })
}

/// Said when a show saved under another name leaves its photos with the old one.
pub const STAY: &str = "The scan photos you kept stay with the show it was";

/// Once a show is saved: the photos of scans that waited for its first save (`before`, in folder
/// `old`) move into the scans it has now (`after`, in folder `new`), so there is one copy of
/// them. Those of a show saved before stay with that one: true when there are any.
pub fn follow_save(before: &Project, old: &Path, after: &Project, new: &Path) -> bool {
    let mut left = false;
    for output in &after.outputs {
        let (Some(from), Some(to)) = (
            scan_of(before, old, &output.id),
            scan_of(after, new, &output.id),
        ) else {
            continue;
        };
        if !from.join(FOLDER).is_dir() || folders::holds(&from, &to) {
            continue;
        }
        if !home::is_unsaved(&from) {
            left = true;
        } else if let Err(e) = move_photos(&from, &to) {
            log::warn!(target: "lumap::scan", "the photos of {} stay at {}: {e}", output.id, from.display());
        }
    }
    left
}

/// Moves the photos of the scan in `from` to the same scan in `to`, on another disk too.
fn move_photos(from: &Path, to: &Path) -> std::io::Result<()> {
    let (old, new) = (from.join(FOLDER), to.join(FOLDER));
    if new.symlink_metadata().is_ok() {
        return Err(std::io::Error::other("there are photos there already"));
    }
    if std::fs::rename(&old, &new).is_ok() {
        return Ok(());
    }
    home::copy_folder(&old, &new, to)?;
    folders::remove_inside(&old, from)
}

/// What is kept with the scans of the open show, looked up on a thread and remembered.
#[derive(Default)]
pub struct Shelf {
    known: HashMap<PathBuf, Option<Kept>>,
    looking: Option<Receiver<Vec<(PathBuf, Option<Kept>)>>>,
}

impl Shelf {
    /// Looks up the scans of `project` (its names relative to `base`) that are not known yet.
    /// Asked every frame; the disk is read on a thread. True while it is.
    pub fn look(&mut self, project: &Project, base: &Path) -> bool {
        if let Some(rx) = &self.looking {
            match rx.try_recv() {
                Ok(found) => self.known.extend(found),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
            self.looking = None;
        }
        let new: Vec<PathBuf> = project
            .outputs
            .iter()
            .filter_map(|o| scan_of(project, base, &o.id))
            .filter(|scan| !self.known.contains_key(scan))
            .collect();
        if new.is_empty() {
            return false;
        }
        let (tx, rx) = channel();
        self.looking = Some(rx);
        std::thread::spawn(move || {
            let found = new.into_iter().map(|scan| {
                let kept = kept_in(&scan);
                (scan, kept)
            });
            let _ = tx.send(found.collect());
        });
        true
    }

    /// The photos kept with the scan in folder `scan`, once they were looked up.
    #[must_use]
    pub fn of(&self, scan: &Path) -> Option<&Kept> {
        self.known.get(scan)?.as_ref()
    }

    /// Forgets what is known, so that it is looked up again: photos were kept, moved or deleted.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "tape_tests.rs"]
mod tests;
