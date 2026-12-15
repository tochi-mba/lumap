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

fn look(h: &mut Harness<'static, LumapApp>) {
    click(h, "Look through sofa");
    h.run_steps(6);
    shot(h, "03b the press asks before it uses the one picture.png");
    click(h, "Use the picture of Sofa camera now");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Sofa camera picture").is_some()
    }));
    h.run_steps(3);
}

#[test]
fn camera_pictures() {
    let _settings = settings_guard();
    let (mut h, rig) = window(None);
    h.get_by_label("Look through it").scroll_to_me();
    h.run_steps(26);
    shot(&mut h, "01 Rig camera row, label on one line.png");
    click(&mut h, "Look through it");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Waiting for the camera...").is_none()
    }));
    h.run_steps(26);
    shot(&mut h, "02 Look through it, picture under its button.png");
    h.get_by_label("Look through sofa").scroll_to_me();
    h.run_steps(26);
    shot(&mut h, "03 action camera card, what its picture costs.png");
    look(&mut h);
    h.get_by_label("Sofa camera picture").scroll_to_me();
    h.run_steps(26);
    shot(&mut h, "04 action camera running, what would end it.png");
    click(&mut h, "Exposure of sofa");
    shot(&mut h, "05 exposure menu open.png");
    click(&mut h, "-1 1/3 stops");
    h.run_steps(6);
    shot(&mut h, "06 exposure chosen.png");
    rig.action.fail_for_good(&format!(
        "The camera ended its live picture. {ACTIONCAM_SPENT_ADVICE}"
    ));
    h.run_steps(190);
    shot(&mut h, "07 error, the camera needs restarting.png");

    let (mut h, rig) = window(Some(format!(
        "{ACTIONCAM_AWAY_MSG}. Nothing answered at 127.0.0.10:8081"
    )));
    h.get_by_label("Look through sofa").scroll_to_me();
    h.run_steps(26);
    click(&mut h, "Look through sofa");
    click(&mut h, "Use the picture of Sofa camera now");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("out of reach").is_some()
    }));
    h.run_steps(20);
    shot(&mut h, "08 error, the camera is out of reach.png");
    h.get_by_label("Look through it").scroll_to_me();
    h.run_steps(26);
    click(&mut h, "Look through it");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().camera.stream("Room webcam").is_some()
    }));
    rig.works
        .fail_for_good(lumap_sources::camera_hub::WENT_PAUSED);
    h.run_steps(190);
    shot(&mut h, "09 error, the phone is locked.png");
    panic!("the pictures are in this run's files");
}
