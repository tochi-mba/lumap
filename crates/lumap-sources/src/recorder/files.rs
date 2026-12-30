//! Where recordings go and what they are called.
//!
//! A recording is named after its show and numbered: `<show> - take 03.mp4`, in a `recordings`
//! folder beside the show. While it is written it ends in `.recording.mp4` with a sidecar
//! `.lumap-part` marker beside it; that file plays however the recording ended, and is turned
//! into the plain `.mp4` when it ends well, or the next time a recording starts in the same
//! folder. Only files lumap marked or wrote itself are ever tidied.

use crate::record::{Encoders, PART_SUFFIX};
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
/// Sidecar marker written beside each part file lumap creates so leftover cleanup never
/// touches a user's own `*.recording.mp4` or a card pull's part file.
const MARKER_SUFFIX: &str = ".lumap-part";
/// Bytes stored inside each sidecar marker file.
const MARKER_CONTENTS: &[u8] = b"lumap-recording-part\n";

/// Where the film `file` is written with its music before it takes the silent one's place.
pub fn sound_temp(file: &Path) -> PathBuf {
    let stem = file.file_stem().unwrap_or(file.as_os_str());
    let mut name = stem.to_os_string();
    name.push(SOUND_SUFFIX);
    file.with_file_name(name)
}

/// Sidecar marker path for a recorder-owned part file `part`.
pub fn marker_for(part: &Path) -> PathBuf {
    let mut name = part.file_name().unwrap_or(part.as_os_str()).to_os_string();
    name.push(MARKER_SUFFIX);
    part.with_file_name(name)
}

/// Creates a new part file exclusively and marks it as lumap's own with a sidecar file.
fn create_marked_part(part: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(part)?;
    if let Err(e) = std::fs::write(marker_for(part), MARKER_CONTENTS) {
        let _ = std::fs::remove_file(part);
        return Err(e);
    }
    Ok(())
}

/// True when `stem` matches lumap's own take naming (`<show> - take NN` or
/// `<show> - take NN - <camera>`, excluding card-pull clips).
fn is_lumap_take_stem(stem: &str) -> bool {
    let lower = stem.to_lowercase();
    if lower.ends_with(" card") {
        return false;
    }
    let Some((_, rest)) = lower.split_once(" - take ") else {
        return false;
    };
    let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits_len == 0 {
        return false;
    }
    let after = &rest[digits_len..];
    after.is_empty() || after.starts_with(" - ")
}

/// True when `path` is a `.sound.tmp` file lumap itself made: either it carries lumap's
/// sidecar marker, or its stem matches lumap's take naming (excluding card clips) and its
/// silent `.mp4` sits beside it.
fn is_own_sound_temp(dir: &Path, path: &Path, sound_stem: &str) -> bool {
    if marker_for(path).is_file() {
        return true;
    }
    is_lumap_take_stem(sound_stem) && dir.join(format!("{sound_stem}.mp4")).is_file()
}

fn is_old_enough(meta: &std::fs::Metadata, now: SystemTime) -> bool {
    meta.modified()
        .ok()
        .and_then(|at| now.duration_since(at).ok())
        .is_some_and(|age| age >= LEFTOVER_AGE)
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
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            if file.ends_with(MARKER_SUFFIX) {
                return None;
            }
            take_of(&file, name)
        })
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
        match create_marked_part(&part) {
            Ok(()) => return Ok((part, done)),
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
    create_marked_part(&part)?;
    Ok((part, done))
}

/// Turns the part file of a recording that has ended into its finished file and returns it. A
/// part file that cannot be tidied is kept under the finished name (it still plays), or where
/// it is when even that fails. An empty one is removed: nothing was recorded.
pub fn finish(encoders: &dyn Encoders, part: &Path, done: &Path) -> Option<PathBuf> {
    let marker = marker_for(part);
    if std::fs::metadata(part).map_or(0, |m| m.len()) == 0 {
        let _ = std::fs::remove_file(part);
        let _ = std::fs::remove_file(&marker);
        return None;
    }
    match encoders.tidy(part, done) {
        Ok(()) => {
            let _ = std::fs::remove_file(part);
            let _ = std::fs::remove_file(&marker);
            Some(done.to_path_buf())
        }
        Err(why) => {
            log::warn!("{} is kept as it was written: {why}", part.display());
            Some(match std::fs::rename(part, done) {
                Ok(()) => {
                    let _ = std::fs::remove_file(&marker);
                    done.to_path_buf()
                }
                Err(_) => part.to_path_buf(),
            })
        }
    }
}

