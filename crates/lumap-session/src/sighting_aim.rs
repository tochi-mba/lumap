//! Live wall-aiming mode (`aim-a-camera-by-the-wall`) for [`super::Sightings`] and [`super::Check`].
//!
//! Turns the projector wall into the aiming screen: swapping patchwork squares at 60 % grey first
//! (ramping to 100 % white only if a full round finds nothing), steady signal-colored dots on seen
//! squares, empty rings on unseen/dark squares, a large camera-perspective arrow with `<= 4`
//! words, a signal border on **Got it**, or `"Can you read this? Then turn the camera towards it."`
//! when nothing is seen. Ends automatically 3 s after **Got it**, after 3 minutes, on `Esc`, or
//! at once when show mode starts.

use super::{display_identity_of, shown_on, Kept, Said, Sees, Sightings, START_WAIT, WINDOW_WAIT};
use crate::camera::CameraHub;
use crate::state::Editor;
use lumap_sources::Frame;
use lumap_vision::sighting::{
    self, AimGuide, AimJudge, AimKind, Patchwork, BRIGHT_LEVEL, GENTLE_LEVEL, MAX_DELAY, ROUND,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// How long **Got it** stays on the wall before aiming ends by itself.
pub const GOT_IT_HOLD: Duration = Duration::from_secs(3);
/// Maximum length of one aiming session.
pub const AIM_TIMEOUT: Duration = Duration::from_mins(3);
/// Wall pattern resolution: sharp squares plus crisp dots, rings, arrow, and words.
const WALL_W: u32 = 640;
const WALL_H: u32 = 360;
/// How often a camera's aiming verdict is refreshed off-thread.
const AIM_ASK_EVERY: f64 = 0.4;

/// Per-camera aiming status in a multi-camera round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AimCameraStatus {
    /// Camera hub key.
    pub key: String,
    /// Live aiming guide for this camera.
    pub guide: AimGuide,
}

/// Snapshot of a running aiming session for the desktop UI, phone remote, and screen readers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AimStatus {
    /// Projector currently showing the aiming patchwork.
    pub projector: String,
    /// Projectors remaining after this one.
    pub after: usize,
    /// Current patchwork brightness (`153` gentle 60 % grey, or `255` white).
    pub level: u8,
    /// Primary camera's live guide (also rendered onto the wall).
    pub primary: AimGuide,
    /// Every camera being judged in the same round, each with its own answer and delay.
    pub cameras: Vec<AimCameraStatus>,
    /// Increments once each time the spoken/displayed answer changes.
    pub change_seq: u64,
    /// True on the frame the primary camera newly reaches **Got it**.
    pub got_it_newly: bool,
    /// Screen-reader friendly announcement for the current state.
    pub announcement: String,
    /// Seconds remaining in the 3 s **Got it** hold before auto-exit.
    pub remaining_got_it: Option<f64>,
    /// Seconds since aiming began.
    pub elapsed: f64,
}

struct AimWatching {
    key: String,
    judge: AimJudge,
    last: u64,
    size: (u32, u32),
    asked: f64,
    thinking: Option<Receiver<AimResult>>,
    guide: AimGuide,
}

struct AimResult {
    guide: Option<AimGuide>,
    judge: AimJudge,
}

/// Active wall-aiming run across one or more projectors and cameras.
pub struct AimSession {
    cameras: Vec<String>,
    projectors: Vec<(String, usize)>,
    current: usize,
    started_at: Instant,
    asked: Option<Instant>,
    began: Option<Instant>,
    got_it_since: Option<Instant>,
    /// The shade, the answer and whether the wall was left bare of it when last drawn.
    last_draw: Option<(i32, u64, bool)>,
    level: u8,
    watching: Vec<AimWatching>,
    open_before: Vec<String>,
    status: AimStatus,
    last_signature: String,
}

impl fmt::Debug for AimSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AimSession")
            .field("projector", &self.status.projector)
            .field("kind", &self.status.primary.kind)
            .field("elapsed", &self.status.elapsed)
            .finish_non_exhaustive()
    }
}

