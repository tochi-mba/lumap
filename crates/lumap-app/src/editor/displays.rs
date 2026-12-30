//! The displays the projector windows go on, and looking again for one that is not there yet.
//!
//! After a restart Windows often signs in before a projector has finished waking and told the
//! computer it is there, so the display a projector window was placed on can be missing when
//! lumap starts. Live, lumap looks for the displays again every few seconds while a projector
//! window's display is missing, and moves the window onto it the moment it arrives.
//!
//! Names are not enough for that: Windows numbers its displays afresh. Which monitor each one is
//! is read on a thread (`lumap_sources::live_input::display_id`), and
//! `Editor::settle_displays` keeps every projector on its own.

use super::outputs::OutputUiState;
use super::LumapApp;
use eframe::egui;
use lumap_core::project::Project;
use lumap_core::words::count;
pub use lumap_session::displays::{missing, placed_on, placed_on_index, MonitorInfo, LOOK_EVERY};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn unplugged_store() -> &'static Mutex<HashMap<u64, Vec<String>>> {
    static STORE: OnceLock<Mutex<HashMap<u64, Vec<String>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Persistent mid-show notice text for a projector whose display is gone.
#[must_use]
pub fn unplug_message(name: &str) -> String {
    format!(
        "Projector {name} is gone. The show goes on at the others. Plug it in and it comes back."
    )
}

/// Projector names with an active, undismissed unplug notice for `session_id`.
#[must_use]
pub fn unplug_notices(session_id: u64) -> Vec<String> {
    unplugged_store()
        .lock()
        .ok()
        .and_then(|map| map.get(&session_id).cloned())
        .unwrap_or_default()
}

/// Records newly unplugged projectors so the live console keeps showing a notice until dismissed
/// or plugged back in.
pub fn note_unplugged(session_id: u64, names: &[&str]) {
    if names.is_empty() {
        return;
    }
    if let Ok(mut map) = unplugged_store().lock() {
        let entry = map.entry(session_id).or_default();
        for name in names {
            if !entry.iter().any(|existing| existing == name) {
                entry.push((*name).to_string());
            }
        }
    }
}

/// Removes unplug notices for projectors that have come back.
pub fn clear_unplugged(session_id: u64, names: &[&str]) {
    if names.is_empty() {
        return;
    }
    if let Ok(mut map) = unplugged_store().lock() {
        if let Some(entry) = map.get_mut(&session_id) {
            entry.retain(|existing| !names.iter().any(|n| n == existing));
            if entry.is_empty() {
                map.remove(&session_id);
            }
        }
    }
}

