//! Design-only saving during a live show (`show-stop-save-and-crash` Part 2).
//!
//! Pressing Ctrl+S in a live show saves the design only: never blackout, live fades, paused
//! films, or values sent live by a controller (including live Master moves and `/output/.../enabled`).
//! Intentional design edits (such as moving a surface corner) are kept.

use super::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::Project;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Status line shown after saving during a live show.
pub const SAVED_LIVE_NOTICE: &str = "Saved. Blackout and live fades are not part of the file.";

#[derive(Debug, Default)]
struct LiveBaseline {
    /// Snapshot of the project right as show mode started.
    design: Option<Project>,
    /// Parameter addresses touched by live controllers (`handle_control`) during this show.
    controller_params: HashMap<String, ParamValue>,
}

fn store() -> &'static Mutex<HashMap<u64, LiveBaseline>> {
    static STORE: OnceLock<Mutex<HashMap<u64, LiveBaseline>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(&session_id);
    }
}

/// Captures the design-time baseline when entering show mode.
pub(super) fn capture_design_baseline(session_id: u64, project: &Project) {
    let mut design = project.clone();
    design.blackout = false;
    if let Ok(mut map) = store().lock() {
        map.insert(
            session_id,
            LiveBaseline {
                design: Some(design),
                controller_params: HashMap::new(),
            },
        );
    }
}

/// Clears the live design baseline when leaving show mode.
pub(super) fn clear_design_baseline(session_id: u64) {
    if let Ok(mut map) = store().lock() {
        map.remove(&session_id);
    }
}

/// Records the pre-live design value of a parameter right before a controller patch modifies it
/// during show mode, so saving in a live show never writes live controller state into the file.
pub(in crate::state) fn note_live_controller_patch(editor: &Editor, patch: &ParamPatch) {
    if !editor.show_mode {
        return;
    }
    let key = patch.address.to_string();
    let Some(current) = editor.project.get_param(&patch.address) else {
        return;
    };
    if let Ok(mut map) = store().lock() {
        let entry = map.entry(editor.session_id).or_default();
        entry.controller_params.entry(key).or_insert(current);
    }
}

