//! How far a show has got: the facts behind the step ticks, the coach line and the pre-flight
//! check before going live. Pure reads of the editor; nothing here changes anything.

use super::super::MonitorInfo;
use super::Editor;
use lumap_core::project::SourceKind;
use lumap_core::words::count;
use std::sync::Arc;

/// What a show has, counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Readiness {
    /// Projectors (outputs) in the show.
    pub projectors: usize,
    /// Projectors that have met a wall: put on a display, scanned, or with their window open.
    /// The demo's two have not.
    pub projectors_placed: usize,
    /// Projectors whose window is open.
    pub projectors_open: usize,
    /// Surfaces in the show.
    pub surfaces: usize,
    /// Surfaces showing real content: a look, media or a live input rather than a test
    /// pattern, and a source that exists.
    pub surfaces_with_content: usize,
    /// Stored cues.
    pub cues: usize,
}

impl Readiness {
    /// At least one projector in the show.
    pub fn setup_done(&self) -> bool {
        self.projectors > 0
    }

    /// At least one projector that has met a wall.
    pub fn rig_done(&self) -> bool {
        self.projectors_placed > 0
    }

    /// At least one surface.
    pub fn map_done(&self) -> bool {
        self.surfaces > 0
    }

    /// Every surface has real content.
    pub fn content_done(&self) -> bool {
        self.surfaces > 0 && self.surfaces_with_content == self.surfaces
    }

    /// At least one cue stored.
    pub fn show_done(&self) -> bool {
        self.cues > 0
    }
}

impl Editor {
    /// Counts what the show has so far.
    pub fn readiness(&self) -> Readiness {
        let p = &self.project;
        let real = |id: &str| {
            p.source(id)
                .is_some_and(|s| !matches!(s.kind, SourceKind::TestPattern { .. }))
        };
        Readiness {
            projectors: p.outputs.len(),
            projectors_placed: p
                .outputs
                .iter()
                .filter(|o| {
                    o.placement.is_some() || o.scan.is_some() || self.open_outputs.contains(&o.id)
                })
                .count(),
            projectors_open: p
                .outputs
                .iter()
                .filter(|o| self.open_outputs.contains(&o.id))
                .count(),
            surfaces: p.surfaces.len(),
            surfaces_with_content: p.surfaces.iter().filter(|s| real(&s.source)).count(),
            cues: p.cues.len(),
        }
    }
}

/// A one-click fix offered beside a line of the pre-flight check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Put the projectors that have no display on free displays.
    Place,
    /// Finish step 1 there.
    Setup,
    /// Finish step 2 there.
    Map,
    /// Finish step 3 there.
    Content,
    /// Open Settings (where ffmpeg is set).
    Settings,
    /// Save the show.
    Save,
    /// Store the live look as a cue.
    StoreCue,
    /// Put the music right on Show.
    Music,
    /// Check with the camera that projectors are where they were scanned.
    CheckDrift,
    /// Move the surfaces of projectors that moved, using the camera.
    Realign,
    /// Scan the room again (the camera moved).
    Rescan,
    /// Check through the camera that a scanned projector is still where it was scanned.
    CheckPosition,
    /// Lift the blackout.
    BlackoutOff,
    /// Bring the master back to full.
    MasterFull,
    /// Open the controllers (OSC, MIDI) on Perform.
    Control,
    /// Open the ambient room, where its sounds are.
    Ambient,
}

impl Fix {
    /// The fix's button text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Place => "Place on free displays",
            Self::Setup => "Open Rig",
            Self::Map => "Open Design",
            Self::Content => "Choose content",
            Self::Settings => "Open Settings",
            Self::Save => "Save the show",
            Self::StoreCue => "Store the first cue",
            Self::Music => "Open the music",
            Self::CheckDrift => "Check with the camera",
            Self::Realign => "Re-align",
            Self::Rescan => "Scan again",
            Self::CheckPosition => "Check position",
            Self::BlackoutOff => "Lift the blackout",
            Self::MasterFull => "Master to full",
            Self::Control => "Open Control",
            Self::Ambient => "Open Ambient",
        }
    }
}

