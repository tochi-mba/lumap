//! What is known of each camera's view of each projector, and the check that finds out.
//!
//! A [`Check`] shows the patchwork of `lumap_vision::sighting` on one projector after another
//! while every camera watches. Its answers are kept beside the show's scans ([`Sightings`]):
//! they belong to the room and not to the show. An answer counts only while the camera stands
//! where it stood, its picture is set up as it was and the projector is on the same display;
//! everybody asks [`Editor::sees`] or [`Editor::sees_wall`] and nobody decides for themselves.

#[path = "sighting_aim.rs"]
mod aim;
pub use aim::{AimCameraStatus, AimSession, AimStatus, AIM_TIMEOUT, GOT_IT_HOLD};

use crate::camera::CameraHub;
use crate::state::Editor;
use lumap_core::camview::CameraView;
use lumap_core::project::{DisplayIdentity, Output};
use lumap_core::sighting_display::{
    check_display_match, trust_allows_beam_mask, DisplayStamp, SightingMatch,
};
use lumap_sources::Frame;
use lumap_vision::sighting::{self, Answer, Doubt, Judge, Patchwork, Sighting, Still};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// The file the answers are kept in, in the show's scan folder.
const FILE: &str = "sightings.json";
/// How often a check asks whether there is an answer yet.
const ASK_EVERY: f64 = 0.5;
/// A check ends this many seconds after the patchwork went up, whatever came of it.
const ENOUGH: f64 = sighting::ROUND + sighting::MAX_DELAY + 2.0;
/// How long a camera may take to start before the patchwork goes up without it.
const START_WAIT: Duration = Duration::from_secs(20);
/// How long the projector's window may take to fill its display.
const WINDOW_WAIT: Duration = Duration::from_secs(2);
/// The light squares, gentle first (`60 %` grey): at full light a phone in a dark room burns out.
const GENTLE: u8 = sighting::GENTLE_LEVEL;
const BRIGHT: u8 = sighting::BRIGHT_LEVEL;
/// How often a camera's view is compared with the view it was checked in.
const COMPARE_EVERY: Duration = Duration::from_millis(500);
/// How long the view must have been another one, or the same again, before that counts.
const SURE_AFTER: Duration = Duration::from_secs(2);

/// What is known now of whether a camera sees a projector, or the projectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sees {
    /// All of it.
    All,
    /// Some of it.
    Part,
    /// None of it.
    No,
    /// It was checked and the pictures did not say.
    Unsure,
    /// Never checked, or something has changed since.
    NotChecked,
}

impl Sees {
    /// The few words of its pill.
    pub const fn pill(self) -> &'static str {
        match self {
            Self::All => "Sees all of it",
            Self::Part => "Sees part of it",
            Self::No => "Does not see it",
            Self::Unsure => "Cannot tell",
            Self::NotChecked => "Sees the wall: not checked",
        }
    }

    const fn of(answer: Answer) -> Self {
        match answer {
            Answer::All => Self::All,
            Answer::Part => Self::Part,
            Answer::No => Self::No,
            Answer::Unsure(_) => Self::Unsure,
        }
    }
}

/// [`Sees`] as it is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Said {
    All,
    Part,
    No,
    Unsure,
}

/// One answer, with what it depends on.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    camera: String,
    projector: String,
    said: Said,
    /// What to do about it, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    advice: Option<String>,
    /// Seconds the camera was behind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delay: Option<f64>,
    /// When it was checked, in seconds since 1970.
    when: u64,
    /// How the camera's picture was set up, and its size.
    view: CameraView,
    size: (u32, u32),
    /// Where the projector's picture went (see [`shown_on`]).
    shown_on: String,
    /// Identity of the physical display the projector stood on when checked, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_identity: Option<DisplayIdentity>,
    /// What stood still in the picture.
    still: Vec<Option<u8>>,
    /// How many of the camera's pixels the projector's light fills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    light: Option<f64>,
}

