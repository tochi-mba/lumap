//! The beat cut of a take: its film cut on the bars of the show's music, made by copying.
//!
//! [`plan`] turns a take, its beat map and the score's bars into the pieces of the cut: the
//! bars become stretches of the film ([`super::beats::film_bars`]), the planner of
//! [`lumap_core::cut_plan`] picks a camera per bar (or leaves the quiet bars out), and each
//! cut point is moved to the nearest whole [`KEY_SECONDS`], where every recording has a
//! keyframe, so a piece copied without encoding starts where the plan says.
//!
//! The bars are on the show's camera's film (its beat map places the music). Another camera's
//! film is lined up with it by that camera's offset ([`super::takes::Angle::offset`], found from
//! the projectors' sync flash): a piece from it is trimmed at `bar + offset`, snapped to its own
//! film's keyframes, and the music under the piece is the music of the show's camera's film at
//! the same moment.
//!
//! [`Montage`] makes it on a thread: every piece is copied out (`ffmpeg -c copy`), the pieces
//! are joined through a concat list, and, when the take's film has no music of its own, the
//! songs heard under each piece are laid under the cut ([`super::sound::lay`]). The cut is
//! `<show> - take NN - cut.mp4` beside the take; it appears only once it is complete, and a
//! cut that fails or is cancelled leaves nothing behind.

use super::beats::{self, Piece};
use super::sound::{self, Sound, Work};
use super::takes::{self, Take};
use crate::record::{Clip, Encoders, Halt, HALTED, KEY_SECONDS};
use lumap_core::cut_plan::{
    cut_filename, plan_beat_cuts, plan_highlight_cuts, summarize, AngleSource, BarEnergy,
    CutSegment, CutSummary,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Bars quieter than this hold the wide camera (or are left out), unless the operator moves
/// the slider.
pub const QUIET: f32 = 0.35;

/// What the operator chose for a cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    /// Bars quieter than this (`0..=1`) are quiet.
    pub quiet: f32,
    /// Quiet bars are left out of the cut instead of holding the wide camera.
    pub leave_out_quiet: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            quiet: QUIET,
            leave_out_quiet: false,
        }
    }
}

/// A beat cut, planned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// The bars of the music as stretches of the film, with their energy.
    pub bars: Vec<BarEnergy>,
    /// The pieces, in the order the cut plays them.
    pub pieces: Vec<Piece>,
    /// Which camera each piece is from (an index into the take's angles).
    pub cameras: Vec<usize>,
    /// The songs to lay under the cut; empty when the pieces bring their own.
    pub clips: Vec<Clip>,
    /// What it comes to.
    pub summary: CutSummary,
    /// Where it goes.
    pub out: PathBuf,
    /// The quiet threshold it was planned with.
    pub quiet: f32,
    /// Each piece as seconds of the show's camera's film (where the music's bars are), for the
    /// preview: a piece from another camera is at another second of its own film.
    pub timeline: Vec<(f64, f64)>,
}

impl Plan {
    /// How long the cut runs, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.pieces.iter().map(|p| p.to - p.from).sum()
    }
}

/// Why a take cannot be cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncuttable {
    /// lumap kept no beat map for it: it was recorded without music, or before lumap kept one.
    NoBeatMap,
    /// The show's music has not been listened to, so its bars are not known.
    NoScore,
    /// None of the music's bars are in the film.
    NoBars,
    /// Every bar is quiet and quiet bars are left out.
    AllQuiet,
}

impl Uncuttable {
    /// The reason, in a sentence.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::NoBeatMap => {
                "This take has no beat map: it was recorded without music, or by an older lumap."
            }
            Self::NoScore => {
                "The show's music has not been listened to yet: make the show to music first."
            }
            Self::NoBars => "None of the music's bars are in this take.",
            Self::AllQuiet => "Every bar is quieter than the threshold: lower it.",
        }
    }
}

