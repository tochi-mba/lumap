use super::*;
use lumap_core::project::demo_project;

/// The source a room effect put on `projector` shows, when that fills its frame.
fn snow_on(editor: &Editor, projector: &str) -> Option<String> {
    editor
        .project
        .surfaces_for_output(projector)
        .into_iter()
        .find(|s| {
            matches!(
                editor.project.source(&s.source).map(|src| &src.kind),
                Some(SourceKind::Room { projector: p, effect: RoomEffect::Snow, .. })
                    if p == projector
            )
        })
        .map(|s| s.source.clone())
}

#[test]
fn a_room_effect_from_the_library_covers_every_scanned_projector() {
    let mut editor = Editor::new(demo_project(), None);
    for projector in ["left", "right"] {
        editor
            .scans
            .put(lumap_session::scan::leaning_scan(projector));
    }
    let surface = apply_room_effect(&mut editor, "left", RoomEffect::Snow).unwrap();
    assert_eq!(editor.project.surface(&surface).unwrap().output, "left");
    assert!(editor.status.contains("whole room: 2 projectors"));
    let (left, right) = (
        snow_on(&editor, "left").unwrap(),
        snow_on(&editor, "right").unwrap(),
    );
    assert_ne!(left, right, "each projector draws through its own scan");
    assert_eq!(whole::shown_on(&editor, &left), Some(ShowOn::WholeRoom));
    assert_eq!(
        show_on_label(&ShowOn::WholeRoom),
        "Whole room (every scanned projector)"
    );
    assert_eq!(show_on_label(&ShowOn::Projector("left".into())), "left");
    // An edit in the inspector reaches the whole family, as one step back.
    edit_kin(&mut editor, &left, true, |k| {
        if let SourceKind::Room { speed, .. } = k {
            *speed = 2.0;
        }
    });
    let speed = |editor: &Editor, id: &str| match editor.project.source(id).map(|s| &s.kind) {
        Some(SourceKind::Room { speed, .. }) => *speed,
        _ => f32::NAN,
    };
    assert!((speed(&editor, &left) - 2.0).abs() < 1e-6);
    assert!((speed(&editor, &right) - 2.0).abs() < 1e-6);
    assert_eq!(whole::shown_on(&editor, &right), Some(ShowOn::WholeRoom));
    assert!(editor.undo());
    assert!((speed(&editor, &left) - 1.0).abs() < 1e-6);
    assert!((speed(&editor, &right) - 1.0).abs() < 1e-6);
}

#[test]
fn with_one_projector_scanned_an_effect_stays_on_it() {
    let mut editor = Editor::new(demo_project(), None);
    editor.scans.put(lumap_session::scan::leaning_scan("left"));
    apply_room_effect(&mut editor, "left", RoomEffect::Snow).unwrap();
    let left = snow_on(&editor, "left").unwrap();
    assert!(snow_on(&editor, "right").is_none());
    assert!(!editor.status.contains("whole room"));
    assert_eq!(
        whole::shown_on(&editor, &left),
        Some(ShowOn::Projector("left".into()))
    );
    // A lone source is edited the way it always was.
    edit_kin(&mut editor, &left, true, |k| {
        if let SourceKind::Room { speed, .. } = k {
            *speed = 3.0;
        }
    });
    assert!(matches!(
        editor.project.source(&left).map(|s| &s.kind),
        Some(SourceKind::Room { speed, .. }) if (*speed - 3.0).abs() < 1e-6
    ));
    assert!(apply_room_effect(&mut editor, "nowhere", RoomEffect::Snow).is_err());
}

#[test]
fn controller_paint_explains_when_no_gyro_pad_is_connected() {
    let mut editor = Editor::new(demo_project(), None);
    assert!(!editor.has_gyro_pad());
    let surface = apply_paint_effect(&mut editor, "left", PaintInput::Controller).unwrap();
    assert_eq!(editor.project.surface(&surface).unwrap().output, "left");
    assert!(editor.status.contains("PlayStation or gyro-capable"));
}

#[test]
fn frozen_drawing_webcam_dims_and_reports_picture_age() {
    use egui_kittest::kittest::Queryable as _;
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use lumap_sources::Frame;
    use std::sync::Arc;

    let cam = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new("Desk Cam", "Desk Cam")],
        Arc::new(|n| Frame::solid(32, 18, [100 + (n % 50) as u8, 120, 140, 255])),
    ));
    let mut hub = crate::editor::camera::fakes::listed(CameraHub::new(
        Arc::clone(&cam) as Arc<dyn CameraBackend>
    ));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while hub.stream("Desk Cam").is_none() {
        assert!(std::time::Instant::now() < deadline, "camera did not open");
        hub.ensure("Desk Cam", std::time::Instant::now());
        hub.tick();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cam.advance();
    hub.ensure("Desk Cam", std::time::Instant::now());
    let ed = Editor::new(demo_project(), None);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(360.0, 420.0))
        .build_ui_state(
            |ui, (ed, cam_hub, st): &mut (Editor, CameraHub, PanelState)| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    return ui.ctx().request_repaint();
                }
                drawing_camera(ui, ed, cam_hub, st);
            },
            (ed, hub, PanelState::default()),
        );
    h.input_mut().time = Some(1.0);
    h.step();
    h.input_mut().time = Some(13.0);
    h.step();
    assert!(h.query_by_label("This picture is 12 s old").is_some());
}