impl Kept {
    fn sees(&self) -> Sees {
        match self.said {
            Said::All => Sees::All,
            Said::Part => Sees::Part,
            Said::No => Sees::No,
            Said::Unsure => Sees::Unsure,
        }
    }
}

/// How many pixels of a camera's picture, `size` across and down, the light it was found to
/// see fills. A camera with more of them reads the wall finer.
fn light_px(said: &Sighting, size: (u32, u32)) -> Option<f64> {
    if !matches!(said.answer, Answer::All | Answer::Part) {
        return None;
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let corners = said
        .corners?
        .map(|c| (c.x.clamp(0.0, 1.0) * w, c.y.clamp(0.0, 1.0) * h));
    let doubled: f64 = (0..4)
        .map(|i| {
            let ((ax, ay), (bx, by)) = (corners[i], corners[(i + 1) % 4]);
            ax * by - bx * ay
        })
        .sum();
    Some(doubled.abs() / 2.0)
}

/// How a camera stands next to where it was checked.
#[derive(Debug, Clone, Copy, Default)]
struct Standing {
    /// It stands where it stood.
    same: bool,
    /// Since when the pictures have said the opposite.
    other_since: Option<Instant>,
}

/// The answers of a show's room, plus an active wall-aiming session if running.
#[derive(Debug, Default)]
pub struct Sightings {
    kept: Vec<Kept>,
    /// The folder they were read from.
    root: Option<PathBuf>,
    standing: HashMap<String, Standing>,
    compared: Option<Instant>,
    pub(crate) aim: Option<AimSession>,
}

/// Where a projector's picture goes: another size or another display is another picture.
fn shown_on(output: &Output) -> String {
    format!("{}x{} {:?}", output.width, output.height, output.placement)
}

/// Builds the current [`DisplayStamp`] for `output`, keeping a same-size display mark's
/// hardware identity even if the operating system renamed the monitor key since placement.
fn current_display_stamp(output: &Output) -> DisplayStamp {
    let mut stamp = DisplayStamp::from_output(output);
    if stamp.identity.is_none() {
        stamp.identity = output
            .display
            .as_ref()
            .filter(|m| m.width == output.width && m.height == output.height)
            .and_then(|m| m.identity.clone());
    }
    stamp
}

/// The monitor identity currently standing behind `output`, if known.
fn display_identity_of(output: &Output) -> Option<DisplayIdentity> {
    current_display_stamp(output).identity
}

/// Builds a [`DisplayStamp`] for a kept sighting paired with the current output's geometry.
fn kept_display_stamp(kept: &Kept, output: &Output) -> DisplayStamp {
    DisplayStamp {
        identity: kept.display_identity.clone(),
        width: output.width,
        height: output.height,
        placement_key: format!("{:?}", output.placement),
    }
}

impl Sightings {
    /// Reads the answers kept in `root`, when they are not the ones held already.
    pub fn sync(&mut self, root: &Path) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        let before = self.root.replace(root.to_path_buf());
        let read = std::fs::read(root.join(FILE)).ok();
        let kept: Option<Vec<Kept>> = read.and_then(|b| serde_json::from_slice(&b).ok());
        match kept {
            Some(kept) => {
                self.kept = kept;
                // Nobody has looked since: they count once the picture is the same one.
                self.standing.clear();
            }
            // The show has just been saved, or saved under another name: the room is the same.
            None if before.is_some() && !self.kept.is_empty() => self.save(),
            None => {
                self.kept.clear();
                self.standing.clear();
            }
        }
    }

    /// Forgets everything: another show, another room.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn save(&self) {
        let Some(root) = &self.root else { return };
        let written = serde_json::to_vec(&self.kept)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                std::fs::create_dir_all(root)?;
                std::fs::write(root.join(FILE), bytes)
            });
        if let Err(e) = written {
            log::warn!("what the cameras see could not be kept: {e}");
        }
    }

    fn keep(&mut self, kept: Kept) {
        self.kept
            .retain(|k| k.camera != kept.camera || k.projector != kept.projector);
        self.standing.insert(
            kept.camera.clone(),
            Standing {
                same: true,
                other_since: None,
            },
        );
        self.kept.push(kept);
        self.save();
    }

    fn of(&self, camera: &str, projector: &str) -> Option<&Kept> {
        self.kept
            .iter()
            .find(|k| k.camera == camera && k.projector == projector)
    }

    /// True when the cameras' views are due to be compared with what they were.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = !self.kept.is_empty()
            && self
                .compared
                .is_none_or(|t| now.saturating_duration_since(t) >= COMPARE_EVERY);
        if due {
            self.compared = Some(now);
        }
        due
    }

    /// Compares `camera`'s newest picture with the view it was checked in. One that was moved
    /// stops counting after two seconds, and one that is put back counts again after two.
    pub fn compare(&mut self, camera: &str, picture: &Frame, now: Instant) {
        let newest = self
            .kept
            .iter()
            .filter(|k| k.camera == camera)
            .max_by_key(|k| k.when);
        let Some(kept) = newest else { return };
        let still = Still {
            spots: kept.still.clone(),
        };
        let size = (picture.width, picture.height);
        let Some(same) = still.matches(size, &picture.rgba) else {
            return;
        };
        let standing = self.standing.entry(camera.to_string()).or_default();
        if same == standing.same {
            standing.other_since = None;
            return;
        }
        let since = *standing.other_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= SURE_AFTER {
            *standing = Standing {
                same,
                other_since: None,
            };
        }
    }
}

