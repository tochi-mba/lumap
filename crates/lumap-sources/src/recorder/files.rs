//! Where recordings go and what they are called.
//!
//! A recording is named after its show and numbered: `<show> - take 03.mp4`, in a `recordings`
//! folder beside the show. While it is written it ends in `.recording.mp4`; that file plays
//! however the recording ended, and is turned into the plain `.mp4` when it ends well, or the
//! next time a recording starts in the same folder. The folder is a person's, so only a file
//! with lumap's own mark beside it ([`super::mark`]) is ever tidied that way.

use super::alive::Alive;
use super::mark::{self, FileMark, MARK_SUFFIX};
use crate::record::{Encoders, PART_SUFFIX};
use lumap_core::words::count;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Reads the free bytes on the disk that holds a folder, when the system tells.
pub type Space = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// Under this much free disk no recording starts and a running one stops: the show's own
/// autosave, the logs and the system need what is left.
pub const FLOOR: u64 = 500 * 1024 * 1024;
/// Under this much the recorder says the disk is filling up.
pub const LOW: u64 = 2 * 1024 * 1024 * 1024;
/// A part file untouched for this long belongs to no running recording.
const LEFTOVER_AGE: Duration = Duration::from_mins(1);
/// The longest show name a file name carries.
const NAME_CHARS: usize = 60;
/// What a film ends in while the music is laid under it, beside the silent one.
const SOUND_SUFFIX: &str = ".sound.tmp";
/// What a clip off a camera's card is named after its camera ([`super::card_film`]). lumap up
/// to 0.16.0 wrote one under a recording's part name, where an interrupted one is half a clip.
const CARD_END: &str = " card";
/// Why a film is not finished once its writer was given up ([`Alive`]).
pub(super) const GIVEN_UP: &str = "its disk stopped answering";

/// Where the film `file` is written with its music before it takes the silent one's place.
pub fn sound_temp(file: &Path) -> PathBuf {
    let stem = file.file_stem().unwrap_or(file.as_os_str());
    let mut name = stem.to_os_string();
    name.push(SOUND_SUFFIX);
    file.with_file_name(name)
}

/// What a recording needs to know about where it goes.
#[derive(Clone)]
pub struct Plan {
    /// The show's name: the file is named after it.
    pub show: String,
    /// Folders to record into: the first that can be written to is used.
    pub folders: Vec<PathBuf>,
    /// Reads the free disk space.
    pub space: Space,
    /// The part of the camera's picture recorded (left, top, right, bottom, as shares of it):
    /// where the projectors show, at the picture's shape (see [`crate::record::crop`]). `None` records
    /// the whole picture.
    pub crop: Option<[f64; 4]>,
}

/// The real disk: the free space of the nearest folder that exists.
pub fn disk() -> Space {
    Arc::new(|dir: &Path| {
        dir.ancestors()
            .find(|d| d.is_dir())
            .and_then(|d| fs4::available_space(d).ok())
    })
}

/// The folders a recording may go to, best first: the one the user chose, `recordings` beside
/// the show, then lumap's folder among the user's videos.
pub fn folders(chosen: &str, show: Option<&Path>, videos: Option<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |dir: PathBuf| {
        if !out.contains(&dir) {
            out.push(dir);
        }
    };
    if !chosen.trim().is_empty() {
        add(PathBuf::from(chosen.trim()));
    }
    if let Some(dir) = show.and_then(Path::parent) {
        add(dir.join("recordings"));
    }
    if let Some(videos) = videos {
        add(videos.join("lumap"));
    }
    out
}

/// A show's name as a file name every system takes: nothing Windows refuses, no longer than
/// `NAME_CHARS`, never empty and never one of the names Windows keeps for devices.
pub fn clean_name(show: &str) -> String {
    clean_segment(show, "show")
}

