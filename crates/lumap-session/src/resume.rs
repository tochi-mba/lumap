//! Putting back what was open after lumap started itself again (see `crate::recover`), or
//! when the user clicks "Put last night's show back on the wall" on the welcome screen.

use super::Editor;
use crate::displays::{has_a_display, in_doubt, placed_on, MonitorInfo};
use crate::recover::{LastNight, LastWindow, LastWorkspace};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Placement, Project};
use lumap_core::words::count;
use std::time::Instant;

/// What was open when lumap stopped answering (see `crate::recover`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resumed {
    /// Outputs that had a projector window open.
    pub windows: Vec<String>,
    /// Show mode was on.
    pub show: bool,
    /// The cue that was on the wall.
    pub cue: Option<String>,
    /// Blackout was on.
    pub blackout: bool,
    /// Where Master stood, when it was known.
    pub master: Option<f64>,
    /// The part of a frame it was stuck in, when that is why.
    pub stuck: Option<String>,
}

impl Resumed {
    /// Back into the live show it was: show mode, Blackout and Master as they were (pressed
    /// live, they are in no file), and the cue that was on the wall from its start. Says what
    /// happened again, since going live says something of its own.
    pub fn go_live(&self, editor: &mut Editor) {
        if !self.show {
            return;
        }
        let said = std::mem::take(&mut editor.status);
        editor.enter_show_mode();
        let clock = editor.sources.time();
        // Before the cue, so the wall is never lit for a frame it was not lit before.
        self.put_back_the_light(editor, clock);
        if let Some(cue) = &self.cue {
            let index = editor.project.cues.iter().position(|c| c.id == *cue);
            match index {
                // A cue from an older file may carry Blackout off: under Blackout it is only
                // selected, so coming back never lifts it.
                Some(i) if self.blackout && lifts_blackout(&editor.project.cues[i]) => {
                    editor.selected_cue = Some(i);
                    editor.cues.current = Some(i);
                }
                _ => {
                    editor.cue_go_id(cue, clock);
                }
            }
        }
        editor.status = said;
    }

    /// Blackout and Master as they were, live the way a controller sets them. Only a value that
    /// differs from the show's is sent, and putting it back does not count as an edit: the
    /// show is as unsaved as it was before.
    fn put_back_the_light(&self, editor: &mut Editor, clock: f64) {
        let mut patches = Vec::new();
        if self.blackout != editor.project.blackout {
            patches.push(("/show/blackout", ParamValue::Bool(self.blackout)));
        }
        if let Some(master) = self.master.filter(|m| m.is_finite()) {
            let master = master.clamp(0.0, 1.0);
            if (master - editor.project.master).abs() > 1e-12 {
                patches.push(("/show/master", ParamValue::Number(master)));
            }
        }
        let dirty = editor.dirty;
        for (address, value) in patches {
            if let Ok(address) = ParamAddress::parse(address) {
                editor.handle_control(&ParamPatch { address, value }, clock);
            }
        }
        editor.dirty = dirty;
    }
}

/// True when running `cue` would switch Blackout off.
fn lifts_blackout(cue: &lumap_core::cues::Cue) -> bool {
    cue.values.get("/show/blackout") == Some(&ParamValue::Bool(false))
}

/// Puts back what was open: the edits from the autosave, the projector windows that still
/// name an output, and a line that says what happened.
pub fn resume(editor: &mut Editor, resumed: &Resumed) {
    let edits_lost = editor.recovery.is_some() && !editor.recover();
    for id in &resumed.windows {
        let known = editor.project.outputs.iter().any(|o| o.id == *id);
        if known && !editor.open_outputs.contains(id) {
            editor.open_outputs.push(id.clone());
        }
    }
    let runs_on = resumed.show
        && resumed
            .cue
            .as_ref()
            .is_some_and(|cue| editor.project.cues.iter().any(|c| c.id == *cue));
    let said = crate::recover::said(resumed.stuck.as_deref(), runs_on);
    log::warn!("{said}");
    editor.status = said;
    if edits_lost {
        editor
            .status
            .push_str(" The edits that were not saved could not be read back.");
    }
}

/// Result of matching last night's remembered projector windows against currently connected
/// displays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowMatchReport {
    /// Output ids whose display is connected (exact or size-matched) and ready to open.
    pub open_outputs: Vec<String>,
    /// `(output_id, monitor_name)` pairs matched by pixel size after a display changed name.
    pub size_remapped: Vec<(String, String)>,
    /// Output ids whose display is currently off or could not be uniquely matched.
    pub missing_outputs: Vec<String>,
    /// True when unconnected windows exist alongside ambiguous spare displays that should be
    /// identified with a flash.
    pub needs_identify: bool,
}

