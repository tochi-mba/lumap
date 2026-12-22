//! What a live show does when something goes wrong in front of people: an unplugged projector
//! and an error are said on the live console, and saving asks nothing.

#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::Placement;
use std::io::Write as _;

fn display(name: &str, x: i32) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    }
}

#[test]
fn an_unplugged_projector_is_said_on_the_live_console_and_so_is_its_return() {
    let mut h = harness(Editor::new(demo_project(), None));
    let both = vec![display("D1", 0), display("D2", 1920)];
    {
        let app = h.state_mut();
        app.monitors.clone_from(&both);
        app.editor.project.output_mut("left").unwrap().placement = Some(Placement {
            monitor: "D2".into(),
            x: 1920,
            y: 0,
        });
        app.editor.show_mode = true;
        app.editor.open_outputs = vec!["left".into()];
        app.take_displays(vec![display("D1", 0)]);
    }
    settle(&mut h);
    assert!(h.query_by_label("Projector: unplugged").is_some());
    assert!(h.query_by_label("Monitor left: unplugged").is_some());
    assert!(h.query_by_label("Projector left is unplugged.").is_some());
    assert!(h.query_by_label("Monitor right").is_some());
    assert!(h.query_by_label_contains("0 projector windows").is_some());
    assert!(h
        .query_by_label_contains("Plug it back in: the picture returns by itself")
        .is_some());
    // Back again: its window moves there, and the status says so.
    h.state_mut().take_displays(both);
    assert_eq!(
        h.state().editor.status,
        "The display of projector left is back, and its picture with it."
    );
    settle(&mut h);
    assert!(h.query_by_label("Projector: unplugged").is_none());
    assert!(h.query_by_label_contains("1 projector window ").is_some());
}

#[test]
fn one_line_says_what_is_on_the_wall_in_every_workspace() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.project.blackout = true;
    for ws in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
        workspace(&mut h, ws);
        assert!(
            h.query_by_label("Nothing is on the wall.").is_some(),
            "in {ws}"
        );
        assert!(h.query_by_label("No projector window is open.").is_some());
    }
    // The phone is told the same.
    assert_eq!(
        h.state().editor.stage.says.whole(),
        "Nothing is on the wall. No projector window is open."
    );
}

#[test]
fn an_error_during_a_show_is_seen_and_dismissed() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.show_mode = true;
    h.state_mut().panels.error = Some("The disk is full.".into());
    settle(&mut h);
    assert!(h.query_by_label("The disk is full.").is_some());
    click(&mut h, "Dismiss");
    assert!(h.query_by_label("The disk is full.").is_none());
    assert_eq!(h.state().panels.error, None);
}

#[test]
fn saving_a_live_show_that_has_no_file_asks_nothing() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let last = dir.path().join("last.lumap.toml");
    demo_project().save(&last).unwrap();
    let mut project = demo_project();
    project.name = "Friday".into();
    project.save(&dir.path().join("Friday.lumap.toml")).unwrap();
    let mut h = harness(Editor::new(project, None));
    h.state_mut().settings.recent = vec![last];
    h.state_mut().editor.show_mode = true;
    h.state_mut().save();
    let path = h.state().editor.path.clone().unwrap();
    assert_eq!(path, dir.path().join("Friday 2.lumap.toml"));
    assert!(path.is_file());
    assert!(h.state().editor.show_mode && !h.state().editor.dirty);
    h.state_mut().settings.recent.clear();
    h.state().settings.save();
}

/// `key` held: it goes down once and then repeats `times` times, as a keyboard sends it.
pub(super) fn hold_key(h: &mut Harness<'static, LumapApp>, key: Key, times: usize) {
    h.key_down(key);
    h.run_steps(1);
    for _ in 0..times {
        h.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.key_up(key);
    h.run_steps(1);
}

/// Waits out the time in which `B` does not bring the light back, which is real time.
pub(super) fn later(h: &mut Harness<'static, LumapApp>) {
    std::thread::sleep(std::time::Duration::from_millis(400));
    h.run_steps(1);
}

/// A live show of three cues with no GO guard, so only the key's own rule holds a GO back.
fn live_with_three_cues() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    {
        let e = &mut h.state_mut().editor;
        e.project.cues.clear();
        e.store_cue("one", 0.0);
        e.store_cue("two", 0.0);
        e.store_cue("three", 0.0);
        e.project.go_guard = 0.0;
        e.show_mode = true;
    }
    settle(&mut h);
    h
}

#[test]
fn blackout_and_go_work_in_a_live_show_with_the_help_sheet_open() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    h.key_press(Key::F1);
    settle(&mut h);
    assert!(h.state().panels.help);

    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout, "B blacks the wall");
    assert!(h
        .query_by_label("Press B to bring the light back.")
        .is_some());
    assert!(h.state().panels.help, "and the sheet stays open");
    later(&mut h);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout, "B again brings it back");

    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(h.state().editor.cues.current, Some(0), "GO goes");
    assert!(h.state().panels.help && h.state().editor.show_mode);
}