/// Fewest camera pixels on the lit wall before the pre-scan check warns that the scan will be
/// coarse (about 350 x 200 px; matches small/far phone or portrait-cropped views).
pub const MIN_WALL_PIXELS: f64 = 70_000.0;

impl Editor {
    /// True when the camera opened by `key` has a current sighting of an enabled projector that
    /// sees the lit wall, yet covers fewer than [`MIN_WALL_PIXELS`] camera pixels.
    #[must_use]
    pub fn wall_too_small(&self, key: &str) -> bool {
        self.project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .filter_map(|o| self.kept_sighting(key, &o.id))
            .any(|k| matches!(k.light, Some(px) if px > 0.0 && px < MIN_WALL_PIXELS))
    }

    /// Records a synthetic sighting with `light_px` pixels on `projector`, for headless UI tests.
    #[doc(hidden)]
    pub fn set_sighting_light_for_test(
        &mut self,
        key: &str,
        projector: &str,
        size: (u32, u32),
        light_px: f64,
    ) {
        let Some(output) = self.project.output(projector).cloned() else {
            return;
        };
        self.sightings.standing.insert(
            key.to_string(),
            Standing {
                same: true,
                other_since: None,
            },
        );
        self.sightings.keep(Kept {
            camera: key.to_string(),
            projector: output.id.clone(),
            said: Said::All,
            advice: None,
            delay: None,
            when: 1,
            view: self.project.camera.view_of(key),
            size,
            shown_on: shown_on(&output),
            display_identity: display_identity_of(&output),
            still: Vec::new(),
            light: Some(light_px),
        });
    }

    /// Whether the camera opened by `key` sees `projector`, as far as it is known now.
    pub fn sees(&self, key: &str, projector: &str) -> Sees {
        self.kept_sighting(key, projector)
            .map_or(Sees::NotChecked, Kept::sees)
    }

    /// Whether the camera opened by `key` has a verified same-display sighting of `projector`
    /// safe for light and beam masks around people (refuses legacy `None == None` identities).
    #[must_use]
    pub fn sees_for_light(&self, key: &str, projector: &str) -> Sees {
        self.kept_sighting_for_light(key, projector)
            .map_or(Sees::NotChecked, Kept::sees)
    }

    /// True only when a kept sighting is cryptographically tied to the exact same physical
    /// display currently standing behind `projector` and sees all or part of it.
    #[must_use]
    pub fn allows_beam_mask(&self, key: &str, projector: &str) -> bool {
        matches!(self.sees_for_light(key, projector), Sees::All | Sees::Part)
    }

