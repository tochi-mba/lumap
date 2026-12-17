//! Cue list, MIDI learn, OSC feedback and the phone remote through the real UI.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::*;
use crate::editor::panels::steps::controllers::{
    osc_status, FEEDBACK_APPLY, OSC_COPY, OSC_START, OSC_STOP,
};
use crate::editor::Editor;
use eframe::egui::{self, accesskit::Role, Key};
use egui_kittest::kittest::{NodeT as _, Queryable};
use lumap_core::midimap::{MidiEvent, MidiKey, MidiMode};
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;

#[test]
fn cue_cards_store_go_update_rename_reorder_and_delete() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    assert!(h.query_by_label("No cues yet").is_some());
    assert!(h.query_by_label("Store a cue first").is_some());

    let field = h.get_by_role_and_label(Role::TextInput, "Cue name");
    field.focus();
    field.type_text("opening");
    settle(&mut h);
    click(&mut h, "Keep this look as a new cue");
    assert_eq!(h.state().editor.project.cues.len(), 1);
    assert_eq!(h.state().editor.project.cues[0].name, "opening");
    assert_eq!(h.state().editor.project.cues[0].fade_seconds, 2.0);
    assert!(h.state().panels.cue_name.is_empty(), "the name box clears");

    // A second cue with logo dimmer and blackout enabled live: cues must NEVER capture blackout.
    h.state_mut()
        .editor
        .set_param("/surface/logo/opacity", ParamValue::Number(0.25));
    h.state_mut()
        .editor
        .set_param("/show/blackout", ParamValue::Bool(true));
    h.state_mut().editor.commit();
    click(&mut h, "Keep this look as a new cue");
    assert_eq!(h.state().editor.project.cues.len(), 2);
    let second = h.state().editor.project.cues[1].id.clone();
    assert_eq!(second, "cue");
    assert!(
        !h.state().editor.project.cues[1]
            .values
            .contains_key("/show/blackout"),
        "Panic Blackout must never be stored in or cleared by cues"
    );
    assert!(h.query_by_label("Next: 1 · opening").is_some());

    // GO the first cue by its own button: blackout stays active for live safety!
    click(&mut h, "GO opening");
    assert_eq!(h.state().editor.cues.current, Some(0));
    assert!(h.query_by_label("fading").is_some());
    assert!(
        h.query_by_label("live").is_some(),
        "the running cue says so"
    );
    h.state_mut().editor.cues.fade.as_mut().unwrap().duration = 0.0;
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    h.state_mut()
        .editor
        .set_param("/show/blackout", ParamValue::Bool(false));
    h.state_mut().editor.commit();
    assert!(!h.state().editor.project.blackout);
    assert!(h.query_by_label("Next: 2 · cue").is_some());

    // Space GOs the next cue.
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(h.state().editor.cues.current, Some(1));
    click(&mut h, "Stop all");
    assert!(h.state().editor.cues.fade.is_none());

    // The selected (just fired) cue: update it with the live look, rename it, change its fade.
    h.state_mut()
        .editor
        .set_param("/surface/logo/opacity", ParamValue::Number(0.45));
    h.state_mut().editor.commit();
    click(&mut h, "Save what is on now into this cue");
    assert!(
        h.get_by_label("Save what is on now into this cue")
            .accesskit_node()
            .is_disabled(),
        "there is nothing more to save"
    );
    assert_eq!(
        h.state().editor.project.cues[1].values["/surface/logo/opacity"],
        ParamValue::Number(0.45)
    );
    let field = h.get_by_role_and_label(Role::TextInput, "Rename");
    field.focus();
    field.type_text("finale");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().editor.project.cues[1].name, "finale");
    assert_eq!(
        h.state().editor.project.cues[1].id,
        second,
        "OSC keeps its id"
    );
    assert!(h.query_by_label("GO finale").is_some());

    // Drag the second card by its dots onto the first: it moves up, and stays the running cue.
    // The rename can scroll the list: measure the cards once they are at rest.
    h.get_by_label("finale").scroll_to_me();
    h.run_steps(20);
    let finale = h.get_by_label("finale").rect();
    let opening = h.get_by_label("opening").rect();
    let grip = egui::pos2(finale.left() - 30.0, finale.center().y);
    drag(&mut h, grip, opening.center());
    assert_eq!(h.state().editor.project.cues[0].id, second);
    assert_eq!(
        h.state().editor.cues.current,
        Some(0),
        "the running cue moved with it"
    );
    assert_eq!(h.state().editor.selected_cue, Some(0));

    // Right-click: move it back down.
    h.get_by_label("finale").click_secondary();
    settle(&mut h);
    click(&mut h, "Move down");
    assert_eq!(h.state().editor.project.cues[1].id, second);
    assert_eq!(h.state().editor.cues.current, Some(1));
    click(&mut h, "Delete cue");
    assert_eq!(h.state().editor.project.cues.len(), 1);
    assert_eq!(h.state().editor.project.cues[0].id, "opening");

    // The big GO fires the next cue; Space while typing does not.
    click(&mut h, "GO");
    assert_eq!(h.state().editor.cues.current, Some(0));
    let field = h.get_by_role_and_label(Role::TextInput, "Cue name");
    field.focus();
    field.type_text(" ");
    settle(&mut h);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(
        h.state().editor.cues.current,
        Some(0),
        "typing a space is not GO"
    );
    // Clicking a card selects it.
    h.state_mut().editor.selected_cue = None;
    settle(&mut h);
    click(&mut h, "opening");
    assert_eq!(h.state().editor.selected_cue, Some(0));
}