/// Plans the beat cut of `take` over `score` (the bars of the show's music, on its timeline),
/// with the camera marked wide in `take`.
pub fn plan(
    take: &Take,
    show: &str,
    score: &[BarEnergy],
    choice: Choice,
) -> Result<Plan, Uncuttable> {
    let map = take.beats.as_ref().ok_or(Uncuttable::NoBeatMap)?;
    if score.is_empty() {
        return Err(Uncuttable::NoScore);
    }
    let bars = beats::film_bars(&map.spans, score);
    if bars.is_empty() {
        return Err(Uncuttable::NoBars);
    }
    // The camera is chosen per bar on the show's camera's film, which the beat map places the
    // music in; each camera's offset is added when the pieces are snapped to its keyframes.
    let angles: Vec<AngleSource> = take
        .angles
        .iter()
        .map(|a| AngleSource {
            label: a.label.clone(),
            path: a.file.clone(),
            is_wide: a.wide,
            sync_offset_secs: 0.0,
        })
        .collect();
    let offsets: Vec<f64> = take.angles.iter().map(takes::Angle::offset).collect();
    let planned = if choice.leave_out_quiet {
        plan_highlight_cuts(&angles, &bars, choice.quiet)
    } else {
        plan_beat_cuts(&angles, &bars, choice.quiet)
    };
    let snapped = snap_angles(&planned, &offsets, f64::from(KEY_SECONDS), map.seconds);
    let segments: Vec<CutSegment> = snapped.iter().map(|(s, _)| s.clone()).collect();
    if segments.is_empty() {
        return Err(if choice.leave_out_quiet {
            Uncuttable::AllQuiet
        } else {
            Uncuttable::NoBars
        });
    }
    let mut at = 0.0;
    let mut heard = Vec::with_capacity(snapped.len());
    let pieces: Vec<Piece> = snapped
        .iter()
        .map(|(s, (from, to))| {
            let piece = Piece {
                film: s.path.clone(),
                from: s.in_secs,
                to: s.out_secs,
                at,
            };
            // What the show's camera's film heard at the same moment.
            heard.push(Piece {
                film: s.path.clone(),
                from: *from,
                to: *to,
                at,
            });
            at += s.out_secs - s.in_secs;
            piece
        })
        .collect();
    let clips = if map.sound {
        Vec::new()
    } else {
        beats::cut_clips(&map.clips, &heard)
    };
    Ok(Plan {
        summary: summarize(&bars, &segments, choice.quiet),
        bars,
        cameras: segments.iter().map(|s| s.angle_index).collect(),
        pieces,
        clips,
        out: take.folder.join(cut_filename(show, take.number)),
        quiet: choice.quiet,
        timeline: snapped.iter().map(|(_, span)| *span).collect(),
    })
}

/// Moves every cut point to the nearest multiple of `key` seconds (no later than the film's
/// `length`, when known), drops pieces that come to nothing and joins pieces of one camera
/// that now meet: [`snap_angles`] for cameras that all started together.
#[must_use]
pub fn snap(segments: &[CutSegment], key: f64, length: f64) -> Vec<CutSegment> {
    snap_angles(segments, &[], key, length)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

/// The pieces of a cut planned on the show's camera's film (`segments`, in its seconds) as
/// stretches of each camera's own film, `offsets[camera]` seconds on from the show's camera's
/// (`0` for a camera missing from it), each starting on a keyframe of its own film (a multiple
/// of `key` seconds) and none running past the end of its film (the show's camera's `length`,
/// moved by the offset, when known). Where one piece follows straight on from the one before,
/// the earlier ends at the moment the later starts, so nothing is shown twice or skipped at an
/// angle change. Pieces that come to nothing are dropped and pieces of one camera that now meet
/// are joined. Each comes with where it is on the show's camera's film.
#[must_use]
pub fn snap_angles(
    segments: &[CutSegment],
    offsets: &[f64],
    key: f64,
    length: f64,
) -> Vec<(CutSegment, (f64, f64))> {
    let offset = |s: &CutSegment| {
        offsets
            .get(s.angle_index)
            .copied()
            .filter(|o| o.is_finite())
            .unwrap_or(0.0)
    };
    // Where a piece starts on its own film: the keyframe nearest its start, never before the
    // film's first.
    let start = |s: &CutSegment| ((s.in_secs + offset(s)) / key).round().max(0.0) * key;
    let mut out: Vec<(CutSegment, (f64, f64))> = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        let o = offset(s);
        let a = start(s);
        let end = match segments.get(i + 1) {
            // It ends, on the show's camera's film, where the next piece starts.
            Some(next) if (next.in_secs - s.out_secs).abs() < 1e-6 => {
                start(next) - offset(next) + o
            }
            _ => ((s.out_secs + o) / key).round() * key,
        };
        let b = if length > 0.0 {
            end.min(length + o)
        } else {
            end
        };
        if b - a < key / 2.0 {
            continue;
        }
        if let Some((last, span)) = out.last_mut() {
            if last.angle_index == s.angle_index && (last.out_secs - a).abs() < 1e-6 {
                last.out_secs = b;
                span.1 = b - o;
                continue;
            }
        }
        out.push((
            CutSegment {
                in_secs: a,
                out_secs: b,
                ..s.clone()
            },
            (a - o, b - o),
        ));
    }
    out
}

