//! The displays the projector windows go on, and looking again for one that is not there yet.
//!
//! After a restart Windows often signs in before a projector has finished waking and told the
//! computer it is there, so the display a projector window was placed on can be missing when
//! lumap starts. Live, lumap looks for the displays again every few seconds while a projector
//! window's display is missing, and moves the window onto it the moment it arrives.

use super::outputs::OutputUiState;
use super::LumapApp;
use lumap_core::project::{Output, Project};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How often the displays are listed again while one is missing.
pub const LOOK_EVERY: Duration = Duration::from_secs(2);

/// A monitor the OS reported.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    /// OS name, e.g. `\\.\DISPLAY2`.
    pub name: String,
    /// Origin in physical pixels of the virtual desktop.
    pub x: i32,
    /// Origin in physical pixels of the virtual desktop.
    pub y: i32,
    /// Size in physical pixels.
    pub width: u32,
    /// Size in physical pixels.
    pub height: u32,
    /// DPI scale.
    pub scale: f64,
}

/// The display an output was placed on: the one with its name, else (Windows numbers its
/// displays afresh now and then) the one that starts where the placed display started.
pub fn placed_on<'m>(output: &Output, monitors: &'m [MonitorInfo]) -> Option<&'m MonitorInfo> {
    let p = output
        .placement
        .as_ref()
        .filter(|p| !p.monitor.is_empty())?;
    monitors
        .iter()
        .find(|m| m.name == p.monitor)
        .or_else(|| monitors.iter().find(|m| (m.x, m.y) == (p.x, p.y)))
}

/// The open projector windows whose display is not there.
pub fn missing(project: &Project, open: &[String], monitors: &[MonitorInfo]) -> Vec<String> {
    open.iter()
        .filter_map(|id| project.output(id))
        .filter(|o| {
            o.placement.as_ref().is_some_and(|p| !p.monitor.is_empty())
                && placed_on(o, monitors).is_none()
        })
        .map(|o| o.id.clone())
        .collect()
}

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

/// Collects monitor metadata from the host OS window.
pub(crate) fn detect_monitors(frame: &eframe::Frame) -> Vec<MonitorInfo> {
    let Some(window) = frame.winit_window() else {
        return Vec::new();
    };
    window
        .available_monitors()
        .map(|m| MonitorInfo {
            name: m.name().unwrap_or_default(),
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
        })
        .collect()
}

impl LumapApp {
    /// While live with a projector window whose display is missing, lists the displays again
    /// every [`LOOK_EVERY`] and moves the windows whose display has come.
    pub(crate) fn look_for_displays(&mut self, frame: &eframe::Frame, now: Instant) {
        if !self.editor.show_mode || self.displays_listed.is_some_and(|at| now < at + LOOK_EVERY) {
            return;
        }
        let waiting = missing(
            &self.editor.project,
            &self.editor.open_outputs,
            &self.monitors,
        );
        if waiting.is_empty() {
            return;
        }
        self.displays_listed = Some(now);
        let listed = detect_monitors(frame);
        if listed.is_empty() {
            return;
        }
        let came = arrived(&self.editor.project, &waiting, &listed, &mut self.wall);
        if !came.is_empty() {
            log::info!(
                "the display of {} is here: moving its window",
                came.join(", ")
            );
            self.monitors = listed;
        }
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

    #[test]
    fn a_display_windows_numbered_afresh_is_found_where_it_was() {
        let mut p = demo_project();
        placed(&mut p, "left", r"\\.\DISPLAY2", 1920);
        let renumbered = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY3", 1920)];
        let o = p.output("left").unwrap();
        assert_eq!(placed_on(o, &renumbered).unwrap().name, r"\\.\DISPLAY3");
        let elsewhere = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY3", 3840)];
        assert!(placed_on(o, &elsewhere).is_none());
        p.output_mut("left").unwrap().placement = None;
        assert!(placed_on(p.output("left").unwrap(), &renumbered).is_none());
    }
}
