//! Camera-free checks for "It looks wrong": `wall_says` blockers, missing files, master at 0,
//! slow drawing / lagging video, dead sound, and an unloaded or turned room scan.

use super::super::stage::WallOwner;
use super::{names, Editor, Fix, MonitorInfo};
use crate::{displays, scan};

/// One-click fix returned by [`Editor::camera_free_issues`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraFreeFix {
    /// Apply a standard readiness [`Fix`].
    Readiness(Fix),
    /// Open placed projector windows.
    OpenProjectors,
    /// Release Hold the wall so edits reach the projector.
    ResumeWall,
    /// Take calibration patterns off every projector.
    TakeOffPatterns,
    /// Take the Set up tool off the wall.
    TakeOffTool,
    /// Relink a missing media file for this source id.
    RelinkSource(String),
    /// Open Practice wall when a projector is unplugged.
    OpenPracticeWall,
    /// Jump to Design to lighten heavy content.
    LightenContent,
}

/// One plain-English problem detected without needing a camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraFreeIssue {
    /// Machine key (`"blackout"`, `"master_zero"`, `"missing_file"`, ...).
    pub code: &'static str,
    /// Single plain-English sentence explaining the problem.
    pub sentence: String,
    /// One-click fix button for this issue.
    pub fix: CameraFreeFix,
}

