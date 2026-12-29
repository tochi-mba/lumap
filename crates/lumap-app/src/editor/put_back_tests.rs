//! *Put it back* through the app: the fake camera photographs the dots the projector shows on
//! a drawn wall whose projector was knocked, and what follows.

use crate::editor::follow::MovedAlert;
use crate::editor::scan::ScanData;
use crate::editor::state::{Check, Fix, PlacedReport};
use crate::editor::{Editor, LumapApp};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::{demo_project, FaceAnchor};
use lumap_core::warp::{BezierMesh, WarpKind};
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::{Gray, Rgba};
use std::path::{Path, PathBuf};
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
    /// The last pattern drawn, kept as grey to sample, with the very picture it came from:
    /// holding that keeps its memory from being reused, so a new pattern made where an old
    /// one was freed is never taken for the old one (an address alone is not a name).
    pattern: Option<(Arc<Frame>, Gray)>,
    true_p: Homography,
    /// A person standing in front of the wall over this box of the camera's picture.
    person: Option<[u32; 4]>,
}

/// The demo's first projector scanned square on by a 320 by 180 camera, its window open, one
/// surface anchored to the panel and a curved mesh beside it.
fn rig(name: &str) -> Rig {
    rig_in(name, PathBuf::new())
}

/// [`rig`], its scan kept in `folder` (none: in memory only).
fn rig_in(name: &str, folder: PathBuf) -> Rig {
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
    e.scans.put(ScanData::build(
        &out.id,
        folder,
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
            if self
                .pattern
                .as_ref()
                .is_none_or(|(p, _)| !Arc::ptr_eq(p, f))
            {
                let g = Gray::from_fn(f.width, f.height, |x, y| {
                    f.rgba[((y * f.width + x) * 4) as usize]
                });
                self.pattern = Some((Arc::clone(f), g));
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
    /// is given to it). The limit only ends a put-back that hangs: unoptimised and measured for
    /// coverage, on a machine shared with three other heavy tests, one solve has passed a minute.
    fn run(&mut self) {
        let t0 = Instant::now();
        let deadline = t0 + Duration::from_mins(5);
        let mut step = 0u64;
        while Instant::now() < deadline {
            self.look();
            self.app
                .tick_put_back(t0 + Duration::from_millis(step * 300));
            step += 1;
            if !self.app.live.put_back.busy() && self.app.live.put_back.said.is_some() {
                return;
            }
            if self.app.editor.scan_pattern.is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        panic!("the put-back never ended: {:?}", self.app.editor.status);
    }

    /// Ticks until the first dots are on the wall.
    fn dots(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.app.editor.scan_pattern.is_none() {
            assert!(Instant::now() < deadline, "{}", self.app.editor.status);
            self.look();
            self.app.tick_put_back(Instant::now());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Many frames in which nothing goes on the wall: no scan, no put-back, no pattern.
    fn nothing_starts(&mut self) {
        let t0 = Instant::now();
        for step in 0..60 {
            self.app
                .tick_put_back(t0 + Duration::from_millis(step * 300));
            assert!(self.app.scan.is_none(), "no scan starts by itself");
            assert!(!self.app.live.put_back.busy());
            assert!(self.app.editor.scan_pattern.is_none());
        }
    }

    /// The scan in place now.
    fn scan(&self) -> Arc<ScanData> {
        self.app.editor.scans.get(&self.out).unwrap()
    }
}

/// Waits until every scan asked to be written is written.
fn written(writer: &super::keep::ScanWriter) {
    let deadline = Instant::now() + Duration::from_mins(1);
    while !writer.idle() {
        assert!(Instant::now() < deadline, "the scan was never written");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The white photo of the scan kept in `folder`.
fn white_in(folder: &Path) -> Gray {
    let img = image::open(folder.join("white.png")).unwrap().into_luma8();
    Gray {
        width: img.width(),
        height: img.height(),
        data: img.into_raw(),
    }
}

/// The scan kept in `folder`, read back as opening the show would: seconds of work.
fn kept(folder: &Path) -> ScanData {
    ScanData::load("left", folder).unwrap()
}

/// True when `kept` is `scan` (its map at the middle of the camera's picture): a carried
/// scan's map is where the knocked projector lands, many projector pixels from the old one.
fn is(kept: &ScanData, scan: &ScanData) -> bool {
    let mid = (90 * CAM.0 + 160) as usize;
    let ([ax, ay], [bx, by]) = (kept.corr.proj[mid], scan.corr.proj[mid]);
    f64::from(ax - bx).hypot(f64::from(ay - by)) < 0.5
}

fn alert(projector: &str) -> MovedAlert {
    MovedAlert {
        projector: projector.into(),
        dx_proj: 40.0,
        dy_proj: 0.0,
        px: 40.0,
        missing_faces: Vec::new(),
        stopped_pieces: Vec::new(),
        proposals: Vec::new(),
        wizard_open: false,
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

    // Undo takes the step back, and the very scan it replaced comes back with it, at once.
    assert!(r.app.editor.undo());
    assert_eq!(r.app.editor.project.surfaces, before);
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &scan), "the scan before the repair");
    // Undo again a moment later (the edit before the repair): the scan stays the one that
    // goes with these surfaces, so that the next check does not move them twice.
    assert!(r.app.editor.undo());
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &scan));
    // Redo the older edit: still the scan before the repair. Redo the repair: the carried one.
    assert!(r.app.editor.redo());
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &scan));
    assert!(r.app.editor.redo());
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &carried), "the repaired scan again");
    // Undo and a new edit in the same moment: the repair is gone for good, with its scan.
    assert!(r.app.editor.undo());
    assert!(r.app.editor.edit(|p| p.surfaces[0].opacity = 0.5));
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &scan));
    r.app.tick_put_back(Instant::now());
    assert!(
        r.app.live.put_back.kept.is_empty(),
        "nothing left to follow"
    );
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