/// Verdict from checking whether a scanned projector's light still lands in its scanned spot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedReport {
    /// Scanned projector id.
    pub projector: String,
    /// `Some(false)` = matching scan, `Some(true)` = moved, `None` = cannot tell (e.g. daylight).
    pub moved: Option<bool>,
    /// Human-readable verdict sentence.
    pub say: String,
}

/// One line of the check before going live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Nothing to do.
    pub ok: bool,
    /// What was found, in a sentence.
    pub text: String,
    /// What would put it right, when something can.
    pub fix: Option<Fix>,
}

impl Check {
    pub(super) fn ok(text: impl Into<String>) -> Self {
        Self {
            ok: true,
            text: text.into(),
            fix: None,
        }
    }

    pub(super) fn fix(text: impl Into<String>, fix: Fix) -> Self {
        Self {
            ok: false,
            text: text.into(),
            fix: Some(fix),
        }
    }
}

/// "left", "left and right", "left, right and top".
pub(super) fn names(ids: &[String]) -> String {
    match ids {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

impl Editor {
    /// Projectors that are on in show mode but have no connected display: a floating window, or
    /// a display that is not plugged in. A custom position counts as placed.
    pub fn unplaced_projectors(&self, monitors: &[MonitorInfo]) -> Vec<String> {
        self.project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .filter(|o| match &o.placement {
                None => true,
                Some(p) => {
                    !p.monitor.is_empty()
                        && super::super::displays::placed_on(o, monitors).is_none()
                }
            })
            .map(|o| o.id.clone())
            .collect()
    }

    /// What to say when a projector's scan is on the show and cannot be read: its files are gone
    /// or broken, so everything that needs to know the room has stopped.
    pub fn scan_missing(&self) -> Option<String> {
        let lost: Vec<String> = self
            .project
            .outputs
            .iter()
            .filter(|o| {
                self.scans
                    .error(&o.id)
                    .is_some_and(|why| why != super::super::scan::TURNED)
            })
            .map(|o| o.id.clone())
            .collect();
        (!lost.is_empty()).then(|| {
            format!(
                "The room scan of {} is missing. Scan the room again.",
                names(&lost)
            )
        })
    }

    /// The camera's line of the check, when any projector has a scan: not checked yet, where
    /// it was scanned, moved (re-align), or the camera itself moved (scan again).
    pub fn preflight_camera(
        &self,
        drift: Option<&[super::super::scan::DriftReport]>,
    ) -> Option<Check> {
        let scanned = self
            .project
            .outputs
            .iter()
            .filter(|o| o.scan.is_some())
            .count();
        if scanned == 0 {
            return None;
        }
        if let Some(missing) = self.scan_missing() {
            return Some(Check::fix(missing, Fix::Rescan));
        }
        let Some(drift) = drift else {
            return Some(Check::fix(
                "Not checked with the camera since the scan",
                Fix::CheckDrift,
            ));
        };
        if drift
            .iter()
            .any(|d| d.camera_moved > super::super::scan::CAMERA_MOVED)
        {
            return Some(Check::fix("The camera moved since the scan", Fix::Rescan));
        }
        let moved: Vec<String> = drift
            .iter()
            .filter(|d| d.mean >= 2.0)
            .map(|d| format!("{} ({:.0} px)", d.projector, d.mean))
            .collect();
        Some(if moved.is_empty() {
            Check::ok("Every projector is where it was scanned")
        } else {
            Check::fix(
                format!("Moved since the scan: {}", names(&moved)),
                Fix::Realign,
            )
        })
    }

    /// Automatic white/black footprint check for scanned projectors on show open or go-live.
    /// Returns `None` when no output has a scan; `"Cannot tell..."` (daylight) does not block.
    pub fn preflight_placed(&self, reports: &[PlacedReport], checking: bool) -> Option<Check> {
        let scanned = self
            .project
            .outputs
            .iter()
            .filter(|o| o.scan.is_some())
            .count();
        if scanned == 0 {
            return None;
        }
        if checking {
            return Some(Check {
                ok: true,
                text: "Checking projector position through the camera…".into(),
                fix: None,
            });
        }
        if let Some(moved) = reports.iter().find(|r| r.moved == Some(true)) {
            return Some(Check::fix(moved.say.clone(), Fix::Realign));
        }
        if reports.is_empty() {
            return Some(Check::fix(
                "Projector position not checked since opening",
                Fix::CheckPosition,
            ));
        }
        if let Some(unclear) = reports.iter().find(|r| r.moved.is_none()) {
            return Some(Check {
                ok: true,
                text: unclear.say.clone(),
                fix: Some(Fix::CheckPosition),
            });
        }
        Some(Check::ok("Projector position matches its scan"))
    }

    /// The recording's line of the check, when every show is recorded: whether the camera is
    /// ready to film it. The sheet keeps the camera on while it is up, so a phone that needs
    /// half a minute to answer has had it by the time the show starts.
    pub fn preflight_recording(view: &crate::record::View) -> Option<Check> {
        use crate::record::Blocked;
        if !view.every_show {
            return None;
        }
        Some(match view.blocked {
            Some(Blocked::NoFfmpeg) => Check::fix(
                "The show will not be recorded: lumap cannot find ffmpeg",
                Fix::Settings,
            ),
            Some(Blocked::NoCamera) => {
                Check::fix("The show will not be recorded: no camera", Fix::Setup)
            }
            _ if view.active() => Check::ok("Recording through the camera already"),
            None if view.camera_ready => Check::ok("The camera is ready to record the show"),
            _ => Check {
                ok: false,
                text: format!(
                    "{}: the recording starts with its first picture",
                    crate::lab::warm::WAKE_PHONE
                ),
                fix: None,
            },
        })
    }

    /// Displays a projector could go on: connected, not hosting the editor window (or falling
    /// back to skipping the first display when `editor_monitor` is unknown), and not already
    /// holding a projector.
    pub fn free_displays_excluding<'m>(
        &self,
        monitors: &'m [MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> Vec<&'m MonitorInfo> {
        let editor_idx = editor_monitor
            .and_then(|name| monitors.iter().position(|m| m.name == name))
            .unwrap_or(0);
        monitors
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != editor_idx)
            .map(|(_, m)| m)
            .filter(|m| {
                !self.project.outputs.iter().any(|o| {
                    super::super::displays::placed_on(o, monitors)
                        .is_some_and(|pm| pm.name == m.name)
                })
            })
            .collect()
    }

    /// Displays a projector could go on: connected, not the first one (the editor's), and not
    /// already holding a projector.
    pub fn free_displays<'m>(&self, monitors: &'m [MonitorInfo]) -> Vec<&'m MonitorInfo> {
        self.free_displays_excluding(monitors, None)
    }

    /// The check before going live: projectors on displays, content on every surface, video
    /// able to play, the show saved (so autosave and crash recovery protect it) and cues to
    /// fade between. Every line is advice; going live anyway is always allowed.
    /// `editor_monitor` is the display the editor is on, which is not one for a projector
    /// (`None`: the first).
    pub fn preflight_beside(
        &self,
        monitors: &[MonitorInfo],
        editor_monitor: Option<&str>,
        ffmpeg_ok: bool,
    ) -> Vec<Check> {
        let r = self.readiness();
        let p = &self.project;
        let mut checks = Vec::new();
        let on = p.outputs.iter().filter(|o| o.enabled).count();
        let unplaced = self.unplaced_projectors(monitors);
        checks.push(if r.projectors == 0 {
            Check::fix("No projectors yet", Fix::Setup)
        } else if on == 0 {
            Check::fix("Every projector is off in show mode", Fix::Setup)
        } else if unplaced.is_empty() {
            Check::ok(format!(
                "{} on {}",
                count(on, "projector"),
                if on == 1 {
                    "its display"
                } else {
                    "their displays"
                }
            ))
        } else {
            let spare = self.free_displays_excluding(monitors, editor_monitor).len();
            let verb = if unplaced.len() == 1 { "has" } else { "have" };
            let text = format!("{} {verb} no display yet", names(&unplaced));
            Check::fix(
                text,
                if spare >= unplaced.len() {
                    Fix::Place
                } else {
                    Fix::Setup
                },
            )
        });
        checks.push(if r.surfaces == 0 {
            Check::fix("No surfaces yet", Fix::Map)
        } else if r.content_done() {
            Check::ok("Every surface has content")
        } else {
            let left = r.surfaces - r.surfaces_with_content;
            Check::fix(
                format!(
                    "{} still {} a test pattern",
                    count(left, "surface"),
                    if left == 1 { "shows" } else { "show" }
                ),
                Fix::Content,
            )
        });
        if p.sources
            .iter()
            .any(|s| matches!(s.kind, SourceKind::Video { .. }))
        {
            checks.push(if ffmpeg_ok {
                Check::ok("Video can play: ffmpeg found")
            } else {
                Check::fix(
                    "Video needs ffmpeg, and lumap cannot find it",
                    Fix::Settings,
                )
            });
        }
        checks.push(if self.path.is_none() {
            Check::fix(
                "Not saved yet: lumap keeps a draft until you save",
                Fix::Save,
            )
        } else if self.dirty {
            Check::fix("Unsaved changes", Fix::Save)
        } else {
            Check::ok("Saved, and autosaved while you work")
        });
        checks.push(if r.cues == 0 {
            Check::fix("No cues: GO has nothing to fade to", Fix::StoreCue)
        } else {
            Check::ok(format!("{} ready for GO", count(r.cues, "cue")))
        });
        checks.extend(self.preflight_music());
        checks
    }

    /// [`Self::preflight_beside`] with the editor on the first display.
    pub fn preflight(&self, monitors: &[MonitorInfo], ffmpeg_ok: bool) -> Vec<Check> {
        self.preflight_beside(monitors, None, ffmpeg_ok)
    }

    /// The music's line of the check, when the show has songs: a song whose file is gone, a
    /// player that is not there, or ready.
    pub fn preflight_music(&self) -> Option<Check> {
        let music = &self.project.soundtrack;
        if music.is_empty() {
            return None;
        }
        let base = self.base_dir();
        let missing: Vec<String> = music
            .tracks
            .iter()
            .filter(|t| !lumap_sources::resolve(&t.path, &base).is_file())
            .map(lumap_core::soundtrack::Track::label)
            .collect();
        Some(if !missing.is_empty() {
            Check::fix(
                format!("The music has lost a file: {}", names(&missing)),
                Fix::Music,
            )
        } else if !self.jukebox.can_play() {
            Check::fix(
                "The music needs ffplay beside ffmpeg, and lumap cannot find it",
                Fix::Settings,
            )
        } else {
            Check::ok(format!(
                "Music ready: {}, {}",
                count(music.tracks.len(), "song"),
                lumap_core::soundtrack::clock(music.seconds())
            ))
        })
    }
}

