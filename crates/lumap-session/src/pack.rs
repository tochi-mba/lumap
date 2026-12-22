//! A show packed to send: a new folder with the show file and every picture, film and song it
//! plays, named relative to it, so it opens on another computer.
//!
//! [`Plan::of`] looks and writes nothing: it says what would go, how large it is, what is
//! missing and what stays. [`write`] then makes the folder, whole or not at all, and never over
//! something that is there.
//!
//! A show file can come from anyone, so no name in it is ever a place to write to: every file
//! goes under a name made here ([`plain_name`]), in the pack's `media` folder. Nor is a name in
//! it reason enough to copy a file: only pictures, films, songs and sound tracks go, so a show
//! somebody sent, packed and sent back, does not carry another file of this computer along.

use crate::scan::{folders, scan_root, tape, unused::size_words};
use lumap_core::ambient_snapshots::{read_custom_atmospheres, write_custom_atmospheres};
use lumap_core::companion::rig::AvatarRig;
use lumap_core::project::{Piece, Project, Source, SourceKind};
use lumap_core::words::count;
use lumap_sources::local_path::{remote, show_folder, Remote};
use lumap_sources::soundscape::SCHEME;
use std::collections::{HashMap, HashSet};
use std::io::{Read as _, Write as _};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The folder in a pack that holds the show's pictures, films and songs.
pub const MEDIA: &str = "media";
/// Said when a pack was stopped and nothing of it is left.
pub const STOPPED: &str = "Stopped. Nothing was packed.";
/// Said when what is tried is not the show yet.
pub const TRYING: &str = "A rule is being tried. Keep it or put it back first, then pack the show.";

/// Film kinds lumap plays that its media dialog does not offer.
const MORE_FILMS: [&str; 6] = ["ts", "mts", "m2ts", "flv", "ogv", "mxf"];
/// The longest name given to a packed file, in letters, before its ending.
const LONGEST: usize = 80;
/// How much is copied between two looks at whether to stop.
const CHUNK: usize = 1024 * 1024;

/// A show as it is to be packed: what its file would hold if it were saved now.
#[derive(Debug, Clone)]
pub struct Show {
    /// The show.
    pub project: Project,
    /// Its file, whose folder its relative names start from. `None` when never saved.
    pub file: Option<PathBuf>,
    /// What its file holds that this lumap does not know, which the pack goes without.
    pub newer: Option<String>,
}

/// One file that goes into the pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copying {
    /// Where it is now.
    pub from: PathBuf,
    /// Its name in the pack, parts separated by `/`.
    pub to: String,
    /// Its size.
    pub bytes: u64,
}

/// What a pack would hold.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The show as the pack's file holds it.
    project: Project,
    /// The name of the show file, without its ending.
    stem: String,
    /// Every file that goes, besides the show file.
    pub files: Vec<Copying>,
    /// Each picture, film, song or scan the show names that does not go, and why.
    pub missing: Vec<String>,
    /// What stays on this computer, a sentence each.
    pub left_out: Vec<String>,
    /// How large the show's room scans are, when it has any, whether or not they go.
    pub scan_bytes: Option<u64>,
    /// Whether the room scans go.
    pub with_scan: bool,
}

/// How far a pack has come, and the way to stop it.
#[derive(Debug, Default)]
pub struct Progress {
    /// Bytes copied.
    pub done: AtomicU64,
    /// Raised to stop.
    pub stop: AtomicBool,
}

impl Plan {
    /// Looks at every file `show` names. Nothing is written, and `show` is not changed.
    #[must_use]
    pub fn of(show: &Show, with_scan: bool) -> Self {
        let mut project = show.project.clone();
        let mut left_out = project.take_private().left_out();
        if let Some(newer) = &show.newer {
            left_out.push(format!(
                "Left out what this lumap does not know: {newer}. The show's own file still has it."
            ));
        }
        let stem = stem_of(show);
        let mut look = Look {
            base: show_folder(show.file.as_deref()),
            ..Look::default()
        };
        look.media_of(&mut project);
        look.scans_of(&mut project, &stem, with_scan);
        let own = leave_own_files(&mut project);
        if !own.is_empty() {
            left_out.push(format!(
                "Left out files that only work on this computer: {}. Choose them again on the \
                 other computer.",
                own.join(", ")
            ));
        }
        Self {
            project,
            stem,
            files: look.files,
            missing: look.missing,
            left_out,
            scan_bytes: look.scan_bytes,
            with_scan,
        }
    }