/// Something in a corner of the picture spoils the camera's measure of its own move while every
/// dot is still read: the picture stays where it is, and the person reads why and what to do.
#[test]
fn a_camera_move_that_cannot_be_trusted_changes_nothing_and_says_what_to_do() {
    let mut r = rig("put-back-untrusted-cam");
    let before = r.app.editor.project.surfaces.clone();
    let steps = r.app.editor.history.undo_len();
    r.person = Some([270, 150, 300, 180]);
    r.app.ask_put_back(None);
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(
        said.contains("Something big in the room may have moved"),
        "{said}"
    );
    assert!(said.contains("Nothing was changed."), "{said}");
    assert!(said.contains("Scan again."), "{said}");
    assert_eq!(r.app.editor.project.surfaces, before);
    assert_eq!(r.app.editor.history.undo_len(), steps);
}

#[test]
fn moved_object_sentence_names_the_object_and_its_side() {
    use lumap_vision::realign::{GuardSpot, MovedSubject, RealignResult, RealignVerdict};

    let spot = |x: f64, face: &str| GuardSpot {
        proj: Vec2::new(x, 100.0),
        cam: Vec2::new(x * 0.5, 50.0),
        face_id: Some(face.into()),
        quality: 1.0,
    };
    let report = crate::editor::follow::BumpedRealignReport {
        verdict: RealignVerdict::ObjectMoved(RealignResult {
            subject: MovedSubject::Object {
                faces: vec!["cabinet".into()],
            },
            camera_move: Homography::identity(),
            projector_move: Homography::identity(),
            camera_score: 0.9,
            camera_shift_px: 0.0,
            projector_shift_px: 0.0,
            matched_spots: 20,
            total_spots: 24,
            inliers: 16,
            rms_proj_px: 0.0,
            rms_cam_px: 0.0,
            rms_before_proj_px: 0.0,
        }),
        refitted_surfaces: 0,
        room_model: None,
        missing_faces: Vec::new(),
        backup: None,
        photo: None,
        step: None,
    };
    let left = super::sentence("Left", &report, &[spot(120.0, "cabinet")], 1000);
    assert_eq!(
        left,
        "The cabinet on the left has moved; the projector has not. Nothing needs putting back."
    );
    let right = super::sentence("Left", &report, &[spot(820.0, "cabinet")], 1000);
    assert_eq!(
        right,
        "The cabinet on the right has moved; the projector has not. Nothing needs putting back."
    );
    let untagged = super::sentence("Left", &report, &[], 1000);
    assert_eq!(
        untagged,
        "The cabinet has moved; the projector has not. Nothing needs putting back."
    );
}