impl AimSession {
    /// Starts aiming `cameras` at `projectors`. `open_before` lists output windows already open
    /// before aiming started so any window opened for aiming closes again afterwards.
    pub fn start(
        editor: &Editor,
        cameras: Vec<String>,
        projectors: &[String],
        open_before: Vec<String>,
        now: Instant,
    ) -> Self {
        let projectors: Vec<(String, usize)> = projectors
            .iter()
            .filter_map(|id| {
                let at = editor.project.outputs.iter().position(|o| o.id == *id)?;
                Some((id.clone(), at))
            })
            .collect();
        let first_proj = projectors
            .first()
            .map(|(id, _)| id.clone())
            .unwrap_or_default();
        let after = projectors.len().saturating_sub(1);
        let initial_cams = cameras
            .iter()
            .map(|k| AimCameraStatus {
                key: k.clone(),
                guide: AimGuide::searching(),
            })
            .collect();
        Self {
            cameras,
            projectors,
            current: 0,
            started_at: now,
            asked: None,
            began: None,
            got_it_since: None,
            last_draw: None,
            level: GENTLE_LEVEL,
            watching: Vec::new(),
            open_before,
            status: AimStatus {
                projector: first_proj,
                after,
                level: GENTLE_LEVEL,
                primary: AimGuide::searching(),
                cameras: initial_cams,
                change_seq: 0,
                got_it_newly: false,
                announcement: "Looking for the projector squares on the wall.".into(),
                remaining_got_it: None,
                elapsed: 0.0,
            },
            last_signature: String::new(),
        }
    }

    /// Current snapshot of the aiming session.
    #[must_use]
    pub fn status(&self) -> &AimStatus {
        &self.status
    }

    /// True if any camera's background judgement worker is still running.
    #[must_use]
    pub fn is_thinking(&self) -> bool {
        self.watching.iter().any(|c| c.thinking.is_some())
    }

    /// Advances aiming one frame. Returns `true` once finished (3 s after **Got it**, 3 min
    /// timeout, or show mode / blackout).
    pub fn tick(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) -> bool {
        self.status.got_it_newly = false;
        self.status.elapsed = now.saturating_duration_since(self.started_at).as_secs_f64();

        if editor.show_mode
            || editor.project.blackout
            || now.saturating_duration_since(self.started_at) >= AIM_TIMEOUT
        {
            self.finish_partial_or_stop(editor);
            return true;
        }
        let Some((id, index)) = self.projectors.get(self.current).cloned() else {
            self.stop(editor);
            return true;
        };
        if !editor.open_outputs.contains(&id) {
            editor.open_outputs.push(id.clone());
        }
        self.status.projector.clone_from(&id);
        self.status.after = self.projectors.len().saturating_sub(self.current + 1);
        self.status.level = self.level;

        let patchwork = Patchwork::for_output(index);
        let asked = *self.asked.get_or_insert(now);
        let waited = now.saturating_duration_since(asked);

        let Some(began) = self.began else {
            self.wait_for_start(editor, hub, &id, patchwork, waited, now);
            return false;
        };

        let at = now.saturating_duration_since(began).as_secs_f64();
        let shade = (sighting::state(at) * 10.0).round() as i32;
        for w in &mut self.watching {
            w.look(hub, at, now);
        }
        self.sync_status(now);

        let primary_guide = &self.status.primary;
        // The words are the first camera's, so it says when they have to go.
        let bare = self
            .watching
            .first()
            .is_some_and(|w| w.judge.wants_bare_wall());
        let drawing = (shade, self.status.change_seq, bare);
        if self.last_draw != Some(drawing) {
            let redrawn = self
                .last_draw
                .is_some_and(|(_, seq, was_bare)| (seq, was_bare) != (drawing.1, bare));
            self.last_draw = Some(drawing);
            let overlay = primary_guide.kind != AimKind::Searching && !bare;
            for w in &mut self.watching {
                w.judge.set_overlay_active(overlay);
                if redrawn {
                    w.judge.redrawn(at);
                }
            }
            show_aim(
                editor,
                &id,
                &patchwork,
                f64::from(shade) / 10.0,
                self.level,
                overlay.then_some(primary_guide),
            );
        }

        // Gentle 60 % grey first; escalate to 100 % white only if a full round finds nothing.
        if self.level < BRIGHT_LEVEL && at >= ROUND + MAX_DELAY {
            let any_seen = self
                .watching
                .iter()
                .any(|w| matches!(w.guide.kind, AimKind::GotIt | AimKind::Guided));
            if !any_seen {
                self.level = BRIGHT_LEVEL;
                (self.asked, self.began, self.last_draw) = (None, None, None);
                return false;
            }
        }

        self.advance_got_it(editor, &id, now)
    }

