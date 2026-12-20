//! *Put it back* through the app: the fake camera photographs the dots the projector shows on
//! a drawn wall whose projector was knocked, and what follows.

use crate::editor::{Editor, LumapApp};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::{demo_project, FaceAnchor};
use lumap_core::warp::{BezierMesh, WarpKind};
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CAM: (u32, u32) = (320, 180);

fn wall(cx: f64, cy: f64) -> f64 {
    95.0 + 35.0 * (cx * 0.05).sin() * (cy * 0.06).cos()
        + if (80.0..180.0).contains(&cx) && (40.0..150.0).contains(&cy) {
            45.0
        } else {
            0.0
        }
}

/// Where the knocked projector's picture lands: its corners 10 to 28 projector pixels from
/// where the scan saw them (the session's bench).
fn knocked(pw: f64, ph: f64) -> Homography {
    Homography::from_points(
        [
            Vec2::ZERO,
            Vec2::new(pw, 0.0),
            Vec2::new(pw, ph),
            Vec2::new(0.0, ph),
        ],
        [
            Vec2::new(28.0, 12.0),
            Vec2::new(pw - 18.0, 18.0),
            Vec2::new(pw - 12.0, ph - 14.0),
            Vec2::new(22.0, ph - 10.0),
        ],
    )
    .unwrap()
}

struct Rig {
    app: LumapApp,
    out: String,
    shown: Arc<Mutex<Frame>>,
    camera: Arc<FakeCamera>,
    /// The last pattern drawn, kept as grey to sample.
    pattern: Option<(usize, Gray)>,
    true_p: Homography,
    /// A person standing in front of the wall over this box of the camera's picture.
    person: Option<[u32; 4]>,
}

/// The demo's first projector scanned square on by a 320 by 180 camera, its window open, one
/// surface anchored to the panel and a curved mesh beside it.
fn rig(name: &str) -> Rig {
    let mut p = demo_project();
    p.camera.device = name.into();
    let mut e = Editor::new(p, None);
    let out = e.project.outputs[0].clone();
    let (pw, ph) = (out.width, out.height);
    let (cw, ch) = CAM;
    let (sx, sy) = (f64::from(pw) / f64::from(cw), f64::from(ph) / f64::from(ch));
    let mut map = vec![[f32::NAN; 2]; (cw * ch) as usize];
    for y in 0..ch {
        for x in 0..cw {
            map[(y * cw + x) as usize] = [
                ((f64::from(x) + 0.5) * sx) as f32,
                ((f64::from(y) + 0.5) * sy) as f32,
            ];
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj: map,
        confidence: vec![240; (cw * ch) as usize],
        band: Vec::new(),
    };
    let lit = |x: u32, y: u32, add: f64| {
        (0.3 * wall(f64::from(x), f64::from(y)) + add).clamp(0.0, 255.0) as u8
    };
    let white = Gray::from_fn(cw, ch, |x, y| lit(x, y, 160.0));
    let black = Gray::from_fn(cw, ch, |x, y| lit(x, y, 20.0));
    let rgba = Rgba::from_fn(cw, ch, |x, y| {
        let v = white.get(x, y);
        [v, v, v, 255]
    });
    e.scans.put(crate::editor::scan::ScanData::build(
        &out.id,
        PathBuf::new(),
        name,
        corr,
        white,
        black,
        &rgba,
        &ScanStats::default(),
    ));
    e.edit(|p| {
        p.surfaces[0].face_anchor = Some(FaceAnchor {
            name: "panel".into(),
            camera_quad: [
                Vec2::new(0.2, 0.2),
                Vec2::new(0.5, 0.2),
                Vec2::new(0.5, 0.5),
                Vec2::new(0.2, 0.5),
            ],
            area: 0.09,
        });
        let mut dome = p.surfaces[0].clone();
        dome.id = "dome".into();
        dome.face_anchor = None;
        dome.warp = WarpKind::Bezier(BezierMesh::flat(1, 1).unwrap());
        p.surfaces.push(dome);
    });
    let mut app = crate::editor::ui_tests::app(e);
    app.editor.open_outputs = vec![out.id.clone()];
    let shown = Arc::new(Mutex::new(Frame::solid(cw, ch, [60, 60, 60, 255])));
    let src = Arc::clone(&shown);
    let camera = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(move |_| src.lock().unwrap().clone()),
    ));
    let backend: Arc<dyn CameraBackend> = camera.clone();
    app.editor.cameras = Arc::clone(&backend);
    app.camera =
        crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.camera.ensure(name, Instant::now()).is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    Rig {
        app,
        out: out.id,
        shown,
        camera,
        pattern: None,
        true_p: knocked(f64::from(pw), f64::from(ph)),
        person: None,
    }
}