/// Plain-English message when last night's projector display is turned off or unplugged.
pub const PROJECTOR_OFF_LINE: &str = "Turn on the projector. It starts by itself when it appears.";

/// Said after what came back when last night's cue has music, which waits for a GO.
pub const CUE_WITHOUT_MUSIC: &str =
    "Last night's cue is back without its music. GO on the first cue starts the music.";

impl WindowMatchReport {
    /// Returns `(info_lines, warning_notice)` describing which remembered windows are ready or off.
    pub fn readout_lines(
        &self,
        total_windows: usize,
        monitors: &[MonitorInfo],
        display_label: impl Fn(&MonitorInfo) -> String,
    ) -> (Vec<String>, Option<&'static str>) {
        if total_windows == 0 {
            return (vec!["No projector windows were open.".into()], None);
        }
        if self.open_outputs.is_empty() {
            let msg = if self.needs_identify {
                "Displays changed. Open the show and press Identify in Rig to flash each display."
            } else {
                PROJECTOR_OFF_LINE
            };
            return (Vec::new(), Some(msg));
        }
        let mut lines = vec![format!(
            "Ready to reopen {} on connected displays.",
            count(self.open_outputs.len(), "projector")
        )];
        let remapped: Vec<String> = self
            .size_remapped
            .iter()
            .filter_map(|(_, mon)| monitors.iter().find(|m| m.name == *mon))
            .map(display_label)
            .collect();
        if !remapped.is_empty() {
            lines.push(format!(
                "Display name changed - matched by size to {}.",
                remapped.join(", ")
            ));
        }
        let warn = (!self.missing_outputs.is_empty()).then_some(PROJECTOR_OFF_LINE);
        (lines, warn)
    }
}

fn same_monitor_name(a: &str, b: &str) -> bool {
    a.trim_start_matches('\\') == b.trim_start_matches('\\')
}

fn is_editor_monitor(m: &MonitorInfo, editor_monitor: Option<&str>) -> bool {
    editor_monitor.is_some_and(|ed| same_monitor_name(&m.name, ed))
}

fn find_by_name<'m>(name: &str, monitors: &'m [MonitorInfo]) -> Option<&'m MonitorInfo> {
    monitors.iter().find(|m| same_monitor_name(&m.name, name))
}