    /// How the kept sighting's display identity compares with the display standing in
    /// `projector`'s place right now.
    #[must_use]
    pub fn sighting_display_match(&self, key: &str, projector: &str) -> Option<SightingMatch> {
        let kept = self.sightings.of(key, projector)?;
        let output = self.project.output(projector)?;
        if kept.shown_on != shown_on(output) {
            return Some(SightingMatch::DifferentPlacementOrSize);
        }
        let kept_stamp = kept_display_stamp(kept, output);
        let current_stamp = current_display_stamp(output);
        Some(check_display_match(&kept_stamp, &current_stamp))
    }

    /// The answer for `key` and `projector`, while it counts for UI display.
    fn kept_sighting(&self, key: &str, projector: &str) -> Option<&Kept> {
        let kept = self.sightings.of(key, projector)?;
        let output = self.project.output(projector)?;
        let standing = self.sightings.standing.get(key)?;
        let match_kind = check_display_match(
            &kept_display_stamp(kept, output),
            &current_display_stamp(output),
        );
        let fits = standing.same
            && kept.shown_on == shown_on(output)
            && match_kind.allowed_for_ui()
            && kept.view == self.project.camera.view_of(key);
        fits.then_some(kept)
    }

    /// The answer for `key` and `projector`, only when proved for the exact same physical
    /// display so missing/legacy identities never authorize beam masks on people.
    fn kept_sighting_for_light(&self, key: &str, projector: &str) -> Option<&Kept> {
        let kept = self.sightings.of(key, projector)?;
        let output = self.project.output(projector)?;
        let standing = self.sightings.standing.get(key)?;
        let fits = standing.same
            && kept.shown_on == shown_on(output)
            && trust_allows_beam_mask(
                &kept_display_stamp(kept, output),
                &current_display_stamp(output),
            )
            && kept.view == self.project.camera.view_of(key);
        fits.then_some(kept)
    }

    /// Whether the camera opened by `key` sees the wall: every projector that is on, taken
    /// together. One that sees one projector and not another sees part of it.
    pub fn sees_wall(&self, key: &str) -> Sees {
        let all: Vec<Sees> = self
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .map(|o| self.sees(key, &o.id))
            .collect();
        let any = |what: Sees| all.contains(&what);
        if all.is_empty() || all.iter().all(|s| *s == Sees::NotChecked) {
            Sees::NotChecked
        } else if all.iter().all(|s| *s == Sees::All) {
            Sees::All
        } else if any(Sees::All) || any(Sees::Part) {
            Sees::Part
        } else if any(Sees::Unsure) || any(Sees::NotChecked) {
            Sees::Unsure
        } else {
            Sees::No
        }
    }

    /// Of the cameras opened by `keys`, the one the projectors' light fills the most pixels of,
    /// once at least two of them have been checked where they stand and one sees the light.
    pub fn widest_camera(&self, keys: &[String]) -> Option<String> {
        let checked: Vec<&String> = keys
            .iter()
            .filter(|key| self.sees_wall(key) != Sees::NotChecked)
            .collect();
        if checked.len() < 2 {
            return None;
        }
        let light = |key: &str| -> f64 {
            let on = self.project.outputs.iter().filter(|o| o.enabled);
            on.filter_map(|o| self.kept_sighting(key, &o.id)?.light)
                .sum()
        };
        checked
            .into_iter()
            .map(|key| (light(key), key))
            .filter(|(px, _)| *px > 0.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, key)| key.clone())
    }

    /// How far behind the check found the camera opened by `key`, while its answer counts.
    pub fn seen_delay(&self, key: &str) -> Option<Duration> {
        let delays = self.project.outputs.iter();
        delays
            .filter_map(|o| self.kept_sighting(key, &o.id)?.delay)
            .max_by(f64::total_cmp)
            .map(Duration::from_secs_f64)
    }

    /// What to say of the camera opened by `key`, projector by projector where there are
    /// several: what it sees and the one thing to do. Nothing when there is nothing to do.
    pub fn sees_words(&self, key: &str) -> Vec<String> {
        let several = self.project.outputs.iter().filter(|o| o.enabled).count() > 1;
        self.project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .filter_map(|o| {
                let kept = self.kept_sighting(key, &o.id)?;
                let advice = kept.advice.clone();
                if !several {
                    return advice;
                }
                let pill = kept.sees().pill();
                Some(match advice {
                    Some(advice) => format!("The projector \"{}\": {pill}. {advice}", o.id),
                    None => format!("The projector \"{}\": {pill}.", o.id),
                })
            })
            .collect()
    }

    /// When the camera opened by `key` was last checked, whether or not that still counts.
    pub fn sees_checked(&self, key: &str) -> Option<SystemTime> {
        let kept = self.sightings.kept.iter().filter(|k| k.camera == key);
        kept.map(|k| k.when)
            .max()
            .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s))
    }
}

