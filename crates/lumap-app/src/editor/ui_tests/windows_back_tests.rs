//! The line that offers a show's shared windows again, through the real app. The windows are
//! fakes: nothing on this computer is listed or shared.

use super::*;
use egui_kittest::kittest::NodeT;
use lumap_control::lab::{LabRequest, Reply};
use lumap_sources::live_input::camera;
use lumap_sources::live_input::screens::{
    FakeScreenBackend, ScreenRuntime, ScreenTarget, WindowEntry,
};
use std::sync::Arc;

const FILM: &str = "My private film - VLC";

type Ui = Harness<'static, LumapApp>;

struct Rig {
    h: Ui,
    fake: Arc<FakeScreenBackend>,
    /// The source on the wall.
    id: String,
    _dir: tempfile::TempDir,
}

fn vlc(hwnd: u64, title: &str) -> WindowEntry {
    FakeScreenBackend::sample_window(hwnd, 100, "vlc.exe", title)
}

/// A show with a window on its wall, saved here and opened again on the computer whose settings
/// are in the folder `computer`, with the windows listed.
fn rig(computer: &str, windows: Vec<WindowEntry>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("party.lumap.toml");
    std::fs::write(&show, demo_project().to_toml().unwrap()).unwrap();
    let fake = Arc::new(FakeScreenBackend::new(vec![vlc(10, FILM)], vec![]));
    let open = |computer: &str| {
        let own = Some(dir.path().join(computer));
        let mut e = Editor::open_in(&show, camera::backend(), own).unwrap();
        let screens = Arc::<FakeScreenBackend>::clone(&fake);
        let (sources, _) = lumap_sources::SourceSet::open_with_screens(
            &e.project,
            dir.path(),
            &camera::backend(),
            &ScreenRuntime::new(screens),
        );
        e.sources = sources;
        e
    };
    let mut first = open("here");
    let on = [first.project.surfaces[0].id.clone()];
    let film = ScreenTarget::Window { hwnd: 10, pid: 100 };
    let id = first
        .put_screen_on_surfaces(film, "", &on, &[], None)
        .unwrap();
    first.save().unwrap();
    drop(first);
    // Not the list of before, so what comes next is a new one.
    fake.set_windows(vec![]);
    let mut h = harness(open(computer));
    fake.set_windows(windows);
    settle(&mut h);
    Rig {
        h,
        fake,
        id,
        _dir: dir,
    }
}

fn shown(rig: &Rig) -> bool {
    rig.h.state().editor.screen_info(&rig.id).target.is_some()
}

#[test]
fn a_shared_window_is_named_when_the_show_opens_and_one_press_shows_it() {
    let _settings = settings_guard();
    let mut r = rig("here", vec![vlc(10, FILM)]);
    r.h.get_by_label("This show had a window on the wall.");
    r.h.get_by_label(FILM);
    assert!(!shown(&r), "it started by itself");
    r.h.get_by_label("Show it again").click();
    settle(&mut r.h);
    assert!(shown(&r));
    assert!(r.h.query_by_label("Show it again").is_none());
    assert!(r.h.query_by_label(FILM).is_none());
}

#[test]
fn two_windows_of_the_program_are_chosen_between_and_a_closed_one_is_said_to_be() {
    let _settings = settings_guard();
    let mut r = rig("here", vec![vlc(10, FILM), vlc(11, "Another film")]);
    let show = r.h.get_by_label("Show it again");
    assert!(show.accesskit_node().is_disabled());
    r.h.get_by_label("Choose which: Vlc").click();
    settle(&mut r.h);
    assert!(r.h.state().editor.screens.picker.open);
    r.h.state_mut().editor.close_screen_picker();

    r.fake.set_windows(vec![]);
    settle(&mut r.h);
    r.h.get_by_label("Choose another: Vlc");
    assert!(!shown(&r));
}

#[test]
fn a_show_somebody_sent_offers_only_the_choice_and_can_be_left_off() {
    let _settings = settings_guard();
    let mut r = rig("another computer", vec![vlc(10, FILM)]);
    assert!(r.h.query_by_label("Show it again").is_none());
    assert!(r.h.query_by_label(FILM).is_none());
    r.h.get_by_label("Choose its window: Vlc").click();
    settle(&mut r.h);
    assert!(r.h.state().editor.screens.picker.open && !shown(&r));
    r.h.state_mut().editor.close_screen_picker();
    settle(&mut r.h);
    r.h.get_by_label("Leave it off").click();
    settle(&mut r.h);
    assert!(r.h.query_by_label("Leave it off").is_none());
    assert!(!shown(&r));
}

#[test]
fn the_lab_is_told_no_title_and_gets_no_picture_of_one() {
    let _settings = settings_guard();
    let mut r = rig("here", vec![vlc(10, FILM)]);
    r.h.state_mut().editor.cover_screens.cover_all = true;
    let tree = r.h.state_mut().lab.submit(LabRequest::UiTree);
    let picture = r.h.state_mut().lab.submit(LabRequest::Ui);
    r.h.run_steps(8);
    r.h.get_by_label(FILM);
    match tree.try_recv().unwrap() {
        Reply::Json(said) => {
            let said = said.to_string();
            assert!(said.contains("Show it again") && !said.contains("private film"));
        }
        other => panic!("{other:?}"),
    }
    match picture.try_recv().unwrap() {
        Reply::Error(409, why) => assert!(why.contains("windows open"), "{why}"),
        other => panic!("{other:?}"),
    }
}