fn match_windows_core(
    windows: &[LastWindow],
    project: Option<&Project>,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> WindowMatchReport {
    let mut report = WindowMatchReport::default();
    let mut used_monitors: Vec<String> = Vec::new();
    let mut unmatched: Vec<&LastWindow> = Vec::new();

    for win in windows {
        let output = project.and_then(|p| p.output(&win.output_id));
        if let Some(proj) = project {
            if !proj
                .outputs
                .iter()
                .any(|o| o.id == win.output_id && o.enabled)
            {
                continue;
            }
        }
        // Its own display is known not to be here, whatever now has its name or its size; or it
        // is just being looked for, and its window opens on it by itself.
        if let Some(o) = output.filter(|o| in_doubt(o)) {
            if has_a_display(o, monitors) {
                used_monitors.extend(placed_on(o, monitors).map(|m| m.name.clone()));
                report.open_outputs.push(win.output_id.clone());
            } else {
                report.missing_outputs.push(win.output_id.clone());
            }
            continue;
        }
        let exact = output.and_then(|o| placed_on(o, monitors)).or_else(|| {
            win.display_name
                .as_deref()
                .and_then(|n| find_by_name(n, monitors))
        });
        if let Some(mon) =
            exact.filter(|m| !used_monitors.iter().any(|u| same_monitor_name(u, &m.name)))
        {
            used_monitors.push(mon.name.clone());
            report.open_outputs.push(win.output_id.clone());
        } else {
            unmatched.push(win);
        }
    }

    for win in unmatched {
        let candidates: Vec<&MonitorInfo> = monitors
            .iter()
            .filter(|m| !is_editor_monitor(m, editor_monitor))
            .filter(|m| !used_monitors.iter().any(|u| same_monitor_name(u, &m.name)))
            .filter(|m| {
                win.width > 0 && win.height > 0 && (m.width, m.height) == (win.width, win.height)
            })
            .collect();
        if candidates.len() == 1 {
            let mon = candidates[0];
            used_monitors.push(mon.name.clone());
            report.open_outputs.push(win.output_id.clone());
            report
                .size_remapped
                .push((win.output_id.clone(), mon.name.clone()));
        } else {
            let spare_exist = monitors.iter().any(|m| {
                !is_editor_monitor(m, editor_monitor)
                    && !used_monitors.iter().any(|u| same_monitor_name(u, &m.name))
            });
            if spare_exist {
                report.needs_identify = true;
            }
            report.missing_outputs.push(win.output_id.clone());
        }
    }
    report
}

/// Fast, zero-I/O display check for the welcome page, matching remembered [`LastWindow`] entries
/// against live [`MonitorInfo`]s (by name, then unique size fallback).
pub fn preview_windows_on_monitors(
    windows: &[LastWindow],
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> WindowMatchReport {
    match_windows_core(windows, None, monitors, editor_monitor)
}

/// Matches remembered [`LastWindow`] entries against `project` and connected `monitors` (by
/// project placement, monitor name, or unique size fallback when a display was renamed).
pub fn match_windows_to_monitors(
    windows: &[LastWindow],
    project: &Project,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> WindowMatchReport {
    match_windows_core(windows, Some(project), monitors, editor_monitor)
}

/// Result of restoring last night's session onto an [`Editor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastNightOutcome {
    /// Projector windows opened on connected displays.
    pub open_outputs: Vec<String>,
    /// `(output_id, monitor_name)` pairs updated via size fallback.
    pub size_remapped: Vec<(String, String)>,
    /// Remembered projector outputs whose displays are off or ambiguous.
    pub missing_outputs: Vec<String>,
    /// The missing projectors whose window waits for its own display: it opens there by
    /// itself when that display is turned on, and never anywhere else.
    pub waiting_outputs: Vec<String>,
    /// True when spare displays exist that could not be uniquely matched by name or size.
    pub needs_identify: bool,
    /// Workspace tab to reopen.
    pub workspace: LastWorkspace,
    /// True when scanned open projector windows can start the quiet position check.
    pub should_check_placed: bool,
    /// Plain-English message describing what came back or what to turn on.
    pub status_line: String,
}

/// Restores last night's windows (when their displays are connected), master level, cue
/// selection, and ambient state onto `editor`, without ever entering live `show_mode`.
///
/// A projector whose display is off gets a window that waits for that display (by its
/// name), so it starts by itself when it is turned on; when the displays changed so that
/// lumap cannot tell which is which, nothing waits and the person is asked to identify them.
/// Blackout is never lifted: under it the cue is selected, not run. The cue's look comes back
/// without its music: nobody pressed GO.
#[allow(clippy::too_many_lines)]
pub fn resume_last_night(
    editor: &mut Editor,
    last: &LastNight,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) -> LastNightOutcome {
    // Never go live by itself: always stay out of live show_mode until the user presses Go live.
    editor.show_mode = false;
    editor.settle_displays(monitors, Instant::now());

    // A display a program made up is no projector, unless a person put one there.
    let real: Vec<MonitorInfo> = monitors
        .iter()
        .filter(|m| {
            let chosen = |p: &Placement| same_monitor_name(&p.monitor, &m.name);
            !editor.screens.displays.is_virtual(&m.name)
                || editor
                    .project
                    .outputs
                    .iter()
                    .any(|o| o.placement.as_ref().is_some_and(chosen))
        })
        .cloned()
        .collect();
    let report = match_windows_to_monitors(&last.windows, &editor.project, &real, editor_monitor);
    for (output_id, mon_name) in &report.size_remapped {
        if let (Some(out), Some(mon)) = (
            editor.project.output_mut(output_id),
            find_by_name(mon_name, monitors),
        ) {
            out.placement = Some(Placement {
                monitor: mon.name.clone(),
                x: mon.x,
                y: mon.y,
            });
            out.display = None;
        }
    }

    // A missing projector waits only for the display it was placed on, never the editor's.
    let waiting_outputs: Vec<String> = if report.needs_identify {
        Vec::new()
    } else {
        report
            .missing_outputs
            .iter()
            .filter(|id| {
                let Some(o) = editor.project.output(id) else {
                    return false;
                };
                // The editor's display may only have the name of the one that is not here.
                in_doubt(o)
                    || o.placement.as_ref().is_some_and(|p| {
                        !p.monitor.is_empty()
                            && !editor_monitor.is_some_and(|ed| same_monitor_name(&p.monitor, ed))
                    })
            })
            .cloned()
            .collect()
    };
    editor.open_outputs.clone_from(&report.open_outputs);
    for id in &waiting_outputs {
        if !editor.open_outputs.contains(id) {
            editor.open_outputs.push(id.clone());
        }
    }
    if last.master.is_finite() {
        editor.project.master = last.master.clamp(0.0, 1.0);
    }

    editor.clear_resumed_silent();
    let cue_idx = last
        .cue
        .as_deref()
        .and_then(|id| editor.project.cues.iter().position(|c| c.id == id));
    let mut music_waits = false;
    if let Some(idx) = cue_idx {
        editor.selected_cue = Some(idx);
        // A cue may carry a blackout value from an older file: under Blackout it is only
        // selected, so a resume never lifts it.
        if last.ambient_enabled || editor.project.blackout {
            editor.cues.current = Some(idx);
        } else {
            let clock = editor.sources.time();
            editor.cue_go(idx, clock);
            // Before the next tick, which is what asks the player for a song.
            music_waits = editor.jukebox.playing();
            editor.jukebox.stop();
            // Keep the resumed cue holding show_running() (night layer, pins, edge glow) and
            // keep a looping list silent when it wraps to cue 0 until explicit GO or Play.
            if music_waits
                || (!editor.project.soundtrack.is_empty()
                    && editor.cues.is_running(&editor.project.cues))
            {
                editor.mark_resumed_silent();
            }
        }
    }
    editor.project.ambient.enabled = last.ambient_enabled;
    editor.ambient_show(last.ambient_enabled);

    let mut status_line = if !last.windows.is_empty() && report.open_outputs.is_empty() {
        if report.needs_identify {
            "Displays changed. Press Identify in Rig to flash each display and pick where each \
             projector goes."
                .into()
        } else {
            "Turn on the projector. It starts by itself when it appears.".into()
        }
    } else if !report.missing_outputs.is_empty() {
        if report.needs_identify {
            "Some displays changed. Press Identify in Rig to flash each display and pick where \
             each projector goes."
                .into()
        } else {
            "Turn on the missing projector. It starts by itself when it appears.".into()
        }
    } else if report.open_outputs.is_empty() {
        format!("Put {} back.", last.display_show_name())
    } else {
        format!(
            "Put {} back on {}.",
            last.display_show_name(),
            count(report.open_outputs.len(), "projector")
        )
    };
    if music_waits {
        status_line.push(' ');
        status_line.push_str(CUE_WITHOUT_MUSIC);
    }
    editor.status.clone_from(&status_line);

    let should_check_placed = !report.open_outputs.is_empty()
        && editor
            .project
            .outputs
            .iter()
            .any(|o| report.open_outputs.contains(&o.id) && o.scan.is_some());

    LastNightOutcome {
        open_outputs: report.open_outputs,
        size_remapped: report.size_remapped,
        missing_outputs: report.missing_outputs,
        waiting_outputs,
        needs_identify: report.needs_identify,
        workspace: last.workspace,
        should_check_placed,
        status_line,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn the_windows_and_the_autosaved_edits_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("room.lumap.toml");
        let mut saved = demo_project();
        saved.save(&path).unwrap();
        let first = saved.outputs[0].id.clone();
        saved.outputs[0].width = 1234;
        let auto = crate::autosave::autosave_path(&path);
        saved.save(&auto).unwrap();

        let mut editor = Editor::open(&path).unwrap();
        editor.recovery = Some(auto);
        let resumed = Resumed {
            windows: vec![first.clone(), "gone".into(), first.clone()],
            ..Resumed::default()
        };
        resume(&mut editor, &resumed);
        assert_eq!(editor.open_outputs, [first]);
        assert_eq!(editor.project.outputs[0].width, 1234);
        assert!(editor.recovery.is_none());
        assert_eq!(editor.status, crate::recover::said(None, false));
    }

    #[test]
    fn a_live_show_goes_on_with_the_cue_that_was_on_the_wall() {
        let mut editor = Editor::new(demo_project(), None);
        editor.store_cue("first", 0.0);
        editor.store_cue("second", 0.0);
        let resumed = Resumed {
            show: true,
            cue: Some(editor.project.cues.last().unwrap().id.clone()),
            stuck: Some("the panels".into()),
            ..Resumed::default()
        };
        let last = editor.project.cues.len() - 1;
        resume(&mut editor, &resumed);
        resumed.go_live(&mut editor);
        assert!(editor.show_mode);
        assert_eq!(editor.cues.current, Some(last));
        assert_eq!(editor.cue_on_the_wall(), resumed.cue.as_deref());
        // Blackout and Master as the show has them are not sent again, nor is a changed one an
        // edit to save.
        let mut light = Editor::new(demo_project(), None);
        light.project.master = 1.0;
        let clock = light.sources.time();
        Resumed {
            blackout: false,
            master: Some(1.0),
            ..Resumed::default()
        }
        .put_back_the_light(&mut light, clock);
        assert!(light.last_patch.is_none(), "{:?}", light.last_patch);
        assert!(!light.dirty);
        Resumed {
            blackout: true,
            master: Some(0.3),
            ..Resumed::default()
        }
        .put_back_the_light(&mut light, clock);
        assert!(light.project.blackout);
        assert!((light.project.master - 0.3).abs() < 1e-9);
        assert!(!light.dirty, "putting the light back is not an edit");
        light.dirty = true;
        Resumed::default().put_back_the_light(&mut light, clock);
        assert!(
            !light.project.blackout && light.dirty,
            "an unsaved show stays unsaved"
        );
        assert_eq!(
            editor.status,
            crate::recover::said(Some("the panels"), true)
        );
        // A cue that is gone is not promised.
        let gone = Resumed {
            cue: Some("gone".into()),
            ..resumed
        };
        resume(&mut editor, &gone);
        assert!(editor.status.ends_with("Press GO to run it again."));
    }

    fn fake_monitor(name: &str, x: i32, width: u32, height: u32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
        }
    }

    #[test]
    fn closing_and_reopening_with_fake_displays_restores_windows_and_scene_without_going_live() {
        let dir = tempfile::tempdir().unwrap();
        let show_path = dir.path().join("evening.lumap.toml");
        let last_night_file = dir.path().join(crate::recover::LAST_NIGHT_FILE);
        let mut proj = demo_project();
        proj.name = "Evening Show".into();
        proj.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        proj.outputs[0].width = 1920;
        proj.outputs[0].height = 1080;
        proj.outputs[0].scan = Some("scans/left".into());
        proj.save(&show_path).unwrap();

        let mut closing = Editor::open(&show_path).unwrap();
        closing.store_cue("Night Look", 1.5);
        closing.save().unwrap();
        let cue_id = closing.project.cues[0].id.clone();
        closing.enter_show_mode();
        closing.cue_go(0, 1.0);
        closing.project.master = 0.78;
        closing.ambient_show(true);
        closing.open_outputs = vec![closing.project.outputs[0].id.clone()];

        let mut rec = crate::recover::LastNightRecorder::default();
        let snap = crate::recover::LastNightRecorder::capture(
            &closing,
            LastWorkspace::Perform,
            1_700_000_123,
        )
        .unwrap();
        rec.record_on_close(&snap, &last_night_file).unwrap();

        // Reopen with fake displays and verify windows + scene come back, never live by itself.
        let (loaded, trouble) = crate::recover::load_last_night_or_set_aside(&last_night_file);
        assert_eq!(trouble, None);
        let loaded = loaded.unwrap();

        let mut reopened = Editor::open(&show_path).unwrap();
        let fake_displays = vec![
            fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080),
            fake_monitor(r"\\.\DISPLAY2", 1920, 1920, 1080),
        ];
        let outcome = resume_last_night(
            &mut reopened,
            &loaded,
            &fake_displays,
            Some(r"\\.\DISPLAY1"),
        );
        assert!(!reopened.show_mode, "must never go live by itself");
        assert_eq!(outcome.open_outputs, vec![proj.outputs[0].id.clone()]);
        assert_eq!(reopened.open_outputs, vec![proj.outputs[0].id.clone()]);
        assert!((reopened.project.master - 0.78).abs() < 1e-6);
        assert!(reopened.project.ambient.enabled);
        assert!(reopened.ambient.asked_for());
        assert_eq!(reopened.selected_cue, Some(0));
        assert_eq!(reopened.project.cues[0].id, cue_id);
        assert_eq!(outcome.workspace, LastWorkspace::Perform);
        assert!(outcome.should_check_placed);
    }

    #[test]
    fn last_nights_cue_comes_back_without_its_song_until_go() {
        use crate::jukebox::Jukebox;
        use lumap_core::cues::Cue;
        use lumap_core::soundtrack::{Soundtrack, Track};
        use lumap_sources::audio::player::FakeOut;

        let dir = tempfile::tempdir().unwrap();
        let show_path = dir.path().join("evening.lumap.toml");
        let last_night_file = dir.path().join(crate::recover::LAST_NIGHT_FILE);
        let cue = |id: &str, follow: Option<f64>, logo: f64| Cue {
            role: None,
            wait_for_go: false,
            id: id.into(),
            name: id.into(),
            fade_seconds: 0.0,
            follow_seconds: follow,
            values: [(
                "/surface/logo/opacity".to_string(),
                ParamValue::Number(logo),
            )]
            .into(),
        };
        let mut proj = demo_project();
        proj.soundtrack.tracks = vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }];
        proj.cues = vec![cue("one", Some(5.0), 0.25), cue("two", None, 0.75)];
        proj.save(&show_path).unwrap();

        let mut closing = Editor::open(&show_path).unwrap();
        closing.cue_go(0, 1.0);
        let snap = crate::recover::LastNightRecorder::capture(
            &closing,
            LastWorkspace::Perform,
            1_700_000_123,
        )
        .unwrap();
        crate::recover::LastNightRecorder::default()
            .record_on_close(&snap, &last_night_file)
            .unwrap();

        let (loaded, trouble) = crate::recover::load_last_night_or_set_aside(&last_night_file);
        assert_eq!(trouble, None);
        let loaded = loaded.unwrap();
        assert_eq!(loaded.cue.as_deref(), Some("one"));
        assert!(!loaded.ambient_enabled);

        let out = FakeOut::new(0.0);
        let mut e = Editor::open(&show_path).unwrap();
        e.jukebox = Jukebox::new(std::sync::Arc::new(out.clone()));
        let outcome = resume_last_night(&mut e, &loaded, &[], None);
        assert!(outcome.status_line.ends_with(CUE_WITHOUT_MUSIC));
        assert_eq!(e.status, outcome.status_line);
        let start = e.sources.time();
        let frame = |e: &mut Editor, now: f64| {
            out.set_now(now);
            e.tick_cues(now);
        };
        for i in 0..3 {
            frame(&mut e, start + f64::from(i));
        }
        assert!(out.started().is_empty(), "nobody pressed GO");
        assert_eq!((e.selected_cue, e.cues.current), (Some(0), Some(0)));
        let logo = e.project.surface("logo").unwrap().opacity;
        assert!((logo - 0.25).abs() < 1e-9, "its look is on: {logo}");

        // GO runs the next cue, with the song at that cue's place.
        assert_eq!(e.cue_go_next(start + 3.0), Some(1));
        frame(&mut e, start + 3.0);
        assert_eq!(out.started().len(), 1);
        assert!((out.started()[0].play.from - 5.0).abs() < 1e-9);
        // GO on the first cue starts it from its beginning.
        e.cue_stop();
        assert!(e.cue_go(0, start + 4.0));
        frame(&mut e, start + 4.0);
        assert_eq!(out.started().len(), 2);
        assert!(out.started()[1].play.from.abs() < 1e-9);

        // A show with no music does not speak of it.
        e.cue_stop();
        e.project.soundtrack = Soundtrack::default();
        let quiet = resume_last_night(&mut e, &loaded, &[], None);
        assert!(!quiet.status_line.contains(CUE_WITHOUT_MUSIC));
    }

    #[test]
    fn renamed_display_matches_by_size_and_unplugged_projector_waits_safely() {
        let mut proj = demo_project();
        proj.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        proj.outputs[0].width = 1280;
        proj.outputs[0].height = 720;

        let last = LastNight {
            path: None,
            show_name: "Living Room".into(),
            windows: vec![LastWindow {
                output_id: proj.outputs[0].id.clone(),
                display_name: Some(r"\\.\DISPLAY2".into()),
                width: 1280,
                height: 720,
            }],
            show_mode: false,
            ambient_enabled: false,
            master: 0.85,
            cue: None,
            cue_name: None,
            workspace: LastWorkspace::Design,
            saved_at_unix: 1_700_000_000,
        };

        // Display moved port: new name AND new x origin, unique 1280x720 size -> size fallback.
        let renamed_displays = vec![
            fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080),
            fake_monitor(r"\\.\DISPLAY4", 3840, 1280, 720),
        ];
        let mut editor = Editor::new(proj.clone(), None);
        let outcome =
            resume_last_night(&mut editor, &last, &renamed_displays, Some(r"\\.\DISPLAY1"));
        assert_eq!(outcome.open_outputs, vec![proj.outputs[0].id.clone()]);
        assert_eq!(
            outcome.size_remapped,
            vec![(proj.outputs[0].id.clone(), r"\\.\DISPLAY4".into())]
        );
        assert_eq!(
            editor.project.outputs[0]
                .placement
                .as_ref()
                .unwrap()
                .monitor,
            r"\\.\DISPLAY4"
        );

        // Two ambiguous 1280x720 displays -> asks to identify rather than guessing wrong wall.
        let ambiguous = vec![
            fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080),
            fake_monitor(r"\\.\DISPLAY4", 2000, 1280, 720),
            fake_monitor(r"\\.\DISPLAY5", 3280, 1280, 720),
        ];
        let mut editor2 = Editor::new(proj.clone(), None);
        let outcome2 = resume_last_night(&mut editor2, &last, &ambiguous, Some(r"\\.\DISPLAY1"));
        assert!(outcome2.open_outputs.is_empty());
        assert!(outcome2.needs_identify);

        // Projector completely off -> says to turn it on and never opens on laptop screen.
        let laptop_only = vec![fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080)];
        let mut editor3 = Editor::new(proj, None);
        let outcome3 = resume_last_night(&mut editor3, &last, &laptop_only, Some(r"\\.\DISPLAY1"));
        assert!(outcome3.open_outputs.is_empty());
        assert!(!outcome3.needs_identify);
        assert_eq!(
            outcome3.status_line,
            "Turn on the projector. It starts by itself when it appears."
        );
    }

    #[test]
    fn a_resume_keeps_blackout_and_a_missing_projector_waits_for_its_own_display() {
        let mut proj = demo_project();
        let left = proj.outputs[0].id.clone();
        proj.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        proj.outputs[0].width = 1280;
        proj.outputs[0].height = 720;
        proj.blackout = true;
        let mut editor = Editor::new(proj, None);
        editor.store_cue("Bright", 0.0);
        // A cue from an older file that would lift Blackout if it ran.
        editor.project.cues[0]
            .values
            .insert("/show/blackout".into(), ParamValue::Bool(false));
        let last = LastNight {
            path: None,
            show_name: "Garden".into(),
            windows: vec![LastWindow {
                output_id: left.clone(),
                display_name: Some(r"\\.\DISPLAY2".into()),
                width: 1280,
                height: 720,
            }],
            show_mode: true,
            ambient_enabled: false,
            master: 0.6,
            cue: Some(editor.project.cues[0].id.clone()),
            cue_name: Some("Bright".into()),
            workspace: LastWorkspace::Perform,
            saved_at_unix: 1_700_000_000,
        };
        let laptop_only = vec![fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080)];
        let outcome = resume_last_night(&mut editor, &last, &laptop_only, Some(r"\\.\DISPLAY1"));

        assert!(!editor.show_mode, "must never go live by itself");
        assert!(editor.project.blackout, "a resume never lifts Blackout");
        assert_eq!(editor.selected_cue, Some(0));
        assert_eq!(editor.cues.since, None, "under Blackout the cue is not run");
        assert!(outcome.open_outputs.is_empty());
        assert_eq!(outcome.waiting_outputs, vec![left.clone()]);
        // Its window waits for DISPLAY2: nothing opens on the laptop's screen.
        assert_eq!(editor.open_outputs, vec![left.clone()]);
        assert_eq!(
            crate::displays::missing(&editor.project, &editor.open_outputs, &laptop_only),
            vec![left]
        );
        assert_eq!(outcome.status_line, PROJECTOR_OFF_LINE);
        assert!(!outcome.should_check_placed);

        // Two spare displays of its size: lumap cannot tell which, so nothing waits.
        let mut unsure = Editor::new(editor.project.clone(), None);
        let two = vec![
            fake_monitor(r"\\.\DISPLAY1", 0, 1920, 1080),
            fake_monitor(r"\\.\DISPLAY4", 2000, 1280, 720),
            fake_monitor(r"\\.\DISPLAY5", 3280, 1280, 720),
        ];
        let asked = resume_last_night(&mut unsure, &last, &two, Some(r"\\.\DISPLAY1"));
        assert!(asked.needs_identify);
        assert!(asked.waiting_outputs.is_empty() && unsure.open_outputs.is_empty());
    }

    fn music_cue(id: &str, fade: f64, follow: Option<f64>, wait: bool) -> lumap_core::cues::Cue {
        lumap_core::cues::Cue {
            role: None,
            wait_for_go: wait,
            id: id.into(),
            name: id.into(),
            fade_seconds: fade,
            follow_seconds: follow,
            values: [("/surface/logo/opacity".to_string(), ParamValue::Number(0.4))].into(),
        }
    }

    fn last_night_for_cue(cue_id: &str) -> LastNight {
        LastNight {
            path: None,
            show_name: "Evening".into(),
            windows: Vec::new(),
            show_mode: false,
            ambient_enabled: false,
            master: 1.0,
            cue: Some(cue_id.into()),
            cue_name: Some(cue_id.into()),
            workspace: LastWorkspace::Perform,
            saved_at_unix: 1_700_000_200,
        }
    }

    #[test]
    fn resumed_wait_for_go_cue_keeps_show_active_and_night_layer_off() {
        use crate::jukebox::Jukebox;
        use crate::state::ambient::NightPhase;
        use crate::state::edge_glow::GlowRule;
        use lumap_core::soundtrack::Track;
        use lumap_sources::audio::player::FakeOut;

        let out = FakeOut::new(0.0);
        let mut e = Editor::new(demo_project(), None);
        e.jukebox = Jukebox::new(std::sync::Arc::new(out.clone()));
        e.project.night_mode.enabled = true;
        e.project.soundtrack.tracks = vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }];
        e.project.cues = vec![music_cue("hold", 0.5, None, true)];

        let outcome = resume_last_night(&mut e, &last_night_for_cue("hold"), &[], None);
        assert!(outcome.status_line.ends_with(CUE_WITHOUT_MUSIC));
        let start = e.sources.time();
        for i in 0..3 {
            let now = start + f64::from(i);
            out.set_now(now);
            e.tick_cues(now);
        }
        assert!(out.started().is_empty(), "music must stay silent");
        assert!(!e.cues.is_fading() && !e.cues.is_running(&e.project.cues));
        assert!(e.show_running(), "resumed cue must keep show_running true");
        assert!(e.a_show_plays(), "night layer must treat show as playing");
        let st = e.tick_night_mode(start + 2.0, Some(23.0));
        assert_eq!(st.phase, NightPhase::WaitingForShow);
        assert_eq!(e.edge_glow_rule(), GlowRule::Busy);

        // Stopping clears the resumed-silent hold so night layer and edge glow can wake.
        e.cue_stop();
        assert!(!e.show_running());
        assert!(!e.a_show_plays());
        assert_eq!(
            e.tick_night_mode(start + 3.0, Some(23.0)).phase,
            NightPhase::Manual
        );
        assert_ne!(e.edge_glow_rule(), GlowRule::Busy);
    }

    #[test]
    fn resumed_looping_list_stays_silent_on_wrap_until_go_or_play() {
        use crate::jukebox::Jukebox;
        use lumap_core::soundtrack::Track;
        use lumap_sources::audio::player::FakeOut;

        let out = FakeOut::new(0.0);
        let mut e = Editor::new(demo_project(), None);
        e.jukebox = Jukebox::new(std::sync::Arc::new(out.clone()));
        e.project.soundtrack.tracks = vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }];
        e.project.cues = vec![
            music_cue("one", 0.0, Some(2.0), false),
            music_cue("two", 0.0, Some(2.0), false),
        ];

        resume_last_night(&mut e, &last_night_for_cue("one"), &[], None);
        let start = e.sources.time();
        let tick = |e: &mut Editor, now: f64| {
            out.set_now(now);
            e.tick_cues(now);
        };
        tick(&mut e, start);
        tick(&mut e, start + 2.0);
        assert_eq!(e.cues.current, Some(1));
        tick(&mut e, start + 4.0);
        assert_eq!(e.cues.current, Some(0), "list wrapped back to cue 0");
        assert!(out.started().is_empty(), "wrap must stay silent until GO");

        // Explicit Play clears the silent hold and starts music.
        assert!(e.toggle_music(start + 5.0));
        tick(&mut e, start + 5.0);
        assert_eq!(out.started().len(), 1);

        // Resuming again re-arms silence even for a cue past the soundtrack end; GO clears it.
        e.cue_stop();
        e.project.soundtrack.tracks[0].seconds = 1.5;
        resume_last_night(&mut e, &last_night_for_cue("two"), &[], None);
        let t2 = e.sources.time();
        tick(&mut e, t2);
        tick(&mut e, t2 + 2.0);
        assert_eq!(e.cues.current, Some(0));
        assert_eq!(
            out.started().len(),
            1,
            "wrap after past-end cue stays silent"
        );
        assert!(e.cue_go(0, t2 + 2.5));
        tick(&mut e, t2 + 2.5);
        assert_eq!(out.started().len(), 2, "explicit GO starts music");
    }
}