/// One camera in a check.
struct Watching {
    key: String,
    judge: Judge,
    /// The last picture judged.
    last: u64,
    size: (u32, u32),
    asked: f64,
    /// An answer being worked out.
    thinking: Option<Receiver<Option<Sighting>>>,
    said: Option<Sighting>,
}

/// A check under way: the patchwork on one projector after another, and every camera asked,
/// or a live aiming session that keeps going until every square has a dot.
pub struct Check {
    cameras: Vec<String>,
    /// The projectors, with their place in the show.
    projectors: Vec<(String, usize)>,
    current: usize,
    /// When this projector's patchwork was asked for, and when it was on the wall.
    asked: Option<Instant>,
    began: Option<Instant>,
    /// The rhythm's state on the wall now, in hundredths.
    shows: Option<i32>,
    level: u8,
    watching: Vec<Watching>,
    /// The windows that were open before.
    open_before: Vec<String>,
    /// What every camera was found to see.
    found: Vec<(String, String, Sighting)>,
    /// Present when running in continuous wall-aiming mode (`Aim it`).
    aim: Option<AimSession>,
}

impl Check {
    /// Starts checking what `cameras` (the keys the hub opens them by) see of `projectors`.
    pub fn start(editor: &Editor, cameras: Vec<String>, projectors: &[String]) -> Self {
        let projectors = projectors
            .iter()
            .filter_map(|id| {
                let at = editor.project.outputs.iter().position(|o| o.id == *id)?;
                Some((id.clone(), at))
            })
            .collect();
        Self {
            cameras,
            projectors,
            current: 0,
            asked: None,
            began: None,
            shows: None,
            level: GENTLE,
            watching: Vec::new(),
            open_before: editor.open_outputs.clone(),
            found: Vec::new(),
            aim: None,
        }
    }

    /// Starts a check in continuous wall-aiming mode (`Aim it`) that stays on until every
    /// square has a dot (plus a 3 s hold), 3 minutes pass, or show mode starts.
    pub fn start_aiming(
        editor: &Editor,
        cameras: Vec<String>,
        projectors: &[String],
        now: Instant,
    ) -> Self {
        let open_before = editor.open_outputs.clone();
        let mut check = Self::start(editor, cameras.clone(), projectors);
        check.aim = Some(AimSession::start(
            editor,
            cameras,
            projectors,
            open_before,
            now,
        ));
        check
    }

    /// Live aiming status when this check is in aiming mode.
    #[must_use]
    pub fn aim_status(&self) -> Option<&AimStatus> {
        self.aim.as_ref().map(AimSession::status)
    }

    /// The projector on now, and how many come after it.
    pub fn projector(&self) -> Option<(&str, usize)> {
        if let Some(aim) = &self.aim {
            let st = aim.status();
            return (!st.projector.is_empty()).then_some((st.projector.as_str(), st.after));
        }
        let (id, _) = self.projectors.get(self.current)?;
        Some((id, self.projectors.len() - self.current - 1))
    }

