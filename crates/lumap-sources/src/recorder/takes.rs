//! The takes of a show on disk, for the takes browser.
//!
//! A recording is `<show> - take NN.mp4` ([`super::files`]); a take filmed from several
//! cameras has a file per camera, `<show> - take NN - <camera>.mp4`; a beat cut of a take is
//! `<show> - take NN - cut.mp4`. [`scan`] finds them in the recording folders and puts each
//! take's files together, with the beat map kept beside it ([`super::beats`]) and how each
//! camera's film lines up with the show's camera's ([`super::angles::Sync`]).

use super::angles::Sync;
use super::beats::{self, BeatMap};
use crate::record::PART_SUFFIX;
use std::path::{Path, PathBuf};

/// The camera of a take recorded without a camera name: the show's camera.
pub const MAIN: &str = "main";
/// The name a beat cut of a take carries in place of a camera's.
pub const CUT: &str = "cut";
/// What a beat cut is called while it is being made.
pub const MAKING: &str = "cut.making";

/// One camera's film of a take.
#[derive(Debug, Clone, PartialEq)]
pub struct Angle {
    /// The camera (`main` for the show's camera).
    pub label: String,
    /// Its film.
    pub file: PathBuf,
    /// It frames the whole wall: a beat cut holds it through quiet bars.
    pub wide: bool,
    /// How it lines up with the show's camera's film, when lumap found that (a take filmed by
    /// several cameras, a clip pulled off a camera's card).
    pub sync: Option<Sync>,
}

impl Angle {
    /// A moment `t` seconds into the show's camera's film is `t + offset()` seconds into this
    /// one (`0` when nothing lines it up).
    #[must_use]
    pub fn offset(&self) -> f64 {
        self.sync.map_or(0.0, |s| s.offset)
    }

    /// What the takes browser says of how it lines up: its flash and offset, or that none was
    /// found.
    #[must_use]
    pub fn sync_text(&self) -> String {
        self.sync.unwrap_or_default().text()
    }
}

/// One take of the show, with every camera's film of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    /// Its number.
    pub number: u32,
    /// The folder it is in.
    pub folder: PathBuf,
    /// Its films, the show's camera first.
    pub angles: Vec<Angle>,
    /// Its beat cut, when one was made.
    pub cut: Option<PathBuf>,
    /// Where the music is in it, when lumap kept that (takes recorded with music).
    pub beats: Option<BeatMap>,
}

impl Take {
    /// What the takes list calls it: `Take 03`, `Take 03 (2 cameras)`.
    #[must_use]
    pub fn name(&self) -> String {
        match self.angles.len() {
            0 | 1 => format!("Take {:02}", self.number),
            n => format!("Take {:02} ({n} cameras)", self.number),
        }
    }

    /// How long its film is, when its beat map says.
    #[must_use]
    pub fn seconds(&self) -> Option<f64> {
        self.beats.as_ref().map(|b| b.seconds)
    }
}

/// The take number and camera of a file of the show called `show`: `None` for a file that is
/// not one of its finished takes; camera `None` for the show's own camera.
#[must_use]
pub fn parse(file: &str, show: &str) -> Option<(u32, Option<String>)> {
    let lower = file.to_lowercase();
    // A clip off a camera's card may be an AVI; everything lumap films is an MP4.
    let film = Path::new(&lower)
        .extension()
        .is_some_and(|e| e == "mp4" || e == "avi");
    if lower.ends_with(PART_SUFFIX) || !film {
        return None;
    }
    let prefix = format!("{} - take ", show.to_lowercase());
    let rest = lower.strip_prefix(&prefix)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let number: u32 = digits.parse().ok()?;
    // The same stretch of the original name, so a camera keeps its own case (the lowered one
    // when lowering changed its length).
    let lower_tail = &rest[digits.len()..];
    let tail = file
        .len()
        .checked_sub(lower_tail.len())
        .and_then(|at| file.get(at..))
        .filter(|t| t.to_lowercase() == lower_tail)
        .unwrap_or(lower_tail);
    let label = &tail[..tail.rfind('.')?];
    if label.is_empty() {
        return Some((number, None));
    }
    let label = label.strip_prefix(" - ")?.trim();
    (!label.is_empty() && !label.eq_ignore_ascii_case(MAKING))
        .then(|| (number, Some(label.to_string())))
}

