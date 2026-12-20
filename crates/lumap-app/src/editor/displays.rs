//! The displays the projector windows go on, and looking again for one that is not there yet.
//!
//! After a restart Windows often signs in before a projector has finished waking and told the
//! computer it is there, so the display a projector window was placed on can be missing when
//! lumap starts. Live, lumap looks for the displays again every few seconds while a projector
//! window's display is missing, and moves the window onto it the moment it arrives.

use super::outputs::OutputUiState;
use super::LumapApp;
use lumap_core::project::Project;
use lumap_core::words::count;
pub use lumap_session::displays::{missing, placed_on, placed_on_index, MonitorInfo, LOOK_EVERY};
use std::collections::HashMap;
use std::time::Instant;

/// Takes a new list of displays. The windows of `waiting` (outputs whose display was missing)
/// start counting their frames again, so each goes fullscreen on its display once it has moved
/// there. Returns the outputs whose display came.
pub fn arrived(
    project: &Project,
    waiting: &[String],
    now_listed: &[MonitorInfo],
    windows: &mut HashMap<String, OutputUiState>,
) -> Vec<String> {
    let came: Vec<String> = waiting
        .iter()
        .filter(|id| {
            project
                .output(id)
                .is_some_and(|o| placed_on(o, now_listed).is_some())
        })
        .cloned()
        .collect();
    for id in &came {
        windows.remove(id);
    }
    came
}

/// Collects monitor metadata from the host OS window along with the monitor name currently
/// hosting the editor window itself. Preserves `available_monitors()` order so indices match
/// [`egui::ViewportCommand::SetMonitor`].
pub(crate) fn detect_monitors_with_editor(
    window: &winit::window::Window,
) -> (Vec<MonitorInfo>, Option<String>) {
    super::flight::displays_listed(
        window
            .available_monitors()
            .map(|m| (m.name().unwrap_or_default(), m.refresh_rate_millihertz())),
    );
    let list = window
        .available_monitors()
        .map(|m| MonitorInfo {
            name: m.name().unwrap_or_default(),
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
        })
        .collect();
    let editor_mon = window
        .current_monitor()
        .or_else(|| window.primary_monitor())
        .and_then(|m| m.name());
    (list, editor_mon)
}