    /// The size of every file that goes.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.bytes).sum()
    }

    /// The show's name, how many files go and how large they are.
    #[must_use]
    pub fn summary(&self) -> String {
        let name = self.project.name.trim();
        format!(
            "{}: {}, {}.",
            if name.is_empty() { &self.stem } else { name },
            count(self.files.len() + 1, "file"),
            size_words(self.bytes().max(1))
        )
    }

    /// What does not go though the show plays it, in one sentence, or `None` when all of it does.
    #[must_use]
    pub fn missing_words(&self) -> Option<String> {
        let n = self.missing.len();
        (n > 0).then(|| {
            format!(
                "{} cannot be packed and will be left out: {}.",
                count(n, "file"),
                self.missing.join(", ")
            )
        })
    }

    /// A folder in `parent` for this pack that is not there yet.
    #[must_use]
    pub fn free_folder(&self, parent: &Path) -> PathBuf {
        let first = parent.join(format!("{} pack", self.stem));
        std::iter::once(first)
            .chain((2_u32..).map(|n| parent.join(format!("{} pack ({n})", self.stem))))
            .find(|to| to.symlink_metadata().is_err())
            .unwrap_or_default()
    }

    /// The show file's name in the pack.
    #[must_use]
    pub fn show_file(&self) -> String {
        format!("{}.lumap.toml", self.stem)
    }
}

/// Makes the pack `plan` as the new folder `to`, whose own folder must be there. It is written
/// beside `to` under another name first, so `to` is there only once it is whole, and what was
/// written is removed when it cannot be finished or is stopped.
///
/// # Errors
/// In words, when something is at `to` already, a file cannot be read or written, or
/// `progress` was told to stop ([`STOPPED`]).
pub fn write(plan: &Plan, to: &Path, progress: &Progress) -> Result<(), String> {
    let taken = || {
        format!(
            "There is something at {} already, so nothing was packed there.",
            to.display()
        )
    };
    if to.symlink_metadata().is_ok() {
        return Err(taken());
    }
    let within = to
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if to.file_name().is_none() || !within.is_dir() {
        return Err(format!("There is no folder {}.", within.display()));
    }
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let half = folders::beside(
        to,
        &format!(".packing-{:x}-{:x}", since.as_nanos(), std::process::id()),
    );
    // Fails when it is there, so what is removed below is only ever this pack's own.
    std::fs::create_dir(&half).map_err(|e| format!("{} cannot be made: {e}", to.display()))?;
    let made = fill(plan, &half, progress).and_then(|()| {
        if to.symlink_metadata().is_ok() {
            return Err(taken());
        }
        std::fs::rename(&half, to).map_err(|e| format!("{} cannot be made: {e}", to.display()))
    });
    made.map_err(|why| match folders::remove_inside(&half, within) {
        Ok(()) => why,
        Err(e) => format!(
            "{why} A half-made pack is still at {} and can be deleted ({e}).",
            half.display()
        ),
    })
}

/// Writes every file of `plan` into the folder `half`.
fn fill(plan: &Plan, half: &Path, progress: &Progress) -> Result<(), String> {
    for file in &plan.files {
        // Every name was made here; this holds even if one day one is not.
        let to = Path::new(&file.to);
        if !to.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("{:?} is not a name for a packed file.", file.to));
        }
        let to = half.join(to);
        let made = to
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| copy(&file.from, &to, progress));
        match made {
            Ok(true) => {}
            Ok(false) => return Err(STOPPED.into()),
            Err(e) => return Err(format!("{} cannot be packed: {e}", file.from.display())),
        }
    }
    let show = plan.show_file();
    plan.project
        .save(&half.join(&show))
        .map_err(|e| format!("{show} cannot be written: {e}"))?;
    // A pack often goes on a stick that is pulled out a moment later.
    folders::sync_files(half).map_err(|e| format!("The pack cannot be finished: {e}"))?;
    if progress.stop.load(Ordering::Relaxed) {
        return Err(STOPPED.into());
    }
    Ok(())
}

/// Copies `from` to the new file `to`; false when stopped part-way.
fn copy(from: &Path, to: &Path, progress: &Progress) -> std::io::Result<bool> {
    let mut from = std::fs::File::open(from)?;
    let mut to = std::fs::File::create_new(to)?;
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        if progress.stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        match from.read(&mut chunk) {
            Ok(0) => return Ok(true),
            Ok(n) => {
                to.write_all(&chunk[..n])?;
                progress.done.fetch_add(n as u64, Ordering::Relaxed);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// `name` as a file's or folder's name that every computer takes and that is no way out of the
/// folder it is put in: no separators, no `..`, no name Windows keeps for a device.
#[must_use]
pub fn plain_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let safe = safe.trim().trim_end_matches(['.', ' ']);
    let (stem, ending) = split(safe);
    let short: String = stem.chars().take(LONGEST).collect();
    let ending: String = ending.chars().take(16).collect();
    let safe = format!("{}{}", short.trim_end(), ending.trim_end());
    if safe.is_empty() {
        "file".into()
    } else if remote(&safe).is_some() {
        format!("_{safe}")
    } else {
        safe
    }
}

/// `name` before its last dot, and from it on.
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    }
}

