//! Display metadata and pure placement matching helpers shared between session state and UI.

mod book;
mod settle;

pub use book::{DisplayAsk, DisplayBook, Doubt};
pub use settle::{has_a_display, in_doubt, shape_kept};

use lumap_core::project::{Output, Placement, Project, Standing};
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

/// True when two display names are the same display's.
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    strip_leading_backslashes(a) == strip_leading_backslashes(b)
}

/// How a display fits what a projector's placement says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fits {
    /// It has the name.
    pub(crate) name: bool,
    /// It starts where the display started.
    pub(crate) place: bool,
    /// It is as large as the projector's picture.
    pub(crate) size: bool,
}

impl Fits {
    pub(crate) fn of(output: &Output, placed: &Placement, m: &MonitorInfo) -> Self {
        Self {
            name: same_name(&m.name, &placed.monitor),
            place: (m.x, m.y) == (placed.x, placed.y),
            size: (m.width, m.height) == (output.width, output.height),
        }
    }

    /// True when it fits by its place: enough to go by until lumap knows which display it is.
    pub(crate) fn by_place(self) -> bool {
        self.place && (self.size || self.name)
    }

    /// How well it fits, 0 the best; `None` when it is not the display at all.
    fn rank(self) -> Option<u8> {
        match (self.name, self.place, self.size) {
            (true, true, true) => Some(0),
            (true, false, true) => Some(1),
            (true, true, false) => Some(2),
            (false, true, true) => Some(3),
            (true, false, false) => Some(4),
            (false, ..) => None,
        }
    }
}

/// The named display a projector is placed on, as its placement has it.
pub(crate) fn placement(output: &Output) -> Option<&Placement> {
    output.placement.as_ref().filter(|p| !p.monitor.is_empty())
}

/// The display that fits the placement best: its name and its size, its name and its place, its
/// place and its size (the system numbered the displays afresh), or its name alone. A display
/// that only starts at the same place may be another screen altogether, so it is not taken.
pub(crate) fn best_fit<'m>(
    output: &Output,
    monitors: impl Iterator<Item = (usize, &'m MonitorInfo)>,
) -> Option<(usize, &'m MonitorInfo)> {
    let placed = placement(output)?;
    monitors
        .filter_map(|(i, m)| Some((Fits::of(output, placed, m).rank()?, i, m)))
        .min_by_key(|(rank, ..)| *rank)
        .map(|(_, i, m)| (i, m))
}

/// Returns `(index, monitor)` for the display `output` was placed on: the best fit by name, place
/// and size. While lumap is reading which display is which, only one that fits by its place counts, and none
/// does once lumap knows that the projector's own is not there, or during a show while that is
/// being read and its picture is on none of them (see [`crate::state::Editor::settle_displays`]).
pub fn placed_on_index<'m>(
    output: &Output,
    monitors: &'m [MonitorInfo],
) -> Option<(usize, &'m MonitorInfo)> {
    let found = best_fit(output, monitors.iter().enumerate())?;
    match output.display_mark().map(|m| m.standing) {
        Some(Standing::Away | Standing::Unsure) => None,
        Some(Standing::Looking) => {
            let placed = placement(output)?;
            monitors
                .iter()
                .enumerate()
                .find(|(_, m)| Fits::of(output, placed, m).by_place())
        }
        Some(Standing::Placed) | None => Some(found),
    }
}

/// The display an output was placed on (see [`placed_on_index`]).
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
    use lumap_core::project::demo_project;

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

    /// Another screen plugged in where the projector was is not the projector.
    #[test]
    fn a_display_of_another_size_at_the_projectors_place_is_not_taken_for_it() {
        let mut p = demo_project();
        placed(&mut p, "left", r"\\.\DISPLAY2", 1920);
        let mut desk = monitor(r"\\.\DISPLAY3", 1920);
        (desk.width, desk.height) = (2560, 1440);
        let left = p.output("left").unwrap();
        let monitors = vec![monitor(r"\\.\DISPLAY1", 0), desk];
        assert!(placed_on(left, &monitors).is_none());
    }

    /// An old show, with nothing but the name and the place to go by.
    #[test]
    fn a_name_that_moved_to_another_display_loses_to_the_place_and_the_size() {
        let mut p = demo_project();
        placed(&mut p, "left", r"\\.\DISPLAY2", 1920);
        let mut laptop = monitor(r"\\.\DISPLAY2", 0);
        (laptop.width, laptop.height) = (1366, 768);
        let monitors = vec![laptop, monitor(r"\\.\DISPLAY3", 1920)];
        let left = p.output("left").unwrap();
        assert_eq!(placed_on(left, &monitors).unwrap().name, r"\\.\DISPLAY3");
        assert_eq!(
            placed_on(left, &monitors[..1]).unwrap().name,
            r"\\.\DISPLAY2",
            "the name alone still counts when nothing else fits, as it always did"
        );
    }
}