/// Every take of the show called `show` in `folders`, newest first. The same take number in
/// two folders is two takes; the first folder's is listed first.
#[must_use]
pub fn scan(folders: &[PathBuf], show: &str) -> Vec<Take> {
    let mut takes: Vec<Take> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut here: Vec<Take> = Vec::new();
        let mut names: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect();
        names.sort();
        for (name, path) in names {
            let Some((number, label)) = parse(&name, show) else {
                continue;
            };
            let index = here
                .iter()
                .position(|t| t.number == number)
                .unwrap_or_else(|| {
                    here.push(Take {
                        number,
                        folder: folder.clone(),
                        angles: Vec::new(),
                        cut: None,
                        beats: None,
                    });
                    here.len() - 1
                });
            let take = &mut here[index];
            match label {
                Some(label) if label.eq_ignore_ascii_case(CUT) => take.cut = Some(path),
                label => take.angles.push(Angle {
                    label: label.unwrap_or_else(|| MAIN.to_string()),
                    sync: Sync::read(&path),
                    file: path,
                    wide: false,
                }),
            }
        }
        for take in &mut here {
            finish(take);
        }
        here.retain(|t| !t.angles.is_empty());
        here.sort_by_key(|t| std::cmp::Reverse(t.number));
        takes.extend(here);
    }
    takes
}

/// Puts the show's camera first, marks the wide one (the show's camera, or the first) and reads
/// the beat map of the first film that has one.
fn finish(take: &mut Take) {
    take.angles
        .sort_by_key(|a| (a.label != MAIN, a.label.to_lowercase()));
    if let Some(first) = take.angles.first_mut() {
        first.wide = true;
    }
    take.beats = take.angles.iter().find_map(|a| BeatMap::read(&a.file));
}

/// The folder a take's files are in, for showing.
#[must_use]
pub fn folder_name(take: &Take) -> String {
    take.folder.file_name().map_or_else(
        || take.folder.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The files deleting `take` removes, those that are there: each camera's film and the beat
/// map and sync kept beside it, and with `with_cut` its beat cut and the cut's beat map too.
#[must_use]
pub fn files_of(take: &Take, with_cut: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cut = take.cut.iter().filter(|_| with_cut);
    for film in take.angles.iter().map(|a| &a.file).chain(cut) {
        out.push(film.clone());
        out.push(beats::path_for(film));
        out.push(Sync::path_for(film));
    }
    out.retain(|p| p.is_file());
    out
}

/// How many bytes deleting `take` frees (see [`files_of`]).
#[must_use]
pub fn size(take: &Take, with_cut: bool) -> u64 {
    files_of(take, with_cut)
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum()
}

/// What deleting a take frees, measured when it was listed (see [`size`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sizes {
    /// Its films and the small files beside them.
    pub films: u64,
    /// Its beat cut and the beat map beside that, `0` with no cut.
    pub cut: u64,
}

/// A take as the takes browser lists it: the take and what deleting it frees.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// The take.
    pub take: Take,
    /// What deleting it frees.
    pub sizes: Sizes,
}

/// Every take of the show called `show` in `folders` (see [`scan`]), each with what deleting it
/// frees, all read from the disk now.
#[must_use]
pub fn list(folders: &[PathBuf], show: &str) -> Vec<Listed> {
    scan(folders, show)
        .into_iter()
        .map(|take| {
            let films = size(&take, false);
            let all = size(&take, true);
            Listed {
                sizes: Sizes {
                    films,
                    cut: all.saturating_sub(films),
                },
                take,
            }
        })
        .collect()
}

/// Lists the takes of a show in the recording folders: the disk itself ([`on_disk`]), or a
/// test's stand-in. It is called on a thread of its own, never on the app's frame loop, since a
/// recording folder may be on a disk that stopped answering.
pub type Scanner =
    std::sync::Arc<dyn Fn(&[PathBuf], &str) -> Vec<Listed> + Send + std::marker::Sync>;

/// The real one: [`list`].
#[must_use]
pub fn on_disk() -> Scanner {
    std::sync::Arc::new(|folders: &[PathBuf], show: &str| list(folders, show))
}

/// True when one of `busy` (files being written or read now: the recording under way, the
/// take a cut is made from) belongs to `take`: a file of its folder named after one of its
/// films, whatever it ends in (`.recording.mp4`, `.sound.tmp`, ` - cut.making.mp4`).
#[must_use]
pub fn in_use(take: &Take, busy: &[PathBuf]) -> bool {
    let mut films = take.angles.iter().map(|a| &a.file).chain(take.cut.iter());
    films.any(|film| {
        let stem = film
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        busy.iter().any(|b| {
            let name = b
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            b.parent() == film.parent()
                && name
                    .strip_prefix(&stem)
                    .is_some_and(|rest| rest.starts_with('.') || rest.starts_with(' '))
        })
    })
}