/// Dismisses the persistent unplug notice for one projector until it drops again.
pub fn dismiss_unplugged(session_id: u64, name: &str) {
    clear_unplugged(session_id, &[name]);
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

/// Shared Windows Extend-display guidance shown whenever a projector has no connected display.
pub(crate) const EXTEND_HINT: &str = "Plug in your projector and set Windows to Extend (Win+P).";

/// Plain-English refusal when scanning a projector that is not on a connected display.
pub(crate) fn unplaced_scan_error(projector: Option<&str>) -> String {
    match projector {
        Some(p) => format!(
            "Projector {p} is not on a display yet. In Rig, pick its Display, then scan. {EXTEND_HINT}"
        ),
        None => format!(
            "No projector is on a display yet. In Rig, pick each projector's Display, then scan. {EXTEND_HINT}"
        ),
    }
}

impl LumapApp {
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
        } else {
            // Not one whose own display lumap knows and cannot find: that one waits for it.
            self.editor
                .place_new_projectors(&self.monitors, self.editor_monitor.as_deref());
        }
        let placed = super::frame_actions::open_placed_outputs(&mut self.editor, &self.monitors);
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
        } else if let Some(waits) = self.waits_for_its_display() {
            format!(
                "{waits} waits for its own display. Turn the projector on: its picture starts \
                 there by itself."
            )
        } else if self.monitors.len() <= 1 {
            format!("Opened floating preview - only 1 display detected. {EXTEND_HINT}")
        } else {
            "Opened floating preview - pick a display for it in Rig.".into()
        };
    }

    /// An open projector whose own display is known not to be there.
    fn waits_for_its_display(&self) -> Option<String> {
        self.editor
            .open_outputs
            .iter()
            .find(|id| {
                self.editor.project.output(id).is_some_and(|o| {
                    lumap_session::displays::in_doubt(o) && placed_on(o, &self.monitors).is_none()
                })
            })
            .cloned()
    }

    /// Lists the displays now, because somebody asked for it, and puts new projectors on the
    /// free ones.
    pub(crate) fn rescan(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let (detected, editor_mon) = detect_monitors_with_editor(window);
        if editor_mon.is_some() {
            self.editor_monitor = editor_mon;
        }
        if detected.is_empty() {
            return;
        }
        let now = Instant::now();
        if self.take_displays(detected) {
            self.editor.screens.displays.ask(now);
        }
        if !self.editor.open_outputs.is_empty()
            && self
                .editor
                .place_new_projectors(&self.monitors, self.editor_monitor.as_deref())
                > 0
        {
            self.wall.clear();
        }
        self.editor.status = format!(
            "{displays} detected.",
            displays = count(self.monitors.len(), "display")
        );
    }

    /// Periodically refreshes connected displays in both editor and show mode so hotplugged or
    /// late-waking projectors are detected automatically and moved onto their display. The
    /// first time, and whenever they change, the system is asked which monitor each one is.
    pub(crate) fn look_for_displays(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        now: Instant,
    ) {
        if self.editor.screens.displays.looking(now) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.say_displays(now);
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
        if self.take_displays(listed) || !self.editor.screens.displays.in_use() {
            self.editor.screens.displays.ask(now);
        }
    }

    /// Takes a new list of displays: windows move onto a display that came, and the status
    /// says when an open projector's display went or came back (once lumap knows which display
    /// is which). Returns true when the list is another one than before.
    pub(crate) fn take_displays(&mut self, listed: Vec<MonitorInfo>) -> bool {
        if listed.is_empty() || listed == self.monitors {
            return false;
        }
        let now = Instant::now();
        let waiting = missing(
            &self.editor.project,
            &self.editor.open_outputs,
            &self.monitors,
        );
        let before = self.where_open_ones_are();
        let old = std::mem::replace(&mut self.monitors, listed);
        self.editor
            .screens
            .displays
            .changed(&old, &self.monitors, now);
        self.editor.settle_displays(&self.monitors, now);
        let came = arrived(
            &self.editor.project,
            &waiting,
            &self.monitors,
            &mut self.wall,
        );
        if !came.is_empty() {
            log::info!(
                "the display of {} is here: moving its window",
                came.join(", ")
            );
        }
        for ((id, was), (_, is)) in before.into_iter().zip(self.where_open_ones_are()) {
            if was != is {
                self.wall.remove(&id);
            }
        }
        self.editor.screens.displays.remember_missing(waiting);
        self.say_displays(now);
        true
    }

    /// The display each open projector is on, by its place in the list and its name.
    fn where_open_ones_are(&self) -> Vec<(String, Option<(usize, String)>)> {
        self.editor
            .open_outputs
            .iter()
            .map(|id| {
                let on = self
                    .editor
                    .project
                    .output(id)
                    .and_then(|o| placed_on_index(o, &self.monitors))
                    .map(|(i, m)| (i, m.name.clone()));
                (id.clone(), on)
            })
            .collect()
    }

    /// Says in the status what a change of displays did to the open projectors, once it is
    /// known which display is which.
    fn say_displays(&mut self, now: Instant) {
        if self.editor.screens.displays.looking(now) {
            return;
        }
        self.editor.settle_displays(&self.monitors, now);
        for (id, (width, height)) in self.editor.screens.displays.take_resized() {
            self.editor.status = format!(
                "The display of projector {id} is {width}×{height} now. Everything still fits."
            );
        }
        let Some(waiting) = self.editor.screens.displays.take_missing(now) else {
            return;
        };
        let missing_now = missing(
            &self.editor.project,
            &self.editor.open_outputs,
            &self.monitors,
        );
        let came: Vec<&str> = waiting
            .iter()
            .filter(|id| self.editor.open_outputs.contains(id) && !missing_now.contains(id))
            .map(String::as_str)
            .collect();
        if !came.is_empty() {
            clear_unplugged(self.editor.session_id, &came);
            self.editor.status = format!(
                "The display of projector {} is back, and its picture with it.",
                came.join(", ")
            );
        }
        let gone: Vec<&str> = missing_now
            .iter()
            .filter(|id| !waiting.contains(id))
            .map(String::as_str)
            .collect();
        if !gone.is_empty() {
            note_unplugged(self.editor.session_id, &gone);
            self.editor.status = unplug_message(&gone.join(", "));
        }
    }
}