/// Any piece of a file name (a show's name, a camera's) cleaned by [`clean_name`]'s rules:
/// control characters and what Windows refuses become spaces, runs of spaces one, dots and
/// spaces at the ends go, it is cut to `NAME_CHARS`, `fallback` stands in for nothing left, and
/// a device name (`CON`, `NUL`, `COM1`...) is followed by `fallback` so Windows takes it.
pub fn clean_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let joined: String = words.join(" ").chars().take(NAME_CHARS).collect();
    let name = joined.trim_matches([' ', '.']).to_string();
    if name.is_empty() {
        return fallback.into();
    }
    let upper = name.to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit()));
    if device {
        format!("{name} {fallback}")
    } else {
        name
    }
}

/// The take number in a file called `<name> - take NN...`, whatever its case and ending.
fn take_of(file: &str, name: &str) -> Option<u32> {
    let prefix = format!("{} - take ", name.to_lowercase());
    let rest = file.to_lowercase();
    let digits: String = rest
        .strip_prefix(&prefix)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Makes `dir` and claims the next take in it for the show called `name`: returns the part
/// file (made, empty, so no other lumap takes the same number) and the finished file's path.
pub fn claim(dir: &Path, name: &str) -> std::io::Result<(PathBuf, PathBuf)> {
    std::fs::create_dir_all(dir)?;
    let last = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| take_of(&e.file_name().to_string_lossy(), name))
        .max()
        .unwrap_or(0);
    let mut why = std::io::Error::other("no take number is free");
    for take in last + 1..last + 1000 {
        let stem = format!("{name} - take {take:02}");
        let done = dir.join(format!("{stem}.mp4"));
        if done.exists() {
            continue;
        }
        let part = dir.join(format!("{stem}{PART_SUFFIX}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
        {
            Ok(_) => return Ok((part, done)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => why = e,
            Err(e) => return Err(e),
        }
    }
    Err(why)
}

/// Makes `dir` and claims another camera's film of take `take` of the show called `show`
/// ([`super::multicam::angle_filename`]): returns the part file (made, empty) and the finished
/// file's path. Refused when that camera's film of the take is there already.
pub fn claim_angle(
    dir: &Path,
    show: &str,
    take: u32,
    camera: &str,
) -> std::io::Result<(PathBuf, PathBuf)> {
    std::fs::create_dir_all(dir)?;
    let name = super::multicam::angle_filename(show, take, camera);
    let done = dir.join(&name);
    if done.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{name} is there already"),
        ));
    }
    let stem = name.strip_suffix(".mp4").unwrap_or(&name);
    let part = dir.join(format!("{stem}{PART_SUFFIX}"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)?;
    Ok((part, done))
}

/// Turns the part file of a recording that has ended into its finished file and returns it. A
/// part file that cannot be tidied is kept under the finished name (it still plays), or where
/// it is when even that fails. An empty one is removed: nothing was recorded. One whose size
/// cannot be read is left where it is. No file that has the finished name already is replaced:
/// the film then goes beside it, as `<finished name> (recovered).mp4`.
///
/// `alive` is given the signs that it goes on. `None` when the writer was given up meanwhile
/// ([`Alive::given_up`]): from then on nothing is touched.
pub fn finish(
    encoders: &dyn Encoders,
    alive: &Arc<Alive>,
    part: &Path,
    done: &Path,
) -> Option<PathBuf> {
    match std::fs::metadata(part) {
        Ok(meta) if meta.len() > 0 => {}
        Ok(_) => {
            // Asked before each thing that is taken away or renamed: the look before it may have
            // been what hung.
            if alive.step() {
                let _ = std::fs::remove_file(part);
            }
            return None;
        }
        Err(why) => {
            log::warn!("cannot look at {}: {why}", part.display());
            return None;
        }
    }
    match tidied(encoders, alive, part, done) {
        _ if !alive.step() => None,
        Ok(film) => {
            let _ = std::fs::remove_file(part);
            Some(film)
        }
        Err(why) => {
            log::warn!("{} is kept as it was written: {why}", part.display());
            Some(renamed(alive, part, done).unwrap_or_else(|| part.to_path_buf()))
        }
    }
}

/// Gives the part file `part` its finished name as it is, `done` or what [`free_name`] gives
/// instead, and returns that. `None` when it stays where it was.
fn renamed(alive: &Alive, part: &Path, done: &Path) -> Option<PathBuf> {
    let film = free_name(done)?;
    if !alive.step() {
        return None;
    }
    // Over the empty file just made under that name, so over nobody else's.
    if let Err(why) = std::fs::rename(part, &film) {
        log::warn!("{} keeps its name: {why}", part.display());
        give_back(alive, &film);
        return None;
    }
    Some(film)
}

/// Makes `path`, a file to be written, empty. An error when anything has that name already, a
/// link that leads nowhere included, so whoever writes there next writes over nobody's file.
pub fn make_new(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(drop)
}

/// The name a finished film gets: `done`, or `<done> (recovered).mp4` when there is something
/// called that already. An empty file is made under it, which holds the name. `None` when both
/// are taken or the folder takes no file.
fn free_name(done: &Path) -> Option<PathBuf> {
    let mut name = done.file_stem()?.to_os_string();
    name.push(" (recovered).mp4");
    [done.to_path_buf(), done.with_file_name(name)]
        .into_iter()
        .find(|film| make_new(film).is_ok())
}

/// Takes away the empty file [`free_name`] made, when nothing was written into it.
fn give_back(alive: &Alive, film: &Path) {
    let empty = std::fs::symlink_metadata(film).is_ok_and(|m| m.is_file() && m.len() == 0);
    if empty && alive.step() {
        let _ = std::fs::remove_file(film);
    }
}

/// Makes the ordinary video of the part file `part`, called `done` or what [`free_name`] gives
/// instead, and returns it once there is something in it: the part file is only given up for a
/// film that is there. When it comes back with `alive` given up, nothing may be touched.
fn tidied(
    encoders: &dyn Encoders,
    alive: &Arc<Alive>,
    part: &Path,
    done: &Path,
) -> Result<PathBuf, String> {
    if !alive.step() {
        return Err(GIVEN_UP.into());
    }
    let film = free_name(done).ok_or("no file can be made under its finished name")?;
    if !alive.step() {
        return Err(GIVEN_UP.into());
    }
    alive.watch(part, &film);
    let made = encoders.tidy(part, &film);
    if !alive.step() {
        return Err(GIVEN_UP.into());
    }
    let made = made.and_then(|()| {
        if std::fs::metadata(&film).map_or(0, |m| m.len()) == 0 {
            return Err("ffmpeg wrote nothing".to_string());
        }
        Ok(())
    });
    if made.is_err() {
        give_back(alive, &film);
    }
    made.map(|()| film)
}

/// What [`leftovers`] did with a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leftovers {
    /// How many interrupted recordings were finished.
    pub finished: usize,
    /// The names of the files called like an interrupted recording that lumap cannot tell are
    /// its own (an older lumap's or a person's: they have no mark, or one that was put for
    /// another file). Not one was touched.
    pub untouched: Vec<String>,
}