/// Produces the project to write to disk:
/// - Blackout is NEVER written (live or in the editor).
/// - While `editor.show_mode` is true, live Master changes, live controller values, live cue
///   fade targets, and paused-film state changes are restored to the design-time baseline,
///   while intentional design edits (like moved corners) are preserved.
pub(super) fn sanitize_for_save(editor: &Editor, candidate: &mut Project) {
    candidate.blackout = false;
    if !editor.show_mode {
        return;
    }
    let Ok(map) = store().lock() else {
        return;
    };
    let Some(baseline) = map.get(&editor.session_id) else {
        return;
    };
    let Some(design) = &baseline.design else {
        return;
    };

    // 1. Live Master is never written when saving during a show.
    candidate.master = design.master;

    // 2. Values touched by live controllers (e.g. /output/.../enabled, live faders) revert to design.
    for (addr, value) in &baseline.controller_params {
        if let Ok(address) = ParamAddress::parse(addr) {
            let patch = ParamPatch {
                address,
                value: value.clone(),
            };
            let _ = candidate.apply_patch(&patch);
        }
    }

    // 3. Any cue target or active fade target reverts to its design-time value (live fades).
    let mut cue_addrs: HashSet<&str> = HashSet::new();
    for cue in &editor.project.cues {
        for addr in cue.values.keys() {
            cue_addrs.insert(addr.as_str());
        }
    }
    if let Some(fade) = &editor.cues.fade {
        for addr in fade.to.keys() {
            cue_addrs.insert(addr.as_str());
        }
        for addr in fade.from.keys() {
            cue_addrs.insert(addr.as_str());
        }
    }
    for addr in cue_addrs {
        if let Ok(address) = ParamAddress::parse(addr) {
            if let Some(design_val) = design.get_param(&address) {
                let _ = candidate.apply_patch(&ParamPatch {
                    address,
                    value: design_val,
                });
            }
        }
    }

    // 4. Paused films revert to their design-time paused state.
    for src in &mut candidate.sources {
        let Some(orig_src) = design.source(&src.id) else {
            continue;
        };
        let Some(orig_pb) = orig_src.kind.playback() else {
            continue;
        };
        if let Some(pb) = src.kind.playback_mut() {
            pb.paused = orig_pb.paused;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::cues::Cue;
    use lumap_core::project::demo_project;
    use lumap_core::warp::WarpKind;

    #[test]
    fn ctrl_s_in_live_show_saves_design_only_and_keeps_corner_moves() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("live.lumap.toml");
        let mut p = demo_project();
        p.master = 0.85;
        p.surfaces[0].opacity = 0.9;
        p.outputs[0].enabled = true;
        let out_id = p.outputs[0].id.clone();
        let surf_id = p.surfaces[0].id.clone();
        p.cues = vec![Cue {
            id: "dim".into(),
            name: "Dim".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: [(
                format!("/surface/{surf_id}/opacity"),
                ParamValue::Number(0.15),
            )]
            .into(),
        }];
        p.save(&show).unwrap();

        let mut e = Editor::open(&show).unwrap();
        e.enter_show_mode();

        // Live changes: blackout on, master pulled to 0, output disabled via OSC, cue fade fired.
        assert!(e.toggle_blackout(1.0));
        assert!(e.handle_control(
            &ParamPatch {
                address: ParamAddress::parse("/show/master").unwrap(),
                value: ParamValue::Number(0.0),
            },
            1.0,
        ));
        assert!(e.handle_control(
            &ParamPatch {
                address: ParamAddress::parse(&format!("/output/{out_id}/enabled")).unwrap(),
                value: ParamValue::Bool(false),
            },
            1.0,
        ));
        assert!(e.cue_go(0, 1.0));
        e.apply_fade_pub(1.0);
        assert!((e.project.surfaces[0].opacity - 0.15).abs() < 1e-6);

        // Intentional design edit while live: move a surface corner.
        if let WarpKind::Quad(q) = &mut e.project.surfaces[0].warp {
            q.corners[0].x = 0.123;
        }

        // Save during show mode.
        e.save().unwrap();
        assert_eq!(e.status, SAVED_LIVE_NOTICE);

        // Disk file has NO blackout, keeps design master/output/opacity, keeps moved corner.
        let raw = std::fs::read_to_string(&show).unwrap();
        assert!(
            !raw.contains("blackout"),
            "blackout leaked into file: {raw}"
        );
        let loaded = Project::load(&show).unwrap();
        assert!(!loaded.blackout);
        assert!((loaded.master - 0.85).abs() < 1e-6);
        assert!(loaded.outputs[0].enabled);
        assert!((loaded.surfaces[0].opacity - 0.9).abs() < 1e-6);
        if let WarpKind::Quad(q) = &loaded.surfaces[0].warp {
            assert!((q.corners[0].x - 0.123).abs() < 1e-6);
        } else {
            panic!("expected quad warp");
        }

        // In-memory live show stays blacked out and faded!
        assert!(e.project.blackout);
        assert!((e.project.master - 0.0).abs() < 1e-6);
        assert!(!e.project.outputs[0].enabled);
    }

    #[test]
    fn saving_outside_show_mode_drops_blackout_but_keeps_editor_master() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("edit.lumap.toml");
        let mut p = demo_project();
        p.master = 0.72;
        p.save(&show).unwrap();

        let mut e = Editor::open(&show).unwrap();
        assert!(e.toggle_blackout(1.0));
        e.save().unwrap();

        let raw = std::fs::read_to_string(&show).unwrap();
        assert!(!raw.contains("blackout"), "blackout must never be saved");
        let loaded = Project::load(&show).unwrap();
        assert!(!loaded.blackout);
        assert!((loaded.master - 0.72).abs() < 1e-6);
    }
}