#[test]
fn control_section_learns_midi_and_runs_feedback_and_remote() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    assert!(h.query_all_by_label("Control").count() >= 1);
    assert!(h.query_by_label("Always on").is_some(), "the keyboard card");
    assert_eq!(
        h.get_all_by_label("Off").count(),
        4,
        "phone, OSC, MIDI and the camera are off"
    );
    click(&mut h, "Refresh MIDI ports");
    // With no port chosen there is nothing to open; a nonexistent one reports an error.
    assert!(h
        .get_by_label("Open MIDI port")
        .accesskit_node()
        .is_disabled());
    h.state_mut().panels.midi_port = "no such midi port".into();
    click(&mut h, "Open MIDI port");
    assert!(h.state().panels.error.is_some());
    assert!(h.state().editor.midi.is_none());
    h.state_mut().panels.midi_port.clear();
    h.state_mut().panels.error = None;
    settle(&mut h);

    // Learn the master fader from the typed address, then feed a CC message.
    click(&mut h, "Learn fader");
    assert_eq!(
        h.state().editor.midi_learn,
        Some(("/show/master".to_string(), MidiMode::Fader))
    );
    assert!(h.query_by_label("move a control for Master").is_some());
    click(&mut h, "Cancel learn");
    assert!(h.state().editor.midi_learn.is_none());
    click(&mut h, "Learn button");
    let cc = MidiEvent {
        key: MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        value: 127,
    };
    h.state_mut().editor.handle_midi_event(cc, 0.0);
    settle(&mut h);
    assert_eq!(h.state().editor.project.midi.mappings.len(), 1);
    assert!(h
        .query_by_label("Last message: CC 7 · channel 1 = 127")
        .is_some());
    assert!(h
        .query_by_label("CC 7 · channel 1 → Master (button)")
        .is_some());
    click(&mut h, "Forget Master");
    assert!(h.state().editor.project.midi.mappings.is_empty());

    // Surface selection in Perform stays non-hijacking; Edit in Design opens Precise & MIDI learn.
    h.state_mut().editor.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Edit in Design");
    click(&mut h, "Transform");
    click(&mut h, "Precise");
    click(&mut h, "MIDI learn opacity");
    assert_eq!(
        h.state().editor.midi_learn,
        Some(("/surface/logo/opacity".to_string(), MidiMode::Fader))
    );
    h.state_mut().editor.handle_midi_event(cc, 0.0);
    h.state_mut()
        .editor
        .handle_midi_event(MidiEvent { value: 0, ..cc }, 0.0);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.surface("logo").unwrap().opacity,
        0.0
    );

    // OSC feedback: return to Perform Control, bad target errors, loopback accepted & saved.
    workspace(&mut h, "Perform");
    h.get_by_role_and_label(Role::Button, "Control").click();
    settle(&mut h);
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    h.state_mut().panels.feedback_target = "not a host".into();
    click(&mut h, FEEDBACK_APPLY);
    assert!(h.state().panels.error.is_some());
    assert!(h.state().editor.feedback.is_none());
    h.state_mut().panels.feedback_target = "127.0.0.1:1".into();
    click(&mut h, FEEDBACK_APPLY);
    assert!(h.state().editor.feedback.is_some());
    assert_eq!(h.state().settings.osc_feedback, "127.0.0.1:1");
    assert!(h.query_by_label("Sending changes to 127.0.0.1:1").is_some());
    h.state_mut().panels.feedback_target.clear();
    click(&mut h, FEEDBACK_APPLY);
    assert!(h.state().editor.feedback.is_none());

    // Phone remote on an ephemeral port: the URL and a QR code appear, Stop removes them.
    assert!(h
        .query_by_label("GO, blackout and the master fader from any phone on the same Wi-Fi.")
        .is_some());
    h.state_mut().panels.remote_port = 0;
    click(&mut h, "Start remote");
    assert!(h.state().editor.remote.is_none(), "port 0 means off");
    let blocker = lumap_control::web::RemoteServer::bind(0).unwrap();
    let free = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    h.state_mut().panels.remote_port = free;
    // Pin the address the links point at, so nothing here depends on this machine's networks.
    h.state_mut().editor.remote_host = Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    click(&mut h, "Start remote");
    assert!(
        h.state().editor.remote.is_some(),
        "remote started on {free}"
    );
    assert_eq!(h.state().settings.remote_port, free);
    // The QR opens the https page once its certificate is made; the plain link stands by.
    let door = wait_for_secure_door(&mut h);
    let url = h.state().editor.remote_url().unwrap();
    assert!(url.starts_with(&format!("https://127.0.0.1:{door}/?token=")));
    assert!(h.query_by_label(url.as_str()).is_none());
    assert!(h
        .query_by_label(lumap_control::web::RemoteRole::Guest.summary())
        .is_some());
    assert!(h.query_by_label("Hold to show PIN").is_none());
    let plain = h
        .state()
        .editor
        .remote_plain_role_url(lumap_control::web::RemoteRole::Full)
        .unwrap();
    assert!(plain.starts_with(&format!("http://127.0.0.1:{free}/?token=")));
    assert!(h.query_by_label(plain.as_str()).is_none());
    click(&mut h, "Copy plain link");
    let at = |label: &str| h.get_by_label_contains(label).rect().expand(2.0);
    let (says, below) = (at("Open on a phone"), at("The phone warns once"));
    let qr = egui::Rect::from_min_max(says.left_bottom(), egui::pos2(says.right(), below.top()));
    let hidden = [qr];
    picture_tests::picture(&mut h, "phone remote QR card", &hidden);
    assert!(h.query_by_label("Open on a phone").is_some());
    assert!(h.query_by_label("On").is_some());

    // A link for a guest: its own token, and in words what it can do.
    let guest_role = lumap_control::web::RemoteRole::Guest;
    click(&mut h, guest_role.label());
    let guest = h.state().editor.remote_role_url(guest_role).unwrap();
    assert!(guest.ends_with("&role=guest"), "{guest}");
    assert!(h.query_by_label(guest.as_str()).is_none());
    assert!(
        h.query_by_label(url.as_str()).is_none(),
        "one link at a time"
    );
    assert!(h.query_by_label(guest_role.summary()).is_some());
    click(&mut h, "Copy remote URL");
    click(&mut h, lumap_control::web::RemoteRole::Full.label());
    assert!(h.query_by_label(url.as_str()).is_none());
    assert!(h.query_by_label("Hold to show PIN").is_some());
    assert!(h.query_by_label_contains("Pairing PIN:").is_none());

    // The network: Automatic forgets the pinned address, and that is remembered.
    click(&mut h, "Rescan networks");
    h.get_by_role_and_label(Role::ComboBox, "Remote network")
        .click();
    settle(&mut h);
    click(&mut h, "Automatic");
    assert_eq!(h.state().editor.remote_host, None);
    assert!(h.state().settings.remote_host.is_empty());
    click(&mut h, "Stop remote");
    assert!(h.state().editor.remote.is_none());
    h.state_mut().panels.remote_port = blocker.addr().port();
    click(&mut h, "Start remote");
    assert!(h.state().panels.error.is_some(), "a taken port is reported");
    assert!(h.state().editor.remote.is_none());
    drop(blocker);

    // OSC: listen on a free port, then stop; the port is remembered.
    let free = {
        let l = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    h.state_mut().panels.osc_port = free;
    assert!(h.query_by_label(&osc_status(None, 0)).is_some());
    click(&mut h, OSC_START);
    assert!(h.state().editor.osc.is_some());
    assert_eq!(h.state().settings.osc_port, free);
    assert!(h.query_by_label(&format!("Port {free}")).is_some());
    // The card says it is listening, and offers an address to try.
    assert!(h
        .query_by_label(&format!("Listening on port {free}: 0 messages received"))
        .is_some());
    assert!(h.query_by_label(OSC_COPY).is_some());
    click(&mut h, "OSC addresses");
    assert!(h.query_by_label("/cue/<id>/go").is_some());
    click(&mut h, OSC_STOP);
    assert!(h.state().editor.osc.is_none());
    assert_eq!(h.state().settings.osc_port, 0);
}

