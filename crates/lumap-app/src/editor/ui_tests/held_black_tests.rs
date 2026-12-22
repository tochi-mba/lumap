//! lumap stopped in a live show or a Blackout: the next start is dark until a person lifts it.

use super::*;
use crate::editor::held_black::{KEEP, LIGHT};
use crate::recover::now_unix_secs;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_session::held_black::{closed_by_hand, Keeper, Mark, FILE, NOT_KEPT, OLD};
use std::path::Path;

/// Leaves the mark a lumap that stopped `ago` seconds ago left.
fn stopped(mark: &Path, why: &str, ago: u64) {
    let at = now_unix_secs() - ago;
    std::fs::write(mark, format!("why = \"{why}\"\nat = {at}\n")).unwrap();
}

/// lumap as it starts with the computer, on a saved show, up to its first frame: the same calls
/// `editor::run` makes. `start_up` false is a start by hand.
fn start(dir: &Path, start_up: bool) -> LumapApp {
    let path = dir.join("room.lumap.toml");
    demo_project().save(&path).unwrap();
    let launch = Launch {
        project: Some(path.clone()),
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show: start_up,
        restart_on_stall: None,
        remote_port: None,
        lab: None,
        resumed: None,
        start_up,
    };
    let mut app = LumapApp::new(
        Editor::open(&path).unwrap(),
        &launch,
        monitors(),
        wgpu::TextureFormat::Rgba8Unorm,
    );
    app.wake_in_the_dark(Some(dir.join(FILE)), None);
    app
}

fn run(app: LumapApp) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    settle(&mut h);
    h
}

fn is_black(app: &mut LumapApp) -> bool {
    let scene = app.editor.output_scene("left").unwrap();
    scene.post.blackout && scene.draws.is_empty()
}

#[test]
fn a_blackout_held_through_a_restart_is_dark_from_the_first_frame_until_b() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join(FILE);
    stopped(&mark, "blackout", 60);
    let mut app = start(dir.path(), true);
    assert!(app.editor.show_mode, "it starts live");
    assert!(is_black(&mut app), "before any frame is drawn");
    let mut h = run(app);
    assert!(h
        .query_by_label(
            "Blackout was on when lumap stopped 1 minute ago, so the wall is still black. Press \
             B to bring the light back."
        )
        .is_some());
    // What a desk or a phone sends.
    let off = ParamPatch {
        address: ParamAddress::parse("/show/blackout").unwrap(),
        value: ParamValue::Bool(false),
    };
    assert!(!h.state_mut().editor.handle_control(&off, 1.0));
    settle(&mut h);
    assert!(is_black(h.state_mut()));
    assert!(Mark::read(&mark).is_some(), "stopped again now: dark again");

    // `B` does not lift in the first 0.3 s after the wall went dark.
    std::thread::sleep(std::time::Duration::from_millis(400));
    h.run_steps(1);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(!is_black(h.state_mut()), "a person's B");
    assert!(h.query_by_label(LIGHT).is_none(), "and the line goes");
}

#[test]
fn a_live_show_leaves_a_mark_and_closing_by_hand_takes_it_away() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join(FILE);
    let mut h = run(start(dir.path(), true));
    assert!(!is_black(h.state_mut()), "nothing stopped: it starts lit");
    assert!(h.query_by_label(LIGHT).is_none());
    assert!(Mark::read(&mark).is_some());
    // The computer goes down here: nobody closes lumap.
    drop(h);
    let mut again = start(dir.path(), true);
    assert!(is_black(&mut again));
    drop(again);
    closed_by_hand(Some(&mark));
    assert!(!is_black(&mut start(dir.path(), true)));
}

#[test]
fn a_black_of_days_ago_asks_and_stays_black_meanwhile() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    stopped(&dir.path().join(FILE), "show", 3 * OLD);
    let mut app = start(dir.path(), false);
    // The start page does not hear B, so its line names the button.
    app.panels.home = true;
    let mut h = run(app);
    assert!(h
        .query_by_label(
            "The show was running when lumap stopped 3 days ago, so the wall is black. Keep it \
             black, or bring the light back?"
        )
        .is_some());
    assert!(is_black(h.state_mut()));
    h.get_by_label(KEEP).click();
    settle(&mut h);
    assert!(is_black(h.state_mut()));
    assert!(h.query_by_label(KEEP).is_none());
    assert!(h
        .query_by_label_contains("Press the button to bring the light back.")
        .is_some());
    h.get_by_label(LIGHT).click();
    settle(&mut h);
    assert!(!is_black(h.state_mut()));
    assert!(!h.state().editor.project.blackout);
}

/// What the window's X does, and what another program that asks for a close does: lumap is told
/// the same of both.
fn asked_to_close(h: &mut Harness<'static, LumapApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    settle(h);
}

#[test]
fn only_a_close_a_person_answered_for_takes_the_mark_of_a_live_show_away() {
    let _settings = settings_guard();
    let path = crate::settings::settings_path().unwrap();
    crate::settings::Settings::default().save_to(&path).unwrap();
    let live = || {
        let mut h = harness(Editor::new(demo_project(), None));
        assert!(h.state().nothing_owed.get(), "nothing is on");
        h.state_mut().editor.enter_show_mode();
        settle(&mut h);
        assert!(!h.state().nothing_owed.get());
        h
    };
    // Asked twice, which ends the show, with no answer to lumap's question.
    let mut h = live();
    asked_to_close(&mut h);
    assert!(h.state().panels.live_close_open);
    asked_to_close(&mut h);
    assert!(!h.state().panels.live_close_open, "it closes");
    assert!(!h.state().nothing_owed.get(), "and the mark stays");

    let mut h = live();
    asked_to_close(&mut h);
    click(&mut h, "Stop show & close");
    assert!(h.state().close_confirmed);
    assert!(h.state().nothing_owed.get());
}

#[test]
fn a_mark_that_cannot_be_written_is_said_on_the_laptop() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut app = start(dir.path(), true);
    // A file where the settings folder should be.
    let folder = dir.path().join("settings");
    std::fs::write(&folder, "").unwrap();
    app.black_mark = Keeper::new(Some(folder.join(FILE)), None);
    let h = run(app);
    assert!(h.query_by_label(NOT_KEPT).is_some());
}