/// A repair saves the show by itself only when nothing else in it was unsaved; otherwise the
/// carried scan waits for the person's own save, and so does the scan an Undo brings back:
/// closed without saving, the scan folder and the show file still go together.
#[test]
fn the_scan_folder_is_written_only_with_the_show_file_it_goes_with() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("scan-left");
    std::fs::create_dir_all(&folder).unwrap();
    let mut r = rig_in("put-back-save-cam", folder.clone());
    let show = dir.path().join("show.lumap.toml");
    r.app.editor.path = Some(show.clone());
    let scan = r.scan();
    // An edit nobody saved: the repair must not save it.
    assert!(r.app.editor.edit(|p| p.surfaces[0].opacity = 0.9));
    assert!(r.app.editor.dirty);
    r.app.ask_put_back(None);
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("Save to keep it"), "{said}");
    assert!(r.app.editor.dirty, "still unsaved");
    assert!(!show.exists(), "the show was not saved by itself");
    let carried = r.scan();
    assert!(!Arc::ptr_eq(&carried, &scan));
    for _ in 0..3 {
        r.app.tick_put_back(Instant::now());
    }
    written(&r.app.live.put_back.writer);
    assert!(
        !folder.join("white.png").exists(),
        "the carried scan waits for the show to be saved"
    );
    // Saved: the scan folder follows.
    r.app.editor.save().unwrap();
    r.app.tick_put_back(Instant::now());
    written(&r.app.live.put_back.writer);
    let on_disk = kept(&folder);
    assert!(is(&on_disk, &carried), "the carried scan is kept");
    assert!(!is(&on_disk, &scan));
    // Undo: the old scan is back in the show, but not on disk until the show is saved again.
    assert!(r.app.editor.undo());
    r.app.tick_put_back(Instant::now());
    assert!(Arc::ptr_eq(&r.scan(), &scan));
    assert!(
        r.app.editor.status.contains("Save to keep it"),
        "{}",
        r.app.editor.status
    );
    written(&r.app.live.put_back.writer);
    assert!(
        is(&kept(&folder), &carried),
        "the folder goes with the file"
    );
    r.app.editor.save().unwrap();
    r.app.tick_put_back(Instant::now());
    written(&r.app.live.put_back.writer);
    assert!(
        is(&kept(&folder), &scan),
        "saved: the scan before the repair is kept"
    );
}

/// With nothing else unsaved the repair is saved with its scan at once.
#[test]
fn a_repair_of_a_saved_show_saves_it_and_its_scan() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("scan-left");
    std::fs::create_dir_all(&folder).unwrap();
    let mut r = rig_in("put-back-saved-cam", folder.clone());
    let show = dir.path().join("show.lumap.toml");
    r.app.editor.path = Some(show.clone());
    r.app.editor.save().unwrap();
    assert!(!r.app.editor.dirty);
    let saved = std::fs::read_to_string(&show).unwrap();
    r.app.ask_put_back(None);
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(!said.contains("Save to keep it"), "{said}");
    assert!(!r.app.editor.dirty, "saved with the repair");
    assert_ne!(std::fs::read_to_string(&show).unwrap(), saved);
    let carried = r.scan();
    r.app.tick_put_back(Instant::now());
    written(&r.app.live.put_back.writer);
    assert!(is(&kept(&folder), &carried));
}

/// Two writes of one folder asked for a moment apart never mix: the newest is what is left.
#[test]
fn the_newest_write_of_a_scan_folder_wins() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("scan");
    std::fs::create_dir_all(&folder).unwrap();
    let make = |level: u8| {
        let white = Gray::from_fn(CAM.0, CAM.1, |x, _| level.saturating_add((x % 7) as u8));
        let black = Gray::from_fn(CAM.0, CAM.1, |_, _| 10);
        let corr = Correspondence {
            cam_w: CAM.0,
            cam_h: CAM.1,
            proj_w: 640,
            proj_h: 360,
            proj: vec![[1.0, 1.0]; (CAM.0 * CAM.1) as usize],
            confidence: vec![240; (CAM.0 * CAM.1) as usize],
            band: Vec::new(),
        };
        let photo = Rgba::from_fn(CAM.0, CAM.1, |x, y| {
            let v = white.get(x, y);
            [v, v, v, 255]
        });
        let scan = ScanData::build(
            "left",
            folder.clone(),
            "cam",
            corr,
            white,
            black,
            &photo,
            &ScanStats::default(),
        );
        (Arc::new(scan), photo)
    };
    let writer = super::keep::ScanWriter::default();
    let (a, b, c) = (make(100), make(150), make(200));
    writer.write(Arc::clone(&a.0), a.1);
    writer.write(Arc::clone(&b.0), b.1);
    writer.write(Arc::clone(&c.0), c.1);
    written(&writer);
    assert_eq!(white_in(&folder), c.0.white);
    // A scan with no folder is kept in memory only.
    let (some, photo) = make(90);
    let lost = ScanData::build(
        "left",
        PathBuf::new(),
        "cam",
        some.corr.clone(),
        some.white.clone(),
        some.black.clone(),
        &photo,
        &ScanStats::default(),
    );
    writer.write(Arc::new(lost), photo);
    assert!(writer.idle());
}