    fn wait_for_start(
        &mut self,
        editor: &mut Editor,
        hub: &mut CameraHub,
        id: &str,
        patchwork: Patchwork,
        waited: Duration,
        now: Instant,
    ) {
        show_aim(editor, id, &patchwork, 0.0, self.level, None);
        let drawn = editor
            .scan_shown
            .as_ref()
            .is_some_and(|s| s.projector == id);
        let ready = self.cameras.iter().all(|key| {
            hub.ensure_through_black(key, now)
                .is_some_and(|s| s.frames_seen() > 0)
        });
        if (drawn || waited >= WINDOW_WAIT) && (ready || waited >= START_WAIT) {
            self.began = Some(now);
            self.last_draw = None;
            if self.watching.is_empty() {
                self.watching = self
                    .cameras
                    .iter()
                    .map(|k| AimWatching::new(k, patchwork))
                    .collect();
            } else {
                for w in &mut self.watching {
                    w.reset_for_level(patchwork);
                }
            }
        }
    }

    fn advance_got_it(&mut self, editor: &mut Editor, id: &str, now: Instant) -> bool {
        let Some(since) = self.got_it_since else {
            return false;
        };
        let held = now.saturating_duration_since(since);
        self.status.remaining_got_it = Some(GOT_IT_HOLD.saturating_sub(held).as_secs_f64());
        if held < GOT_IT_HOLD {
            return false;
        }
        self.save_current_projector(editor, id);
        self.current += 1;
        if self.current >= self.projectors.len() {
            self.stop(editor);
            return true;
        }
        self.level = GENTLE_LEVEL;
        self.got_it_since = None;
        self.status.remaining_got_it = None;
        self.watching.clear();
        (self.asked, self.began, self.last_draw) = (None, None, None);
        false
    }

    /// Primary camera's live aiming guide.
    #[must_use]
    pub fn primary_guide(&self) -> &AimGuide {
        &self.status.primary
    }

    fn sync_status(&mut self, now: Instant) {
        self.status.cameras = self
            .watching
            .iter()
            .map(|w| AimCameraStatus {
                key: w.key.clone(),
                guide: w.guide.clone(),
            })
            .collect();
        let primary = self
            .watching
            .first()
            .map_or_else(AimGuide::searching, |w| w.guide.clone());
        let prev_kind = self.status.primary.kind;
        self.status.primary = primary.clone();

        if primary.kind == AimKind::GotIt {
            if self.got_it_since.is_none() {
                self.got_it_since = Some(now);
            }
            if prev_kind != AimKind::GotIt {
                self.status.got_it_newly = true;
            }
        } else {
            self.got_it_since = None;
            self.status.remaining_got_it = None;
        }

        let sig = signature(&primary);
        if sig != self.last_signature && primary.kind != AimKind::Searching {
            self.last_signature = sig;
            self.status.change_seq += 1;
            self.status.announcement = format_announcement(&primary);
        }
    }

