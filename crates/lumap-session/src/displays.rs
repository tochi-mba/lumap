//! Display metadata and pure placement matching helpers shared between session state and UI.

use lumap_core::project::{Output, Project};
use std::time::Duration;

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

/// Strips leading Windows device path backslashes so `\.\DISPLAY2` matches `\\.\DISPLAY2`.
fn strip_leading_backslashes(name: &str) -> &str {
    name.trim_start_matches('\\')
}

/// Returns `(index, monitor)` for the display `output` was placed on: first matching by monitor
/// name (ignoring leading backslashes), then matching desktop origin `(x, y)` + resolution, and
/// finally `(x, y)` alone (for OS renumbering).
pub fn placed_on_index<'m>(
    output: &Output,
    monitors: &'m [MonitorInfo],
) -> Option<(usize, &'m MonitorInfo)> {
    let p = output
        .placement
        .as_ref()
        .filter(|p| !p.monitor.is_empty())?;
    let target = strip_leading_backslashes(&p.monitor);
    monitors
        .iter()
        .enumerate()
        .find(|(_, m)| strip_leading_backslashes(&m.name) == target)
        .or_else(|| {
            monitors.iter().enumerate().find(|(_, m)| {
                (m.x, m.y) == (p.x, p.y) && (m.width, m.height) == (output.width, output.height)
            })
        })
        .or_else(|| {
            monitors
                .iter()
                .enumerate()
                .find(|(_, m)| (m.x, m.y) == (p.x, p.y))
        })
}

/// The display an output was placed on: the one with its name, else (Windows numbers its
/// displays afresh now and then) the one that starts where the placed display started.
pub fn placed_on<'m>(output: &Output, monitors: &'m [MonitorInfo]) -> Option<&'m MonitorInfo> {
    placed_on_index(output, monitors).map(|(_, m)| m)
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::Editor;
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

    #[test]
    fn free_displays_excluding_picks_monitor_zero_when_editor_is_on_monitor_one() {
        let mut p = demo_project();
        p.outputs[0].placement = None;
        p.outputs[1].placement = None;
        let e = Editor::new(p, None);
        let monitors = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY2", 1920)];
        let free = e.free_displays_excluding(&monitors, Some(r"\\.\DISPLAY2"));
        assert_eq!(free.len(), 1);
        assert_eq!(free[0].name, r"\\.\DISPLAY1");
    }

    #[test]
    fn short_backslash_monitor_name_and_geometry_match_os_display() {
        let mut p = demo_project();
        placed(&mut p, "left", r"\.\DISPLAY2", 9999);
        let monitors = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY2", 1920)];
        let left = p.output("left").unwrap();
        assert_eq!(placed_on(left, &monitors).unwrap().name, r"\\.\DISPLAY2");

        placed(&mut p, "right", r"\\.\DISPLAY9", 1920);
        let right = p.output("right").unwrap();
        assert_eq!(placed_on(right, &monitors).unwrap().name, r"\\.\DISPLAY2");

        let e = Editor::new(p, None);
        assert!(e.unplaced_projectors(&monitors).is_empty());
    }
}