    /// How far it is, `0..=1`.
    pub fn progress(&self, now: Instant) -> f32 {
        if let Some(aim) = &self.aim {
            return (aim.status().elapsed / AIM_TIMEOUT.as_secs_f64()).clamp(0.0, 1.0) as f32;
        }
        let here = self.began.map_or(0.0, |t| {
            let at = now.saturating_duration_since(t).as_secs_f64();
            (at / (sighting::ROUND + sighting::MAX_DELAY)).min(1.0)
        });
        let of = self.projectors.len().max(1) as f64;
        ((self.current as f64 + here) / of).min(1.0) as f32
    }

    /// What it found: camera, projector and answer.
    pub fn found(&self) -> &[(String, String, Sighting)] {
        &self.found
    }

    /// Whether any camera's sighting judgement is still running on a background thread.
    #[must_use]
    pub fn is_thinking(&self) -> bool {
        if let Some(aim) = &self.aim {
            return aim.is_thinking();
        }
        self.watching.iter().any(|c| c.thinking.is_some())
    }

    /// Goes on with the check; call once a frame. True when it is over: the projectors are then
    /// as they were and the answers are kept.
    pub fn tick(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) -> bool {
        if let Some(aim) = &mut self.aim {
            return aim.tick(editor, hub, now);
        }
        let Some((id, index)) = self.projectors.get(self.current).cloned() else {
            self.stop(editor);
            return true;
        };
        if editor.show_mode || editor.project.blackout {
            self.stop(editor);
            return true;
        }
        if !editor.open_outputs.contains(&id) {
            editor.open_outputs.push(id.clone());
        }
        let asked = *self.asked.get_or_insert(now);
        let waited = now.saturating_duration_since(asked);
        let patchwork = Patchwork::for_output(index);
        let Some(began) = self.began else {
            // Both are ready first: the window on its display and the cameras' pictures.
            show(editor, &id, &patchwork, 0.0, self.level);
            let drawn = editor
                .scan_shown
                .as_ref()
                .is_some_and(|s| s.projector == id);
            let cameras = self.cameras.iter().all(|key| {
                let stream = hub.ensure_through_black(key, now);
                stream.is_some_and(|s| s.frames_seen() > 0)
            });
            if (drawn || waited >= WINDOW_WAIT) && (cameras || waited >= START_WAIT) {
                self.began = Some(now);
                self.shows = None;
                self.watching = self
                    .cameras
                    .iter()
                    .map(|k| Watching::new(k, patchwork))
                    .collect();
            }
            return false;
        };
        let at = now.saturating_duration_since(began).as_secs_f64();
        let state = sighting::state(at);
        // A new picture only when it looks different: the window draws the one it has.
        let shade = (state * 10.0).round() as i32;
        if self.shows != Some(shade) {
            self.shows = Some(shade);
            show(editor, &id, &patchwork, f64::from(shade) / 10.0, self.level);
        }
        for camera in &mut self.watching {
            camera.look(hub, at, now);
        }
        let all_said = self.watching.iter().all(|c| c.said.is_some());
        // A slow computer may still be working out an answer: it is heard before the end.
        let thinking = self.watching.iter().any(|c| c.thinking.is_some());
        if !all_said && (at < ENOUGH || thinking) {
            return false;
        }
        let doubtful = |s: &Option<Sighting>| {
            let faint = [Doubt::Restless, Doubt::Unclear].map(Answer::Unsure);
            s.as_ref().is_some_and(|s| faint.contains(&s.answer))
        };
        if self.level < BRIGHT && self.watching.iter().any(|c| doubtful(&c.said)) {
            // Once more, with all the light there is.
            self.level = BRIGHT;
            (self.asked, self.began) = (None, None);
            return false;
        }
        self.finish_projector(editor, &id);
        false
    }

