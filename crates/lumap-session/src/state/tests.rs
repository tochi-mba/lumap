use super::*;
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::warp::{BezierMesh, Quad};
use std::time::Duration;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

#[test]
fn params_go_through_undo_with_coalescing() {
    let mut e = editor();
    assert!(e.set_param("/surface/logo/opacity", ParamValue::Number(0.5)));
    assert!(e.set_param("/surface/logo/opacity", ParamValue::Number(0.3)));
    assert_eq!(
        e.get_param("/surface/logo/opacity"),
        Some(ParamValue::Number(0.3))
    );
    assert_eq!(e.history.undo_len(), 1, "drag coalesced");
    assert!(e.dirty);
    e.commit();
    assert!(e.set_param("/surface/logo/opacity", ParamValue::Number(0.9)));
    assert_eq!(e.history.undo_len(), 2);
    assert!(e.undo());
    assert_eq!(
        e.get_param("/surface/logo/opacity"),
        Some(ParamValue::Number(0.3))
    );
    assert!(e.undo());
    assert_eq!(
        e.get_param("/surface/logo/opacity"),
        Some(ParamValue::Number(0.8))
    );
    assert!(!e.undo());
    assert!(e.redo());
    assert!(
        e.set_param("/surface/logo/opacity", ParamValue::Number(0.3)),
        "no-op when unchanged"
    );
    assert!(!e.set_param("/nope", ParamValue::Number(1.0)));
    assert!(!e.set_param("bad", ParamValue::Number(1.0)));
}

#[test]
fn geometry_commands_coalesce_and_revert() {
    let mut e = editor();
    let mut q = Quad::full_frame();
    q.set_corner(0, Vec2::new(0.1, 0.1));
    assert!(e.set_warp("wall-right", WarpKind::Quad(q)));
    q.set_corner(0, Vec2::new(0.2, 0.2));
    assert!(e.set_warp("wall-right", WarpKind::Quad(q)));
    assert_eq!(e.history.undo_len(), 1);
    assert!(
        e.set_warp("wall-right", WarpKind::Quad(q)),
        "identical warp is a no-op"
    );
    assert!(!e.set_warp("ghost", WarpKind::default()));
    e.commit();
    let mesh = BezierMesh::flat(2, 2).unwrap();
    assert!(e.set_warp("wall-right", WarpKind::Bezier(mesh.clone())));
    assert_eq!(e.history.undo_len(), 2);
    e.undo();
    assert_eq!(
        e.project.surface("wall-right").unwrap().warp,
        WarpKind::Quad(q)
    );
    e.undo();
    assert_eq!(
        e.project.surface("wall-right").unwrap().warp,
        WarpKind::default()
    );

    // Masks are a separate coalescing stream from warps.
    let m = vec![Mask::hole(vec![
        Vec2::ZERO,
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
    ])];
    assert!(e.set_masks("wall-right", m.clone()));
    assert!(
        e.set_masks("wall-right", m.clone()),
        "identical masks are a no-op"
    );
    assert!(!e.set_masks("ghost", m.clone()));
    assert!(e.set_warp("wall-right", WarpKind::Bezier(mesh)));
    assert!(e.set_masks("wall-right", vec![]));
    assert_eq!(
        e.history.undo_len(),
        3,
        "warp between two mask edits splits them"
    );
    e.undo();
    assert_eq!(e.project.surface("wall-right").unwrap().masks, m);
}

#[test]
fn structural_edits_are_single_snapshots() {
    let mut e = editor();
    e.add_output();
    assert_eq!(e.selection, Selection::Output("output".into()));
    assert_eq!(e.project.outputs.len(), 3);
    e.add_output();
    assert_eq!(e.project.outputs[3].id, "output-2");
    e.add_surface("output");
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "surface".into(),
            mask: None
        }
    );
    assert_eq!(e.project.surfaces.last().unwrap().output, "output");
    let n = e.history.undo_len();
    assert!(e.edit(|_| {}), "no change is still ok");
    assert_eq!(e.history.undo_len(), n);
    e.delete_selection();
    assert_eq!(e.project.surfaces.len(), 3);
    e.selection = Selection::Output("output".into());
    e.open_outputs.push("output".into());
    e.delete_selection();
    assert_eq!(e.project.outputs.len(), 3);
    assert!(e.open_outputs.is_empty());
    assert_eq!(e.selection, Selection::None);
    e.undo();
    assert_eq!(e.project.outputs.len(), 4);
    e.selection = Selection::None;
    e.delete_selection();
}