    fn save_current_projector(&self, editor: &mut Editor, id: &str) {
        let when = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let output = editor.project.output(id).map(shown_on).unwrap_or_default();
        let display_identity = editor.project.output(id).and_then(display_identity_of);
        for w in &self.watching {
            let said = w.guide.to_sighting().unwrap_or(super::NOTHING);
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
                view: editor.project.camera.view_of(&w.key),
                size: w.size,
                shown_on: output.clone(),
                display_identity: display_identity.clone(),
                still: w.judge.still().spots,
                light: super::light_px(&said, w.size),
                camera: w.key.clone(),
                projector: id.to_string(),
            });
        }
    }

    fn finish_partial_or_stop(&mut self, editor: &mut Editor) {
        if let Some((id, _)) = self.projectors.get(self.current).cloned() {
            if self
                .watching
                .iter()
                .any(|w| w.guide.kind != AimKind::Searching && w.guide.kind != AimKind::Moving)
            {
                self.save_current_projector(editor, &id);
            }
        }
        self.stop(editor);
    }

    /// Stops aiming and restores projector windows as they were before aiming began.
    pub fn stop(&self, editor: &mut Editor) {
        editor.scan_pattern = None;
        if !editor.show_mode {
            editor.open_outputs.clone_from(&self.open_before);
        }
    }
}

impl AimWatching {
    fn new(key: &str, patchwork: Patchwork) -> Self {
        Self {
            key: key.to_string(),
            judge: AimJudge::new(patchwork),
            last: 0,
            size: (0, 0),
            asked: 0.0,
            thinking: None,
            guide: AimGuide::searching(),
        }
    }

    fn reset_for_level(&mut self, patchwork: Patchwork) {
        self.judge = AimJudge::new(patchwork);
        self.asked = 0.0;
        self.thinking = None;
    }