/// The moved-projector bar stays up while its put-back waits (and says what for), goes with
/// it once it starts, and comes back when it could not tell; one pressed while its projector
/// is being put back already goes to that one; one for another projector is never lost.
#[test]
fn the_moved_projector_bar_stays_until_its_put_back_starts_and_comes_back_when_nothing_changed() {
    let mut r = rig("put-back-alert-cam");
    r.person = Some([40, 20, 290, 165]);
    // Something else is on the projector: the put-back waits, says so, and the bar stays.
    r.app.editor.scan_pattern = Some((r.out.clone(), Arc::new(Frame::solid(4, 4, [0, 0, 0, 255]))));
    r.app.live.moved_alert = Some(alert(&r.out));
    r.app.put_back_from_alert();
    assert!(r.app.live.put_back.busy());
    r.app.tick_put_back(Instant::now());
    assert!(!r.app.live.put_back.under_way());
    assert!(
        r.app.live.moved_alert.is_some(),
        "the bar stays while it waits"
    );
    assert!(
        r.app.editor.status.contains("Place by light"),
        "{}",
        r.app.editor.status
    );
    // Nothing else lights the wall meanwhile.
    let now = Instant::now();
    assert_eq!(
        r.app
            .start_scan(crate::editor::scan::Kind::Drift, None, now),
        Err(super::PUT_BACK_BUSY.to_string())
    );
    assert_eq!(
        r.app.start_align(&[], false, now),
        Err(super::PUT_BACK_BUSY.to_string())
    );
    r.app.live.auto_placed_queue.push_back(r.out.clone());
    r.app.editor.scan_pattern = None;
    r.app.tick_placed_check(now);
    assert!(r.app.live.auto_placed.is_none(), "no position check");
    r.app.live.auto_placed_queue.clear();
    // The wall is free: it starts, and the bar goes with it.
    r.app.tick_put_back(Instant::now());
    assert!(r.app.live.put_back.under_way());
    assert!(r.app.live.moved_alert.is_none(), "handed to its put-back");
    // Somebody in most of the picture: it cannot tell, and the bar is back.
    r.run();
    assert!(r
        .app
        .live
        .put_back
        .said
        .clone()
        .unwrap()
        .contains("nothing changed"));
    assert_eq!(
        r.app.live.moved_alert.as_ref().map(|a| a.projector.clone()),
        Some(r.out.clone())
    );

    // A bar pressed while its projector is being put back already goes to that one.
    r.app.live.moved_alert = None;
    r.app.ask_put_back(None);
    r.app.tick_put_back(Instant::now());
    assert!(r.app.live.put_back.under_way());
    r.app.live.moved_alert = Some(alert(&r.out));
    r.app.put_back_from_alert();
    assert!(r.app.live.moved_alert.is_none());
    assert!(r.app.live.put_back.run.as_ref().unwrap().alert.is_some());
    r.run();
    assert!(r.app.live.moved_alert.is_some(), "back, as nothing changed");

    // A bar for a projector that cannot be put back stays up.
    let other = r.app.editor.project.outputs[1].id.clone();
    r.app.live.moved_alert = Some(alert(&other));
    r.app.put_back_from_alert();
    assert!(!r.app.live.put_back.busy());
    assert_eq!(
        r.app.live.moved_alert.as_ref().map(|a| a.projector.clone()),
        Some(other)
    );
}