impl Rig {
    /// What the camera sees now: the wall, lit by whatever the projector shows through the
    /// knocked projector, and the person if there is one.
    fn look(&mut self) {
        let pat = self
            .app
            .editor
            .scan_pattern
            .as_ref()
            .map(|(_, f)| Arc::clone(f));
        if let Some(f) = &pat {
            let id = Arc::as_ptr(f) as usize;
            if self.pattern.as_ref().is_none_or(|(p, _)| *p != id) {
                let g = Gray::from_fn(f.width, f.height, |x, y| {
                    f.rgba[((y * f.width + x) * 4) as usize]
                });
                self.pattern = Some((id, g));
            }
        }
        let out = self.app.editor.project.output(&self.out).unwrap();
        let (pw, ph) = (f64::from(out.width), f64::from(out.height));
        let (cw, ch) = CAM;
        let (sx, sy) = (pw / f64::from(cw), ph / f64::from(ch));
        let g = pat.and(self.pattern.as_ref().map(|(_, g)| g));
        let frame = Frame::from_fn(cw, ch, |x, y| {
            if self
                .person
                .is_some_and(|[x0, y0, x1, y1]| (x0..x1).contains(&x) && (y0..y1).contains(&y))
            {
                let v = 30 + ((x * 5 + y * 3) % 15) as u8;
                return [v, v, v, 255];
            }
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let light = g.map_or(0.0, |g| {
                let p = self.true_p.map(Vec2::new(c.x * sx, c.y * sy)).unwrap();
                g.sample(p.x, p.y)
            });
            let v = (0.35 * wall(c.x, c.y) + 0.55 * light + 15.0).clamp(0.0, 255.0) as u8;
            [v, v, v, 255]
        });
        *self.shown.lock().unwrap() = frame;
        self.camera.advance();
    }