/// Finishes the part files that recordings left in `dir` when lumap or the computer stopped
/// under them. Only part files carrying lumap's sidecar marker (written by [`claim`] and
/// [`claim_angle`]) are ever touched, so a foreign `*.recording.mp4` or a card pull's part
/// file is left alone. A file touched in the last minute may still be written and is left
/// alone, as is one that cannot be read. Returns how many were finished. A half-made
/// `.sound.tmp` file lumap wrote is removed once old enough when its silent film sits beside
/// it (or it carries a marker). Stale orphan markers whose part file is gone are also cleared.
pub fn leftovers(encoders: &dyn Encoders, dir: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut finished = 0;
    for entry in entries.flatten() {
        let part = entry.path();
        let file = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if let Some(target_name) = file.strip_suffix(MARKER_SUFFIX) {
            if !dir.join(target_name).exists() && is_old_enough(&meta, now) {
                let _ = std::fs::remove_file(&part);
            }
            continue;
        }
        if let Some(sound_stem) = file.strip_suffix(SOUND_SUFFIX) {
            if is_old_enough(&meta, now) && is_own_sound_temp(dir, &part, sound_stem) {
                let _ = std::fs::remove_file(&part);
                let _ = std::fs::remove_file(marker_for(&part));
            }
            continue;
        }
        let Some(stem) = file.strip_suffix(PART_SUFFIX) else {
            continue;
        };
        let marker = marker_for(&part);
        if !marker.is_file() || !is_old_enough(&meta, now) {
            continue;
        }
        if meta.len() == 0 {
            let _ = std::fs::remove_file(&part);
            let _ = std::fs::remove_file(&marker);
            continue;
        }
        let Some(done) = [format!("{stem}.mp4"), format!("{stem} (recovered).mp4")]
            .into_iter()
            .map(|name| dir.join(name))
            .find(|done| !done.exists())
        else {
            continue;
        };
        if encoders.tidy(&part, &done).is_ok() {
            log::info!("finished an interrupted recording: {}", done.display());
            let _ = std::fs::remove_file(&part);
            let _ = std::fs::remove_file(&marker);
            finished += 1;
        }
    }
    finished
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
        assert!(marker_for(&part).is_file());
        // Nothing recorded: no file at all, and the marker is removed too.
        assert_eq!(finish(&fake, &part, &done), None);
        assert!(!part.exists() && !done.exists() && !marker_for(&part).exists());
        // Tidied: the plain file stays, the part file and its marker go.
        let (part, done) = claim(dir.path(), "Dream").unwrap();
        std::fs::write(&part, b"video").unwrap();
        assert_eq!(finish(&fake, &part, &done), Some(done.clone()));
        assert!(!part.exists() && !marker_for(&part).exists());
        assert_eq!(std::fs::read(&done).unwrap(), b"video");
        // Cannot be tidied: the part file is kept under the finished name, marker removed.
        fake.tidy_fails(true);
        let (part, done) = claim(dir.path(), "Dream").unwrap();
        std::fs::write(&part, b"fragments").unwrap();
        assert_eq!(finish(&fake, &part, &done), Some(done.clone()));
        assert!(!part.exists() && !marker_for(&part).exists());
        assert_eq!(std::fs::read(&done).unwrap(), b"fragments");
    }

    #[test]
    fn interrupted_recordings_are_finished_the_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeEncoders::default();
        let (p1, _) = claim(dir.path(), "Dream").unwrap();
        let (p2, _) = claim(dir.path(), "Dream").unwrap();
        let (p3, _) = claim(dir.path(), "Dream").unwrap();
        std::fs::write(&p1, b"one").unwrap();
        std::fs::write(&p2, b"two").unwrap();
        std::fs::write(dir.path().join("Dream - take 02.mp4"), b"already").unwrap();
        std::fs::write(&p3, b"").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
        // Just written: they may be another lumap's, recording now.
        assert_eq!(leftovers(&fake, dir.path(), SystemTime::now()), 0);
        assert!(p1.exists() && marker_for(&p1).exists());
        // Two minutes on, they are nobody's.
        let later = SystemTime::now() + Duration::from_mins(2);
        assert_eq!(leftovers(&fake, dir.path(), later), 2);
        let read = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
        assert_eq!(read("Dream - take 01.mp4"), b"one");
        assert_eq!(read("Dream - take 02.mp4"), b"already");
        assert_eq!(read("Dream - take 02 (recovered).mp4"), b"two");
        for p in [&p1, &p2, &p3] {
            assert!(!p.exists() && !marker_for(p).exists());
        }
        // A film with sound that was never completed goes, once it is nobody's; its silent
        // film stays.
        let half = sound_temp(&dir.path().join("Dream - take 01.mp4"));
        assert_eq!(half, dir.path().join("Dream - take 01.sound.tmp"));
        assert_eq!(sound_temp(Path::new("a.b.mp4")), Path::new("a.b.sound.tmp"));
        std::fs::write(&half, b"half").unwrap();
        assert_eq!(leftovers(&fake, dir.path(), SystemTime::now()), 0);
        assert!(half.exists());
        assert_eq!(leftovers(&fake, dir.path(), later), 0);
        assert!(!half.exists() && read("Dream - take 01.mp4") == b"one");
        // One that cannot be read is left where it is with its marker.
        let (p4, _) = claim(dir.path(), "Dream").unwrap();
        std::fs::write(&p4, b"broken").unwrap();
        fake.tidy_fails(true);
        assert_eq!(leftovers(&fake, dir.path(), later), 0);
        assert!(p4.exists() && marker_for(&p4).exists());
        assert_eq!(leftovers(&fake, &dir.path().join("nowhere"), later), 0);
    }

    #[test]
    fn foreign_and_card_pull_part_files_survive_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeEncoders::default();
        let foreign = dir.path().join(format!("x{PART_SUFFIX}"));
        let foreign_empty = dir.path().join(format!("empty{PART_SUFFIX}"));
        let foreign_named_like_take = dir.path().join(format!("Dream - take 01{PART_SUFFIX}"));
        let card_part = dir
            .path()
            .join(format!("Dream - take 01 - Action card{PART_SUFFIX}"));
        let foreign_sound = dir.path().join(format!("other{SOUND_SUFFIX}"));
        let orphan_sound = dir.path().join(format!("Dream - take 09{SOUND_SUFFIX}"));
        let card_sound = dir
            .path()
            .join(format!("Dream - take 01 - Action card{SOUND_SUFFIX}"));
        let stale_marker = marker_for(&dir.path().join(format!("Dream - take 05{PART_SUFFIX}")));

        std::fs::write(&foreign, b"foreign film").unwrap();
        std::fs::write(&foreign_empty, b"").unwrap();
        std::fs::write(&foreign_named_like_take, b"user film").unwrap();
        std::fs::write(&card_part, b"card pull bytes").unwrap();
        std::fs::write(&foreign_sound, b"user tmp").unwrap();
        std::fs::write(&orphan_sound, b"no silent film").unwrap();
        std::fs::write(&card_sound, b"card tmp").unwrap();
        std::fs::write(&stale_marker, MARKER_CONTENTS).unwrap();

        let later = SystemTime::now() + Duration::from_mins(2);
        assert_eq!(leftovers(&fake, dir.path(), later), 0);
        assert_eq!(std::fs::read(&foreign).unwrap(), b"foreign film");
        assert!(foreign_empty.exists());
        assert_eq!(
            std::fs::read(&foreign_named_like_take).unwrap(),
            b"user film"
        );
        assert_eq!(std::fs::read(&card_part).unwrap(), b"card pull bytes");
        assert_eq!(std::fs::read(&foreign_sound).unwrap(), b"user tmp");
        assert_eq!(std::fs::read(&orphan_sound).unwrap(), b"no silent film");
        assert_eq!(std::fs::read(&card_sound).unwrap(), b"card tmp");
        assert!(!stale_marker.exists(), "orphan marker is cleared when old");
    }

    #[test]
    fn angle_part_files_are_marked_and_tidied_only_when_owned() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeEncoders::default();
        let (angle_part, angle_done) = claim_angle(dir.path(), "Dream", 1, "Side").unwrap();
        assert!(marker_for(&angle_part).is_file());
        std::fs::write(&angle_part, b"angle video").unwrap();
        let later = SystemTime::now() + Duration::from_mins(2);
        assert_eq!(leftovers(&fake, dir.path(), later), 1);
        assert!(!angle_part.exists() && !marker_for(&angle_part).exists());
        assert_eq!(std::fs::read(&angle_done).unwrap(), b"angle video");
    }

    #[test]
    fn foreign_recording_mp4_survives_a_real_recorder_start_and_stop() {
        use super::super::tests::{eventually, plan, room, Cam, ROOMY};
        use super::super::{By, Recorder};
        use std::sync::atomic::AtomicU64;
        use std::time::Instant;

        let dir = tempfile::tempdir().unwrap();
        let foreign = dir.path().join(format!("x{PART_SUFFIX}"));
        std::fs::write(&foreign, b"keep me").unwrap();

        let fake = FakeEncoders::default();
        let free = Arc::new(AtomicU64::new(ROOMY));
        let cam = Cam::new("foreign part file survives recorder start (files test)");
        let mut rec = Recorder::new(Arc::new(fake.clone()));
        assert!(rec.start(plan(&[dir.path()], &free), By::Hand));
        rec.feed(Some(Arc::clone(&cam.stream)));
        cam.show(room(60));
        assert!(eventually(|| rec.rolling()));

        let own_part = dir.path().join(format!("Dream - take 01{PART_SUFFIX}"));
        assert!(marker_for(&own_part).is_file());
        assert_eq!(std::fs::read(&foreign).unwrap(), b"keep me");

        assert!(rec.stop(Duration::ZERO, Instant::now()));
        let mut outcome = None;
        assert!(eventually(|| {
            outcome = rec.poll(Instant::now());
            outcome.is_some()
        }));
        assert!(outcome.is_some());
        assert!(!marker_for(&own_part).exists());
        assert_eq!(std::fs::read(&foreign).unwrap(), b"keep me");
        let later = SystemTime::now() + Duration::from_mins(2);
        assert_eq!(leftovers(&fake, dir.path(), later), 0);
        assert_eq!(std::fs::read(&foreign).unwrap(), b"keep me");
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