#[test]
fn blackout_works_in_a_live_show_with_a_question_open_and_does_not_answer_it() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    h.state_mut().panels.live_close_open = true;
    settle(&mut h);
    assert!(h.query_by_label("A show is running").is_some());
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    assert!(
        h.state().panels.live_close_open,
        "the question still stands"
    );
    assert!(h.state().editor.show_mode && !h.state().close_confirmed);
}

#[test]
fn blackout_works_live_while_a_button_or_a_number_box_has_the_keyboard() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    h.get_by_label("Unlock editor").focus();
    settle(&mut h);
    assert!(h.ctx.egui_wants_keyboard_input());
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout, "a focused button");

    later(&mut h);
    // The number beside a slider is a box once it is clicked.
    let master = h.state().editor.project.master;
    let number = h
        .query_all_by_role_and_label(Role::SpinButton, "Master")
        .next()
        .map(|n| n.rect().center())
        .unwrap();
    click_at(&mut h, number);
    assert!(h.ctx.egui_wants_keyboard_input());
    h.event(egui::Event::Text("b".into()));
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout, "a number box");
    assert_eq!(h.state().editor.project.master, master);
}

/// Presses `B` on a lit wall with the control `find` picks holding the keyboard.
fn darkens_with_focus_on(
    h: &mut Harness<'static, LumapApp>,
    what: &str,
    find: impl Fn(&Harness<'static, LumapApp>),
) {
    h.state_mut().editor.project.blackout = false;
    settle(h);
    find(h);
    settle(h);
    assert!(h.ctx.egui_wants_keyboard_input(), "{what} has the keyboard");
    assert!(!h.state().editor.project.blackout);
    h.key_press(Key::B);
    settle(h);
    assert!(h.state().editor.project.blackout, "{what}");
}

#[test]
fn blackout_darkens_live_whichever_kind_of_control_has_the_keyboard() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    darkens_with_focus_on(&mut h, "a button", |h| {
        h.get_by_label("Unlock editor").focus();
    });
    for (what, role) in [
        ("a slider", Role::Slider),
        ("a combo box", Role::ComboBox),
        ("a number", Role::SpinButton),
    ] {
        darkens_with_focus_on(&mut h, what, |h| {
            h.query_all_by_role(role).next().unwrap().focus();
        });
    }
    // The console's switches are buttons; its one real checkbox is in this question.
    h.state_mut().panels.live_close_open = true;
    settle(&mut h);
    darkens_with_focus_on(&mut h, "a checkbox", |h| {
        h.query_all_by_role(Role::CheckBox).next().unwrap().focus();
    });
    assert!(h.state().panels.live_close_open);
}

#[test]
fn an_escape_that_closes_a_menu_takes_no_other_key_of_its_frame_with_it() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    egui::Popup::open_id(&h.ctx, egui::Id::unique("a menu of this test"));
    // Straight into the input: queued events get a frame each.
    for key in [Key::Escape, Key::B, Key::Space] {
        h.input_mut().events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    h.step();
    assert!(h.state().editor.project.blackout, "B");
    assert_eq!(h.state().editor.cues.current, Some(0), "GO");
}

/// Has windows of their own drawn as Windows draws them, and gives each of them a `B`. The
/// window that is drawn around them hears nothing.
fn other_windows_hear_b() -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
        let id = viewport.ids.this;
        let b = |pressed| egui::Event::Key {
            key: Key::B,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut raw = egui::RawInput {
            viewport_id: id,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events: vec![b(true), b(false)],
            ..egui::RawInput::default()
        };
        let info = egui::ViewportInfo {
            parent: Some(viewport.ids.parent),
            native_pixels_per_point: Some(1.0),
            ..egui::ViewportInfo::default()
        };
        raw.viewports.insert(id, info);
        let mut out = ctx.run_ui(raw, |ui| (viewport.viewport_ui_cb)(ui));
        out.textures_delta.clear();
    });
    ctx
}

#[test]
fn a_projector_window_in_front_hears_blackout() {
    let ctx = other_windows_hear_b();
    let mut editor = Editor::new(demo_project(), None);
    editor.show_mode = true;
    editor.open_outputs = vec!["left".into()];
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::editor::outputs::show_output_windows(
            ui.ctx(),
            &mut editor,
            &monitors(),
            wgpu::TextureFormat::Rgba8Unorm,
            &mut std::collections::HashMap::new(),
            false,
            0,
        );
    });
    out.textures_delta.clear();
    assert!(editor.project.blackout);
}

