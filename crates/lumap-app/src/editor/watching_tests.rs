#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::Editor;
use lumap_core::camview::CameraView;
use lumap_core::project::{
    demo_project, Brush, CameraKind, CameraRole, CameraSlot, LooksAt, PaintInput, Source,
    SourceKind, Zone,
};
use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
use std::sync::Arc;

const WALL: &str = "Wall Cam (watching test)";
const DESK: &str = "Desk Cam (watching test)";
const SOFA: &str = "Sofa Cam (watching test)";

/// The app with three cameras: the wall's, the desk's and one for the sofa.
fn app() -> LumapApp {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let camera = |name: &str| FakeCamera::solid(name, 64, 36, [40, 40, 40, 255]);
    let rig = FakeRig::new([WALL, DESK, SOFA].map(camera).into());
    app.camera = listed(CameraHub::new(Arc::new(rig)));
    let setup = &mut app.editor.project.camera;
    setup.device = WALL.into();
    setup.draw_device = DESK.into();
    setup.views.push(CameraSlot {
        id: "sofa".into(),
        name: "Sofa".into(),
        kind: CameraKind::Device {
            device: SOFA.into(),
        },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: Some(LooksAt::People),
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    app
}

/// Ticks until `done`.
fn until(app: &mut LumapApp, presence: bool, done: impl Fn(&LumapApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(app) {
        assert!(Instant::now() < deadline);
        app.watch_vision(Instant::now(), presence);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn watches(worker: Option<&Vision>) -> Option<&str> {
    worker.map(Vision::camera)
}

#[test]
fn the_desk_draws_while_the_wall_is_watched() {
    let mut app = app();
    app.editor.project.sources.push(Source {
        id: "ink".into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Hand,
            brush: Brush::Ink,
            color: [1.0; 4],
            size: 12.0,
            fade_seconds: 0.0,
        },
    });
    app.editor.project.camera.zones.push(Zone {
        id: "door".into(),
        points: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
        ],
        sensitivity: 1.0,
    });
    app.room.sync(&mut app.editor, None);
    until(&mut app, false, |a| a.live.desk.is_some());
    assert_eq!(watches(app.live.desk.as_ref()), Some(DESK));
    assert!(app.vision.is_none(), "nobody asks the wall for anything");
    // A zone's meter is on screen: that is the wall's, whatever the desk does.
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.vision.is_none() {
        assert!(Instant::now() < deadline);
        app.panels.camera_meters = true;
        app.watch_vision(Instant::now(), false);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(watches(app.vision.as_ref()), Some(WALL));
    assert_eq!(watches(app.live.desk.as_ref()), Some(DESK));
}

#[test]
fn presence_is_read_where_the_people_are() {
    let mut app = app();
    until(&mut app, true, |a| a.live.people.is_some());
    assert_eq!(watches(app.live.people.as_ref()), Some(SOFA));
    assert!(app.vision.is_none() && app.live.desk.is_none());

    // With nobody's camera for the people, the wall's camera says it.
    app.editor.project.camera.views.clear();
    until(&mut app, true, |a| a.vision.is_some());
    assert_eq!(watches(app.vision.as_ref()), Some(WALL));
    assert!(app.live.people.is_none());

    // Nobody asks any more: no worker is left.
    app.watch_vision(Instant::now(), false);
    assert!(app.vision.is_none());
}

#[test]
fn the_role_main_decides_which_camera_is_the_shows() {
    let mut app = app();
    let setup = &mut app.editor.project.camera;
    setup.views[0].role = CameraRole::Main;
    setup.views[0].looks_at = None;
    assert_eq!(app.camera_device().as_deref(), Some(SOFA));
    until(&mut app, true, |a| a.vision.is_some());
    assert_eq!(watches(app.vision.as_ref()), Some(SOFA));
}

/// Two answers to "which is the show's camera" had one camera scanned and another watched.
#[test]
fn nothing_reads_the_chosen_device_past_the_camera_with_the_role() {
    fn look(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "ui_tests" {
                    look(&path, found);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || name.ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            let reads = code
                .lines()
                .filter(|l| l.contains("project.camera.device") && !l.contains("clone_from("));
            found.extend(reads.map(|l| format!("{name}: {}", l.trim())));
        }
    }
    let mut found = Vec::new();
    look(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/editor"),
        &mut found,
    );
    // The lab writes the chosen device down as it is, beside the slots.
    found.retain(|l| !l.starts_with("rig.rs: device:"));
    assert!(found.is_empty(), "ask `main_camera` instead: {found:#?}");
}