impl LumapApp {
    /// Opens every enabled projector that is already placed on a connected display. Returns the
    /// number of placed windows opened.
    pub(crate) fn open_placed_output_windows(&mut self) -> usize {
        let ids: Vec<String> = self
            .editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled && placed_on(o, &self.monitors).is_some())
            .map(|o| o.id.clone())
            .collect();
        for id in &ids {
            if !self.editor.open_outputs.contains(id) {
                self.editor.open_outputs.push(id.clone());
            }
        }
        ids.len()
    }

    /// Handles the top-bar "Show on wall / Projector on" button cleanly, auto-placing any
    /// unplaced or stale-display outputs and reporting clear display/Win+P guidance.
    pub(crate) fn toggle_projector_outputs(&mut self) {
        if !self.editor.open_outputs.is_empty() {
            self.editor.open_outputs.clear();
            self.editor.status = "Projector preview closed.".into();
            return;
        }
        self.rescan_displays = true;
        self.displays_listed = None;
        if self.editor.project.outputs.is_empty() {
            if self.monitors.len() > 1 {
                self.editor.create_outputs_for_monitors_excluding(
                    &self.monitors,
                    self.editor_monitor.as_deref(),
                    true,
                );
            } else {
                self.editor.add_output();
            }
        } else if !self.editor.unplaced_projectors(&self.monitors).is_empty()
            && !self
                .editor
                .free_displays_excluding(&self.monitors, self.editor_monitor.as_deref())
                .is_empty()
        {
            self.editor
                .place_on_free_displays_excluding(&self.monitors, self.editor_monitor.as_deref());
        }
        let placed = self.open_placed_output_windows();
        if placed == 0 {
            let ids: Vec<String> = self
                .editor
                .project
                .outputs
                .iter()
                .filter(|o| o.enabled)
                .map(|o| o.id.clone())
                .collect();
            for id in ids {
                if !self.editor.open_outputs.contains(&id) {
                    self.editor.open_outputs.push(id);
                }
            }
        }
        let n = self.editor.open_outputs.len();
        self.editor.status = if n == 0 {
            "No enabled projector to show.".into()
        } else if placed == 1 {
            let display_desc = self
                .editor
                .open_outputs
                .first()
                .and_then(|id| self.editor.project.output(id))
                .and_then(|o| placed_on(o, &self.monitors))
                .map_or_else(
                    || "projector display".into(),
                    super::panels::steps::setup::display_label,
                );
            format!("Projector live fullscreen on {display_desc}")
        } else if placed > 1 {
            format!(
                "Showing live fullscreen on {projectors}.",
                projectors = count(n, "projector")
            )
        } else if self.monitors.len() <= 1 {
            "Opened floating preview - only 1 display detected. Plug in your projector and set \
             Windows to Extend (Win+P)."
                .into()
        } else {
            "Opened floating preview - pick a display for it in Rig.".into()
        };
    }

    /// Periodically refreshes connected displays in both editor and show mode so hotplugged or
    /// late-waking projectors are detected automatically and moved onto their display.
    pub(crate) fn look_for_displays(&mut self, frame: &eframe::Frame, now: Instant) {
        if self.displays_listed.is_some_and(|at| now < at + LOOK_EVERY) {
            return;
        }
        self.displays_listed = Some(now);
        let Some(window) = frame.winit_window() else {
            return;
        };
        let (listed, editor_mon) = detect_monitors_with_editor(window);
        if editor_mon.is_some() {
            self.editor_monitor = editor_mon;
        }
        self.take_displays(listed);
    }

    /// Takes a new list of displays: windows move onto a display that came, and the status
    /// says when an open projector's display went or came back.
    pub(crate) fn take_displays(&mut self, listed: Vec<MonitorInfo>) {
        if listed.is_empty() || listed == self.monitors {
            return;
        }
        let waiting = missing(
            &self.editor.project,
            &self.editor.open_outputs,
            &self.monitors,
        );
        if !waiting.is_empty() {
            let came = arrived(&self.editor.project, &waiting, &listed, &mut self.wall);
            if !came.is_empty() {
                let came = came.join(", ");
                log::info!("the display of {came} is here: moving its window");
                self.editor.status =
                    format!("The display of projector {came} is back, and its picture with it.");
            }
        }
        let gone: Vec<String> = missing(&self.editor.project, &self.editor.open_outputs, &listed)
            .into_iter()
            .filter(|id| !waiting.contains(id))
            .collect();
        if !gone.is_empty() {
            self.editor.status = format!(
                "The display of projector {} is unplugged. Plug it back in: the picture returns \
                 by itself.",
                gone.join(", ")
            );
        }
        for id in &self.editor.open_outputs {
            if let Some(o) = self.editor.project.output(id) {
                let before = placed_on_index(o, &self.monitors).map(|(i, m)| (i, m.name.as_str()));
                let after = placed_on_index(o, &listed).map(|(i, m)| (i, m.name.as_str()));
                if before != after {
                    self.wall.remove(id);
                }
            }
        }
        self.monitors = listed;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Placement};

    fn monitor(name: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }
    }

    fn placed(project: &mut Project, id: &str, monitor: &str, x: i32) {
        project.output_mut(id).unwrap().placement = Some(Placement {
            monitor: monitor.into(),
            x,
            y: 0,
        });
    }

    #[test]
    fn a_projector_display_that_wakes_late_is_waited_for_and_then_used() {
        let mut p = demo_project();
        placed(&mut p, "left", r"\\.\DISPLAY2", 1920);
        p.output_mut("right").unwrap().placement = None;
        let open = vec!["left".to_string(), "right".to_string()];
        let laptop = vec![monitor(r"\\.\DISPLAY1", 0)];
        assert_eq!(
            missing(&p, &open, &laptop),
            ["left"],
            "a floating window waits for nothing"
        );
        assert!(
            missing(&p, &[], &laptop).is_empty(),
            "a closed window waits for nothing"
        );

        let mut windows = HashMap::new();
        windows.insert("left".to_string(), OutputUiState::default());
        windows.insert("right".to_string(), OutputUiState::default());
        assert!(arrived(&p, &["left".into()], &laptop, &mut windows).is_empty());
        assert_eq!(windows.len(), 2);

        let both = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY2", 1920)];
        assert_eq!(arrived(&p, &["left".into()], &both, &mut windows), ["left"]);
        assert!(!windows.contains_key("left"), "it goes fullscreen afresh");
        assert!(windows.contains_key("right"));
        assert!(missing(&p, &open, &both).is_empty());
    }
}