/// Chooses target projector ids to scan (auto-placing unplaced projectors when starting a full
/// scan across all projectors), returning `(ids, skipped_unplaced)`.
pub(super) fn scan_targets(
    editor: &mut super::Editor,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    is_full: bool,
    projector: Option<&str>,
) -> Result<(Vec<String>, Vec<String>), String> {
    let mut unplaced = editor.unplaced_projectors(monitors);
    if let Some(p) = projector.filter(|p| !monitors.is_empty() && unplaced.iter().any(|id| id == p))
    {
        return Err(unplaced_scan_error(Some(p)));
    }
    let find_ids = |ed: &super::Editor, skip: &[String]| -> Vec<String> {
        match projector {
            Some(p) => vec![p.to_string()],
            None => ed
                .project
                .outputs
                .iter()
                .filter(|o| !skip.contains(&o.id))
                .filter(|o| {
                    if is_full {
                        o.enabled
                    } else {
                        ed.scans.get(&o.id).is_some()
                    }
                })
                .map(|o| o.id.clone())
                .collect(),
        }
    };
    let mut ids = find_ids(editor, &unplaced);
    if projector.is_none() && is_full && ids.is_empty() && !unplaced.is_empty() {
        editor.place_on_free_displays_excluding(monitors, editor_monitor);
        unplaced = editor.unplaced_projectors(monitors);
        if unplaced.len() == 1 && !monitors.is_empty() {
            editor.place_on_free_displays(monitors);
            unplaced = editor.unplaced_projectors(monitors);
        }
        ids = find_ids(editor, &unplaced);
    }
    if ids.is_empty() {
        return Err(match (is_full, unplaced.is_empty()) {
            (true, false) => unplaced_scan_error(None),
            (true, true) => "There is no projector to scan.".into(),
            (false, _) => "No projector has a scan yet.".into(),
        });
    }
    let skipped = if projector.is_none() && is_full {
        unplaced
    } else {
        Vec::new()
    };
    Ok((ids, skipped))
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
    fn unplug_notice_persists_until_dismissed_or_reconnected() {
        let session = 9_999_001_u64;
        clear_unplugged(session, &["Left", "Right"]);
        note_unplugged(session, &["Left"]);
        // Duplicate unplug event does not duplicate the notice.
        note_unplugged(session, &["Left", "Right"]);
        assert_eq!(unplug_notices(session), ["Left", "Right"]);
        assert_eq!(
            unplug_message("Left"),
            "Projector Left is gone. The show goes on at the others. Plug it in and it comes back."
        );
        // Plugging Right back in clears only Right.
        clear_unplugged(session, &["Right"]);
        assert_eq!(unplug_notices(session), ["Left"]);
        // Dismiss clears Left.
        dismiss_unplugged(session, "Left");
        assert!(unplug_notices(session).is_empty());
    }
}