#[test]
fn masks_add_and_delete() {
    let mut e = editor();
    e.add_mask("wall-left");
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: Some(0)
        }
    );
    assert_eq!(e.project.surface("wall-left").unwrap().masks.len(), 1);
    e.add_mask("ghost");
    e.delete_selection();
    assert!(e.project.surface("wall-left").unwrap().masks.is_empty());
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None
        }
    );
    e.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: Some(7),
    };
    e.delete_selection();
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None
        }
    );
}

#[test]
fn sources_add_with_fresh_ids_and_reload() {
    let mut e = Editor::new(Project::default(), None);
    e.add_output();
    let out = e.project.outputs[0].id.clone();
    e.add_surface(&out);
    assert_eq!(
        e.project.sources.len(),
        1,
        "a surface on an empty project gets a pattern"
    );
    let id = e.add_source(SourceKind::Solid {
        color: [1.0, 0.0, 0.0, 1.0],
    });
    assert_eq!(id, "solid");
    assert_eq!(
        e.add_source(SourceKind::Solid { color: [0.0; 4] }),
        "solid-2"
    );
    assert_eq!(
        e.add_source(SourceKind::Image {
            path: "missing.png".into()
        }),
        "image"
    );
    assert!(e.status.contains("failed to open"));
    assert_eq!(
        e.add_source(SourceKind::Spout {
            sender: String::new()
        }),
        "spout"
    );
    assert!(e.sources.frame("solid").is_some());
    assert_eq!(e.fresh_id("bad id"), "badid");
}

#[test]
fn show_mode_locks_edits_and_double_escape_exits() {
    let mut e = editor();
    e.enter_show_mode();
    assert!(e.show_mode);
    assert_eq!(e.open_outputs, ["left", "right"]);
    assert!(!e.set_param("/surface/logo/opacity", ParamValue::Number(0.1)));
    assert!(!e.set_warp("logo", WarpKind::default()));
    assert!(!e.set_masks("logo", vec![]));
    assert!(!e.edit(|p| p.name.clear()));
    assert!(!e.undo() && !e.redo());
    let t = Instant::now();
    assert!(!e.press_escape(t, Duration::from_secs(2)));
    assert!(
        !e.press_escape(t + Duration::from_secs(3), Duration::from_secs(2)),
        "too late, re-armed"
    );
    assert!(e.press_escape(t + Duration::from_secs(4), Duration::from_secs(2)));
    assert!(!e.show_mode);
    e.selection = Selection::Output("left".into());
    assert!(!e.press_escape(t, Duration::from_secs(2)));
    assert_eq!(
        e.selection,
        Selection::None,
        "escape clears the selection when editing"
    );
}

#[test]
fn save_load_autosave_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    assert!(e.save().is_err(), "no path yet");
    let path = dir.path().join("show.lumap.toml");
    e.set_param("/show/master", ParamValue::Number(0.5));
    e.save_as(&path).unwrap();
    assert!(!e.dirty);
    assert_eq!(e.path.as_deref(), Some(path.as_path()));
    assert!(e.title().starts_with("show.lumap.toml"));
    let reopened = Editor::open(&path).unwrap();
    assert_eq!(reopened.project.master, 0.5);
    assert!(Editor::open(&dir.path().join("nope.toml")).is_err());

    // Autosave only when dirty and due. An hour-long interval keeps "not due" true however
    // slowly a busy machine runs the lines in between.
    e.autosave = Autosave::new(Duration::from_hours(1));
    let now = Instant::now();
    assert!(!e.maybe_autosave(now + Duration::from_hours(2)), "clean");
    e.set_param("/show/master", ParamValue::Number(0.25));
    assert!(e.title().starts_with('*'));
    assert!(!e.maybe_autosave(now), "not due");
    assert!(e.maybe_autosave(now + Duration::from_hours(2)));
    e.flush_disk_writer();
    let auto = autosave::autosave_path(&path);
    assert!(auto.exists());
    assert_eq!(Project::load(&auto).unwrap().master, 0.25);
    e.save().unwrap();
    assert!(!auto.exists(), "clean save discards the autosave");
    e.enter_show_mode();
    e.dirty = true;
    assert!(
        !e.maybe_autosave(now + Duration::from_mins(10)),
        "never in show mode"
    );
    let mut untitled = editor();
    untitled.dirty = true;
    let saved_draft = untitled.maybe_autosave(now + Duration::from_mins(10));
    assert_eq!(saved_draft, autosave::draft_autosave_path().is_some());
    untitled.drop_autosave();
    assert!(untitled.autosaved.is_none());
    let mut bad = editor();
    bad.path = Some(dir.path().join("missing-dir").join("x").join("y.toml"));
    std::fs::write(dir.path().join("missing-dir"), b"file").unwrap();
    bad.dirty = true;
    assert!(bad.maybe_autosave(now + Duration::from_mins(10)));
    bad.flush_disk_writer();
    assert!(bad.status.contains("Could not save a safety copy:"));
}

