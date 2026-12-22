//! How far a show has got: the facts behind the step ticks, the coach line and the pre-flight
//! check before going live. Pure reads of the editor; nothing here changes anything.

use super::super::scan::Misfit;
use super::super::MonitorInfo;
use super::Editor;
use lumap_core::project::SourceKind;
use lumap_core::words::count;

#[path = "readiness_free.rs"]
mod free;
pub use free::{CameraFreeFix, CameraFreeIssue};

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
    /// Cut the camera's black bars as they were when the room was scanned.
    CutBars,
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
    /// Ask what the show wants the person's say about.
    AnswerNow,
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
            Self::CutBars => "Cut the bars again",
            Self::CheckPosition => "Check position",
            Self::BlackoutOff => "Lift the blackout",
            Self::MasterFull => "Master to full",
            Self::Control => "Open Control",
            Self::Ambient => "Open Ambient",
            Self::AnswerNow => "Answer now",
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
            .filter(|o| self.scans.error(&o.id).is_some() && self.scans.unfit(&o.id).is_none())
            .map(|o| o.id.clone())
            .collect();
        (!lost.is_empty()).then(|| {
            format!(
                "The room scan of {} is missing. Scan the room again.",
                names(&lost)
            )
        })
    }

    /// Why a projector's scan does not fit the camera's picture any more, and the one press that
    /// puts it right. A scan that is not in use comes first.
    pub fn scan_unfit(&self) -> Option<(Misfit, Fix)> {
        let unfit = |used: bool| {
            let here = self.project.outputs.iter();
            let mut ids = here
                .map(|o| o.id.as_str())
                .filter(|id| self.scans.get(id).is_some() == used);
            ids.find_map(|id| self.scans.unfit(id))
        };
        let why = unfit(false).or_else(|| unfit(true))?;
        Some((
            why,
            if why == Misfit::BarsBack {
                Fix::CutBars
            } else {
                Fix::Rescan
            },
        ))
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
        if let Some((why, fix)) = self.scan_unfit() {
            return Some(Check::fix(why.told(), fix));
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

    /// Whether the film of a show that is recorded by itself would fit, and has a folder.
    pub fn preflight_film_room(view: &crate::record::View) -> Option<Check> {
        if !view.by_itself() || view.active() || view.blocked.is_some() {
            return None;
        }
        let (ok, said) = view.room.as_ref()?.says()?;
        Some(if ok {
            Check::ok(said)
        } else {
            Check::fix(said, Fix::Settings)
        })
    }

    /// The recording's line of the check, when shows are recorded by themselves: whether the camera is
    /// ready to film it, and whether what it films would be the show: a picture that is stuck or
    /// not of the wall is no film of it. The sheet keeps the camera on while it is up, so a phone that needs
    /// half a minute to answer has had it by the time the show starts.
    pub fn preflight_recording(view: &crate::record::View) -> Option<Check> {
        use crate::record::Blocked;
        if !view.by_itself() {
            return None;
        }
        Some(match view.blocked {
            Some(Blocked::NoFfmpeg) => Check::fix(
                "The show will not be recorded: lumap cannot find ffmpeg",
                Fix::Settings,
            ),
            Some(Blocked::NoCamera) => Check::fix(
                "There is no camera: the show is recorded from when one is connected",
                Fix::Setup,
            ),
            _ if view.active() => Check::ok("Recording through the camera already"),
            None if view.camera_ready => match view.trouble {
                Some(trouble) => Check::fix(trouble.before(), Fix::Setup),
                None => Check::ok("The camera is ready to record the show"),
            },
            _ => Check {
                ok: false,
                text: if view.phone {
                    format!(
                        "{}: the recording starts with its first picture",
                        crate::record::WAKE_THE_PHONE
                    )
                } else {
                    "The camera is starting: the recording starts with its first picture".into()
                },
                fix: None,
            },
        })
    }

    /// Displays a projector could go on: connected, not hosting the editor window (or falling
    /// back to skipping the first display when `editor_monitor` is unknown), not made up by a
    /// program, where nobody would see the show, and not already holding a projector.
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
            .filter(|m| !self.screens.displays.is_virtual(&m.name))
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
        checks.extend(self.preflight_music_cached());
        checks
    }

    /// [`Self::preflight_beside`] with the editor on the first display.
    pub fn preflight(&self, monitors: &[MonitorInfo], ffmpeg_ok: bool) -> Vec<Check> {
        self.preflight_beside(monitors, None, ffmpeg_ok)
    }

    /// [`Self::preflight_music`], cached for two seconds per show/track-list so the Go live
    /// sheet does not stat every song on disk sixty times a second.
    fn preflight_music_cached(&self) -> Option<Check> {
        type MusicKey = (std::path::PathBuf, Vec<String>, bool);
        type MusicEntry = (std::time::Instant, MusicKey, Option<Check>);
        const DISK_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);
        static MUSIC_CHECK: std::sync::Mutex<Vec<(u64, MusicEntry)>> =
            std::sync::Mutex::new(Vec::new());

        let music = &self.project.soundtrack;
        if music.is_empty() {
            return None;
        }
        let key = (
            self.base_dir(),
            music.tracks.iter().map(|t| t.path.clone()).collect(),
            self.jukebox.can_play(),
        );
        let now = std::time::Instant::now();
        {
            let cache = MUSIC_CHECK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((_, (at, cached_key, check))) =
                cache.iter().find(|(sid, _)| *sid == self.session_id)
            {
                if *cached_key == key && now.saturating_duration_since(*at) < DISK_CHECK_EVERY {
                    return check.clone();
                }
            }
        }
        let check = self.preflight_music();
        let mut cache = MUSIC_CHECK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, entry)) = cache.iter_mut().find(|(sid, _)| *sid == self.session_id) {
            *entry = (now, key, check.clone());
        } else {
            if cache.len() >= 64 {
                cache.remove(0);
            }
            cache.push((self.session_id, (now, key, check.clone())));
        }
        check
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
    fn preflight_beside_caches_music_disk_checks_within_two_seconds() {
        use lumap_core::soundtrack::Track;
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("song.flac");
        std::fs::write(&song, b"audio").unwrap();

        let mut e = Editor::new(demo_project(), Some(dir.path().join("show.lumap.toml")));
        e.jukebox = crate::jukebox::Jukebox::new(std::sync::Arc::new(
            lumap_sources::audio::player::FakeOut::new(0.0),
        ));
        e.project.soundtrack.tracks.push(Track {
            path: "song.flac".into(),
            seconds: 12.0,
            title: String::new(),
        });

        let first = e.preflight(&[], true);
        assert!(first
            .iter()
            .any(|c| c.ok && c.text.starts_with("Music ready")));

        // Removing the file immediately still returns the cached check within the 2 s TTL.
        std::fs::remove_file(&song).unwrap();
        let cached = e.preflight(&[], true);
        assert!(cached
            .iter()
            .any(|c| c.ok && c.text.starts_with("Music ready")));

        // Direct uncached check sees the removed file immediately.
        assert!(!e.preflight_music().unwrap().ok);
    }
}