impl Leftovers {
    /// What the recording's result says of the files left alone; `None` when there are none.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        let first = self.untouched.first()?;
        let (files, are, it) = match self.untouched.len() {
            1 => (first.clone(), "it looks like an unfinished recording", "it"),
            n => (
                format!("{first} and {}", count(n - 1, "more file")),
                "they look like unfinished recordings",
                "them",
            ),
        };
        Some(format!(
            "lumap left {files} in the folder alone: {are}, but lumap cannot tell that it made \
             {it}. Such a film plays; take .recording out of its name to see it among the takes."
        ))
    }
}

/// Finishes the part files that recordings left in `dir` when lumap or the computer stopped
/// under them. Only files with lumap's mark beside them are looked at ([`super::mark`]), and of
/// those not one that is being written (its mark is held), that was touched in the last minute,
/// that cannot be read, or that is not the one its mark was put for. A film with sound that was
/// never completed is removed when its silent film is there.
///
/// Everything else in the folder is a person's and stays as it is. Interrupted recordings from
/// before there were marks, and a film put where a marked one was, are named in
/// [`Leftovers::untouched`], for the person to settle.
///
/// `alive` is given the signs that it goes on; once it is given up nothing more is touched.
pub fn leftovers(
    encoders: &dyn Encoders,
    alive: &Arc<Alive>,
    dir: &Path,
    now: SystemTime,
) -> Leftovers {
    let mut out = Leftovers::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    // Listed before anything is finished, since that adds and removes files.
    let names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    for name in &names {
        if !alive.step() {
            break;
        }
        if let Some(file) = name.strip_suffix(MARK_SUFFIX) {
            match settle_marked(encoders, alive, dir, file, now) {
                Marked::Finished => out.finished += 1,
                Marked::NotOurs if is_take_part(file) => out.untouched.push(file.to_string()),
                Marked::NotOurs | Marked::Left => {}
            }
            continue;
        }
        let path = dir.join(name);
        if is_take_part(name)
            && matches!(mark::path_for(&path).try_exists(), Ok(false))
            && at_rest(&path, now).is_some_and(|len| len > 0)
        {
            log::info!("{} has no mark of lumap's: left alone", path.display());
            out.untouched.push(name.clone());
        }
    }
    out.untouched.sort();
    out
}