    fn look(&mut self, hub: &mut CameraHub, at: f64, now: Instant) {
        let Some(stream) = hub.ensure_through_black(&self.key, now) else {
            return;
        };
        let seen = stream.frames_seen();
        if seen != self.last {
            self.last = seen;
            if let Some(picture) = stream.latest() {
                self.size = (picture.width, picture.height);
                self.judge.push(self.size, &picture.rgba, at);
            }
        }
        if let Some(rx) = self.thinking.take() {
            match rx.try_recv() {
                Ok(res) => {
                    if let Some(g) = res.guide {
                        self.guide = g;
                    }
                    // What it learned, the camera's delay first of all: without it every look
                    // would be the slow first one again. The pictures added here while it
                    // worked stay.
                    self.judge.learn(res.judge);
                }
                Err(TryRecvError::Empty) => {
                    self.thinking = Some(rx);
                    return;
                }
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if at - self.asked < AIM_ASK_EVERY {
            return;
        }
        self.asked = at;
        let mut judge = self.judge.clone();
        let (tx, rx) = channel();
        self.thinking = Some(rx);
        std::thread::spawn(move || {
            let guide = judge.verdict();
            let _ = tx.send(AimResult { guide, judge });
        });
    }
}

fn show_aim(
    editor: &mut Editor,
    id: &str,
    patchwork: &Patchwork,
    state: f64,
    level: u8,
    guide: Option<&AimGuide>,
) {
    let rgba = sighting::render_aim(patchwork, state, level, guide, WALL_W, WALL_H);
    let frame = Frame {
        width: rgba.width,
        height: rgba.height,
        rgba: rgba.data,
    };
    editor.scan_pattern = Some((id.to_string(), Arc::new(frame)));
}

fn signature(guide: &AimGuide) -> String {
    let dots = guide
        .squares
        .map(|s| {
            s.iter()
                .map(|sq| match sq {
                    sighting::Square::Seen => '1',
                    sighting::Square::OutOfView => '0',
                    sighting::Square::Dark => 'd',
                })
                .collect::<String>()
        })
        .unwrap_or_default();
    format!("{:?}:{:?}:{}:{dots}", guide.kind, guide.arrow, guide.words)
}

fn format_announcement(guide: &AimGuide) -> String {
    if guide.words.is_empty() {
        guide.detail.clone()
    } else if guide.detail == guide.words || guide.kind == AimKind::Moving {
        guide.words.clone()
    } else if guide.words == "Something in the light"
        && guide.detail.starts_with("Something is in the light")
    {
        guide.detail.clone()
    } else if guide.words.ends_with(['.', '?', '!']) {
        format!("{} {}", guide.words, guide.detail)
    } else {
        format!("{}. {}", guide.words, guide.detail)
    }
}

impl Sightings {
    /// Starts live wall-aiming mode (`Aim it`), remembering `open_before` so windows opened
    /// for aiming close again afterwards.
    pub fn start_aim(
        &mut self,
        editor_open_outputs: Vec<String>,
        projectors: &[String],
        cameras: Vec<String>,
        project_outputs: &[lumap_core::project::Output],
        now: Instant,
    ) {
        let proj: Vec<(String, usize)> = projectors
            .iter()
            .filter_map(|id| {
                let at = project_outputs.iter().position(|o| o.id == *id)?;
                Some((id.clone(), at))
            })
            .collect();
        let first_proj = proj.first().map(|(id, _)| id.clone()).unwrap_or_default();
        let after = proj.len().saturating_sub(1);
        let initial_cams = cameras
            .iter()
            .map(|k| AimCameraStatus {
                key: k.clone(),
                guide: AimGuide::searching(),
            })
            .collect();
        self.aim = Some(AimSession {
            cameras,
            projectors: proj,
            current: 0,
            started_at: now,
            asked: None,
            began: None,
            got_it_since: None,
            last_draw: None,
            level: GENTLE_LEVEL,
            watching: Vec::new(),
            open_before: editor_open_outputs,
            status: AimStatus {
                projector: first_proj,
                after,
                level: GENTLE_LEVEL,
                primary: AimGuide::searching(),
                cameras: initial_cams,
                change_seq: 0,
                got_it_newly: false,
                announcement: "Looking for the projector squares on the wall.".into(),
                remaining_got_it: None,
                elapsed: 0.0,
            },
            last_signature: String::new(),
        });
    }

    /// True while live wall-aiming mode is active.
    #[must_use]
    pub fn is_aiming(&self) -> bool {
        self.aim.is_some()
    }

    /// Current live wall-aiming status, if active.
    #[must_use]
    pub fn aim_status(&self) -> Option<&AimStatus> {
        self.aim.as_ref().map(AimSession::status)
    }
}

impl Editor {
    /// Starts live wall-aiming mode for `cameras` and `projectors`.
    pub fn start_wall_aim(
        &mut self,
        cameras: Vec<String>,
        projectors: &[String],
        mut open_before: Vec<String>,
        now: Instant,
    ) {
        // A Set up tool gives the wall back first, and the window that was opened for it.
        if self.exit_tool_stage() {
            open_before.retain(|o| self.open_outputs.contains(o));
        }
        let outputs = self.project.outputs.clone();
        self.sightings
            .start_aim(open_before, projectors, cameras, &outputs, now);
    }

    /// Advances live wall-aiming mode by one frame. Returns `true` when aiming ended this frame.
    pub fn tick_wall_aim(&mut self, hub: &mut CameraHub, now: Instant) -> bool {
        let Some(mut aim) = self.sightings.aim.take() else {
            return false;
        };
        let done = aim.tick(self, hub, now);
        if !done {
            self.sightings.aim = Some(aim);
        }
        done
    }

    /// Stops live wall-aiming mode and puts projector windows back as they were.
    pub fn stop_wall_aim(&mut self) {
        if let Some(aim) = self.sightings.aim.take() {
            aim.stop(self);
        }
    }

    /// Short overlapping-projector summary when a camera sees one projector and not another, e.g.
    /// `"Sees Left, not Right"`.
    #[must_use]
    pub fn sees_pair_summary(&self, key: &str) -> Option<String> {
        let enabled: Vec<&str> = self
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .map(|o| o.id.as_str())
            .collect();
        if enabled.len() < 2 {
            return None;
        }
        let mut seen = Vec::new();
        let mut unseen = Vec::new();
        for id in enabled {
            match self.sees(key, id) {
                Sees::All | Sees::Part => seen.push(title_id(id)),
                Sees::No => unseen.push(title_id(id)),
                Sees::Unsure | Sees::NotChecked => {}
            }
        }
        if seen.is_empty() || unseen.is_empty() {
            return None;
        }
        Some(format!(
            "Sees {}, not {}",
            seen.join(" and "),
            unseen.join(" or ")
        ))
    }
}

fn title_id(id: &str) -> String {
    let mut chars = id.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "sighting_aim_tests.rs"]
mod sighting_aim_tests;