impl Editor {
    /// Runs every check that needs no camera (`wall_says` blockers, missing files, master = 0,
    /// slow drawing, dead sound, and an unloaded or turned scan), ordered most likely first.
    #[allow(clippy::too_many_lines)]
    pub fn camera_free_issues(
        &self,
        monitors: &[MonitorInfo],
        fps: Option<f32>,
        busy: bool,
    ) -> Vec<CameraFreeIssue> {
        let mut out = Vec::new();
        let mut push = |code: &'static str, sentence: String, fix: CameraFreeFix| {
            if !out.iter().any(|i: &CameraFreeIssue| i.code == code) {
                out.push(CameraFreeIssue {
                    code,
                    sentence,
                    fix,
                });
            }
        };
        if self.open_outputs.is_empty() {
            let (msg, fix) = if self.project.outputs.is_empty() {
                (
                    "No projector has been added yet.".into(),
                    CameraFreeFix::Readiness(Fix::Setup),
                )
            } else if self
                .project
                .outputs
                .iter()
                .any(|o| o.enabled && displays::placed_on(o, monitors).is_some())
            {
                (
                    "No projector window is open yet.".into(),
                    CameraFreeFix::OpenProjectors,
                )
            } else {
                (
                    "No projector window is open on a connected display.".into(),
                    CameraFreeFix::Readiness(Fix::Setup),
                )
            };
            push("no_open_outputs", msg, fix);
        } else {
            let gone = displays::missing(&self.project, &self.open_outputs, monitors);
            if !gone.is_empty() {
                push(
                    "unplugged",
                    format!(
                        "Projector {} is unplugged, so nothing reaches that wall.",
                        names(&gone)
                    ),
                    CameraFreeFix::OpenPracticeWall,
                );
            }
            let small: Vec<String> = self
                .small_windows()
                .into_iter()
                .map(str::to_string)
                .collect();
            if !small.is_empty() {
                push(
                    "small_window",
                    format!(
                        "The window of projector {} does not fill its display.",
                        names(&small)
                    ),
                    CameraFreeFix::Readiness(Fix::Setup),
                );
            }
        }
        if self.project.blackout {
            push(
                "blackout",
                "Blackout is on, so every projector is black.".into(),
                CameraFreeFix::Readiness(Fix::BlackoutOff),
            );
        }
        // A Set up tool is drawn over a held wall and at full light, whatever Master says.
        let tool = self.tool_stage_active();
        if self.project.master < 0.05 && !tool {
            let sentence = if self.project.master <= 0.0 {
                "Master is at 0, so nothing reaches the wall."
            } else {
                "Master is nearly at 0, so the picture is too dim to see."
            };
            push(
                "master_zero",
                sentence.into(),
                CameraFreeFix::Readiness(Fix::MasterFull),
            );
        }
        if self.stage.wall_held && !tool {
            push(
                "wall_held",
                "The wall is held, so your latest changes are not on the projector yet.".into(),
                CameraFreeFix::ResumeWall,
            );
        }
        match self.stage_state().owner {
            WallOwner::Tool => {
                if let Some(up) = self.tool_up() {
                    push(
                        "tool",
                        format!(
                            "{} is on projector {} instead of your show.",
                            up.kind.label(),
                            up.projector
                        ),
                        CameraFreeFix::TakeOffTool,
                    );
                }
            }
            WallOwner::Overlay => push(
                "overlay",
                "A calibration pattern is covering the show.".into(),
                CameraFreeFix::TakeOffPatterns,
            ),
            WallOwner::Ambient => {
                if let Some(why) = self.ambient_dark_because() {
                    push(
                        "ambient_dark",
                        why.to_string(),
                        CameraFreeFix::Readiness(Fix::Ambient),
                    );
                }
            }
            WallOwner::Show => {
                let lit_any = self.project.surfaces.iter().any(|s| {
                    s.visible
                        && s.opacity > 0.0
                        && !s.source.is_empty()
                        && self.project.output(&s.output).is_some_and(|o| o.enabled)
                });
                if !lit_any {
                    let (msg, fix) = if self.project.surfaces.is_empty() {
                        (
                            "No surfaces are on the show yet.",
                            CameraFreeFix::Readiness(Fix::Map),
                        )
                    } else {
                        (
                            "No surface is visible with content right now.",
                            CameraFreeFix::Readiness(Fix::Content),
                        )
                    };
                    push("no_lit_surface", msg.into(), fix);
                }
            }
            WallOwner::Scan | WallOwner::Beacon | WallOwner::Reveal => push(
                "camera_borrowing",
                "The camera is using the wall right now; your show returns when it finishes."
                    .into(),
                CameraFreeFix::Readiness(Fix::Setup),
            ),
            WallOwner::Arcade | WallOwner::SpoutGame => {}
        }
        self.push_missing_file_and_scan_issues(&mut push);
        self.push_pace_and_sound_issues(fps, busy, &mut push);
        out
    }

    fn push_missing_file_and_scan_issues(
        &self,
        push: &mut impl FnMut(&'static str, String, CameraFreeFix),
    ) {
        let base = self.base_dir();
        for sf in &self.project.surfaces {
            if sf.source.is_empty() {
                continue;
            }
            let Some(src) = self.project.source(&sf.source) else {
                push(
                    "missing_source",
                    format!("Surface {} points to missing content.", sf.id),
                    CameraFreeFix::Readiness(Fix::Content),
                );
                break;
            };
            if let Some(path) = src.kind.path() {
                if !lumap_sources::resolve(path, &base).exists() {
                    push(
                        "missing_file",
                        format!("The file for {} is missing on disk ({path}).", src.id),
                        CameraFreeFix::RelinkSource(src.id.clone()),
                    );
                    break;
                }
                if let Some(trouble) = self.trouble_with(&src.id) {
                    push(
                        "broken_file",
                        trouble.said(),
                        CameraFreeFix::RelinkSource(src.id.clone()),
                    );
                    break;
                }
            }
        }
        if let Some(missing) = self.scan_missing() {
            push("scan_error", missing, CameraFreeFix::Readiness(Fix::Rescan));
        } else if self
            .project
            .outputs
            .iter()
            .any(|o| self.scans.error(&o.id).is_some_and(|w| w == scan::TURNED))
        {
            push(
                "scan_turned",
                scan::TURNED.into(),
                CameraFreeFix::Readiness(Fix::Rescan),
            );
        } else if scan::home::waits(&self.project) {
            push(
                "scan_unsaved",
                scan::home::WAITS.into(),
                CameraFreeFix::Readiness(Fix::Save),
            );
        } else {
            let unloaded: Vec<String> = self
                .project
                .outputs
                .iter()
                .filter(|o| {
                    o.scan.is_some()
                        && self.scans.get(&o.id).is_none()
                        && !self.scans.loading(&o.id)
                        && self.scans.error(&o.id).is_none()
                })
                .map(|o| o.id.clone())
                .collect();
            if !unloaded.is_empty() {
                push(
                    "scan_unloaded",
                    format!("The room scan of {} has not loaded yet.", names(&unloaded)),
                    CameraFreeFix::Readiness(Fix::Rescan),
                );
            }
        }
    }

    fn push_pace_and_sound_issues(
        &self,
        fps: Option<f32>,
        busy: bool,
        push: &mut impl FnMut(&'static str, String, CameraFreeFix),
    ) {
        if busy || fps.is_some_and(|f| f > 0.0 && f < crate::pace::BUSY_FPS) {
            let val = fps.unwrap_or(0.0).max(0.0);
            push(
                "slow_drawing",
                format!(
                    "Drawing is running slow ({val:.0} fps), so motion and video can stutter or freeze."
                ),
                CameraFreeFix::LightenContent,
            );
        } else if let Some((vid, behind_s)) = self.sources.lagging_videos().into_iter().next() {
            push(
                "lagging_video",
                format!("Video {vid} is running {behind_s:.1} s behind its clock."),
                CameraFreeFix::LightenContent,
            );
        }
        if !self.project.soundtrack.is_empty() {
            if let Some(why) = &self.jukebox.trouble {
                push(
                    "dead_sound",
                    format!("Music stopped: {why}"),
                    CameraFreeFix::Readiness(Fix::Music),
                );
            } else if let Some(c) = self.preflight_music().filter(|c| !c.ok) {
                push(
                    "dead_sound",
                    c.text,
                    CameraFreeFix::Readiness(c.fix.unwrap_or(Fix::Music)),
                );
            }
        }
        if let Some(why) = &self.ambient_sound.trouble {
            push(
                "dead_ambient_sound",
                format!("Ambient sound stopped: {why}"),
                CameraFreeFix::Readiness(Fix::Ambient),
            );
        } else if let Some(c) = self.preflight_ambient_sound().filter(|c| !c.ok) {
            push(
                "dead_ambient_sound",
                c.text,
                CameraFreeFix::Readiness(c.fix.unwrap_or(Fix::Ambient)),
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Placement, SourceKind};
    use lumap_core::soundtrack::Track;

    fn display(name: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }
    }

    fn open_show() -> (Editor, Vec<MonitorInfo>) {
        let mut e = Editor::new(demo_project(), None);
        e.project.output_mut("left").unwrap().placement = Some(Placement {
            monitor: "D2".into(),
            x: 1920,
            y: 0,
        });
        e.open_outputs = vec!["left".into()];
        (e, vec![display("D1", 0), display("D2", 1920)])
    }

    #[test]
    fn camera_free_issues_finds_master_zero_missing_file_slow_drawing_and_dead_sound() {
        let (mut e, m) = open_show();
        assert!(e.camera_free_issues(&m, Some(60.0), false).is_empty());

        e.project.master = 0.0;
        let master = e.camera_free_issues(&m, Some(60.0), false);
        assert_eq!(master[0].code, "master_zero");
        assert_eq!(master[0].fix, CameraFreeFix::Readiness(Fix::MasterFull));
        e.project.master = 1.0;

        let sid = e.project.surfaces[0].id.clone();
        let vid = e.add_source(SourceKind::Video {
            path: "missing-film.mp4".into(),
            playback: lumap_core::project::Playback::default(),
        });
        e.project.surface_mut(&sid).unwrap().source = vid.clone();
        let missing = e.camera_free_issues(&m, Some(60.0), false);
        assert_eq!(missing[0].code, "missing_file");
        assert_eq!(missing[0].fix, CameraFreeFix::RelinkSource(vid));

        let (e2, m2) = open_show();
        let slow = e2.camera_free_issues(&m2, Some(12.0), true);
        assert_eq!(slow[0].code, "slow_drawing");

        let (mut e3, m3) = open_show();
        e3.project.soundtrack.tracks.push(Track {
            path: "gone-song.wav".into(),
            seconds: 10.0,
            title: "Gone".into(),
        });
        let sound = e3.camera_free_issues(&m3, Some(60.0), false);
        assert_eq!(sound[0].code, "dead_sound");
    }
}