    /// Ticks until the put-back asked for has ended (the solve runs on a thread: real time
    /// is given to it).
    fn run(&mut self) {
        let t0 = Instant::now();
        for step in 0..400u64 {
            self.look();
            self.app
                .tick_put_back(t0 + Duration::from_millis(step * 300));
            if !self.app.live.put_back.busy() && self.app.live.put_back.said.is_some() {
                return;
            }
            if self.app.editor.scan_pattern.is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        panic!("the put-back never ended: {:?}", self.app.editor.status);
    }
}

#[test]
fn put_it_back_waits_to_be_asked_refuses_blackout_and_moves_every_surface_in_one_step() {
    let mut r = rig("put-back-cam");
    let before = r.app.editor.project.surfaces.clone();
    let scan = r.app.editor.scans.get(&r.out).unwrap();
    // Nobody asked: nothing goes on the wall, frame after frame.
    let t0 = Instant::now();
    for step in 0..10 {
        r.look();
        r.app.tick_put_back(t0 + Duration::from_millis(step * 300));
        assert!(r.app.editor.scan_pattern.is_none() && !r.app.live.put_back.busy());
    }
    // Under Blackout the dots (light) are refused, and it says why.
    r.app.editor.project.blackout = true;
    r.app.ask_put_back(None);
    assert!(!r.app.live.put_back.busy());
    assert!(
        r.app.editor.status.contains("blacked out"),
        "{}",
        r.app.editor.status
    );
    r.app.editor.project.blackout = false;

    // The phone asks.
    let steps = r.app.editor.history.undo_len();
    r.app.editor.stage.put_back_asked = true;
    r.app.live.put_back.said = None;
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("put the picture back"), "{said}");
    assert!(
        r.app.editor.scan_pattern.is_none(),
        "the wall is given back"
    );
    assert_eq!(r.app.editor.history.undo_len(), steps + 1, "one undo step");
    assert!(matches!(
        r.app.editor.project.surface("dome").unwrap().warp,
        WarpKind::Bezier(_)
    ));
    // The panel's first corner went where the knocked projector now shows that place.
    let out = r.app.editor.project.output(&r.out).unwrap();
    let (pw, ph) = (f64::from(out.width), f64::from(out.height));
    let corner = |s: &[lumap_core::project::Surface]| match &s[0].warp {
        WarpKind::Quad(q) => Vec2::new(q.corners[0].x * pw, q.corners[0].y * ph),
        WarpKind::Bezier(b) => {
            let c = b.outer_quad().corners[0];
            Vec2::new(c.x * pw, c.y * ph)
        }
    };
    let want = r.true_p.map(corner(&before)).unwrap();
    let got = corner(&r.app.editor.project.surfaces);
    // 1.5 camera pixels, at 6 projector pixels a camera pixel.
    assert!(got.distance(want) < 9.0, "{got:?} vs {want:?}");
    let carried = r.app.editor.scans.get(&r.out).unwrap();
    assert!(!Arc::ptr_eq(&carried, &scan));

    // Undo takes the step back, and the scan it replaced follows (made again on a thread).
    assert!(r.app.editor.undo());
    assert_eq!(r.app.editor.project.surfaces, before);
    let deadline = Instant::now() + Duration::from_mins(1);
    while r
        .app
        .editor
        .scans
        .get(&r.out)
        .is_some_and(|s| Arc::ptr_eq(&s, &carried))
    {
        assert!(Instant::now() < deadline, "the old scan never came back");
        r.app.tick_put_back(Instant::now());
        std::thread::sleep(Duration::from_millis(20));
    }
    let back = r.app.editor.scans.get(&r.out).unwrap();
    let mid = (90 * CAM.0 + 160) as usize;
    assert_eq!(back.corr.proj[mid], scan.corr.proj[mid]);
    // Redo: the repaired scan again.
    assert!(r.app.editor.redo());
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(
        &r.app.editor.scans.get(&r.out).unwrap(),
        &carried
    ));
}

#[test]
fn somebody_in_most_of_the_picture_or_a_running_show_changes_nothing() {
    let mut r = rig("put-back-person-cam");
    let before = r.app.editor.project.surfaces.clone();
    let steps = r.app.editor.history.undo_len();
    let scan = r.app.editor.scans.get(&r.out).unwrap();
    r.person = Some([40, 20, 290, 165]);
    r.app.ask_put_back(None);
    assert!(r.app.live.put_back.busy());
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("nothing changed"), "{said}");
    assert_eq!(r.app.editor.project.surfaces, before);
    assert_eq!(r.app.editor.history.undo_len(), steps);
    assert!(Arc::ptr_eq(&r.app.editor.scans.get(&r.out).unwrap(), &scan));

    // A show running: refused before anything goes on the wall.
    r.app.editor.store_cue("One", 0.0);
    r.app.editor.store_cue("Two", 0.0);
    r.app.editor.show_mode = true;
    assert!(r.app.editor.cue_go(0, 0.0));
    r.app.editor.tick_ambient(0.1);
    r.app.ask_put_back(None);
    assert!(!r.app.live.put_back.busy());
    assert!(
        r.app.editor.status.contains("show is running"),
        "{}",
        r.app.editor.status
    );
}
