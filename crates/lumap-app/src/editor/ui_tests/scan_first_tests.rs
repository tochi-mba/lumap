//! *Scan the room* comes first: on screen without scrolling on a fresh show, one click from the
//! Studio, and through the camera that sees the projector's light largest.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera::{CHECK_AND_FINE_TUNE, MORE};
use crate::editor::panels::steps::sees::SKIP;
use crate::editor::panels::Actions;
use crate::editor::scan::Kind;
use crate::editor::window_size::SMALLEST;
use crate::editor::Editor;
use egui_kittest::kittest::{NodeT, Queryable};
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot, WifiCamProtocol};
use lumap_sources::camera_hub::CameraStatus;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig, FrameFn};
use lumap_sources::Frame;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SCAN: &str = "Scan the room";
/// The height of a laptop's window.
const LAPTOP: f32 = 860.0;

/// A show with one projector and nothing scanned, on Rig, with a camera called `name`, or none.
fn fresh(name: Option<&str>) -> Harness<'static, LumapApp> {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.outputs.truncate(1);
    let cameras = name.map(|n| FakeCamera::solid(n, 64, 36, [40, 40, 40, 255]));
    on_rig(editor, cameras.into_iter().collect(), [1400.0, LAPTOP])
}

/// `editor` on Rig in a window of `size`, with `cameras`. A scan does not check them first.
fn on_rig(editor: Editor, cameras: Vec<FakeCamera>, size: [f32; 2]) -> Harness<'static, LumapApp> {
    let mut app = app(editor);
    app.camera = listed(CameraHub::new(Arc::new(FakeRig::new(cameras)) as Arc<_>));
    app.settings.prove_camera = false;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::from(size))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Rig");
    h.run_steps(3);
    h
}

