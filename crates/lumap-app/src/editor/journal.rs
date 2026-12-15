//! Operational state written once when it changes, so every run leaves a useful history.

use super::camera::{CameraStatus, WENT_DARK, WENT_PAUSED};
use super::{panels, LumapApp};
use lumap_core::project::CameraSetup;
use std::time::{Duration, Instant};

/// How long after a camera was asked for black or a spinner is its start-up and no fault: a
/// phone used as a webcam can take this long to connect.
const SETTLING: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Journal {
    status: String,
    error: Option<String>,
    camera: CameraLog,
    mode: Option<(bool, bool, bool)>,
    step: Option<panels::shell::Workspace>,
    outputs: Vec<String>,
    scan: bool,
    dirty: bool,
}

/// A camera by its place in the show, never by its name, which on a phone is often a person's.
fn slot_words(setup: &CameraSetup, key: &str) -> String {
    setup
        .all_slots()
        .iter()
        .position(|slot| slot.hub_key() == key)
        .map_or_else(
            || "camera (in no slot)".to_string(),
            |at| format!("camera slot {}", at + 1),
        )
}

/// What the log last said of the cameras.
#[derive(Default)]
struct CameraLog {
    said: Option<(log::Level, String)>,
    /// When a camera was first asked for since none was.
    asked: Option<Instant>,
}

impl CameraLog {
    /// The line for the cameras' state at `now`, when it is another than the last: a picture
    /// that has stood still for longer is the same news, and is not told again.
    fn line(
        &mut self,
        camera: Option<(String, &CameraStatus)>,
        now: Instant,
    ) -> Option<(log::Level, String)> {
        use log::Level::{Error, Info};
        let next = match camera {
            None | Some((_, CameraStatus::Off)) => {
                self.asked = None;
                (Info, "cameras: off".to_string())
            }
            Some((slot, status)) => {
                let asked = *self.asked.get_or_insert(now);
                match status {
                    CameraStatus::Failed(why)
                        if (why == WENT_DARK || why == WENT_PAUSED)
                            && now.duration_since(asked) < SETTLING =>
                    {
                        (Info, format!("{slot}: no picture yet"))
                    }
                    CameraStatus::Failed(why) | CameraStatus::NeedsRestart(why) => {
                        (Error, format!("{slot} failed: {why}"))
                    }
                    CameraStatus::Frozen { .. } => (Info, format!("{slot}: frozen on one picture")),
                    CameraStatus::On { size: (w, h), .. } => (Info, format!("{slot}: on, {w}x{h}")),
                    CameraStatus::Starting | CameraStatus::Off => {
                        (Info, format!("{slot}: starting"))
                    }
                }
            }
        };
        if self.said.as_ref() == Some(&next) {
            return None;
        }
        self.said = Some(next.clone());
        Some(next)
    }
}

impl LumapApp {
    /// Record state transitions at the app boundary. Most failures ultimately become either
    /// the panel error or editor status; journalling those here means a new call site cannot
    /// accidentally show an error to the user without preserving it in the run log.
    pub(super) fn journal_changes(&mut self) {
        if self.editor.status != self.journal.status {
            if !self.editor.status.is_empty() {
                log::info!(target: "lumap::journal", "status: {}", self.editor.status);
            }
            self.journal.status.clone_from(&self.editor.status);
        }
        if self.panels.error != self.journal.error {
            if let Some(error) = &self.panels.error {
                log::error!(target: "lumap::journal", "user-visible error: {error}");
            }
            self.journal.error.clone_from(&self.panels.error);
        }
        let worst = self.camera.worst();
        let camera = worst
            .as_ref()
            .map(|(key, status)| (slot_words(&self.editor.project.camera, key), status));
        if let Some((level, line)) = self.journal.camera.line(camera, Instant::now()) {
            log::log!(target: "lumap::journal", level, "{line}");
        }
        let mode = (
            self.editor.show_mode,
            self.editor.project.blackout,
            self.panels.home,
        );
        if self.journal.mode != Some(mode) {
            log::info!(
                target: "lumap::journal",
                "mode: show={}, blackout={}, home={}", mode.0, mode.1, mode.2
            );
            self.journal.mode = Some(mode);
        }
        if self.journal.step != Some(self.panels.workspace) {
            log::info!(target: "lumap::journal", "workspace: {:?}", self.panels.workspace);
            self.journal.step = Some(self.panels.workspace);
        }
        if self.journal.outputs != self.editor.open_outputs {
            log::info!(target: "lumap::journal", "open outputs: {:?}", self.editor.open_outputs);
            self.journal.outputs.clone_from(&self.editor.open_outputs);
        }
        let scanning = self.scan.is_some();
        if self.journal.scan != scanning {
            log::info!(target: "lumap::journal", "scan active: {scanning}");
            self.journal.scan = scanning;
        }
        if self.journal.dirty != self.editor.dirty {
            log::debug!(target: "lumap::journal", "unsaved changes: {}", self.editor.dirty);
            self.journal.dirty = self.editor.dirty;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines the log gets for `states`, each `(seconds after the start, status)`.
    fn lines(states: impl IntoIterator<Item = (u64, CameraStatus)>) -> Vec<(log::Level, String)> {
        let start = Instant::now();
        let mut log = CameraLog::default();
        let setup = CameraSetup {
            device: "A person's phone".into(),
            ..CameraSetup::default()
        };
        states
            .into_iter()
            .filter_map(|(secs, status)| {
                let slot = slot_words(&setup, "A person's phone");
                log.line(Some((slot, &status)), start + Duration::from_secs(secs))
            })
            .collect()
    }

    #[test]
    fn a_frozen_camera_is_one_line_however_long_it_stays_and_has_no_name() {
        let name = || "A person's phone".to_string();
        let on = CameraStatus::On {
            name: name(),
            size: (1280, 720),
        };
        let frozen = (30..900).map(|same_frames| {
            let name = name();
            (2, CameraStatus::Frozen { name, same_frames })
        });
        let said = lines(std::iter::once((1, on)).chain(frozen));
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said.iter().all(|(_, line)| !line.contains("person")));
        assert_eq!(said[1].1, "camera slot 1: frozen on one picture");
    }

    #[test]
    fn black_is_start_up_at_first_and_an_error_once_it_lasts() {
        let dark = || CameraStatus::Failed(WENT_DARK.to_string());
        let said = lines([
            (0, CameraStatus::Starting),
            (9, dark()),
            (20, dark()),
            (31, dark()),
        ]);
        let levels: Vec<log::Level> = said.iter().map(|(level, _)| *level).collect();
        assert_eq!(
            levels,
            [log::Level::Info, log::Level::Info, log::Level::Error],
            "{said:?}"
        );
        let unplugged = lines([(1, CameraStatus::Failed("unplugged".into()))]);
        assert_eq!(
            unplugged[0].0,
            log::Level::Error,
            "a real fault is one at once"
        );
    }

    #[test]
    fn a_camera_no_slot_holds_is_not_named_either() {
        let words = slot_words(&CameraSetup::default(), "A person's phone");
        assert!(!words.contains("person"), "{words}");
    }
}