#[test]
fn the_practice_wall_in_a_window_of_its_own_hears_blackout_in_a_live_show() {
    use crate::settings::{WallSimHost, WallSimSettings};
    let _settings = settings_guard();
    for live in [true, false] {
        let ctx = other_windows_hear_b();
        let mut app = app(Editor::new(demo_project(), None));
        app.editor.show_mode = live;
        app.wall_sim.open = true;
        app.settings.wall_sim = WallSimSettings {
            host: WallSimHost::DetachedViewport,
            ..WallSimSettings::default()
        };
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut actions = crate::editor::panels::Actions::default();
            app.show_wall_sim(ui.ctx(), std::time::Instant::now(), &mut actions);
        });
        out.textures_delta.clear();
        assert_eq!(app.editor.project.blackout, live);
    }
}

#[test]
fn blackout_go_and_escape_work_in_a_show_started_while_the_start_page_was_up() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.store_cue("one", 0.0);
    h.state_mut().panels.home = true;
    settle(&mut h);
    // As a phone's Go live does it.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    h.key_press(Key::Space);
    settle(&mut h);
    assert_eq!(h.state().editor.cues.current, Some(0));
    h.key_press(Key::Escape);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().editor.show_mode, "Escape twice leaves");
}

#[test]
fn a_dialog_holds_blackout_and_go_while_the_show_is_not_live() {
    // The rule is the live show's: while a show is being made, a dialog keeps every key.
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    h.state_mut().editor.show_mode = false;
    workspace(&mut h, "Perform");
    h.state_mut().panels.help = true;
    settle(&mut h);
    h.key_press(Key::B);
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert_eq!(h.state().editor.cues.current, None);
}

#[test]
fn a_held_key_blacks_out_once_goes_once_and_cannot_leave_the_show() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    // Two seconds of a held B at a keyboard's usual 30 repeats a second.
    hold_key(&mut h, Key::B, 60);
    assert!(
        h.state().editor.project.blackout,
        "one change, not a strobe"
    );
    later(&mut h);
    // A long press that lifts stays lit. Few repeats: after a second and a half of real time a
    // press still held darkens again (`blackout_key.rs` tests that with times of its own).
    hold_key(&mut h, Key::B, 5);
    assert!(!h.state().editor.project.blackout);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout, "a fresh press, at once");

    hold_key(&mut h, Key::Space, 40);
    assert_eq!(h.state().editor.cues.current, Some(0), "one GO");

    // A held Escape is one press: it arms, and never is the second press that leaves.
    hold_key(&mut h, Key::Escape, 40);
    assert!(h.state().editor.show_mode);
    assert!(h.state().editor.escape_armed.is_some());
}

#[test]
fn a_held_f10_opens_the_check_and_does_not_go_live() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    hold_key(&mut h, Key::F10, 20);
    assert!(h.state().panels.golive);
    assert!(!h.state().editor.show_mode);
}

#[test]
fn osc_and_the_phone_black_the_wall_out_with_the_help_sheet_open() {
    let _settings = settings_guard();
    let mut h = live_with_three_cues();
    h.state_mut().panels.help = true;
    settle(&mut h);
    let osc = lumap_control::OscServer::bind("127.0.0.1:0").unwrap();
    let to = osc.local_addr();
    h.state_mut().editor.osc = Some(osc);
    // `/show/blackout` with one float, as a desk sends it.
    let packet = |on: f32| {
        let mut bytes = b"/show/blackout\0\0,f\0\0".to_vec();
        bytes.extend(on.to_be_bytes());
        bytes
    };
    let desk = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    for on in [true, false] {
        desk.send_to(&packet(f32::from(u8::from(on))), to).unwrap();
        for _ in 0..100 {
            h.run_steps(1);
            if h.state().editor.project.blackout == on {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(h.state().editor.project.blackout, on, "OSC");
    }

    let remote = lumap_control::web::RemoteServer::bind(0).unwrap();
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], remote.addr().port()));
    let token = remote.token().to_string();
    h.state_mut().editor.remote = Some(remote);
    let mut phone = std::net::TcpStream::connect(to).unwrap();
    let body = r#"{"address":"/show/blackout","value":true}"#;
    write!(
        phone,
        "POST /api/param HTTP/1.1\r\nHost: {to}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    for _ in 0..100 {
        h.run_steps(1);
        if h.state().editor.project.blackout {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(h.state().editor.project.blackout, "the phone");
    assert!(h.state().panels.help);
}

#[test]
fn b_in_a_text_box_is_a_letter_and_not_a_blackout() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    h.get_by_role_and_label(Role::TextInput, "Name").focus();
    settle(&mut h);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
}

#[test]
fn a_new_show_starts_with_a_go_guard_and_an_opened_one_keeps_its_own() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    assert_eq!(h.state().editor.project.go_guard, 0.0, "as its file has it");
    h.state_mut().request(Pending::New);
    settle(&mut h);
    assert_eq!(h.state().editor.pending, None, "nothing unsaved to ask of");
    assert_eq!(h.state().editor.project.go_guard, 0.3);
    // The show lumap starts with is a new one too.
    let first = crate::editor::untitled_show();
    assert_eq!(first.project.go_guard, 0.3);
}