#[test]
fn osc_patches_apply_live() {
    let mut e = editor();
    assert_eq!(e.poll_osc(), 0, "no server");
    e.set_osc_port(0);
    assert!(e.osc.is_none());
    e.set_osc_port(0);
    // Bind to an ephemeral port by asking for 0 through the server directly.
    e.osc = Some(OscServer::bind("127.0.0.1:0").unwrap());
    let addr = e.osc.as_ref().unwrap().local_addr();
    let client = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let msg = rosc_packet("/show/blackout", 1.0);
    client.send_to(&msg, addr).unwrap();
    client
        .send_to(&rosc_packet("/surface/ghost/opacity", 1.0), addr)
        .unwrap();
    let mut applied = 0;
    for _ in 0..50 {
        applied += e.poll_osc();
        if applied > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(applied, 1);
    assert!(e.project.blackout);
    assert!(e.dirty);
    assert!(e
        .last_patch
        .as_deref()
        .unwrap()
        .starts_with("/show/blackout"));
}

/// An editor with a real OSC server on a free port, and a socket to send to it from.
fn osc_editor() -> (Editor, std::net::UdpSocket, std::net::SocketAddr) {
    let mut e = editor();
    e.osc = Some(OscServer::bind("127.0.0.1:0").unwrap());
    let addr = e.osc.as_ref().unwrap().local_addr();
    (e, std::net::UdpSocket::bind("127.0.0.1:0").unwrap(), addr)
}

#[test]
fn only_a_command_from_the_companion_copies_the_whole_show() {
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    use lumap_core::companion::rights::CompanionAsker;
    let (mut e, client, addr) = osc_editor();
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    // OSC, the real way in: a message on the socket, run by the frame's poll.
    client
        .send_to(&rosc_packet("/show/blackout", 1.0), addr)
        .unwrap();
    let mut applied = 0;
    for _ in 0..50 {
        applied += e.poll_osc();
        if applied > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(applied, 1);
    assert!(e.project.blackout);
    // MIDI and the phone remote send the same command through the same bus.
    for (actor, level) in [(Actor::Midi, 0.4), (Actor::PhoneRemote, 0.6)] {
        let cmd = Command::SetParam {
            address: "/show/master".into(),
            value: ParamValue::Number(level),
        };
        let out = e.dispatch(CommandEnvelope::new(actor, cmd), 1.0).unwrap();
        assert!(out.changed, "{actor:?}");
    }
    assert_eq!(e.bus.show_copies(), 0, "no copy for OSC, MIDI or the phone");
    // The companion's change is kept to undo tonight, so it alone is copied.
    e.dispatch(
        CommandEnvelope::new(
            Actor::Companion(CompanionAsker::Phone),
            Command::CompanionMood {
                mood: lumap_core::companion::CompanionMood::Happy,
            },
        ),
        1.0,
    )
    .unwrap();
    assert_eq!(e.bus.show_copies(), 1);
    assert_eq!(e.tonight_entries_newest_first().len(), 1, "still undoable");
}

#[test]
fn a_flood_of_osc_runs_a_bounded_number_each_frame_and_keeps_the_rest_in_order() {
    use super::editor_ops::OSC_PER_FRAME;
    let (mut e, client, addr) = osc_editor();
    // Repeated /show/master messages coalesce in the queue so the newest value wins.
    let sent = 200_u16;
    for i in 1..=sent {
        let level = f32::from(i) / 1000.0;
        client
            .send_to(&rosc_packet("/show/master", level), addr)
            .unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    let mut coalesced = 0;
    for _ in 0..50 {
        let ran = e.poll_osc();
        assert!(ran <= OSC_PER_FRAME, "one frame ran {ran}");
        coalesced += ran;
        if let Some(ParamValue::Number(master)) = e.get_param("/show/master") {
            if (master - 0.2).abs() < 1e-6 {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        coalesced < usize::from(sent),
        "expected coalescing, ran {coalesced}"
    );
    assert_eq!(e.bus.osc_waiting(), 0);
    let Some(ParamValue::Number(master)) = e.get_param("/show/master") else {
        panic!("no master");
    };
    assert!((master - 0.2).abs() < 1e-6, "{master}");

    // Non-coalescing event messages (/notify) drain at most OSC_PER_FRAME per frame in order.
    let (mut e2, client2, addr2) = osc_editor();
    for i in 1..=sent {
        let packet = rosc_string_packet("/notify", &format!("msg-{i}"));
        client2.send_to(&packet, addr2).unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    let first = e2.poll_osc();
    assert!(first <= OSC_PER_FRAME, "one frame ran {first}");
    assert!(e2.bus.osc_waiting() > 0, "the rest wait for the next frame");
    let mut total = first;
    for _ in 0..100 {
        let ran = e2.poll_osc();
        assert!(ran <= OSC_PER_FRAME, "one frame ran {ran}");
        total += ran;
        if total >= usize::from(sent) {
            break;
        }
        if ran == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    assert_eq!(total, usize::from(sent));
    assert_eq!(e2.bus.osc_waiting(), 0);
}

pub(super) fn rosc_packet(addr: &str, v: f32) -> Vec<u8> {
    // Hand-encode a float OSC message so the test does not need the rosc crate.
    fn pad(mut s: Vec<u8>) -> Vec<u8> {
        s.push(0);
        while !s.len().is_multiple_of(4) {
            s.push(0);
        }
        s
    }
    let mut out = pad(addr.as_bytes().to_vec());
    out.extend(pad(b",f".to_vec()));
    out.extend(v.to_be_bytes());
    out
}

fn rosc_string_packet(addr: &str, v: &str) -> Vec<u8> {
    fn pad(mut s: Vec<u8>) -> Vec<u8> {
        s.push(0);
        while !s.len().is_multiple_of(4) {
            s.push(0);
        }
        s
    }
    let mut out = pad(addr.as_bytes().to_vec());
    out.extend(pad(b",s".to_vec()));
    out.extend(pad(v.as_bytes().to_vec()));
    out
}

#[test]
fn an_autosave_goes_only_when_its_own_edits_are_safe() {
    let dir = tempfile::tempdir().unwrap();
    let later = Instant::now() + Duration::from_mins(10);
    let draft = dir.path().join("draft.lumap.toml.autosave");
    let mut changed = demo_project();
    changed.master = 0.1;
    changed.save(&draft).unwrap();

    // Saving another show leaves the draft of one that was never saved.
    let path = dir.path().join("other.lumap.toml");
    let mut other = editor();
    other.save_as(&path).unwrap();
    assert!(draft.exists());

    // Recovered and then saved under a name, the draft has done its work.
    let mut back = editor();
    back.recovery = Some(draft.clone());
    assert!(back.recover());
    assert!(draft.exists(), "the only copy until it is saved");
    back.save_as(&dir.path().join("back.lumap.toml")).unwrap();
    assert!(!draft.exists());

    // One still on offer is neither written over nor deleted by a save.
    let auto = autosave::autosave_path(&path);
    changed.save(&auto).unwrap();
    other.recovery = Some(auto.clone());
    other.set_param("/show/master", ParamValue::Number(0.9));
    assert!(!other.maybe_autosave(later));
    other.save().unwrap();
    assert_eq!(Project::load(&auto).unwrap().master, 0.1);
}

#[test]
fn recovery_flow() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.lumap.toml");
    let mut e = editor();
    e.save_as(&path).unwrap();
    assert!(!e.recover(), "nothing pending");
    let auto = autosave::autosave_path(&path);
    let mut changed = demo_project();
    changed.master = 0.1;
    changed.save(&auto).unwrap();
    e.recovery = Some(auto.clone());
    assert!(e.recover());
    assert_eq!(e.project.master, 0.1);
    assert!(e.dirty);
    e.recovery = Some(auto.clone());
    e.discard_recovery();
    e.flush_disk_writer();
    assert!(!auto.exists());
    // A show that was never saved has its draft elsewhere: Discard deletes that file too, or it
    // would be offered at every start.
    let draft = dir.path().join("draft.lumap.toml.autosave");
    changed.save(&draft).unwrap();
    let mut untitled = editor();
    untitled.recovery = Some(draft.clone());
    untitled.discard_recovery();
    untitled.flush_disk_writer();
    assert!(!draft.exists());
    e.recovery = Some(dir.path().join("missing.autosave"));
    assert!(!e.recover());
    assert!(e.status.contains("cannot recover"));
}

#[test]
fn multi_select_and_duplicate_and_lock() {
    let mut e = editor();
    e.select_surface("logo", false);
    e.select_surface("wall-right", true);
    assert_eq!(e.selected_surfaces(), ["wall-right", "logo"]);
    e.select_surface("wall-right", true);
    assert_eq!(
        e.selected_surfaces(),
        ["wall-right", "logo"],
        "re-selecting the primary is a no-op"
    );
    e.select_surface("logo", true);
    assert_eq!(
        e.selected_surfaces(),
        ["logo", "wall-right"],
        "swapped roles, still two"
    );
    e.select_surface("wall-left", false);
    assert_eq!(e.selected_surfaces(), ["wall-left"]);
    e.select_surface("logo", true);
    e.delete_selection();
    assert!(e.project.surface("logo").is_none() && e.project.surface("wall-left").is_none());
    assert_eq!(e.selection, Selection::None);
    assert!(e.extra_selected.is_empty());
    e.undo();
    assert_eq!(e.project.surfaces.len(), 3);

    let copy = e.duplicate_surface("logo").unwrap();
    assert_eq!(copy, "logo-copy");
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: copy.clone(),
            mask: None
        }
    );
    assert!(e.duplicate_surface("ghost").is_none());
    e.set_locked(&copy, true);
    assert!(e.is_locked(&copy) && !e.is_locked("logo") && !e.is_locked("ghost"));
    e.enter_show_mode();
    assert!(e.duplicate_surface("logo").is_none());
}

#[test]
fn rename_updates_selection_and_windows() {
    let mut e = editor();
    e.selection = Selection::Surface {
        id: "logo".into(),
        mask: Some(0),
    };
    e.rename("logo", " badge ").unwrap();
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "badge".into(),
            mask: Some(0)
        }
    );
    assert!(e.project.surface("badge").is_some());
    e.open_outputs.push("left".into());
    e.selection = Selection::Output("left".into());
    e.rename("left", "L").unwrap();
    assert_eq!(e.selection, Selection::Output("L".into()));
    assert_eq!(e.open_outputs, ["L"]);
    assert_eq!(e.project.surfaces[0].output, "L");
    e.rename("grid", "g").unwrap();
    assert!(e.sources.frame("g").is_some());
    assert!(e.rename("g", "bad id").is_err());
    assert!(e.rename("ghost", "x").is_err());
    assert!(e.rename("g", "g").is_ok());
    assert!(e.undo(), "a rename is one undo step");
    assert!(e.project.source("grid").is_some());
    e.enter_show_mode();
    assert!(e.rename("grid", "x").is_err());
}

#[test]
fn ordering_and_alignment() {
    let mut e = editor();
    let order = |e: &Editor| {
        e.project
            .surfaces_for_output("right")
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&e), ["wall-right", "logo"]);
    e.move_surface("logo", -1);
    assert_eq!(order(&e), ["logo", "wall-right"]);
    e.move_surface("logo", -1);
    assert_eq!(order(&e), ["logo", "wall-right"], "already at the bottom");
    e.send_surface("logo", true);
    assert_eq!(order(&e), ["wall-right", "logo"]);
    e.send_surface("logo", false);
    assert_eq!(order(&e), ["logo", "wall-right"]);
    e.move_surface("ghost", 1);

    for op in [
        AlignOp::FlipHorizontal,
        AlignOp::FlipVertical,
        AlignOp::RotateQuarter,
        AlignOp::Centre,
        AlignOp::MatchSourceAspect,
        AlignOp::FitOutput,
    ] {
        assert!(e.align("logo", op), "{op:?}");
        assert!(e.project.is_valid());
    }
    assert_eq!(e.project.surface("logo").unwrap().warp, WarpKind::default());
    assert!(!e.align("ghost", AlignOp::Centre));
    let mut orphan = editor();
    orphan.project.surfaces[2].output = "ghost".into();
    assert!(!orphan.align("logo", AlignOp::Centre));
    let mut no_frame = editor();
    no_frame.project.surfaces[2].source = "ghost".into();
    assert!(
        no_frame.align("logo", AlignOp::MatchSourceAspect),
        "falls back to the output aspect"
    );
}

#[test]
fn identify_and_monitor_outputs() {
    let mut e = Editor::new(Project::default(), None);
    let t = Instant::now();
    assert!(!e.identify_active(t));
    e.identify(t);
    assert!(e.identify_active(t + Duration::from_secs(1)));
    assert!(!e.identify_active(t + Duration::from_secs(4)));
    assert!(e.identify_until.is_none());

    let monitors = vec![
        crate::MonitorInfo {
            name: "a".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        },
        crate::MonitorInfo {
            name: "b".into(),
            x: 1920,
            y: 0,
            width: 1280,
            height: 720,
            scale: 1.0,
        },
        crate::MonitorInfo {
            name: "c".into(),
            x: 3200,
            y: 0,
            width: 0,
            height: 0,
            scale: 1.0,
        },
    ];
    let ids = e.create_outputs_for_monitors(&monitors, true);
    assert_eq!(ids, ["projector-1", "projector-2"]);
    assert_eq!(
        e.project.outputs[0].placement.as_ref().unwrap().monitor,
        "b"
    );
    assert_eq!(
        (e.project.outputs[1].width, e.project.outputs[1].height),
        (1, 1),
        "zero sizes are clamped"
    );
    assert_eq!(e.project.surfaces.len(), 2);
    assert_eq!(e.open_outputs, ids);
    assert_eq!(e.selection, Selection::Output("projector-1".into()));
    assert!(e.dirty && e.history.can_undo());
    assert!(e.project.is_valid());
    let more = e.create_outputs_for_monitors(&monitors[..1], true);
    assert_eq!(
        more,
        ["projector-1-2"],
        "a single monitor is used even when skipping the primary"
    );
    assert!(e.undo(), "monitor setup is one undoable batch step");
    assert_eq!(e.project.outputs.len(), 2);
    assert!(e.create_outputs_for_monitors(&[], false).is_empty());
}

#[test]
fn files_become_sources_and_pending_actions() {
    let dir = tempfile::tempdir().unwrap();
    let img = dir.path().join("photo.PNG");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
        .save(&img)
        .unwrap();
    let mut e = editor();
    e.path = Some(dir.path().join("show.lumap.toml"));
    e.selection = Selection::Output("right".into());
    let (place, how) = (dropped::Place::Selected, dropped::Several::OneAfterAnother);
    let files = [img.clone(), dir.path().join("notes.txt")];
    assert_eq!(e.put_files(&files, &place, how), 1);
    assert!(e.status.contains("photo-surface"), "{}", e.status);
    let src = e.project.source("photo").unwrap();
    assert_eq!(
        src.kind,
        SourceKind::Image {
            path: "photo.PNG".into()
        },
        "stored relative to the project"
    );
    assert_eq!(
        e.selection,
        Selection::Surface {
            id: "photo-surface".into(),
            mask: None
        }
    );
    assert_eq!(e.project.surface("photo-surface").unwrap().output, "right");
    // The photo decodes on a thread of its own: its picture arrives a few frames later.
    let deadline = Instant::now() + Duration::from_secs(20);
    while e.sources.frame("photo").is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
        e.sources.poll_now();
    }
    assert!(e.sources.frame("photo").is_some());
    assert!(matches!(
        source_kind_for(Path::new("x.mov")),
        Some(SourceKind::Video { .. })
    ));
    assert!(matches!(
        source_kind_for(Path::new("x.GIF")),
        Some(SourceKind::Sequence { .. })
    ));
    assert!(
        matches!(
            source_kind_for(dir.path()),
            Some(SourceKind::Sequence { .. })
        ),
        "folders are sequences"
    );
    assert!(source_kind_for(Path::new("x.txt")).is_none());
    assert!(source_kind_for(Path::new("noext")).is_none());
    let mut empty = Editor::new(Project::default(), None);
    assert_eq!(
        empty.put_files(&[img], &place, how),
        1,
        "no output: source only"
    );
    assert!(empty.project.surfaces.is_empty());

    assert!(
        !e.request(Pending::Close),
        "the new files dirtied the project"
    );
    e.pending = None;
    e.dirty = false;
    assert!(e.request(Pending::New));
    e.dirty = true;
    assert!(!e.request(Pending::Open(dir.path().join("o.toml"))));
    assert!(e.pending.is_some());
    assert_eq!(e.resolve_pending(false), None);
    assert!(e.pending.is_none());
    e.request(Pending::Close);
    assert_eq!(e.resolve_pending(true), Some(Pending::Close));
}