/// How big each scanned projector's picture is drawn to be checked against its scan.
const WALL_CHECK_SIZE: (u32, u32) = (320, 180);
/// How long the wall's line of the check stands before it is drawn and checked again.
const WALL_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// The wall's line of the check as last worked out: when, for which projectors.
type WallCheck = (std::time::Instant, Vec<String>, Option<Check>);
static WALL_CHECK: std::sync::Mutex<Option<WallCheck>> = std::sync::Mutex::new(None);

/// What the Map inspector says of the wall (see [`Editor::wall_advice()`]).
#[derive(Debug, Default)]
pub struct WallAdvice {
    /// The projector it is of.
    of: String,
    asked: Option<std::time::Instant>,
    /// The last answer; a thread working on the next holds it too.
    said: Arc<std::sync::Mutex<Vec<&'static str>>>,
}

/// What a wall-lint finding means, in words for the person at the screen.
fn wall_words(code: &str) -> &'static str {
    match code {
        "feathered_border" => "light spills into a blend's soft edge",
        "occlusion_gap" => "light falls where the camera saw no wall, or across a step",
        "bright_cap" => "bright light on pale paint will glare",
        "unaligned_edge" => "hard edges miss the room's real edges",
        "too_thin_for_focus" => "thin lines fall where the projector is out of focus",
        _ => "something does not fit the scanned wall",
    }
}