    /// Keeps the answers of the projector that is on and goes to the next one.
    fn finish_projector(&mut self, editor: &mut Editor, id: &str) {
        let when = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let output = editor.project.output(id).map(shown_on).unwrap_or_default();
        let display_identity = editor.project.output(id).and_then(display_identity_of);
        for camera in self.watching.drain(..) {
            let said = camera.said.unwrap_or(NOTHING);
            log::info!(
                target: "lumap::sighting",
                "{id}: {} ({:?}, {:?} s behind, floor {:.1})",
                said.pill(),
                said.answer,
                said.delay,
                said.floor
            );
            editor.sightings.keep(Kept {
                said: match Sees::of(said.answer) {
                    Sees::All => Said::All,
                    Sees::Part => Said::Part,
                    Sees::No => Said::No,
                    Sees::Unsure | Sees::NotChecked => Said::Unsure,
                },
                advice: said.advice(),
                delay: said.delay,
                when,
                view: editor.project.camera.view_of(&camera.key),
                size: camera.size,
                shown_on: output.clone(),
                display_identity: display_identity.clone(),
                still: camera.judge.still().spots,
                light: light_px(&said, camera.size),
                camera: camera.key.clone(),
                projector: id.to_string(),
            });
            self.found.push((camera.key, id.to_string(), said));
        }
        self.current += 1;
        self.level = GENTLE;
        (self.asked, self.began, self.shows) = (None, None, None);
    }

    /// Ends it and puts the projectors back as they were.
    pub fn stop(&self, editor: &mut Editor) {
        if let Some(aim) = &self.aim {
            aim.stop(editor);
            return;
        }
        editor.scan_pattern = None;
        if !editor.show_mode {
            editor.open_outputs.clone_from(&self.open_before);
        }
    }
}

/// The answer of a camera that gave none in time.
const NOTHING: Sighting = Sighting {
    answer: Answer::Unsure(Doubt::FewPictures),
    delay: None,
    squares: None,
    off: Vec::new(),
    turn: None,
    corners: None,
    floor: f64::INFINITY,
};

/// Puts the patchwork on projector `id`. A few pixels are enough: the window draws each as a
/// sharp block.
fn show(editor: &mut Editor, id: &str, patchwork: &Patchwork, state: f64, level: u8) {
    let grey = patchwork.render(state, level, 96, 64);
    let frame = Frame {
        width: grey.width,
        height: grey.height,
        rgba: grey.data.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
    };
    editor.scan_pattern = Some((id.to_string(), Arc::new(frame)));
}

impl Watching {
    fn new(key: &str, patchwork: Patchwork) -> Self {
        Self {
            key: key.to_string(),
            judge: Judge::new(patchwork),
            last: 0,
            size: (0, 0),
            asked: 0.0,
            thinking: None,
            said: None,
        }
    }

    /// Judges the camera's newest picture, `at` seconds into the patchwork.
    fn look(&mut self, hub: &mut CameraHub, at: f64, now: Instant) {
        let Some(stream) = hub.ensure_through_black(&self.key, now) else {
            return;
        };
        if self.said.is_some() {
            return;
        }
        let seen = stream.frames_seen();
        if seen != self.last {
            self.last = seen;
            if let Some(picture) = stream.latest() {
                self.size = (picture.width, picture.height);
                self.judge.push(self.size, &picture.rgba, at);
            }
        }
        match self.thinking.as_ref().map(Receiver::try_recv) {
            Some(Ok(said)) => {
                self.said = said;
                self.thinking = None;
            }
            Some(Err(TryRecvError::Empty)) => return,
            Some(Err(TryRecvError::Disconnected)) => self.thinking = None,
            None => {}
        }
        let due = (sighting::ROUND..ENOUGH).contains(&at) && at - self.asked >= ASK_EVERY;
        if self.said.is_some() || !due {
            return;
        }
        // Working it out takes longer than a frame may.
        self.asked = at;
        let judge = self.judge.clone();
        let (tell, hear) = channel();
        self.thinking = Some(hear);
        std::thread::spawn(move || {
            let _ = tell.send(judge.verdict());
        });
    }
}

#[cfg(test)]
#[path = "sighting_tests.rs"]
mod tests;