/// A put-back that could not tell leaves the go-live lines up and has them offer the scan; one
/// that put the picture back answers them.
#[test]
fn a_put_back_answers_the_go_live_lines_or_offers_the_scan_when_it_could_not_tell() {
    let mut r = rig("put-back-golive-cam");
    r.app.live.drift = Some(vec![crate::editor::scan::DriftReport {
        projector: r.out.clone(),
        mean: 12.0,
        max: 20.0,
        camera_moved: 0.0,
    }]);
    r.app.live.placed_reports = vec![PlacedReport {
        projector: r.out.clone(),
        moved: Some(true),
        say: "It moved".into(),
    }];
    let lines = || {
        vec![Check {
            ok: false,
            text: "Moved since the scan".into(),
            fix: Some(Fix::Realign),
        }]
    };
    let offered = |r: &Rig| {
        let mut checks = lines();
        crate::editor::panels::golive::offer_scan_after_put_back(
            &mut checks,
            &r.app.live.put_back.said_scan_again(&r.app.editor),
            r.app.live.drift.as_deref(),
            &r.app.live.placed_reports,
        );
        checks[0].fix
    };
    assert_eq!(offered(&r), Some(Fix::Realign), "two photos first");
    // Somebody in the way: it could not tell, so the line offers the scan now.
    r.person = Some([40, 20, 290, 165]);
    r.app.ask_put_back(Some(r.out.clone()));
    r.run();
    assert_eq!(
        r.app.live.put_back.said_scan_again(&r.app.editor),
        vec![r.out.clone()]
    );
    assert_eq!(r.app.live.placed_reports.len(), 1, "still moved");
    assert_eq!(offered(&r), Some(Fix::Rescan));
    // They moved: the picture is put back, and the lines are answered.
    r.person = None;
    r.app.ask_put_back(Some(r.out.clone()));
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("put the picture back"), "{said}");
    assert!(r.app.live.placed_reports.is_empty());
    assert_eq!(r.app.live.drift.as_deref().map(<[_]>::len), Some(0));
    assert!(r
        .app
        .live
        .put_back
        .said_scan_again(&r.app.editor)
        .is_empty());
}

/// *Re-align* takes the two photos first. When they could not tell it says so and offers the
/// scan; no scan starts, live or not, and nothing in the show changes.
#[test]
fn realign_that_could_not_tell_offers_the_scan_and_starts_none() {
    let mut r = rig("put-back-realign-cam");
    r.person = Some([40, 20, 290, 165]);
    let before = r.app.editor.project.surfaces.clone();
    r.app.editor.show_mode = true;
    r.app.ask_realign();
    assert!(r.app.live.put_back.busy(), "{}", r.app.editor.status);
    r.run();
    r.nothing_starts();
    r.app.editor.show_mode = false;
    r.nothing_starts();

    r.app.panels.scan_sheet = true;
    r.app.ask_realign();
    assert!(!r.app.panels.scan_sheet, "the results make room");
    assert!(r.app.scan.is_none(), "two photos first");
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("nothing changed"), "{said}");
    assert!(!said.contains("Scanning again"), "{said}");
    assert!(r.app.panels.looks_wrong.open, "the answer has its window");
    assert_eq!(
        r.app.panels.looks_wrong.scan_again,
        [(r.out.clone(), said)],
        "offered, with what was said"
    );
    r.nothing_starts();
    assert_eq!(r.app.editor.project.surfaces, before);
}

/// Blackout, or show mode, on and off again while the photos are taken: nothing starts after.
#[test]
fn realign_interrupted_by_blackout_or_show_mode_starts_nothing_later() {
    let mut r = rig("put-back-realign-dark-cam");
    r.person = Some([40, 20, 290, 165]);
    r.app.ask_realign();
    r.dots();
    r.app.editor.project.blackout = true;
    r.app.tick_put_back(Instant::now());
    assert!(!r.app.live.put_back.busy(), "ended by the blackout");
    r.nothing_starts();
    r.app.editor.project.blackout = false;
    r.nothing_starts();
    assert!(r.app.panels.looks_wrong.scan_again.is_empty(), "no verdict");

    // Live with no show running the photos go on, and only say what they found.
    r.app.ask_realign();
    r.dots();
    r.app.editor.show_mode = true;
    r.app.tick_put_back(Instant::now());
    r.app.editor.show_mode = false;
    r.run();
    r.nothing_starts();
    assert_eq!(r.app.panels.looks_wrong.scan_again.len(), 1);

    // After the verdict too.
    r.app.editor.project.blackout = true;
    r.nothing_starts();
    r.app.editor.project.blackout = false;
    r.nothing_starts();
}