/// Where a cut stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Stage {
    /// Not started.
    #[default]
    Waiting,
    /// Copying the pieces out of the films.
    Copying,
    /// Joining the pieces.
    Joining,
    /// Laying the songs under the cut.
    AddingMusic,
    /// Made: the file, and what went wrong on the way when something did.
    Done(PathBuf, Option<String>),
    /// It could not be made (why).
    Failed(String),
    /// It was cancelled.
    Cancelled,
}

impl Stage {
    /// True once it is over, however it ended.
    #[must_use]
    pub fn over(&self) -> bool {
        matches!(self, Self::Done(..) | Self::Failed(_) | Self::Cancelled)
    }
}

/// How far a cut has come.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Progress {
    /// Steps done.
    pub done: usize,
    /// Steps in all: a copy per piece, the join and laying the songs when there are any.
    pub of: usize,
    /// Pieces the cut is joined from.
    pub pieces: usize,
    /// What it is doing.
    pub stage: Stage,
}

impl Progress {
    /// How far it has come, `0..=1`.
    #[must_use]
    pub fn share(&self) -> f32 {
        if self.of == 0 {
            0.0
        } else {
            (self.done as f32 / self.of as f32).clamp(0.0, 1.0)
        }
    }

    /// One line for the panel.
    #[must_use]
    pub fn text(&self) -> String {
        match &self.stage {
            Stage::Waiting => "Starting the cut.".into(),
            Stage::Copying => format!(
                "Copying piece {} of {}.",
                (self.done + 1).min(self.pieces),
                self.pieces
            ),
            Stage::Joining => "Joining the pieces.".into(),
            Stage::AddingMusic => "Adding the music.".into(),
            Stage::Done(file, note) => {
                let name = file.file_name().map_or_else(
                    || file.display().to_string(),
                    |n| n.to_string_lossy().into(),
                );
                match note {
                    Some(why) => format!("Made {name}, without its music: {why}."),
                    None => format!("Made {name}."),
                }
            }
            Stage::Failed(why) => format!("The cut could not be made: {why}."),
            Stage::Cancelled => "The cut was cancelled.".into(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a cut is put together before it takes its name: `<cut stem>.making.mp4`, and a folder
/// of pieces beside it.
fn making(out: &Path) -> (PathBuf, PathBuf) {
    let stem = out
        .file_stem()
        .unwrap_or(out.as_os_str())
        .to_string_lossy()
        .into_owned();
    (
        out.with_file_name(format!("{stem}.making.mp4")),
        out.with_file_name(format!("{stem}.parts")),
    )
}

/// Makes the cut `plan` with `encoders`, telling `progress` how far it has come and giving up
/// when `halt` is raised. Returns the cut and what went wrong with its music, if anything.
pub fn run(
    encoders: &dyn Encoders,
    plan: &Plan,
    progress: &Mutex<Progress>,
    halt: &Halt,
) -> Result<(PathBuf, Option<String>), String> {
    if plan.pieces.is_empty() {
        return Err("there is nothing to cut".into());
    }
    let (temp, parts) = making(&plan.out);
    let result = make(encoders, plan, progress, halt, &temp, &parts);
    let _ = std::fs::remove_dir_all(&parts);
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn make(
    encoders: &dyn Encoders,
    plan: &Plan,
    progress: &Mutex<Progress>,
    halt: &Halt,
    temp: &Path,
    parts: &Path,
) -> Result<(PathBuf, Option<String>), String> {
    std::fs::create_dir_all(parts).map_err(|e| crate::record::plain(&e.to_string()))?;
    let step = |done: usize, stage: Stage| {
        let mut p = lock(progress);
        p.done = done;
        p.stage = stage;
    };
    let mut names = Vec::with_capacity(plan.pieces.len());
    for (i, piece) in plan.pieces.iter().enumerate() {
        step(i, Stage::Copying);
        if halt.raised() {
            return Err(HALTED.into());
        }
        let name = PathBuf::from(format!("piece {i:03}.mp4"));
        encoders.trim(&piece.film, piece.from, piece.to, &parts.join(&name), halt)?;
        names.push(name);
    }
    step(plan.pieces.len(), Stage::Joining);
    let list = parts.join("list.txt");
    std::fs::write(
        &list,
        lumap_core::cut_plan::build_ffmpeg_concat_manifest(&names),
    )
    .map_err(|e| crate::record::plain(&e.to_string()))?;
    encoders.join(&list, temp, halt)?;
    let mut note = None;
    if !plan.clips.is_empty() {
        step(plan.pieces.len() + 1, Stage::AddingMusic);
        let work = [Work {
            file: temp.to_path_buf(),
            clips: plan.clips.clone(),
            seconds: plan.seconds(),
        }];
        match sound::lay(encoders, &work, halt) {
            Sound::Failed(why) if why == HALTED => return Err(why),
            Sound::Failed(why) => note = Some(why),
            Sound::Added | Sound::None => {}
        }
    }
    if halt.raised() {
        return Err(HALTED.into());
    }
    let _ = std::fs::remove_file(&plan.out);
    std::fs::rename(temp, &plan.out).map_err(|e| crate::record::plain(&e.to_string()))?;
    let of = lock(progress).of;
    step(of, Stage::Done(plan.out.clone(), note.clone()));
    Ok((plan.out.clone(), note))
}

/// A beat cut being made on a thread of its own.
pub struct Montage {
    progress: Arc<Mutex<Progress>>,
    halt: Halt,
    thread: Option<JoinHandle<()>>,
    /// Where it goes.
    pub out: PathBuf,
}

impl Montage {
    /// Starts making `plan` with `encoders`.
    pub fn start(encoders: Arc<dyn Encoders>, plan: Plan) -> std::io::Result<Self> {
        let progress = Arc::new(Mutex::new(Progress {
            done: 0,
            of: plan.pieces.len() + 1 + usize::from(!plan.clips.is_empty()),
            pieces: plan.pieces.len(),
            stage: Stage::Waiting,
        }));
        let halt = Halt::default();
        let (theirs, stop) = (Arc::clone(&progress), halt.clone());
        let out = plan.out.clone();
        let thread = std::thread::Builder::new()
            .name("lumap-beat-cut".into())
            .spawn(move || {
                let ended = match run(&*encoders, &plan, &theirs, &stop) {
                    Ok((file, note)) => Stage::Done(file, note),
                    Err(_) if stop.raised() => Stage::Cancelled,
                    Err(why) => Stage::Failed(why),
                };
                match &ended {
                    Stage::Failed(why) => log::warn!("the beat cut failed: {why}"),
                    Stage::Done(file, _) => log::info!("beat cut made: {}", file.display()),
                    _ => {}
                }
                lock(&theirs).stage = ended;
            })?;
        Ok(Self {
            progress,
            halt,
            thread: Some(thread),
            out,
        })
    }

    /// How far it has come.
    #[must_use]
    pub fn progress(&self) -> Progress {
        lock(&self.progress).clone()
    }

    /// Gives it up: the pieces and the half-made cut are removed.
    pub fn cancel(&self) {
        self.halt.raise();
    }

    /// True once it is over and its thread has ended.
    #[must_use]
    pub fn over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Montage {
    /// lumap is closing: the cut is given up.
    fn drop(&mut self) {
        self.halt.raise();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The takes listed for the show called `show` in `folders` (see [`takes::scan`]).
#[must_use]
pub fn takes_of(folders: &[PathBuf], show: &str) -> Vec<Take> {
    takes::scan(folders, &super::files::clean_name(show))
}

#[cfg(test)]
#[path = "montage_tests.rs"]
mod tests;