/// The last part of a file's `name` in a show, as either system writes one. What follows the
/// path of a web address is not part of it: it may hold a key.
fn short(name: &str) -> &str {
    let name = if remote(name) == Some(Remote::Address) {
        name.split(['?', '#']).next().unwrap_or(name)
    } else {
        name
    };
    name.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
}

/// What the packed show file is called, without its ending.
fn stem_of(show: &Show) -> String {
    let file = show.file.as_deref().and_then(Path::file_name);
    let name = file.map_or_else(
        || show.project.name.clone(),
        |f| {
            f.to_string_lossy()
                .trim_end_matches(".toml")
                .trim_end_matches(".lumap")
                .to_string()
        },
    );
    if name.trim().is_empty() {
        "show".into()
    } else {
        plain_name(&name)
    }
}

/// What a file is to the show, which says which kinds of file it may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Is {
    /// A picture, a film, a song or a sound.
    Media,
    /// The same, or a folder of pictures played as a film.
    Frames,
    /// Where a sound goes as it plays.
    Track,
}

fn ending(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn may_go(path: &Path, is: Is) -> bool {
    let ending = ending(path);
    let is_one = |of: &[&str]| of.contains(&ending.as_str());
    match is {
        Is::Track => ending == "json",
        Is::Media | Is::Frames => {
            is_one(crate::state::MEDIA_EXTENSIONS)
                || is_one(&lumap_sources::audio::EXTENSIONS)
                || is_one(&MORE_FILMS)
        }
    }
}

/// The search for a show's files.
#[derive(Default)]
struct Look {
    /// The folder the show's relative names start from.
    base: PathBuf,
    files: Vec<Copying>,
    missing: Vec<String>,
    scan_bytes: Option<u64>,
    /// Names given in the pack, in small letters: `A.png` and `a.png` are one file on Windows.
    taken: HashSet<String>,
    /// What each file found here is called in the pack.
    placed: HashMap<PathBuf, String>,
    /// What each name in the show became.
    named: HashMap<(String, Is), String>,
}

impl Look {
    /// Finds every picture, film and song of `project` and names each as the pack has it.
    fn media_of(&mut self, project: &mut Project) {
        // Read before the names change: they are part of what the made show is checked against.
        let beatmap = &project.beatmap;
        let up_to_date = beatmap.made_from.is_some() && !beatmap.stale(&project.soundtrack);
        self.sources(&mut project.sources);
        self.pieces(&mut project.ambient.pieces);
        let mut rooms = read_custom_atmospheres(project);
        if !rooms.is_empty() {
            for room in &mut rooms {
                self.sources(&mut room.owned_sources);
                self.pieces(&mut room.pieces);
            }
            write_custom_atmospheres(project, &rooms);
        }
        let mut loops = crate::state::soundboard::read_soundboard_loops(project);
        if !loops.is_empty() {
            for sound in &mut loops {
                if let Some(name) = sound.clip_id.strip_prefix("custom:") {
                    sound.clip_id = format!("custom:{}", self.name(name, Is::Media));
                }
            }
            crate::state::soundboard::write_soundboard_loops(project, &loops);
        }
        // What was heard in a song is found by the song's name.
        project.beatmap.retain_songs_of(&project.soundtrack);
        for beat in &mut project.beatmap.songs {
            beat.path = self.name(&beat.path, Is::Media);
        }
        for track in &mut project.soundtrack.tracks {
            track.path = self.name(&track.path, Is::Media);
        }
        if up_to_date {
            project.beatmap.made_from = Some(project.beatmap.fingerprint(&project.soundtrack));
        }
    }

    fn sources(&mut self, sources: &mut [Source]) {
        for source in sources {
            match &mut source.kind {
                SourceKind::Image { path } | SourceKind::Video { path, .. } => {
                    *path = self.name(path, Is::Media);
                }
                SourceKind::Sequence { path, .. } => *path = self.name(path, Is::Frames),
                _ => {}
            }
        }
    }

    fn pieces(&mut self, pieces: &mut [Piece]) {
        for sound in pieces.iter_mut().filter_map(|p| p.sound.as_mut()) {
            sound.path = self.name(&sound.path.to_string_lossy(), Is::Media).into();
            if let Some(track) = &mut sound.track {
                *track = self.name(&track.to_string_lossy(), Is::Track).into();
            }
        }
    }

    /// What `name` in the show is called in the pack. One that cannot go gets a name there too:
    /// whoever has the file can put it in, and no folder of this computer is told.
    fn name(&mut self, name: &str, is: Is) -> String {
        if name.trim().is_empty() || name.starts_with(SCHEME) {
            return name.to_string();
        }
        let key = (name.to_string(), is);
        if let Some(done) = self.named.get(&key) {
            return done.clone();
        }
        let done = self.find(name, is).unwrap_or_else(|why| {
            let short = short(name);
            self.missing.push(format!("{short} ({why})"));
            self.free(&plain_name(short))
        });
        self.named.insert(key, done.clone());
        done
    }

    fn find(&mut self, name: &str, is: Is) -> Result<String, String> {
        if let Some(why) = remote(name) {
            return Err(why.what().into());
        }
        let at = lumap_sources::resolve(name, &self.base);
        let there = std::fs::metadata(&at).map_err(|_| "not found")?;
        let frames = is == Is::Frames && there.is_dir();
        if !frames && !(there.is_file() && may_go(&at, is)) {
            return Err("not a picture, a film or a song".into());
        }
        let real = at.canonicalize().map_err(|_| "not found")?;
        // A link may have a picture's name and lead to another kind of file.
        if !frames && !may_go(&real, is) {
            return Err("not a picture, a film or a song".into());
        }
        if let Some(done) = self.placed.get(&real) {
            return Ok(done.clone());
        }
        let own = real.file_name().unwrap_or_default().to_string_lossy();
        let to = if frames {
            let pictures = pictures_in(&at);
            if pictures.is_empty() {
                return Err("a folder with no pictures in it".into());
            }
            let folder = self.free(&plain_name(&own));
            for (from, bytes) in pictures {
                let own = from.file_name().unwrap_or_default().to_string_lossy();
                let to = self.free_in(&folder, &plain_name(&own));
                self.files.push(Copying { from, to, bytes });
            }
            folder
        } else {
            let to = self.free(&plain_name(&own));
            self.files.push(Copying {
                from: at,
                to: to.clone(),
                bytes: there.len(),
            });
            to
        };
        self.placed.insert(real, to.clone());
        Ok(to)
    }

    /// `name` in the pack's media folder, or `name (2)` when that is another file's.
    fn free(&mut self, name: &str) -> String {
        self.free_in(MEDIA, name)
    }

    fn free_in(&mut self, folder: &str, name: &str) -> String {
        let (stem, ending) = split(name);
        let mut to = format!("{folder}/{name}");
        let mut n = 2;
        while !self.taken.insert(to.to_lowercase()) {
            to = format!("{folder}/{stem} ({n}){ending}");
            n += 1;
        }
        to
    }

    /// Finds the room scans of `project`: they go with the show when `with_scan` says so, and
    /// otherwise the packed show has none. The walkaround photos and the photos kept of a scan
    /// show somebody's room and are not needed to play it: they never go.
    fn scans_of(&mut self, project: &mut Project, stem: &str, with_scan: bool) {
        project.walkaround = None;
        let root = scan_root(Path::new(stem));
        for output in &mut project.outputs {
            let Some(name) = output.scan.take().filter(|name| !name.trim().is_empty()) else {
                continue;
            };
            let at = lumap_sources::resolve(&name, &self.base);
            let what = format!("the scan of {}", output.id);
            // A folder that holds the show itself holds more than a scan.
            let holds_the_show = match (at.canonicalize(), self.base.canonicalize()) {
                (Ok(at), Ok(base)) => base.starts_with(at),
                _ => false,
            };
            if holds_the_show || !at.join("scan.toml").is_file() {
                if with_scan {
                    self.missing.push(format!("{what} (not found)"));
                }
                continue;
            }
            let mut files = Vec::new();
            if let Err(e) = scan_files(&at, "", &mut files) {
                if with_scan {
                    self.missing.push(format!("{what} ({e})"));
                }
                continue;
            }
            *self.scan_bytes.get_or_insert(0) += files.iter().map(|f| f.bytes).sum::<u64>();
            if !with_scan {
                continue;
            }
            let Some(home) = folders::folder_of(&root, &output.id) else {
                self.missing
                    .push(format!("{what} ({})", folders::NOT_A_FOLDER));
                continue;
            };
            let home = home.to_string_lossy().replace('\\', "/");
            self.files.extend(files.into_iter().map(|f| Copying {
                to: format!("{home}/{}", f.to),
                ..f
            }));
            output.scan = Some(home);
        }
    }
}

fn is_picture(path: &Path) -> bool {
    ["png", "jpg", "jpeg"].contains(&ending(path).as_str())
}

/// The pictures right in the folder `dir`, as a sequence plays them.
fn pictures_in(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut found: Vec<(PathBuf, u64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        // A link may have a picture's name and lead to another kind of file.
        .filter(|p| is_picture(p) && p.canonicalize().is_ok_and(|real| is_picture(&real)))
        .filter_map(|p| Some((std::fs::metadata(&p).ok().filter(|m| m.is_file())?.len(), p)))
        .map(|(bytes, path)| (path, bytes))
        .collect();
    found.sort();
    found
}

/// Every file of the scan folder `dir` and the folders in it, named from it. Links are not
/// followed, and the photos kept with it are left (see `scan::tape`).
fn scan_files(dir: &Path, inside: &str, files: &mut Vec<Copying>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let own = entry.file_name();
        if own == tape::FOLDER {
            continue;
        }
        let to = format!("{inside}{}", own.to_string_lossy());
        if kind.is_dir() {
            scan_files(&entry.path(), &format!("{to}/"), files)?;
        } else if kind.is_file() {
            files.push(Copying {
                from: entry.path(),
                to,
                bytes: entry.metadata()?.len(),
            });
        }
    }
    Ok(())
}

/// Hands the file of every widget in `sources` to `clear`, and what it is for.
fn widget_files(sources: &mut [Source], clear: &mut dyn FnMut(&mut String, &str)) {
    for source in sources {
        if let SourceKind::Widget(widget) = &mut source.kind {
            clear(&mut widget.path, &format!("the files of {}", source.id));
        }
    }
}

/// Hands every sound file of the clocks in `pieces` to `clear`, taken out of its place.
fn clock_files(pieces: &mut [Piece], clear: &mut dyn FnMut(&mut String, &str)) {
    for audio in pieces.iter_mut().map(|p| &mut p.audio) {
        for slot in [
            &mut audio.custom_tick_path,
            &mut audio.custom_tock_path,
            &mut audio.custom_minute_path,
            &mut audio.custom_chime_path,
        ] {
            if let Some(mut name) = slot.take() {
                clear(&mut name, "your own clock sounds");
            }
        }
    }
}

/// Takes out of `project` the names of files that lumap looks for by their full name on this
/// computer (a widget's photos or list, the companion's face, sounds of the clocks and of the
/// controllers): they would not be found from a pack's folder, and tell whose computer this is.
/// Returns what each was for.
fn leave_own_files(project: &mut Project) -> Vec<String> {
    let mut own = Vec::new();
    let mut clear = |name: &mut String, what: &str| {
        if !std::mem::take(name).trim().is_empty() && !own.iter().any(|o| o == what) {
            own.push(what.to_string());
        }
    };
    widget_files(&mut project.sources, &mut clear);
    clock_files(&mut project.ambient.pieces, &mut clear);
    let mut rooms = read_custom_atmospheres(project);
    if !rooms.is_empty() {
        for room in &mut rooms {
            widget_files(&mut room.owned_sources, &mut clear);
            clock_files(&mut room.pieces, &mut clear);
        }
        write_custom_atmospheres(project, &rooms);
    }
    let face = "the companion's face";
    clear(&mut project.companion.avatar_path, face);
    match &mut project.companion.avatar_rig {
        Some(AvatarRig::SpriteSheet(sheet)) => clear(&mut sheet.path, face),
        Some(AvatarRig::Layered(layers)) => {
            for name in [
                &mut layers.base_path,
                &mut layers.eyes_open_path,
                &mut layers.eyes_closed_path,
                &mut layers.mouth_closed_path,
                &mut layers.mouth_open_path,
            ] {
                clear(name, face);
            }
        }
        None => {}
    }
    let grab = &mut project.followers.grab;
    for slot in [
        &mut grab.custom_grab_sound,
        &mut grab.custom_snap_sound,
        &mut grab.custom_drop_sound,
        &mut grab.custom_cancel_sound,
        &mut grab.custom_wall_button_sound,
        &mut grab.custom_layout_recall_sound,
        &mut grab.custom_menu_open_sound,
        &mut grab.custom_menu_hover_sound,
        &mut grab.custom_dwell_tick_sound,
        &mut grab.custom_menu_select_sound,
        &mut grab.gyro_audio.custom_loop_path,
    ] {
        if let Some(mut name) = slot.take() {
            clear(&mut name, "your own controller sounds");
        }
    }
    own
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "pack_tests.rs"]
mod tests;