/// The wall in somebody else's hands: *Re-align* is refused at once, and nothing goes up when
/// the wall is free again.
#[test]
fn realign_is_refused_while_something_else_has_the_wall_and_never_waits() {
    let mut r = rig("put-back-realign-held-cam");
    r.app.editor.scan_pattern = Some((r.out.clone(), Arc::new(Frame::solid(4, 4, [0, 0, 0, 255]))));
    r.app.ask_realign();
    assert!(!r.app.live.put_back.busy(), "not kept for later");
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("cannot be put back now"), "{said}");
    assert!(said.contains("Place by light"), "{said}");
    r.app.editor.scan_pattern = None;
    r.nothing_starts();
}

/// The whole way in the real window: the verdict comes with *Scan again*, nothing but its press
/// starts the scan, and a press under Blackout starts none, then or once it is lifted.
#[test]
fn only_scan_again_starts_the_scan_after_a_realign_that_could_not_tell() {
    use crate::editor::panels::Actions;
    use crate::editor::scan::Kind;
    use crate::editor::ui_tests::{click, settings_guard};
    use egui_kittest::kittest::Queryable;

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("scan-left");
    std::fs::create_dir_all(&folder).unwrap();
    let mut r = rig_in("put-back-realign-window-cam", folder.clone());
    // Named by the show, or the first whole frame would forget it.
    r.app.editor.project.output_mut(&r.out).unwrap().scan =
        Some(folder.to_string_lossy().into_owned());
    r.app.editor.project.output_mut(&r.out).unwrap().placement =
        Some(lumap_core::project::Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
    r.person = Some([40, 20, 290, 165]);
    r.app.ask_realign();
    r.run();
    let out = r.out.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), r.app);
    crate::theme::apply(&h.ctx);
    h.run_steps(30);
    assert!(h.query_by_label("Scan again").is_some());
    assert!(h.state().scan.is_none(), "nobody pressed it");

    // Show mode on: the window is not there, and what its button asks for is refused.
    h.state_mut().editor.show_mode = true;
    h.run_steps(5);
    assert!(h.query_by_label("Scan again").is_none());
    let press = Actions {
        scan: Some((Kind::Realign, Some(out.clone()))),
        ..Actions::default()
    };
    h.state_mut().run_scan_action(&press, Instant::now());
    assert!(h.state().scan.is_none());
    h.state_mut().panels.error = None;
    h.state_mut().editor.show_mode = false;
    h.run_steps(30);
    assert!(h.state().scan.is_none(), "nor after show mode");

    // Pressed under Blackout, also when lumap checks the camera before a scan: refused, not kept.
    h.state_mut().settings.prove_camera = true;
    h.state_mut().editor.project.blackout = true;
    h.run_steps(3);
    click(&mut h, "Scan again");
    let why = h.state().panels.error.clone().unwrap_or_default();
    assert!(why.contains("blacked out"), "{why}");
    assert!(h.state().scan.is_none() && !h.state().live.sight.waits());
    h.state_mut().panels.error = None;
    h.state_mut().editor.project.blackout = false;
    h.run_steps(30);
    assert!(h.state().scan.is_none() && !h.state().live.sight.waits());
    h.state_mut().settings.prove_camera = false;

    // Opened again it still offers the scan, and the press starts it.
    h.state_mut().panels.looks_wrong.open = true;
    h.run_steps(3);
    click(&mut h, "Scan again");
    let app = h.state();
    let scan = app.scan.as_ref().unwrap();
    assert_eq!(scan.kind, Kind::Realign);
    assert_eq!(scan.projectors().collect::<Vec<_>>(), [out.as_str()]);
    assert!(app.panels.scan_sheet, "with its Stop scanning button");
    assert!(!app.panels.looks_wrong.open);
}

/// *Re-align* that the photos answer puts the picture back and scans nothing.
#[test]
fn realign_that_two_photos_answer_never_scans() {
    let mut r = rig("put-back-realign-good-cam");
    r.app.ask_realign();
    r.run();
    let said = r.app.live.put_back.said.clone().unwrap();
    assert!(said.contains("put the picture back"), "{said}");
    assert!(r.app.scan.is_none());
}
