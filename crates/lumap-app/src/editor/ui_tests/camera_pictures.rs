//! Pictures for the owner. Not committed.
#![allow(clippy::unwrap_used, missing_docs)]
use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
use lumap_sources::live_input::camera::actioncam::{ACTIONCAM_AWAY_MSG, ACTIONCAM_SPENT_ADVICE};
use lumap_sources::live_input::camera::{
    CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera,
};
use lumap_sources::{Frame, SourceError};
use std::sync::Arc;

const KEY: &str = "actioncam://127.0.0.9:8080";
/// Cameras are shared by their key, so the one that fails has its own.
const AWAY: &str = "actioncam://127.0.0.10:8080";

/// A made-up room: a dark wall, a lit panel and a lamp.
fn picture() -> Frame {
    let (w, h) = (320u32, 180u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let lit = (90..230).contains(&x) && (30..110).contains(&y);
            let px: [u8; 3] = if y > 140 {
                [58, 44, 36]
            } else if lit {
                let band = [
                    [214, 255, 62],
                    [40, 120, 255],
                    [250, 120, 60],
                    [240, 240, 240],
                ];
                band[((x - 90) / 35) as usize]
            } else {
                let d = (x / 6 + y / 8) as u8;
                [26 + d / 2, 28 + d / 2, 38 + d / 2]
            };
            rgba.extend_from_slice(&px);
            rgba.push(255);
        }
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

/// Cameras that show [`picture`], or say `fails`.
struct Rig {
    works: FakeCamera,
    action: FakeCamera,
    fails: Option<String>,
}

impl CameraBackend for Rig {
    fn list(&self) -> Vec<CameraInfo> {
        vec![CameraInfo::new("Room webcam", "Room webcam")]
    }
    fn open(&self, d: &str, s: &CaptureSettings) -> Result<Arc<dyn CameraStream>, SourceError> {
        if let Some(why) = self.fails.as_ref().filter(|_| d == AWAY) {
            return Err(SourceError::Video(d.into(), why.clone()));
        }
        if d == "Room webcam" {
            self.works.open(d, s)
        } else {
            self.action.open(d, s)
        }
    }
}

fn window(fails: Option<String>) -> (Harness<'static, LumapApp>, Arc<Rig>) {
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.device = "Room webcam".into();
    editor.project.camera.views.push(CameraSlot {
        id: "sofa".into(),
        name: "Sofa camera".into(),
        kind: CameraKind::ActionCam {
            address: if fails.is_some() {
                "127.0.0.10".into()
            } else {
                "127.0.0.9".into()
            },
            adapter: None,
            exposure: None,
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
    });
    let rig = Arc::new(Rig {
        works: FakeCamera::new(
            vec![CameraInfo::new("Room webcam", "Room webcam")],
            20,
            Arc::new(|_| picture()),
        ),
        action: FakeCamera::new(vec![CameraInfo::new(KEY, KEY)], 20, Arc::new(|_| picture())),
        fails,
    });
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 860.0))
        .with_pixels_per_point(1.0)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    workspace(&mut h, "Rig");
    h.run_steps(4);
    (h, rig)
}

fn shot(h: &mut Harness<'static, LumapApp>, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let name = name.replace(".png", ".actual.png").replace(',', "");
    h.render().unwrap().save(dir.join(name)).unwrap();
}

fn looking(h: &mut Harness<'static, LumapApp>) {
    click(h, "Look through it");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));
    h.run_steps(26);
}

#[test]
fn camera_pictures() {
    let _settings = settings_guard();
    let (mut h, rig) = window(None);
    h.get_by_label("Look through it").scroll_to_me();
    h.run_steps(26);
    looking(&mut h);
    rig.works
        .fail_for_good(lumap_sources::camera_hub::WENT_PAUSED);
    h.run_steps(190);
    shot(
        &mut h,
        "09 the phone is locked, its last picture is dimmed.png",
    );
    drop(h);

    let (mut h, _rig) = window(None);
    h.state_mut()
        .editor
        .add_source(lumap_core::project::SourceKind::Paint {
            projector: "left".into(),
            input: lumap_core::project::PaintInput::Light,
            brush: lumap_core::project::Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        });
    looking(&mut h);
    click(&mut h, "Camera on");
    shot(&mut h, "10 Camera on, what it is used for.png");
    click(&mut h, crate::editor::panels::camera_pill::DOT);
    click(&mut h, "Camera on");
    workspace(&mut h, "Design");
    h.run_steps(26);
    shot(&mut h, "11 the dot on the wall, bottom right.png");
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    click(&mut h, "Camera on");
    shot(&mut h, "12 Camera on over a live show.png");
    click(&mut h, crate::editor::panels::camera_pill::TURN_OFF);
    h.run_steps(26);
    shot(&mut h, "13 Camera off.png");
    h.state_mut().settings.camera_dot = false;
    panic!("the pictures are in this run's files");
}