/// What came of a file with a mark beside it.
enum Marked {
    /// It was an interrupted recording and is finished.
    Finished,
    /// It is not the file the mark was put for, or that cannot be told: not touched.
    NotOurs,
    /// Anything else: still being written, gone, tidied away, or not to be finished now.
    Left,
}

/// Tidies `file` of `dir`, which has a mark beside it.
fn settle_marked(
    encoders: &dyn Encoders,
    alive: &Arc<Alive>,
    dir: &Path,
    file: &str,
    now: SystemTime,
) -> Marked {
    let part = dir.join(file);
    let film = file.strip_suffix(PART_SUFFIX);
    let sound = file.strip_suffix(SOUND_SUFFIX);
    if film.is_none() && sound.is_none() {
        return Marked::Left;
    }
    // A mark just made may not be locked yet.
    if at_rest(&mark::path_for(&part), now).is_none() {
        return Marked::Left;
    }
    // Held: the file is being written, however long ago the last of it reached the disk.
    let Some(mark) = FileMark::take(&part) else {
        return Marked::Left;
    };
    if matches!(part.try_exists(), Ok(false)) {
        if alive.step() {
            mark.settle();
        }
        return Marked::Left;
    }
    let Some(len) = at_rest(&part, now) else {
        return Marked::Left;
    };
    if !mark.fits() {
        log::info!("{} is not what its mark was put for", part.display());
        return if len > 0 {
            Marked::NotOurs
        } else {
            Marked::Left
        };
    }
    if !alive.step() {
        return Marked::Left;
    }
    let mut came = Marked::Left;
    if let Some(stem) = film {
        if len == 0 {
            let _ = std::fs::remove_file(&part);
        } else {
            match tidied(encoders, alive, &part, &dir.join(format!("{stem}.mp4"))) {
                _ if !alive.step() => return Marked::Left,
                Ok(done) => {
                    log::info!("finished an interrupted recording: {}", done.display());
                    let _ = std::fs::remove_file(&part);
                    came = Marked::Finished;
                }
                Err(why) => log::warn!("cannot finish {}: {why}", part.display()),
            }
        }
    } else if let Some(stem) = sound {
        let silent = std::fs::metadata(dir.join(format!("{stem}.mp4")));
        if silent.is_ok_and(|m| m.is_file() && m.len() > 0) && alive.step() {
            let _ = std::fs::remove_file(&part);
        }
    }
    if alive.step() {
        mark.settle();
    }
    came
}

/// The size of the file at `path` when nobody has touched it for [`LEFTOVER_AGE`]: `None` for
/// a newer one, a link, a folder, and whatever cannot be read. The file itself is asked, not
/// the folder's list, which on Windows can be old while a file is being written.
fn at_rest(path: &Path, now: SystemTime) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let age = now.duration_since(meta.modified().ok()?).ok()?;
    (meta.is_file() && age >= LEFTOVER_AGE).then(|| meta.len())
}