fn scan_left(h: &mut Harness<'static, LumapApp>) {
    let actions = Actions {
        scan: Some((Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    h.run_steps(3);
}

#[test]
fn the_scan_button_is_on_screen_on_a_fresh_show_and_stands_over_the_other_controls() {
    let _settings = settings_guard();
    let h = fresh(Some("Camera of a fresh show (ui test)"));
    let button = h.get_by_label(SCAN).rect();
    // The status bar takes the last points of the window.
    assert!(button.bottom() < LAPTOP - 40.0, "{button:?}");
    assert!(!h.get_by_label(SCAN).accesskit_node().is_disabled());
    for below in [
        "Refresh",
        "Look through it",
        "Check what the camera sees",
        MORE,
    ] {
        let at = h.get_by_label(below).rect();
        assert!(at.top() > button.bottom(), "{below}: {at:?}");
    }
    assert!(h.query_by_label("Keep the camera open").is_none(), "folded");
}

#[test]
fn a_scan_starts_with_one_click_from_the_studio() {
    let _settings = settings_guard();
    let mut h = fresh(Some("Camera for one click (ui test)"));
    click(&mut h, CHECK_AND_FINE_TUNE);
    assert!(h.state().panels.scan_sheet);
    assert!(h.query_all_by_label_contains("Step 0").next().is_none());
    click(&mut h, "Start Quick Scan");
    assert!(h.state().scan_session().is_some());
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
}

#[test]
fn without_a_camera_the_button_is_there_and_waits_for_one() {
    let _settings = settings_guard();
    let h = fresh(None);
    assert!(h.get_by_label(SCAN).accesskit_node().is_disabled());
    assert!(h.query_by_label("Look for cameras again").is_some());
}

#[test]
fn the_scan_button_is_on_screen_in_the_smallest_window_and_with_many_projectors() {
    let _settings = settings_guard();
    let grey = |name: &str| vec![FakeCamera::solid(name, 64, 36, [40, 40, 40, 255])];
    // The demo has two projectors: their cards alone fill the smallest window.
    let small = on_rig(
        Editor::new(demo_project(), None),
        grey("Camera of a small window (ui test)"),
        SMALLEST,
    );
    let mut editor = Editor::new(demo_project(), None);
    for n in 0..6 {
        let mut more = editor.project.outputs[0].clone();
        more.id = format!("more-{n}");
        editor.project.outputs.push(more);
    }
    let many = on_rig(
        editor,
        grey("Camera of many projectors (ui test)"),
        [1400.0, LAPTOP],
    );
    for (h, height) in [(&small, SMALLEST[1]), (&many, LAPTOP)] {
        let button = h.get_by_label(SCAN).rect();
        assert!(button.top() >= 0.0, "{button:?}");
        assert!(button.bottom() < height - 40.0, "{button:?}");
        assert!(
            h.query_by_label_contains("about a minute with a webcam")
                .is_some(),
            "how long it takes stands under it"
        );
    }
}

/// What is on the wall, for the cameras to see.
type Wall = Arc<Mutex<Option<Arc<Frame>>>>;

/// A camera called `name` whose picture the projector's light fills for `share` of its sides.
fn sees_wall(name: &str, share: f64, wall: &Wall) -> FakeCamera {
    let wall = Arc::clone(wall);
    let (w, h) = (384u32, 216u32);
    let size = [w, h].map(|side| (f64::from(side) * share) as u32);
    let from = [(w - size[0]) / 2, (h - size[1]) / 2];
    let frames: FrameFn = Arc::new(move |_| {
        let wall = wall.lock().unwrap().clone();
        Frame::from_fn(w, h, |x, y| {
            let at = [x.wrapping_sub(from[0]), y.wrapping_sub(from[1])];
            let lit = at[0] < size[0] && at[1] < size[1];
            let v = wall.as_ref().filter(|_| lit).map_or(0, |f| {
                let (px, py) = (at[0] * f.width / size[0], at[1] * f.height / size[1]);
                f.rgba[((py * f.width + px) * 4) as usize]
            });
            let v = 20 + (f64::from(v) * 0.7) as u8;
            [v, v, v, 255]
        })
    });
    FakeCamera::new(vec![CameraInfo::new(name, name)], 20, frames)
}

/// Two cameras on the demo's wall, the one that sees it small first in the list.
fn two_cameras(small: &str, large: &str) -> (Harness<'static, LumapApp>, Wall) {
    let wall = Wall::default();
    let cameras = vec![sees_wall(small, 0.5, &wall), sees_wall(large, 0.85, &wall)];
    let size = [1400.0, LAPTOP];
    let mut ed = Editor::new(demo_project(), None);
    ed.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    let mut h = on_rig(ed, cameras, size);
    h.state_mut().settings.prove_camera = true;
    h.run_steps(2);
    (h, wall)
}

/// Runs lumap in real time, its wall seen by the cameras, until the scan that waited starts and
/// its sheet is up.
fn until_scanning(h: &mut Harness<'static, LumapApp>, wall: &Wall) {
    let asked = Instant::now();
    while h.state().scan_session().is_none() {
        assert!(asked.elapsed() < Duration::from_secs(90), "it never came");
        let ask = &h.state().panels.sees.ask;
        assert!(ask.is_none(), "a camera did not see the wall: {ask:?}");
        let shown = h.state().editor.scan_pattern.as_ref();
        *wall.lock().unwrap() = shown.map(|(_, frame)| Arc::clone(frame));
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    // The scan starts at the end of a frame: the next one draws its sheet.
    settle(h);
}

#[test]
fn a_scan_picks_the_camera_that_sees_the_light_largest_and_says_why() {
    let _settings = settings_guard();
    let (small, large) = ("Sees it small (ui test)", "Sees it large (ui test)");
    let (mut h, wall) = two_cameras(small, large);
    let line = "You have 2 cameras and have not chosen one. The scan starts by looking through \
                each, and uses the one that sees the projector's light largest.";
    assert!(h.query_by_label(line).is_some());
    scan_left(&mut h);
    let comparing = "It looks through your 2 cameras at once. The one that sees the light \
                     largest is used for the scan.";
    assert!(
        h.query_by_label(comparing).is_some(),
        "it says what it does"
    );
    until_scanning(&mut h, &wall);
    assert_eq!(h.state().editor.project.camera.main_camera(), large);
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
    workspace(&mut h, "Rig");
    h.run_steps(3);
    let why = format!(
        "The scan uses {large}: of your cameras it sees the projector's light largest. You can \
         choose another below."
    );
    assert!(h.query_by_label(&why).is_some());
}

#[test]
fn a_camera_somebody_chose_stays_the_one_for_the_scan() {
    let _settings = settings_guard();
    let (small, large) = ("Chosen, small (ui test)", "Not chosen, large (ui test)");
    let (mut h, wall) = two_cameras(small, large);
    h.state_mut().editor.project.camera.device = small.into();
    h.run_steps(2);
    assert!(h.query_by_label_contains("have not chosen one").is_none());
    scan_left(&mut h);
    assert!(h.query_by_label_contains("cameras at once").is_none());
    assert_eq!(h.state().camera.status_for(large), CameraStatus::Off);
    until_scanning(&mut h, &wall);
    assert_eq!(h.state().editor.project.camera.main_camera(), small);
}

#[test]
fn comparing_cameras_never_opens_a_network_camera_the_show_names() {
    let _settings = settings_guard();
    let (mut h, _wall) = two_cameras("First of two (ui test)", "Second of two (ui test)");
    let slot = CameraSlot {
        id: "theirs".into(),
        name: "Somebody's camera".into(),
        kind: CameraKind::WifiCam {
            url: "rtsp://192.0.2.7:554/live".into(),
            protocol: WifiCamProtocol::ViidureRtsp,
            adapter: None,
            wakeup_url: None,
            username: None,
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    };
    let key = slot.hub_key();
    h.state_mut().editor.project.camera.views.push(slot);
    scan_left(&mut h);
    assert!(h.query_by_label(SKIP).is_some(), "the check runs");
    h.run_steps(20);
    assert_eq!(h.state().camera.status_for(&key), CameraStatus::Off);
    let two = "It looks through your 2 cameras at once";
    assert!(h.query_by_label_contains(two).is_some());
    h.state_mut().stop_sight();
}

#[test]
fn without_the_check_the_card_says_the_first_camera_is_used() {
    let _settings = settings_guard();
    let first = "First in the list (ui test)";
    let (mut h, _wall) = two_cameras(first, "Second in the list (ui test)");
    h.state_mut().settings.prove_camera = false;
    h.run_steps(2);
    let said = format!("so the scan uses {first}, the first in the list");
    assert!(h.query_by_label_contains(&said).is_some());
}
