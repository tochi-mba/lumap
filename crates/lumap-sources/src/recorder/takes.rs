//! The takes of a show on disk, for the takes browser.
//!
//! A recording is `<show> - take NN.mp4` ([`super::files`]); a take filmed from several
//! cameras has a file per camera, `<show> - take NN - <camera>.mp4`; a beat cut of a take is
//! `<show> - take NN - cut.mp4`. [`scan`] finds them in the recording folders and puts each
//! take's files together, with the beat map kept beside it ([`super::beats`]).

use super::beats::BeatMap;
use crate::record::PART_SUFFIX;
use std::path::PathBuf;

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
    let mp4 = std::path::Path::new(&lower)
        .extension()
        .is_some_and(|e| e == "mp4");
    if lower.ends_with(PART_SUFFIX) || !mp4 {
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
    let label = tail
        .strip_suffix(".mp4")
        .or_else(|| tail.strip_suffix(".MP4"))?;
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
}