#[test]
fn overlays_blend_suggestion_gamma_and_placement_moves() {
    use lumap_core::project::{Overlay, Placement};
    let mut e = editor();
    assert!(e.set_overlay("left", Some(Overlay::Crosshair)));
    assert_eq!(
        e.project.output("left").unwrap().overlay,
        Some(Overlay::Crosshair)
    );
    assert!(e.set_overlay("ghost", None), "unknown ids are a no-op edit");
    assert!(e.undo());
    assert_eq!(e.project.output("left").unwrap().overlay, None);

    assert_eq!(e.suggest_blends(), 0);
    assert_eq!(e.status, "No placed projectors overlap");
    e.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "a".into(),
            x: 0,
            y: 0,
        });
        p.outputs[1].placement = Some(Placement {
            monitor: "b".into(),
            x: 1728,
            y: 0,
        });
    });
    assert_eq!(e.suggest_blends(), 2);
    assert!(e.status.starts_with("set 2 blend edges"));
    assert!((e.project.output("right").unwrap().blend.left.width - 0.1).abs() < 1e-9);

    let g0 = e.project.output("left").unwrap().blend.gamma;
    assert!(e.adjust_blend_gamma("left", 0.05));
    assert!((e.project.output("left").unwrap().blend.gamma - (g0 + 0.05)).abs() < 1e-9);
    assert!(e.adjust_blend_gamma("left", 10.0));
    assert_eq!(e.project.output("left").unwrap().blend.gamma, 3.0);
    assert!(!e.adjust_blend_gamma("ghost", 0.1));
    assert!(e.undo(), "each nudge is its own undo step");

    assert!(!e.move_placement("left", 0, 0));
    assert!(e.move_placement("left", 10, -5));
    let p = e.project.output("left").unwrap().placement.clone().unwrap();
    assert_eq!((p.x, p.y), (10, -5));
    assert!(
        e.move_placement("ghost", 1, 1),
        "unknown id is a no-op edit"
    );
    e.enter_show_mode();
    assert!(!e.set_overlay("left", Some(Overlay::Grid)));
    assert!(!e.adjust_blend_gamma("left", 0.1));
}