/// Why a take was not deleted.
#[derive(Debug)]
pub enum DeleteError {
    /// It is being recorded or cut (see [`in_use`]); nothing was deleted.
    InUse,
    /// A file could not be removed; those before it were.
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for DeleteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InUse => write!(f, "the take is being recorded or cut"),
            Self::Io(path, e) => write!(f, "{} could not be deleted ({e})", file_name(path)),
        }
    }
}

/// Deletes `take` from the disk for good: its films and their beat maps, and with `with_cut`
/// its beat cut. Refused, deleting nothing, while it is in use (see [`in_use`]). Returns the
/// files removed.
pub fn delete(take: &Take, with_cut: bool, busy: &[PathBuf]) -> Result<Vec<PathBuf>, DeleteError> {
    if in_use(take, busy) {
        return Err(DeleteError::InUse);
    }
    let files = files_of(take, with_cut);
    for file in &files {
        std::fs::remove_file(file).map_err(|e| DeleteError::Io(file.clone(), e))?;
    }
    Ok(files)
}

/// A file's name, for showing.
#[must_use]
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::recorder::beats::Span;

    #[test]
    fn take_files_are_told_apart_by_number_and_camera() {
        assert_eq!(parse("Dream - take 03.mp4", "Dream"), Some((3, None)));
        assert_eq!(parse("dream - TAKE 12.MP4", "Dream"), Some((12, None)));
        assert_eq!(
            parse("Dream - take 03 - Side Cam.mp4", "Dream"),
            Some((3, Some("Side Cam".into())))
        );
        assert_eq!(
            parse("Dream - take 03 - cut.mp4", "Dream"),
            Some((3, Some("cut".into())))
        );
        // Not finished, not the show's, not a take, or a cut being made.
        assert_eq!(parse("Dream - take 03.recording.mp4", "Dream"), None);
        assert_eq!(parse("Other - take 03.mp4", "Dream"), None);
        assert_eq!(parse("Dream - notes.mp4", "Dream"), None);
        assert_eq!(parse("Dream - take 03.beats.json", "Dream"), None);
        assert_eq!(parse("Dream - take 03 - cut.making.mp4", "Dream"), None);
        assert_eq!(parse("Dream - take 03 (recovered).mp4", "Dream"), None);
        assert_eq!(parse("Dream - take xx.mp4", "Dream"), None);
    }

    #[test]
    fn a_folder_of_takes_is_grouped_newest_first_with_their_cuts_and_beat_maps() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("recordings");
        std::fs::create_dir_all(&folder).unwrap();
        for name in [
            "Dream - take 01.mp4",
            "Dream - take 02.mp4",
            "Dream - take 02 - cut.mp4",
            "Dream - take 03 - wide.mp4",
            "Dream - take 03.mp4",
            "Dream - take 04 - cut.mp4",
            "Other - take 05.mp4",
        ] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        let map = BeatMap {
            spans: vec![Span {
                music: 0.0,
                film: 1.0,
                seconds: 30.0,
            }],
            seconds: 31.0,
            ..BeatMap::default()
        };
        map.write(&folder.join("Dream - take 02.mp4")).unwrap();
        let takes = scan(&[folder.clone(), dir.path().join("missing")], "Dream");
        // Take 04 has only a cut and no film: it is not listed.
        let numbers: Vec<u32> = takes.iter().map(|t| t.number).collect();
        assert_eq!(numbers, vec![3, 2, 1]);
        let three = &takes[0];
        assert_eq!(three.name(), "Take 03 (2 cameras)");
        let labels: Vec<(&str, bool)> = three
            .angles
            .iter()
            .map(|a| (a.label.as_str(), a.wide))
            .collect();
        assert_eq!(labels, vec![("main", true), ("wide", false)]);
        assert_eq!(three.beats, None);
        let two = &takes[1];
        assert_eq!(two.name(), "Take 02");
        assert_eq!(two.cut, Some(folder.join("Dream - take 02 - cut.mp4")));
        assert_eq!(two.beats, Some(map));
        assert!((two.seconds().unwrap() - 31.0).abs() < 1e-9);
        assert_eq!(folder_name(two), "recordings");
    }

    #[test]
    fn each_camera_s_film_is_listed_with_how_it_lines_up() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Dream - take 05.mp4", "Dream - take 05 - Side.mp4"] {
            std::fs::write(dir.path().join(name), b"film").unwrap();
        }
        let side = dir.path().join("Dream - take 05 - Side.mp4");
        let sync = Sync {
            flash: Some(0.9),
            offset: -0.3,
        };
        sync.write(&side).unwrap();
        let take = scan(&[dir.path().to_path_buf()], "Dream").remove(0);
        assert_eq!(take.angles[0].sync, None);
        assert!(take.angles[0].offset().abs() < 1e-12);
        assert_eq!(take.angles[0].sync_text(), "no flash found");
        assert_eq!(take.angles[1].sync, Some(sync));
        assert!((take.angles[1].offset() + 0.3).abs() < 1e-12);
        assert_eq!(take.angles[1].sync_text(), "flash at 0.90 s, -0.30 s");
        // Deleting the take takes its films' syncs too.
        assert_eq!(files_of(&take, false).len(), 3);
        delete(&take, false, &[]).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    fn make_take(dir: &Path) -> Take {
        for name in [
            "Dream - take 03.mp4",
            "Dream - take 03 - side.mp4",
            "Dream - take 03 - cut.mp4",
            "Dream - take 04.mp4",
        ] {
            std::fs::write(dir.join(name), b"12345").unwrap();
        }
        BeatMap::default()
            .write(&dir.join("Dream - take 03.mp4"))
            .unwrap();
        scan(&[dir.to_path_buf()], "Dream")
            .into_iter()
            .find(|t| t.number == 3)
            .unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn deleting_a_take_removes_its_films_and_beat_map_and_its_cut_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let take = make_take(dir.path());
        assert_eq!(files_of(&take, false).len(), 3, "two films and a beat map");
        assert_eq!(files_of(&take, true).len(), 4);
        let beat_map = std::fs::metadata(beats::path_for(&take.angles[0].file))
            .unwrap()
            .len();
        assert_eq!(size(&take, false), 10 + beat_map);
        assert_eq!(size(&take, true), 15 + beat_map);
        let gone = delete(&take, false, &[]).unwrap();
        assert_eq!(gone.len(), 3);
        assert_eq!(
            names(dir.path()),
            ["Dream - take 03 - cut.mp4", "Dream - take 04.mp4"],
            "the cut and the other take stay"
        );
        // Again with the cut: only what is left goes.
        let gone = delete(&take, true, &[]).unwrap();
        assert_eq!(gone, vec![dir.path().join("Dream - take 03 - cut.mp4")]);
        assert_eq!(names(dir.path()), ["Dream - take 04.mp4"]);
        assert_eq!(file_name(&gone[0]), "Dream - take 03 - cut.mp4");
    }

    #[test]
    fn a_listed_take_carries_what_deleting_it_frees() {
        let dir = tempfile::tempdir().unwrap();
        let take = make_take(dir.path());
        let listed = on_disk()(&[dir.path().to_path_buf()], "Dream");
        let three = listed.iter().find(|l| l.take.number == 3).unwrap();
        assert_eq!(three.take, take);
        assert_eq!(three.sizes.films, size(&take, false));
        assert_eq!(three.sizes.cut, 5, "the cut's film");
        let four = listed.iter().find(|l| l.take.number == 4).unwrap();
        assert_eq!(four.sizes, Sizes { films: 5, cut: 0 });
    }

    #[test]
    fn a_take_being_recorded_or_cut_is_not_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let take = make_take(dir.path());
        let before = names(dir.path());
        for busy in [
            "Dream - take 03.recording.mp4",
            "Dream - take 03.sound.tmp",
            "Dream - take 03 - cut.making.mp4",
            "Dream - take 03.mp4",
        ] {
            let busy = vec![dir.path().join(busy)];
            assert!(in_use(&take, &busy), "{busy:?}");
            let refused = delete(&take, true, &busy).unwrap_err();
            assert!(matches!(refused, DeleteError::InUse));
            assert_eq!(refused.to_string(), "the take is being recorded or cut");
        }
        assert_eq!(names(dir.path()), before);
        // Another take, the same name in another folder, or a longer number: not this one.
        for other in [
            dir.path().join("Dream - take 04.recording.mp4"),
            dir.path().join("elsewhere").join("Dream - take 03.mp4"),
            dir.path().join("Dream - take 030.mp4"),
        ] {
            assert!(!in_use(&take, std::slice::from_ref(&other)), "{other:?}");
        }
    }
}