#[test]
fn midi_learn_finds_ports_takes_a_target_and_a_range_and_forgets_one_control() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.midi_lister = || vec!["lumap test pad 7f3a".to_string()];
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    // The ports list themselves: nobody presses Refresh, and a found controller is one
    // click away.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while h.state().panels.midi_ports.is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "the MIDI ports never listed themselves"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.run_steps(1);
    }
    settle(&mut h);
    click(&mut h, "Connect lumap test pad 7f3a");
    assert_eq!(h.state().panels.midi_port, "lumap test pad 7f3a");
    assert!(
        h.state().editor.midi.is_none() && h.state().editor.midi_error.is_some(),
        "no such controller on a test machine: it is said, not hidden"
    );
    assert!(h
        .query_by_label_contains("The MIDI port did not open")
        .is_some());
    assert!(h.query_by_label("MIDI: did not open").is_some());
    h.state_mut().editor.midi_error = None;
    h.state_mut().panels.error = None;

    // A ready-made target fills in the address; the range is the fader's own.
    h.get_by_role_and_label(Role::ComboBox, "Learn target")
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Learn target")
        .click();
    settle(&mut h);
    click(&mut h, "Ambient brightness");
    assert_eq!(h.state().panels.midi_address, "/ambient/level");
    h.state_mut().panels.midi_range = (0.2, 0.8);
    settle(&mut h);
    click(&mut h, "Learn fader");
    assert_eq!(
        h.state().editor.midi_learn,
        Some(("/ambient/level".to_string(), MidiMode::Fader))
    );
    assert_eq!(h.state().editor.midi_learn_range, Some((0.2, 0.8)));
    let cc = |controller: u8, value: u8| MidiEvent {
        key: MidiKey::Cc {
            channel: 0,
            controller,
        },
        value,
    };
    h.state_mut().editor.handle_midi_event(cc(7, 0), 0.0);
    settle(&mut h);
    {
        let map = &h.state().editor.project.midi.mappings;
        assert_eq!(map.len(), 1);
        assert_eq!((map[0].min, map[0].max), (0.2, 0.8));
    }
    // The fader all the way up is the top of its range, not 1.
    h.state_mut().editor.handle_midi_event(cc(7, 127), 0.0);
    settle(&mut h);
    let level = h
        .state()
        .editor
        .get_param("/ambient/level")
        .and_then(|v| v.as_f64())
        .unwrap();
    assert!((level - 0.8).abs() < 1e-9, "{level}");
    assert!(h
        .query_by_label("CC 7 · channel 1 → Ambient brightness (fader)")
        .is_some());
    assert!(h.query_by_label("Forget Ambient brightness").is_some());

    // A second control on the same address: each row forgets its own.
    click(&mut h, "Learn fader");
    h.state_mut().editor.handle_midi_event(cc(8, 0), 0.0);
    settle(&mut h);
    assert_eq!(h.state().editor.project.midi.mappings.len(), 2);
    assert!(h.query_by_label("Forget Ambient brightness").is_none());
    // Its range is changed on its row: a drag is one change.
    h.get_by_role_and_label(Role::SpinButton, "Highest of CC 8 · channel 1")
        .scroll_to_me();
    settle(&mut h);
    let high = h
        .get_by_role_and_label(Role::SpinButton, "Highest of CC 8 · channel 1")
        .rect();
    drag(&mut h, high.center(), high.center() + egui::vec2(30.0, 0.0));
    {
        let map = &h.state().editor.project.midi.mappings;
        assert!(map[1].max > 0.8, "dragged up: {}", map[1].max);
        assert_eq!((map[0].min, map[0].max), (0.2, 0.8), "the other row stays");
    }
    click(&mut h, "Forget Ambient brightness (CC 7 · channel 1)");
    {
        let map = &h.state().editor.project.midi.mappings;
        assert_eq!(map.len(), 1, "one control went, the other stayed");
        assert_eq!(
            map[0].key,
            MidiKey::Cc {
                channel: 0,
                controller: 8
            }
        );
    }
    click(&mut h, "Forget Ambient brightness");
    assert!(h.state().editor.project.midi.mappings.is_empty());
}