#[test]
fn output_window_toggle_and_misc() {
    let mut e = editor();
    e.toggle_output_window("left");
    assert_eq!(e.open_outputs, ["left"]);
    e.toggle_output_window("left");
    assert!(e.open_outputs.is_empty());
    assert!(e.base_dir().is_absolute(), "{}", e.base_dir().display());
    e.exit_show_mode();
    assert_eq!(e.status, "editing");
    assert_eq!(e.title(), "untitled - lumap");
    let s = Snapshot {
        before: Project::default().into(),
        after: demo_project().into(),
    };
    assert!(Command::<Project>::coalesce_key(&s).is_none());
    let mut g = SetGeometry {
        surface: "a".into(),
        what: GeometryKind::Warp,
        before: Geometry::Warp(WarpKind::default()),
        after: Geometry::Warp(WarpKind::default()),
    };
    assert!(!Command::<Project>::merge(&mut g, &s));
    let other = SetGeometry {
        surface: "b".into(),
        ..g.clone()
    };
    assert!(!Command::<Project>::merge(&mut g, &other));
    // Geometry commands on a vanished surface are harmless.
    let mut p = Project::default();
    g.apply(&mut p);
    g.revert(&mut p);
    assert_eq!(p, Project::default());
}

#[test]
fn measure_white_balance_gain_neutralizes_mint_cast_and_undoes() {
    // 0.76 : 1.00 : 0.96 mint-cast white wall photo (152, 200, 192).
    let mint = lumap_vision::Rgba::from_fn(20, 20, |_, _| [152, 200, 192, 255]);
    let gain = measure_white_balance_gain(&mint).unwrap();
    assert_eq!(gain, [1.0, 0.76, 0.8]);

    let dark = lumap_vision::Rgba::from_fn(8, 8, |_, _| [10, 10, 10, 255]);
    assert!(measure_white_balance_gain(&dark).is_none());

    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    assert!(e.measure_output_color_gain("left").is_err());

    let mut corr = lumap_vision::correspondence::Correspondence {
        cam_w: 20,
        cam_h: 20,
        proj_w: 40,
        proj_h: 40,
        proj: vec![[f32::NAN; 2]; 400],
        confidence: vec![255; 400],
        band: Vec::new(),
    };
    for y in 0..20u32 {
        for x in 0..20u32 {
            corr.proj[(y * 20 + x) as usize] = [x as f32 * 2.0, y as f32 * 2.0];
        }
    }
    let gray = lumap_vision::Gray::from_rgba(&mint);
    let scan = crate::scan::ScanData::build(
        "left",
        dir.path().to_path_buf(),
        "",
        corr,
        gray.clone(),
        gray,
        &mint,
        &lumap_vision::graycode::ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 0.8,
            bits_x: 6,
            bits_y: 6,
        },
    );
    e.scans.put(scan);

    let applied = e.measure_output_color_gain("left").unwrap();
    assert_eq!(applied, [1.0, 0.76, 0.8]);
    assert_eq!(
        e.project.output("left").unwrap().color.gain,
        [1.0, 0.76, 0.8]
    );
    assert!(e.undo());
    assert_eq!(
        e.project.output("left").unwrap().color.gain,
        [1.0, 1.0, 1.0]
    );
}