/// True for a file named the way lumap names a take while it films it, `<show> - take NN` with
/// or without ` - <camera>`, and not for a clip off a camera's card.
fn is_take_part(file: &str) -> bool {
    let Some(stem) = file.strip_suffix(PART_SUFFIX) else {
        return false;
    };
    // A show may have ` - take ` in its own name.
    let sep = " - take ";
    !stem.ends_with(CARD_END)
        && stem.match_indices(sep).any(|(at, _)| {
            let rest = &stem[at + sep.len()..];
            let tail = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            let camera = tail.strip_prefix(" - ").is_some_and(|c| !c.is_empty());
            at > 0 && rest.len() - tail.len() >= 2 && (tail.is_empty() || camera)
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::record::FakeEncoders;

    #[test]
    fn recordings_go_to_the_chosen_folder_then_beside_the_show_then_to_the_videos() {
        let show = Path::new("shows/dream.lumap.toml");
        let videos = Some(PathBuf::from("Videos"));
        assert_eq!(
            folders("  D:/takes ", Some(show), videos.clone()),
            vec![
                PathBuf::from("D:/takes"),
                PathBuf::from("shows/recordings"),
                PathBuf::from("Videos/lumap")
            ]
        );
        // A show that was never saved has no folder of its own.
        assert_eq!(
            folders("", None, videos),
            vec![PathBuf::from("Videos/lumap")]
        );
        // The same folder twice is one folder.
        assert_eq!(
            folders("shows/recordings", Some(show), None),
            vec![PathBuf::from("shows/recordings")]
        );
        assert!(folders("", None, None).is_empty());
    }

    #[test]
    fn a_show_name_becomes_a_file_name_every_system_takes() {
        assert_eq!(clean_name("Dream"), "Dream");
        assert_eq!(clean_name("  a/b\\c: d?  "), "a b c d");
        assert_eq!(clean_name("what <is> \"this\"|*"), "what is this");
        assert_eq!(clean_name("tabs\tand\nlines"), "tabs and lines");
        assert_eq!(clean_name("ends with dots..."), "ends with dots");
        assert_eq!(clean_name(""), "show");
        assert_eq!(clean_name(" ./\\. "), "show");
        assert_eq!(clean_name("nul"), "nul show");
        assert_eq!(clean_name("COM3"), "COM3 show");
        assert_eq!(clean_name("Common"), "Common");
        // Letters of any script stay; a long name is cut, not refused.
        assert_eq!(clean_name("Rêve d'été 夢"), "Rêve d'été 夢");
        let long = "x".repeat(200);
        assert_eq!(clean_name(&long).chars().count(), NAME_CHARS);
    }

    #[test]
    fn each_recording_claims_the_next_take() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("not yet").join("recordings");
        let (part, done) = claim(&folder, "Dream").unwrap();
        assert!(part.ends_with("Dream - take 01.recording.mp4") && part.is_file());
        assert!(done.ends_with("Dream - take 01.mp4") && !done.exists());
        // The claimed number is taken, whether its file is still a part file or finished.
        let (second, _) = claim(&folder, "Dream").unwrap();
        assert!(second.ends_with("Dream - take 02.recording.mp4"));
        std::fs::write(folder.join("dream - TAKE 07.mp4"), b"x").unwrap();
        std::fs::write(folder.join("Dream - take 03 (recovered).mp4"), b"x").unwrap();
        std::fs::write(folder.join("Other - take 40.mp4"), b"x").unwrap();
        std::fs::write(folder.join("Dream - notes.txt"), b"x").unwrap();
        let (next, done) = claim(&folder, "Dream").unwrap();
        assert!(next.ends_with("Dream - take 08.recording.mp4"));
        assert!(done.ends_with("Dream - take 08.mp4"));
        // Another show counts its own takes.
        assert!(claim(&folder, "Other")
            .unwrap()
            .0
            .ends_with("Other - take 41.recording.mp4"));
        // A folder that cannot be made is an error, not a panic.
        std::fs::write(dir.path().join("a file"), b"x").unwrap();
        assert!(claim(&dir.path().join("a file").join("recordings"), "Dream").is_err());
    }

    #[test]
    fn another_camera_claims_its_film_of_the_show_camera_s_take() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recordings");
        let (part, done) = claim(&folder, "Dream").unwrap();
        assert!(done.ends_with("Dream - take 01.mp4"));
        let (side_part, side) = claim_angle(&folder, "Dream", 1, "Side\tcam").unwrap();
        assert!(side_part.ends_with("Dream - take 01 - Side cam.recording.mp4"));
        assert!(side_part.is_file() && side.ends_with("Dream - take 01 - Side cam.mp4"));
        // The same camera's film of the take is claimed once.
        assert!(claim_angle(&folder, "Dream", 1, "Side cam").is_err());
        std::fs::write(&side, b"x").unwrap();
        std::fs::remove_file(&side_part).unwrap();
        assert!(claim_angle(&folder, "Dream", 1, "Side cam").is_err());
        // Another camera's film of a take counts as that take: the next take is 02.
        std::fs::remove_file(&part).unwrap();
        let (_, next) = claim(&folder, "Dream").unwrap();
        assert!(next.ends_with("Dream - take 02.mp4"));
    }

    #[test]
    fn a_finished_recording_is_tidied_and_one_that_cannot_be_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeEncoders::default();
        let (part, done) = claim(dir.path(), "Dream").unwrap();
        // Nothing recorded: no file at all.
        assert_eq!(finish(&fake, &Arc::default(), &part, &done), None);
        assert!(!part.exists() && !done.exists());
        // Tidied: the plain file stays, the part file goes.
        std::fs::write(&part, b"video").unwrap();
        assert_eq!(
            finish(&fake, &Arc::default(), &part, &done),
            Some(done.clone())
        );
        assert!(!part.exists() && std::fs::read(&done).unwrap() == b"video");
        // Cannot be tidied: the part file is kept under the finished name.
        fake.tidy_fails(true);
        let (part, done) = claim(dir.path(), "Dream").unwrap();
        std::fs::write(&part, b"fragments").unwrap();
        assert_eq!(
            finish(&fake, &Arc::default(), &part, &done),
            Some(done.clone())
        );
        assert!(!part.exists() && std::fs::read(&done).unwrap() == b"fragments");
    }

    #[test]
    fn a_film_put_under_the_finished_name_meanwhile_is_never_replaced() {
        for fails in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let fake = FakeEncoders::default();
            fake.tidy_fails(fails);
            let (part, done) = claim(dir.path(), "Dream").unwrap();
            std::fs::write(&part, b"video").unwrap();
            std::fs::write(&done, b"mine").unwrap();
            let beside = dir.path().join("Dream - take 01 (recovered).mp4");
            assert_eq!(
                finish(&fake, &Arc::default(), &part, &done),
                Some(beside.clone())
            );
            assert_eq!(std::fs::read(&done).unwrap(), b"mine");
            assert_eq!(std::fs::read(&beside).unwrap(), b"video");
            assert!(!part.exists());
            // Both names taken: the film stays where it was written.
            std::fs::write(&part, b"again").unwrap();
            assert_eq!(
                finish(&fake, &Arc::default(), &part, &done),
                Some(part.clone())
            );
            assert_eq!(std::fs::read(&part).unwrap(), b"again");
            assert_eq!(std::fs::read(&done).unwrap(), b"mine");
            assert_eq!(std::fs::read(&beside).unwrap(), b"video");
        }
    }

    #[test]
    fn a_persons_film_put_where_a_marked_one_was_is_left_alone_and_told_of() {
        let dir = tempfile::tempdir().unwrap();
        mark::needs_made_times(dir.path());
        let fake = FakeEncoders::default();
        let name = "Dream - take 01.recording.mp4";
        let film = dir.path().join(name);
        std::fs::write(&film, b"mine").unwrap();
        drop(FileMark::put(&film).unwrap());
        // As if the mark had been put an hour before this film was made.
        let mark = mark::path_for(&film);
        let text = std::fs::read_to_string(&mark).unwrap();
        let (words, made) = text.trim_end().rsplit_once(' ').unwrap();
        let earlier = made.parse::<u64>().unwrap() - 3_600_000;
        std::fs::write(&mark, format!("{words} {earlier}\n")).unwrap();
        let later = SystemTime::now() + Duration::from_mins(2);
        let left = leftovers(&fake, &Arc::default(), dir.path(), later);
        assert_eq!((left.finished, left.untouched), (0, vec![name.to_string()]));
        assert_eq!(std::fs::read(&film).unwrap(), b"mine");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        // Moved away, it leaves only a stray mark, which goes.
        std::fs::rename(&film, dir.path().join("mine.mp4")).unwrap();
        assert_eq!(
            leftovers(&fake, &Arc::default(), dir.path(), later),
            Leftovers::default()
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_film_whose_mark_does_not_say_when_it_was_made_is_left_alone() {
        // What a drive that keeps no such time leaves, on whatever drive the test runs.
        let dir = tempfile::tempdir().unwrap();
        let silent = dir.path().join("Dream - take 02.mp4");
        std::fs::write(&silent, b"silent").unwrap();
        let name = "Dream - take 01.recording.mp4";
        let marked = [dir.path().join(name), sound_temp(&silent)];
        for file in &marked {
            std::fs::write(file, b"film").unwrap();
            drop(FileMark::put(file).unwrap());
            let mark = mark::path_for(file);
            let text = std::fs::read_to_string(&mark).unwrap();
            let words = text.lines().next().unwrap();
            std::fs::write(&mark, format!("{words}\n")).unwrap();
        }
        let later = SystemTime::now() + Duration::from_mins(2);
        let left = leftovers(&FakeEncoders::default(), &Arc::default(), dir.path(), later);
        assert_eq!((left.finished, left.untouched), (0, vec![name.to_string()]));
        for file in &marked {
            assert_eq!(std::fs::read(file).unwrap(), b"film");
        }
        // The silent film, the two files and their marks.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 5);
    }

    #[test]
    fn interrupted_recordings_are_finished_the_next_time() {
        let dir = tempfile::tempdir().unwrap();
        mark::needs_made_times(dir.path());
        let fake = FakeEncoders::default();
        let part = |name: &str| dir.path().join(format!("{name}{PART_SUFFIX}"));
        std::fs::write(part("Dream - take 01"), b"one").unwrap();
        std::fs::write(part("Dream - take 02"), b"two").unwrap();
        std::fs::write(dir.path().join("Dream - take 02.mp4"), b"already").unwrap();
        std::fs::write(part("Dream - take 03"), b"").unwrap();
        // Dropped like this, a mark is what a crash leaves.
        let crashed = |file: &Path| drop(FileMark::put(file).unwrap());
        for n in 1..=3 {
            crashed(&part(&format!("Dream - take 0{n}")));
        }
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
        let finished = |now| leftovers(&fake, &Arc::default(), dir.path(), now).finished;
        // Just written: they may be another lumap's, recording now.
        assert_eq!(finished(SystemTime::now()), 0);
        assert!(part("Dream - take 01").exists());
        // Two minutes on, they are nobody's.
        let later = SystemTime::now() + Duration::from_mins(2);
        assert_eq!(finished(later), 2);
        let read = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
        assert_eq!(read("Dream - take 01.mp4"), b"one");
        assert_eq!(read("Dream - take 02.mp4"), b"already");
        assert_eq!(read("Dream - take 02 (recovered).mp4"), b"two");
        for n in 1..=3 {
            let part = part(&format!("Dream - take 0{n}"));
            assert!(!part.exists() && !mark::path_for(&part).exists());
        }
        // A film with sound that was never completed goes, once it is nobody's; its silent
        // film stays.
        let half = sound_temp(&dir.path().join("Dream - take 01.mp4"));
        assert_eq!(half, dir.path().join("Dream - take 01.sound.tmp"));
        assert_eq!(sound_temp(Path::new("a.b.mp4")), Path::new("a.b.sound.tmp"));
        std::fs::write(&half, b"half").unwrap();
        crashed(&half);
        assert_eq!(finished(SystemTime::now()), 0);
        assert!(half.exists());
        assert_eq!(finished(later), 0);
        assert!(!half.exists() && read("Dream - take 01.mp4") == b"one");
        // With no silent film beside it, it may be all there is: it stays.
        let alone = sound_temp(&dir.path().join("Dream - take 09.mp4"));
        std::fs::write(&alone, b"half").unwrap();
        crashed(&alone);
        assert_eq!(finished(later), 0);
        assert!(alone.exists());
        // One that cannot be read is left where it is, with its mark, for the next time.
        std::fs::write(part("Dream - take 04"), b"broken").unwrap();
        crashed(&part("Dream - take 04"));
        fake.tidy_fails(true);
        assert_eq!(finished(later), 0);
        assert!(part("Dream - take 04").exists());
        fake.tidy_fails(false);
        assert_eq!(finished(later), 1);
        assert_eq!(read("Dream - take 04.mp4"), b"broken");
        // A mark whose file was moved away goes, once it is nobody's.
        crashed(&part("Dream - take 05"));
        let mark = mark::path_for(&part("Dream - take 05"));
        assert_eq!(finished(SystemTime::now()), 0);
        assert!(mark.exists());
        assert_eq!(finished(later), 0);
        assert!(!mark.exists());
        assert_eq!(
            leftovers(&fake, &Arc::default(), &dir.path().join("nowhere"), later),
            Leftovers::default()
        );
    }

    #[test]
    fn a_film_that_is_being_written_is_not_a_leftover_however_old_it_looks() {
        let dir = tempfile::tempdir().unwrap();
        mark::needs_made_times(dir.path());
        let fake = FakeEncoders::default();
        let part = dir.path().join("Dream - take 01.recording.mp4");
        std::fs::write(&part, b"film").unwrap();
        let held = FileMark::put(&part).unwrap();
        let hours_on = SystemTime::now() + Duration::from_hours(3);
        assert_eq!(
            leftovers(&fake, &Arc::default(), dir.path(), hours_on),
            Leftovers::default(),
            "neither finished nor told of"
        );
        assert_eq!(std::fs::read(&part).unwrap(), b"film");
        assert!(!dir.path().join("Dream - take 01.mp4").exists());
        drop(held);
        assert_eq!(
            leftovers(&fake, &Arc::default(), dir.path(), hours_on).finished,
            1
        );
    }

    #[test]
    fn only_names_like_an_unfinished_take_are_told_of() {
        for name in [
            "Dream - take 03.recording.mp4",
            "Dream - take 103 - Side cam.recording.mp4",
            "Me - take five - take 03.recording.mp4",
        ] {
            assert!(is_take_part(name), "{name}");
        }
        for name in [
            "something.recording.mp4",
            "Dream - take 3.recording.mp4",
            "Dream - take 03 (recovered).recording.mp4",
            "Dream - take 03 - .recording.mp4",
            " - take 03.recording.mp4",
            "Dream - take 03 - Side card.recording.mp4",
            "Dream - take 03.mp4",
            "Dream - take 03.sound.tmp",
        ] {
            assert!(!is_take_part(name), "{name}");
        }
        let told = |names: &[&str]| {
            Leftovers {
                finished: 1,
                untouched: names.iter().map(|n| (*n).to_string()).collect(),
            }
            .note()
        };
        assert_eq!(told(&[]), None);
        let several = told(&["a", "b", "c"]).unwrap();
        assert!(several
            .starts_with("lumap left a and 2 more files in the folder alone: they look like"));
        assert!(several.contains("cannot tell that it made them."));
    }

    #[test]
    fn the_free_space_of_a_folder_not_made_yet_is_its_disk_s() {
        let dir = tempfile::tempdir().unwrap();
        let space = disk();
        let here = space(dir.path()).unwrap();
        assert!(here > 0);
        let there = space(&dir.path().join("not").join("made").join("yet")).unwrap();
        assert!(there > 0);
    }
}