/// Draws frames until the phone remote's secure door is open, and gives its port.
fn wait_for_secure_door(h: &mut Harness<'static, LumapApp>) -> u16 {
    for _ in 0..500 {
        h.step();
        let door = h.state().editor.remote.as_ref().unwrap().secure_addr();
        if let Some(door) = door {
            settle(h);
            return door.port();
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the secure door never opened");
}

#[test]
fn settings_open_controllers_and_show_launch_takes_a_remote_port() {
    let _settings = settings_guard();
    let dir = config_dir();
    let free = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let settings = crate::settings::Settings {
        midi_port: "no such midi port".into(),
        osc_feedback: "127.0.0.1:1".into(),
        remote_port: free,
        remote_host: " 127.0.0.1 ".into(),
        ..crate::settings::Settings::default()
    };
    let mut a = app(Editor::new(demo_project(), None));
    a.apply_settings(settings);
    assert!(
        a.editor.midi.is_none(),
        "a missing port is logged, not fatal"
    );
    assert_eq!(a.panels.midi_port, "no such midi port");
    assert!(a.editor.feedback.is_some());
    assert!(a.editor.remote.is_some());
    assert_eq!(a.panels.remote_port, free);
    // The network picked for the phone remote's links comes back with the settings.
    assert_eq!(
        a.editor.remote_host,
        Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
    );
    assert!(a
        .editor
        .remote_url()
        .unwrap()
        .starts_with(&format!("http://127.0.0.1:{free}/?token=")));
    a.apply_settings(crate::settings::Settings {
        remote_host: "not an address".into(),
        ..crate::settings::Settings::default()
    });
    assert_eq!(a.editor.remote_host, None, "nonsense means automatic");
    drop(a);

    // A fresh port: Windows keeps the one the dropped app bound busy for a while.
    let fresh = || {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let launch = Launch {
        project: None,
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show: true,
        restart_on_stall: None,
        remote_port: None,
        lab: None,
        resumed: None,
        start_up: false,
    };
    // Another test can take a port between its being found free and being opened here, so one
    // that is gone is no failure: five in a row would be.
    let app = (0..5)
        .map(|_| {
            let launch = Launch {
                remote_port: Some(fresh()),
                ..launch.clone()
            };
            LumapApp::new(
                Editor::new(demo_project(), None),
                &launch,
                monitors(),
                wgpu::TextureFormat::Rgba8Unorm,
            )
        })
        .find(|app| app.editor.remote.is_some())
        .unwrap();
    let bad = Launch {
        remote_port: Some(app.editor.remote.as_ref().unwrap().addr().port()),
        ..launch
    };
    let second = LumapApp::new(
        Editor::new(demo_project(), None),
        &bad,
        monitors(),
        wgpu::TextureFormat::Rgba8Unorm,
    );
    assert!(second.editor.remote.is_none(), "a taken port is logged");
    let _ = dir;
}

#[test]
fn stage_view_selects_drags_and_the_calibration_tools_work() {
    use lumap_core::project::{Overlay, Placement};
    let mut h = harness(Editor::new(demo_project(), None));
    // Nothing placed: the stage still shows the monitors (no crash) and the hint.
    h.key_press(Key::T);
    settle(&mut h);
    assert!(h.state().canvas.is_stage());
    assert!(h.state().canvas.stage_rects.is_empty());
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
        p.outputs[1].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1728,
            y: 0,
        });
    });
    settle(&mut h);
    assert_eq!(h.state().canvas.stage_rects.len(), 2);
    // Click the right output to select it.
    let right = h.state().canvas.stage_rects[1].1;
    click_at(&mut h, right.center());
    settle(&mut h);
    assert_eq!(
        h.state().editor.selection,
        Selection::Output("right".into())
    );
    assert_eq!(h.state().canvas.output.as_deref(), Some("right"));
    // Selecting swaps the inspector, which can resize the stage: measure again.
    let right = h.state().canvas.stage_rects[1].1;
    // Drag it 40 screen points right: the placement moves by 40 / scale desktop pixels.
    let scale = right.width() / 1920.0;
    drag(
        &mut h,
        right.center(),
        right.center() + egui::vec2(40.0, 0.0),
    );
    let p = h
        .state()
        .editor
        .project
        .output("right")
        .unwrap()
        .placement
        .clone()
        .unwrap();
    let expected = (40.0 / scale).round() as i32;
    assert!(
        (p.x - 1728 - expected).abs() <= 2,
        "{} vs {}",
        p.x,
        1728 + expected
    );
    assert!(h.state().canvas.stage_drag.is_none());
    // Click empty space clears the selection.
    click_at(&mut h, egui::pos2(right.max.x + 2.0, right.max.y + 2.0));
    settle(&mut h);
    // Suggest blends from the overlap, through the Setup step's inspector.
    h.state_mut().editor.selection = Selection::None;
    workspace(&mut h, "Rig");
    click(&mut h, "Suggest blends");
    assert!(
        h.state()
            .editor
            .project
            .output("left")
            .unwrap()
            .blend
            .right
            .width
            > 0.0
    );
    // Back to the output view; the test pattern picker and gamma keys on the shown output.
    click(&mut h, "Stage view");
    assert!(!h.state().canvas.is_stage());
    click(&mut h, "Select projector left");
    click(&mut h, "Test pattern");
    click(&mut h, "Crosshair");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        Some(Overlay::Crosshair)
    );
    // The same press takes the grey steps away.
    click(&mut h, "Match the greys");
    click(&mut h, "Match the greys");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        None
    );
    click(&mut h, "Match the greys");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        Some(Overlay::GreySteps)
    );
    let g = h.state().editor.project.output("left").unwrap().blend.gamma;
    h.key_press_modifiers(Modifiers::ALT, Key::CloseBracket);
    settle(&mut h);
    assert!((h.state().editor.project.output("left").unwrap().blend.gamma - g - 0.05).abs() < 1e-9);
    h.key_press_modifiers(Modifiers::ALT, Key::OpenBracket);
    settle(&mut h);
    assert!((h.state().editor.project.output("left").unwrap().blend.gamma - g).abs() < 1e-9);
    click(&mut h, "Test pattern");
    click(&mut h, "Off");
    assert_eq!(
        h.state().editor.project.output("left").unwrap().overlay,
        None
    );
    // Show mode ignores the stage and gamma keys.
    h.state_mut().editor.enter_show_mode();
    h.key_press(Key::T);
    h.key_press_modifiers(Modifiers::ALT, Key::CloseBracket);
    settle(&mut h);
    assert!(!h.state().canvas.is_stage());
    assert!((h.state().editor.project.output("left").unwrap().blend.gamma - g).abs() < 1e-9);
}