#[test]
fn stop_builtin_game_evicts_game_source_and_show_mode_routes_master_and_ambient_sliders() {
    let mut e = Editor::new(Project::default(), None);
    e.start_builtin_game();
    assert!(e.builtin_game_active());
    assert!(e.sources.frame(lumap_core::game::GAME_SOURCE_ID).is_some() || e.project.game.enabled);
    e.stop_builtin_game();
    assert!(!e.builtin_game_active());
    assert!(!e.sources.remove_source(lumap_core::game::GAME_SOURCE_ID));

    e.enter_show_mode();
    let patch = lumap_core::params::ParamPatch {
        address: lumap_core::params::ParamAddress::parse("/show/master").unwrap(),
        value: ParamValue::Number(0.42),
    };
    assert!(e.handle_control(&patch, 1.0));
    assert!((e.project.master - 0.42).abs() < 1e-6);

    // Capturing a cue preserves global master & blackout outside automatic snapshots.
    let snapped = lumap_core::cues::capture(&e.project);
    assert!(!snapped.contains_key("/show/master"));
    assert!(!snapped.contains_key("/show/blackout"));
}

#[test]
fn frame_scene_cache_reuses_arc_without_marking_remote_dirty() {
    let mut e = editor();
    let out_id = e.project.outputs[0].id.clone();
    e.frame_scenes = Some(std::collections::HashMap::new());
    e.remote_dirty = false;

    let first = super::super::scene_for(&mut e, &out_id).unwrap();
    let second = super::super::scene_for(&mut e, &out_id).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert!(!e.remote_dirty);

    let patch = lumap_core::params::ParamPatch {
        address: lumap_core::params::ParamAddress::parse("/show/master").unwrap(),
        value: ParamValue::Number(0.55),
    };
    assert!(e.handle_control(&patch, 2.0));
    assert!(e.remote_dirty);
    let third = super::super::scene_for(&mut e, &out_id).unwrap();
    assert!(!Arc::ptr_eq(&first, &third));
}

#[test]
fn with_nothing_playing_the_looks_hear_silence() {
    let mut e = editor();
    // A loud pulse left over from before: hearing the silent players puts it back to quiet.
    e.sources.set_audio_pulse(lumap_sources::AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.5,
        beat_hit: 1.0,
    });
    e.poll_sources(false);
    assert_eq!(e.sources.audio_pulse(), lumap_sources::AudioPulse::QUIET);
    e.hear_music(Instant::now() + Duration::from_millis(16));
    assert_eq!(e.sources.audio_pulse(), lumap_sources::AudioPulse::QUIET);
}