impl Editor {
    /// The projectors the wall's line of the check looks at: on in show mode, with a scan
    /// loaded.
    fn wall_checked(&self) -> Vec<String> {
        self.project
            .outputs
            .iter()
            .filter(|o| o.enabled && o.scan.is_some() && self.scans.get(&o.id).is_some())
            .map(|o| o.id.clone())
            .collect()
    }

    /// The wall's line of the check, when a projector has a scan: what each scanned projector
    /// shows now, checked against what its scan knows of the wall (light spilling into a
    /// blend's soft edge, falling into a gap or across a step, glaring on pale paint, hard
    /// edges that miss the room's real ones, thin lines out of focus). Advice only. Worked out
    /// again at most every couple of seconds, as the sheet asks for it every frame.
    pub fn preflight_wall(&mut self) -> Option<Check> {
        let ids = self.wall_checked();
        if ids.is_empty() {
            return None;
        }
        let now = std::time::Instant::now();
        let mut kept = WALL_CHECK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, for_ids, check)) = kept.as_ref() {
            if *for_ids == ids && now.saturating_duration_since(*at) < WALL_CHECK_EVERY {
                return check.clone();
            }
        }
        let check = self.preflight_wall_now();
        *kept = Some((now, ids, check.clone()));
        check
    }

    /// What `id` shows now, ready to be checked against its scan: the work itself, for whoever
    /// calls it here or on a thread. `None` without a scan or a picture.
    fn wall_look(
        &mut self,
        id: &str,
    ) -> Option<impl FnOnce() -> Vec<&'static str> + Send + 'static> {
        let scan = self.scans.get(id)?;
        let blend = self.project.output(id)?.blend;
        let scene = crate::helpers::scene_for(self, id)?;
        Some(move || {
            let (w, h) = WALL_CHECK_SIZE;
            let image = lumap_render::software::render_at(&scene, w, h);
            let frame = lumap_vision::Rgba {
                width: image.width(),
                height: image.height(),
                data: image.into_raw(),
            };
            let input = lumap_vision::wall_lint::WallLintInput {
                frame: &frame,
                blend,
                map: Some(&scan.map),
                steps: Some(&scan.steps),
                edges: Some(&scan.edges),
                white: Some(&scan.white),
                sharp: (scan.sharp.width > 0).then_some(&scan.sharp),
            };
            let mut said: Vec<&'static str> = Vec::new();
            for f in lumap_vision::wall_lint::check_wall_frame(&input) {
                let words = wall_words(&f.code);
                if !said.contains(&words) {
                    said.push(words);
                }
            }
            said
        })
    }

    /// What does not fit the scanned wall in what projector `id` shows, in words, for the Map
    /// inspector: the last answer, worked out again on a thread every couple of seconds while
    /// it is asked for. Empty until the first one, and without a scan.
    pub fn wall_advice(&mut self, id: &str) -> Vec<&'static str> {
        if self.wall_advice.of != id {
            self.wall_advice = WallAdvice {
                of: id.to_string(),
                ..WallAdvice::default()
            };
        }
        let now = std::time::Instant::now();
        let due = self
            .wall_advice
            .asked
            .is_none_or(|at| now.saturating_duration_since(at) >= WALL_CHECK_EVERY);
        let kept = Arc::clone(&self.wall_advice.said);
        // Two are only held when a thread still works on the last one.
        if due && Arc::strong_count(&kept) == 2 {
            self.wall_advice.asked = Some(now);
            match self.wall_look(id) {
                Some(look) => {
                    let theirs = Arc::clone(&kept);
                    let started = std::thread::Builder::new()
                        .name("lumap-wall-advice".into())
                        .spawn(move || {
                            let said = look();
                            *theirs
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) = said;
                        });
                    if let Err(e) = started {
                        log::warn!("the wall cannot be checked: {e}");
                    }
                }
                None => kept
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clear(),
            }
        }
        let said = kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        said.clone()
    }

    /// [`Editor::preflight_wall`], worked out now.
    pub fn preflight_wall_now(&mut self) -> Option<Check> {
        let ids = self.wall_checked();
        if ids.is_empty() {
            return None;
        }
        let mut said: Vec<String> = Vec::new();
        for id in &ids {
            if let Some(look) = self.wall_look(id) {
                said.extend(look().into_iter().map(|words| format!("{id}: {words}")));
            }
        }
        Some(match said.as_slice() {
            [] => Check::ok("What the projectors show fits the scanned wall"),
            [one] => Check::fix(format!("On the wall, {one}"), Fix::Map),
            [first, rest @ ..] => Check::fix(
                format!("On the wall, {first} (and {} more)", rest.len()),
                Fix::Map,
            ),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Project};

    fn monitors(n: usize) -> Vec<MonitorInfo> {
        (0..n)
            .map(|i| MonitorInfo {
                name: format!("DISPLAY{}", i + 1),
                x: 1920 * i as i32,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            })
            .collect()
    }

    fn failing(checks: &[Check]) -> Vec<(String, Option<Fix>)> {
        checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| (c.text.clone(), c.fix))
            .collect()
    }

    #[test]
    fn an_empty_show_is_told_where_to_start() {
        let e = Editor::new(Project::default(), None);
        let checks = e.preflight(&monitors(1), true);
        assert_eq!(
            failing(&checks),
            vec![
                ("No projectors yet".to_string(), Some(Fix::Setup)),
                ("No surfaces yet".to_string(), Some(Fix::Map)),
                (
                    "Not saved yet: lumap keeps a draft until you save".to_string(),
                    Some(Fix::Save)
                ),
                (
                    "No cues: GO has nothing to fade to".to_string(),
                    Some(Fix::StoreCue)
                ),
            ]
        );
        for fix in [
            Fix::Place,
            Fix::Setup,
            Fix::Map,
            Fix::Content,
            Fix::Settings,
            Fix::Save,
            Fix::StoreCue,
            Fix::CheckDrift,
            Fix::Realign,
            Fix::Rescan,
        ] {
            assert!(!fix.label().is_empty());
        }
    }

    #[test]
    fn projectors_without_a_display_are_placed_on_free_ones() {
        let mut e = Editor::new(demo_project(), None);
        // The demo's projectors float; two spare displays take them both.
        let three = monitors(3);
        assert_eq!(e.unplaced_projectors(&three), vec!["left", "right"]);
        let checks = e.preflight(&three, true);
        assert_eq!(checks[0].text, "left and right have no display yet");
        assert_eq!(checks[0].fix, Some(Fix::Place));
        // With one spare display there is not room for both: Setup decides.
        assert_eq!(e.preflight(&monitors(2), true)[0].fix, Some(Fix::Setup));
        assert_eq!(e.place_on_free_displays(&three), 2);
        assert!(e.unplaced_projectors(&three).is_empty());
        let left = e.project.output("left").unwrap_or_else(|| unreachable!());
        let placement = left.placement.clone().unwrap_or_else(|| unreachable!());
        assert_eq!(placement.monitor, "DISPLAY2", "never the editor's display");
        assert_eq!((left.width, left.height), (1920, 1080));
        assert_eq!(
            e.preflight(&three, true)[0],
            Check::ok("2 projectors on their displays")
        );
        // Unplugging a display unplaces its projector; nothing is free to take it.
        assert_eq!(e.unplaced_projectors(&monitors(2)), vec!["right"]);
        assert_eq!(e.place_on_free_displays(&monitors(2)), 0);
        assert_eq!(
            e.preflight(&monitors(2), true)[0].text,
            "right has no display yet"
        );
        // A projector that is off in show mode is not checked; all off is its own line.
        for o in &mut e.project.outputs {
            o.enabled = false;
        }
        assert!(e.unplaced_projectors(&monitors(1)).is_empty());
        assert_eq!(
            e.preflight(&three, true)[0].text,
            "Every projector is off in show mode"
        );
        e.project.outputs[0].enabled = true;
        assert_eq!(
            e.preflight(&three, true)[0].text,
            "1 projector on its display"
        );
    }

    #[test]
    fn the_camera_line_appears_with_a_scan_and_follows_the_drift_check() {
        use crate::scan::DriftReport;
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.preflight_camera(None), None, "no scan, no camera line");
        e.project.outputs[0].scan = Some("show.scan/left".into());
        assert_eq!(e.preflight_camera(None).unwrap().fix, Some(Fix::CheckDrift));
        let report = |mean: f64, camera_moved: f64| DriftReport {
            projector: "left".into(),
            mean,
            max: mean,
            camera_moved,
        };
        assert!(e.preflight_camera(Some(&[report(0.5, 0.0)])).unwrap().ok);
        let moved = e.preflight_camera(Some(&[report(14.0, 0.0)])).unwrap();
        assert_eq!(moved.text, "Moved since the scan: left (14 px)");
        assert_eq!(moved.fix, Some(Fix::Realign));
        assert_eq!(
            e.preflight_camera(Some(&[report(0.0, 0.9)])).unwrap().fix,
            Some(Fix::Rescan)
        );
    }

    #[test]
    fn content_video_saving_and_cues_each_have_a_line() {
        let mut e = Editor::new(demo_project(), None);
        let checks = e.preflight(&monitors(3), false);
        assert_eq!(checks[1].fix, Some(Fix::Content));
        assert!(
            checks[1].text.ends_with("still show a test pattern"),
            "{}",
            checks[1].text
        );
        assert!(
            !checks.iter().any(|c| c.text.contains("ffmpeg")),
            "no video, no ffmpeg line"
        );
        let id = e.project.surfaces[0].id.clone();
        let ids: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
        for sid in ids.iter().skip(1) {
            let look = lumap_core::looks::find("Campfire").unwrap_or_else(|| unreachable!());
            look.apply(&mut e.project, sid);
        }
        assert_eq!(
            e.preflight(&monitors(3), true)[1].text,
            "1 surface still shows a test pattern"
        );
        e.add_source(SourceKind::Video {
            path: "clip.mp4".into(),
            playback: lumap_core::project::Playback::default(),
        });
        let video = e
            .project
            .sources
            .last()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        e.project
            .surface_mut(&id)
            .unwrap_or_else(|| unreachable!())
            .source = video;
        let checks = e.preflight(&monitors(3), false);
        assert_eq!(checks[1], Check::ok("Every surface has content"));
        assert_eq!(checks[2].fix, Some(Fix::Settings));
        assert_eq!(
            e.preflight(&monitors(3), true)[2],
            Check::ok("Video can play: ffmpeg found")
        );
        // Saving: no file, then unsaved changes, then saved.
        let dir = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        e.path = Some(dir.path().join("show.lumap.toml"));
        e.dirty = true;
        let last_but_one = |e: &Editor| {
            let c = e.preflight(&monitors(3), true);
            c[c.len() - 2].clone()
        };
        assert_eq!(last_but_one(&e), Check::fix("Unsaved changes", Fix::Save));
        e.dirty = false;
        assert!(last_but_one(&e).ok);
        e.store_cue("opening", 1.0);
        e.store_cue("", 1.0);
        let checks = e.preflight(&monitors(3), true);
        assert_eq!(checks.last(), Some(&Check::ok("2 cues ready for GO")));
    }

    #[test]
    fn an_empty_show_has_nothing_done() {
        let e = Editor::new(Project::default(), None);
        let r = e.readiness();
        assert_eq!(r, Readiness::default());
        assert!(!r.setup_done() && !r.map_done() && !r.content_done() && !r.show_done());
    }

    #[test]
    fn the_demo_is_set_up_and_mapped_and_a_look_completes_its_content() {
        let mut e = Editor::new(demo_project(), None);
        let r = e.readiness();
        assert!(r.setup_done() && r.map_done());
        assert_eq!(r.projectors, e.project.outputs.len());
        assert_eq!(r.projectors_open, 0);
        assert_eq!(r.surfaces, e.project.surfaces.len());
        assert!(
            !r.content_done(),
            "test patterns are placeholders, not content: {r:?}"
        );
        let look = lumap_core::looks::find("Campfire").unwrap_or_else(|| unreachable!());
        let ids: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
        for id in &ids {
            look.apply(&mut e.project, id);
        }
        e.open_outputs.push(e.project.outputs[0].id.clone());
        let r = e.readiness();
        assert!(r.content_done(), "{r:?}");
        assert_eq!(r.projectors_open, 1);
        assert!(!r.show_done());
        e.store_cue("opening", 1.0);
        assert!(e.readiness().show_done());
        // A surface pointing at a source that no longer exists has no content.
        e.project.surfaces[0].source = "gone".into();
        assert!(!e.readiness().content_done());
    }

    #[test]
    fn preflight_placed_tracks_unmoved_moved_and_daylight_non_blocking() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.preflight_placed(&[], false), None);

        e.project.outputs[0].scan = Some("show.scan/left".into());
        assert_eq!(
            e.preflight_placed(&[], false).unwrap().fix,
            Some(Fix::CheckPosition)
        );
        assert!(e.preflight_placed(&[], true).unwrap().ok);

        let still = vec![PlacedReport {
            projector: "left".into(),
            moved: Some(false),
            say: "left is where it was scanned.".into(),
        }];
        assert!(e.preflight_placed(&still, false).unwrap().ok);

        let daylight = vec![PlacedReport {
            projector: "left".into(),
            moved: None,
            say: "Cannot tell whether left has moved in this light: the camera sees only 12% of its picture.".into(),
        }];
        let c = e.preflight_placed(&daylight, false).unwrap();
        assert!(
            c.ok,
            "daylight unclear result must not block going live: {c:?}"
        );
        assert_eq!(c.fix, Some(Fix::CheckPosition));

        let moved = vec![PlacedReport {
            projector: "left".into(),
            moved: Some(true),
            say: "left has moved since its scan".into(),
        }];
        let c = e.preflight_placed(&moved, false).unwrap();
        assert!(!c.ok);
        assert_eq!(c.fix, Some(Fix::Realign));
    }

    #[test]
    fn the_wall_check_reads_what_the_projectors_show_against_their_scans() {
        use lumap_core::project::{Source, Surface};
        use lumap_core::warp::{Quad, WarpKind};
        let mut e = Editor::new(demo_project(), None);
        // No scan: no line.
        assert_eq!(e.preflight_wall_now(), None);
        assert_eq!(e.preflight_wall(), None);
        // The left projector lit white all over, scanned, with a soft left edge for a blend.
        assert!(e.edit(|p| {
            let Some(mut surface) = p.surfaces.first().cloned() else {
                return;
            };
            surface.output = "left".into();
            surface.warp = WarpKind::Quad(Quad::full_frame());
            surface.visible = true;
            surface.opacity = 1.0;
            surface.level = 1.0;
            surface.source_quad = None;
            surface.crop = lumap_core::project::Crop::default();
            surface.masks.clear();
            p.surfaces.clear();
            p.sources.push(Source {
                id: "white".into(),
                kind: SourceKind::Solid { color: [1.0; 4] },
            });
            p.surfaces.push(Surface {
                id: "all".into(),
                source: "white".into(),
                ..surface
            });
            for o in &mut p.outputs {
                o.scan = (o.id == "left").then(|| "left.scan".into());
                o.blend.left.width = 0.2;
            }
        }));
        e.scans.put(crate::scan::leaning_scan("left"));
        let check = e.preflight_wall_now().unwrap();
        assert!(!check.ok, "{check:?}");
        assert_eq!(check.fix, Some(Fix::Map));
        assert!(
            check
                .text
                .contains("left: light spills into a blend's soft edge"),
            "{check:?}"
        );
        // The sheet's copy says the same, and keeps it while nothing changes.
        assert_eq!(e.preflight_wall(), Some(check.clone()));
        assert_eq!(e.preflight_wall(), Some(check));
        // The inspector's lines say it too, from a thread, for that projector only.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while e.wall_advice("left").is_empty() {
            assert!(std::time::Instant::now() < until, "never said");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(e
            .wall_advice("left")
            .contains(&"light spills into a blend's soft edge"));
        assert!(e.wall_advice("right").is_empty(), "it has no scan");
        for code in [
            "occlusion_gap",
            "bright_cap",
            "unaligned_edge",
            "too_thin_for_focus",
            "?",
        ] {
            assert!(!wall_words(code).is_empty());
        }
    }
}
