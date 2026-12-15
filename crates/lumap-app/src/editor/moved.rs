//! "The camera has moved": the camera's picture now compared with each scan's photo of the room.
//!
//! A scan's map holds only while the camera stays where it was. When the camera is on anyway
//! (nothing here opens it), a picture is compared with the scans every [`EVERY`] on a thread
//! of its own; two checks in a row that agree on a shift of [`MOVED`] pixels or more put a
//! notice in the status bar with two ways out: shift the scans' maps by what was measured
//! (seconds, nothing projected), or scan again.
//!
//! With extra cameras (`SecondView`, `AudienceView`) that are on too, each is compared with its
//! own view in the scans, and the cameras together tell what moved: the projector (every camera
//! saw the light shift), one camera (it alone saw a shift), or only the daylight.

use super::scan::ScanData;
use super::LumapApp;
use lumap_core::words::count;
use lumap_sources::Frame;
use lumap_vision::placed::{CameraObservation, MoveCause};
use lumap_vision::shift::{self, Shift};
use serde::Serialize;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the camera is compared with the scans.
pub const EVERY: Duration = Duration::from_secs(15);
/// The farthest shift looked for, in camera pixels.
pub const REACH: u32 = 80;
/// A shift this many camera pixels or more is worth saying.
pub const MOVED: f64 = 2.0;
/// Two checks in a row agree when they are this close.
const AGREE: f64 = 1.5;
/// What the main camera is called in a diagnosis across cameras.
pub const MAIN_CAMERA: &str = "Main camera";

/// What one comparison found for one projector's scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    /// The projector whose scan it was.
    pub projector: String,
    /// Across, in camera pixels: what was at x in the scan's photo is at x + dx now.
    pub dx: f64,
    /// Down, in camera pixels.
    pub dy: f64,
    /// How far.
    pub moved: f64,
    /// How well the pictures matched, -1 to 1.
    pub score: f64,
    /// The match is good enough to believe.
    pub sure: bool,
}

impl Seen {
    fn of(projector: &str, s: Shift) -> Self {
        let round = |v: f64| (v * 10.0).round() / 10.0;
        Self {
            projector: projector.to_string(),
            dx: round(s.dx),
            dy: round(s.dy),
            moved: round(s.distance()),
            score: (s.score * 100.0).round() / 100.0,
            sure: s.sure(),
        }
    }
}

/// Compares a camera picture from `camera` with every scan taken at its size. Scans that record
/// another camera's name are skipped so a secondary desk webcam never triggers a main-camera
/// movement warning.
pub fn compare_for_camera(scans: &[Arc<ScanData>], camera: &str, frame: &Frame) -> Vec<Seen> {
    let now = lumap_vision::Gray::from_rgba(&super::camera::to_rgba(frame));
    scans
        .iter()
        .filter(|s| s.stats.camera.is_empty() || camera.is_empty() || s.stats.camera == camera)
        .filter(|s| s.white.width == now.width && s.white.height == now.height)
        .filter_map(|s| shift::estimate(&s.white, &now, REACH).map(|m| Seen::of(&s.projector, m)))
        .collect()
}

/// Compares a camera picture with every scan taken at its size.
pub fn compare(scans: &[Arc<ScanData>], frame: &Frame) -> Vec<Seen> {
    compare_for_camera(scans, "", frame)
}

/// The camera's shift when two checks in a row agree on one, over [`MOVED`]: the surest
/// reading of the latest check.
pub fn agreed(before: &[Seen], latest: &[Seen]) -> Option<Seen> {
    let best = |all: &[Seen]| {
        all.iter()
            .filter(|s| s.sure)
            .max_by(|a, b| a.score.total_cmp(&b.score))
            .cloned()
    };
    let (a, b) = (best(before)?, best(latest)?);
    let close = (a.dx - b.dx).hypot(a.dy - b.dy) <= AGREE;
    (close && b.moved >= MOVED).then_some(b)
}

/// What one check found: the main camera against each scan, and what moved when more than one
/// camera could be compared with the scans.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Check {
    /// The main camera's picture against each projector's scan.
    pub seen: Vec<Seen>,
    /// What moved, told apart by two cameras or more; `None` with only one to look through.
    pub cause: Option<MoveCause>,
}

/// An extra camera's newest picture, for a check.
pub struct SideLook {
    /// Its slot, which names its view in the scans.
    pub slot_id: String,
    /// What it is called, for the diagnosis.
    pub name: String,
    /// Its picture now.
    pub frame: Arc<Frame>,
}

/// One check: the main camera (`main_cam`, its picture `main`) against the scans, and with the
/// extra cameras `sides`, what moved.
pub fn check(scans: &[Arc<ScanData>], main_cam: &str, main: &Frame, sides: &[SideLook]) -> Check {
    let seen = compare_for_camera(scans, main_cam, main);
    let mut observations: Vec<CameraObservation> = scans
        .iter()
        .filter(|s| s.stats.camera.is_empty() || main_cam.is_empty() || s.stats.camera == main_cam)
        .find_map(|s| observe_camera(MAIN_CAMERA, &s.white, main))
        .into_iter()
        .collect();
    for side in sides {
        let seen_by_side = scans
            .iter()
            .filter_map(|s| s.views.get(&side.slot_id))
            .find_map(|view| observe_camera(&side.name, &view.white, &side.frame));
        observations.extend(seen_by_side);
    }
    let cause = (observations.len() >= 2).then(|| diagnose_multicam_move(&observations));
    Check { seen, cause }
}

/// What moved, in a sentence for the status bar: `None` while nothing did.
#[must_use]
pub fn diagnosis(cause: &MoveCause) -> Option<String> {
    Some(match cause {
        MoveCause::Steady => return None,
        MoveCause::ProjectorMoved => {
            "Projector shifted: every camera saw its light move. Scan again.".into()
        }
        MoveCause::CameraMoved { camera_id } if camera_id == MAIN_CAMERA => {
            "Main camera bumped: the other cameras held still, so the projector did not move. \
             Put the camera back, or re-align the scans to it."
                .into()
        }
        MoveCause::CameraMoved { camera_id } => format!(
            "Side camera bumped: {camera_id} moved while the main camera held still. Scan again \
             with it, or put it back."
        ),
        MoveCause::MultipleCamerasMoved(ids) => format!(
            "Cameras bumped: {} moved different ways. Scan again.",
            ids.join(", ")
        ),
        MoveCause::DaylightChanged => {
            "Daylight changed: neither the cameras nor the projector moved.".into()
        }
    })
}

/// The watch between frames.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    running: Option<Receiver<Check>>,
    last: Vec<Seen>,
    /// The camera's agreed shift since the scans, while it stands.
    pub moved: Option<Seen>,
    /// Disambiguated cause across multiple cameras, when available.
    pub multicam_cause: Option<MoveCause>,
    /// Scans being shifted: the notice waits for them.
    pub shifting: bool,
}

impl Watch {
    /// The status bar's notice, when there is one.
    pub fn notice(&self) -> Option<String> {
        if self.shifting && self.moved.is_some() {
            return Some("Re-aligning the scans to the camera...".into());
        }
        if let Some(cause) = &self.multicam_cause {
            // Daylight is said only when it explains a move the main camera saw.
            let daylight_alone = *cause == MoveCause::DaylightChanged && self.moved.is_none();
            if let Some(s) = diagnosis(cause).filter(|_| !daylight_alone) {
                return Some(s);
            }
        }
        let m = self.moved.as_ref()?;
        Some(format!("Camera moved {:.0} px since the scan", m.moved))
    }

    /// Takes in a finished check; true when it changed what the notice says.
    fn receive(&mut self) -> bool {
        let Some(rx) = &self.running else {
            return false;
        };
        let Ok(Check { seen, cause }) = rx.try_recv() else {
            return false;
        };
        self.running = None;
        let cause_before = std::mem::replace(&mut self.multicam_cause, cause);
        let moved = agreed(&self.last, &seen);
        // One check that sees the camera where the scan had it clears the notice.
        let still = seen
            .iter()
            .any(|s| s.sure && s.moved < MOVED && !self.shifting);
        self.last = seen;
        let before = self.moved.clone();
        if moved.is_some() {
            self.moved = moved;
        } else if still {
            self.moved = None;
        }
        before != self.moved || cause_before != self.multicam_cause
    }
}

impl LumapApp {
    /// Compares the camera with the scans now and then, when the camera is on anyway and no
    /// show or scan is running.
    pub(crate) fn watch_camera(&mut self, now: Instant) {
        let w = &mut self.live.moved;
        if w.receive() {
            if let Some(why) = w.multicam_cause.as_ref().and_then(diagnosis) {
                log::warn!("{why}");
            }
            if let Some(m) = &w.moved {
                log::warn!(
                    "the camera has moved {:.1} px since {}'s scan ({:+.1}, {:+.1})",
                    m.moved,
                    m.projector,
                    m.dx,
                    m.dy
                );
            }
            if says_rig_moved(w.moved.as_ref(), w.multicam_cause.as_ref()) {
                let clock = self.editor.sources.time();
                self.editor.note_rig_moved(clock);
            }
        }
        let busy = self.editor.show_mode || self.scan.as_ref().is_some_and(|s| !s.finished());
        if busy
            || self.live.moved.running.is_some()
            || self.live.moved.next.is_some_and(|t| now < t)
        {
            return;
        }
        let Some(main_cam) = self.camera_device() else {
            return;
        };
        let Some(frame) = self.camera.stream(&main_cam).and_then(|s| s.latest()) else {
            return;
        };
        let scans = self.editor.scans.ready();
        if scans.is_empty() {
            return;
        }
        // The extra cameras that are on anyway: nothing here opens one.
        let sides: Vec<SideLook> = self
            .editor
            .project
            .camera
            .view_cameras()
            .into_iter()
            .filter_map(|slot| {
                let frame = self.camera.stream(&slot.hub_key())?.latest()?;
                Some(SideLook {
                    slot_id: slot.id.clone(),
                    name: slot.name.clone(),
                    frame,
                })
            })
            .collect();
        let w = &mut self.live.moved;
        w.next = Some(now + EVERY);
        let (tx, rx) = channel();
        w.running = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(check(&scans, &main_cam, &frame, &sides));
        });
    }

    /// Shifts every scan taken at the camera's size by the camera's measured move, so they fit
    /// where it stands now. Returns how many are being shifted.
    pub(crate) fn follow_camera(&mut self, dx: f64, dy: f64) -> usize {
        let n = self.editor.scans.shift_all(dx, dy);
        self.live.moved.shifting = n > 0;
        self.editor.status = if n > 0 {
            format!(
                "Re-aligning {scans} to where the camera is now.",
                scans = count(n, "scan")
            )
        } else {
            "There is no scan to re-align.".into()
        };
        n
    }

    /// Takes in shifted scans; the notice goes once they are all in.
    pub(crate) fn followed_camera(&mut self) {
        let w = &mut self.live.moved;
        if w.shifting && !self.editor.scans.any_loading() {
            w.shifting = false;
            w.moved = None;
            w.last.clear();
            self.editor.status = "The scans fit the camera again.".into();
        }
    }
}

/// Measures one camera's image shift and ambient brightness delta against its scan baseline.
pub fn observe_camera(
    camera_id: &str,
    scan_white: &lumap_vision::Gray,
    now_frame: &Frame,
) -> Option<CameraObservation> {
    let now = lumap_vision::Gray::from_rgba(&super::camera::to_rgba(now_frame));
    if scan_white.width != now.width || scan_white.height != now.height {
        return None;
    }
    let shift = shift::estimate(scan_white, &now, REACH)?;
    let mean = |g: &lumap_vision::Gray| {
        let sum: u64 = g.data.iter().map(|&v| u64::from(v)).sum();
        sum as f64 / g.data.len().max(1) as f64
    };
    let light_changed = (mean(&now) - mean(scan_white)).abs() >= 12.0;
    Some(CameraObservation {
        camera_id: camera_id.to_string(),
        dx: shift.dx,
        dy: shift.dy,
        sure: shift.sure(),
        light_changed,
    })
}

/// Disambiguates projector move, single-camera move, or daylight across multiple cameras.
#[must_use]
pub fn diagnose_multicam_move(observations: &[CameraObservation]) -> MoveCause {
    lumap_vision::placed::classify_two_camera_move(observations)
}

/// Whether a new agreed move means the rig no longer fits its scan (the `Projector moved`
/// rule trigger): a move is there, and two cameras do not say it was only one camera or only
/// the daylight.
#[must_use]
pub fn says_rig_moved(moved: Option<&Seen>, cause: Option<&MoveCause>) -> bool {
    use MoveCause;
    let rig = match cause {
        Some(MoveCause::ProjectorMoved) => return true,
        Some(
            MoveCause::CameraMoved { .. }
            | MoveCause::MultipleCamerasMoved(_)
            | MoveCause::DaylightChanged,
        ) => false,
        Some(MoveCause::Steady) | None => true,
    };
    rig && moved.is_some()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_rig_move_fires_the_projector_moved_rule() {
        use MoveCause;
        let m = seen(6.0, 1.0, 0.8);
        assert!(says_rig_moved(Some(&m), None));
        assert!(!says_rig_moved(None, None));
        assert!(says_rig_moved(None, Some(&MoveCause::ProjectorMoved)));
        assert!(!says_rig_moved(Some(&m), Some(&MoveCause::DaylightChanged)));
        let one = MoveCause::CameraMoved {
            camera_id: "side".into(),
        };
        assert!(!says_rig_moved(Some(&m), Some(&one)));
        assert!(says_rig_moved(Some(&m), Some(&MoveCause::Steady)));
    }

    fn seen(dx: f64, dy: f64, score: f64) -> Seen {
        Seen::of("p", Shift { dx, dy, score })
    }

    #[test]
    fn two_checks_must_agree_on_a_real_move() {
        let moved = agreed(&[seen(5.0, 1.0, 0.8)], &[seen(5.5, 1.2, 0.7)]).unwrap();
        assert!((moved.dx - 5.5).abs() < 1e-9 && moved.sure);
        // They disagree, one is unsure, or the move is too small to matter.
        assert_eq!(agreed(&[seen(5.0, 1.0, 0.8)], &[seen(9.0, 1.0, 0.8)]), None);
        assert_eq!(agreed(&[seen(5.0, 1.0, 0.1)], &[seen(5.0, 1.0, 0.8)]), None);
        assert_eq!(agreed(&[seen(1.0, 0.5, 0.8)], &[seen(1.0, 0.5, 0.8)]), None);
        assert_eq!(agreed(&[], &[seen(5.0, 1.0, 0.8)]), None);
    }

    #[test]
    fn the_notice_comes_after_two_checks_and_goes_with_a_still_one() {
        let mut w = Watch::default();
        let feed = |w: &mut Watch, all: Vec<Seen>| {
            let (tx, rx) = channel();
            tx.send(Check {
                seen: all,
                cause: None,
            })
            .unwrap();
            w.running = Some(rx);
            w.receive()
        };
        assert!(!feed(&mut w, vec![seen(6.0, -3.0, 0.7)]));
        assert_eq!(w.notice(), None);
        assert!(feed(&mut w, vec![seen(6.2, -3.1, 0.7)]));
        assert_eq!(w.notice().unwrap(), "Camera moved 7 px since the scan");
        w.shifting = true;
        assert!(w.notice().unwrap().starts_with("Re-aligning"));
        w.shifting = false;
        assert!(feed(&mut w, vec![seen(0.2, 0.1, 0.9)]));
        assert_eq!(w.notice(), None);
        // Nothing running, nothing to take in.
        assert!(!w.receive());
    }

    #[test]
    fn a_shifted_scan_sees_the_same_projector_pixel_where_the_camera_now_sees_it() {
        let mut scan = crate::editor::wall::tests::leaning_scan("p");
        scan.folder = std::env::temp_dir().join(format!("lumap-moved-{}", std::process::id()));
        let photo = lumap_vision::Rgba::from_gray(&scan.white);
        scan.save(&photo).unwrap();
        let moved = scan.shifted(5.2, -2.0).unwrap();
        for (x, y) in [(60, 40), (100, 30), (40, 60)] {
            assert_eq!(moved.corr.get(x + 5, y - 2), scan.corr.get(x, y), "{x},{y}");
        }
        // What came in from beyond the old picture's edge was not seen.
        assert_eq!(moved.corr.get(0, 45), None);
        assert_eq!(moved.white.get(0, 45), 0);
        assert_eq!(moved.white.get(60, 40), scan.white.get(55, 42));
        // Saved: it loads back the same.
        let back = ScanData::load("p", &scan.folder).unwrap();
        // (The map is kept as 16-bit numbers: a hundredth of a pixel either way.)
        let near = |a: Option<lumap_core::geom::Vec2>, b: Option<lumap_core::geom::Vec2>| {
            a.zip(b).is_some_and(|(a, b)| a.distance(b) < 0.05)
        };
        assert!(near(back.corr.get(65, 38), scan.corr.get(60, 40)));
        // The store shifts every ready scan on a thread and takes them back in.
        let mut store = super::super::scan::ScanStore::default();
        store.put(back);
        assert_eq!(store.shift_all(-5.0, 2.0), 1);
        assert!(store.any_loading());
        // Shifting is seconds of work on a thread: a debug build under load takes its time.
        let deadline = Instant::now() + Duration::from_mins(1);
        while store.any_loading() && Instant::now() < deadline {
            store.receive();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!store.any_loading(), "the shifted scan never came back");
        let again = store.get("p").unwrap();
        assert!(near(again.corr.get(60, 40), scan.corr.get(60, 40)));
        let _ = std::fs::remove_dir_all(&scan.folder);
    }

    #[test]
    fn moved_check_uses_main_camera_and_ignores_desk_webcam() {
        let mut scan = crate::editor::wall::tests::leaning_scan("p");
        scan.stats.camera = "wall-cam".into();
        for y in 15..55 {
            for x in 20..70 {
                let v = if (35..55).contains(&x) && (25..45).contains(&y) {
                    40
                } else {
                    220
                };
                scan.white.set(x, y, v);
            }
        }
        let scans = vec![Arc::new(scan)];
        let altered_desk = Frame::solid(
            scans[0].white.width,
            scans[0].white.height,
            [200, 10, 10, 255],
        );
        assert!(
            compare_for_camera(&scans, "desk-cam", &altered_desk).is_empty(),
            "frames from desk-cam must not be compared against wall-cam scans"
        );
        let white_rgba = lumap_vision::Rgba::from_gray(&scans[0].white);
        let matching_wall = Frame {
            width: white_rgba.width,
            height: white_rgba.height,
            rgba: white_rgba.data,
        };
        let seen_wall = compare_for_camera(&scans, "wall-cam", &matching_wall);
        assert_eq!(seen_wall.len(), 1);
        assert!(seen_wall[0].moved < 0.5);
    }

    #[test]
    fn multicam_move_tells_projector_camera_and_daylight_apart() {
        use lumap_vision::Gray;
        let mut base = Gray::from_fn(48, 36, |x, y| {
            if (14..32).contains(&x) && (10..26).contains(&y) {
                200
            } else {
                30
            }
        });
        base.set(16, 12, 50);
        let shifted = Gray::from_fn(48, 36, |x, y| {
            base.get(x.saturating_sub(5), y.saturating_sub(1))
        });
        let brighter = Gray::from_fn(48, 36, |x, y| base.get(x, y).saturating_add(30));

        let to_frame = |g: &Gray| {
            let rgba = lumap_vision::Rgba::from_gray(g);
            Frame {
                width: rgba.width,
                height: rgba.height,
                rgba: rgba.data,
            }
        };

        // 1. Both shifted -> projector moved.
        let both = vec![
            observe_camera("main", &base, &to_frame(&shifted)).unwrap(),
            observe_camera("side", &base, &to_frame(&shifted)).unwrap(),
        ];
        assert_eq!(diagnose_multicam_move(&both), MoveCause::ProjectorMoved);

        // 2. Only side shifted -> side camera moved.
        let one = vec![
            observe_camera("main", &base, &to_frame(&base)).unwrap(),
            observe_camera("side", &base, &to_frame(&shifted)).unwrap(),
        ];
        assert_eq!(
            diagnose_multicam_move(&one),
            MoveCause::CameraMoved {
                camera_id: "side".into()
            }
        );

        // 3. Neither shifted, room brightness rose -> daylight.
        let day = vec![
            observe_camera("main", &base, &to_frame(&brighter)).unwrap(),
            observe_camera("side", &base, &to_frame(&brighter)).unwrap(),
        ];
        assert_eq!(diagnose_multicam_move(&day), MoveCause::DaylightChanged);
    }
}

/// The watch through the app with two camera streams, a main camera and a side one, each
/// against its own view in the scan.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod multicam_tests {
    use super::*;
    use crate::editor::scan::multicam::AuxScanView;
    use crate::editor::Editor;
    use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera, FakeRig};
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::{Gray, Rgba};
    use std::sync::Mutex;

    const W: u32 = 200;
    const H: u32 = 120;

    /// A room with plenty to match on, seen moved by `(dx, dy)` camera pixels.
    fn room(dx: i64, dy: i64) -> Gray {
        Gray::from_fn(W, H, |x, y| {
            let (bx, by) = (
                (i64::from(x) - dx).div_euclid(6),
                (i64::from(y) - dy).div_euclid(5),
            );
            let h = (bx.wrapping_mul(2_654_435_761) ^ by.wrapping_mul(40_503))
                .wrapping_mul(2_246_822_519);
            (30 + (h >> 7).rem_euclid(200)) as u8
        })
    }

    fn frame(g: &Gray) -> Frame {
        let rgba = Rgba::from_gray(g);
        Frame {
            width: rgba.width,
            height: rgba.height,
            rgba: rgba.data,
        }
    }

    fn nothing_mapped() -> lumap_vision::correspondence::Correspondence {
        lumap_vision::correspondence::Correspondence {
            cam_w: W,
            cam_h: H,
            proj_w: 160,
            proj_h: 90,
            proj: vec![[f32::NAN; 2]; (W * H) as usize],
            confidence: vec![255; (W * H) as usize],
            band: Vec::new(),
        }
    }

    fn scan_of(folder: std::path::PathBuf, camera: &str) -> ScanData {
        let white = room(0, 0);
        ScanData::build(
            "left",
            folder,
            camera,
            nothing_mapped(),
            white.clone(),
            white.clone(),
            &Rgba::from_gray(&white),
            &ScanStats {
                valid_fraction: 1.0,
                mean_contrast: 0.8,
                bits_x: 7,
                bits_y: 6,
            },
        )
    }

    struct TwoCameras {
        app: LumapApp,
        rig: Arc<FakeRig>,
        main: Arc<Mutex<Frame>>,
        side: Arc<Mutex<Frame>>,
        _dirs: (tempfile::TempDir, tempfile::TempDir),
    }

    /// The app with a scan of `left` seen by both cameras, both cameras on.
    fn two_cameras(main_name: &str, side_name: &str) -> TwoCameras {
        let dirs = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut scan = scan_of(dirs.0.path().to_path_buf(), main_name);
        let side_scan = scan_of(dirs.1.path().to_path_buf(), side_name);
        scan.views.insert(
            "side".into(),
            AuxScanView {
                camera_id: "side".into(),
                camera_name: "Side".into(),
                role: CameraRole::SecondView,
                corr: side_scan.corr.clone(),
                map: side_scan.map.clone(),
                white: side_scan.white.clone(),
                black: side_scan.black.clone(),
                stats: side_scan.stats.clone(),
                lag_ms: 0,
            },
        );
        let mut p = demo_project();
        p.camera.device = main_name.into();
        p.camera.views.push(CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind: CameraKind::Device {
                device: side_name.into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        });
        let mut e = Editor::new(p, None);
        e.scans.put(scan);
        let mut app = crate::editor::ui_tests::app(e);

        let still = frame(&room(0, 0));
        let main = Arc::new(Mutex::new(still.clone()));
        let side = Arc::new(Mutex::new(still));
        let camera = |name: &str, shown: &Arc<Mutex<Frame>>| {
            let shown = Arc::clone(shown);
            FakeCamera::stepped(
                vec![CameraInfo::new(name, name)],
                Arc::new(move |_| shown.lock().unwrap().clone()),
            )
        };
        let rig = Arc::new(FakeRig::new(vec![
            camera(main_name, &main),
            camera(side_name, &side),
        ]));
        let backend: Arc<dyn CameraBackend> = rig.clone();
        app.editor.cameras = Arc::clone(&backend);
        app.camera =
            crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
        let opened = crate::editor::camera::fakes::eventually(|| {
            let now = Instant::now();
            let a = app.camera.ensure(main_name, now).is_some();
            let b = app.camera.ensure(side_name, now).is_some();
            a && b
        });
        assert!(opened, "the cameras never opened");
        TwoCameras {
            app,
            rig,
            main,
            side,
            _dirs: dirs,
        }
    }

    impl TwoCameras {
        /// Both cameras now see the room moved as given, and send that picture.
        fn see(&self, main: (i64, i64), side: (i64, i64)) {
            *self.main.lock().unwrap() = frame(&room(main.0, main.1));
            *self.side.lock().unwrap() = frame(&room(side.0, side.1));
            self.rig.camera(0).advance();
            self.rig.camera(1).advance();
        }

        /// Runs one check at `at` and takes in what it found.
        fn check(&mut self, at: Instant) {
            self.app.watch_camera(at);
            assert!(self.app.live.moved.running.is_some(), "no check started");
            let deadline = Instant::now() + Duration::from_secs(30);
            while self.app.live.moved.running.is_some() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
                self.app.watch_camera(at);
            }
            assert!(
                self.app.live.moved.running.is_none(),
                "the check never ended"
            );
        }

        /// Two checks in a row, as the watch needs to believe a move.
        fn two_checks(&mut self) {
            let t0 = Instant::now();
            self.check(t0);
            self.check(t0 + EVERY);
        }
    }

    #[test]
    fn both_cameras_seeing_the_light_move_say_the_projector_shifted() {
        let mut t = two_cameras("Main cam, projector bumped", "Side cam, projector bumped");
        t.see((6, 1), (6, 1));
        t.two_checks();
        let w = &t.app.live.moved;
        assert!(w.moved.is_some(), "the main camera saw the move");
        assert_eq!(w.multicam_cause, Some(MoveCause::ProjectorMoved));
        assert!(w.notice().unwrap().starts_with("Projector shifted"));
    }

    #[test]
    fn only_the_main_camera_seeing_a_move_says_it_was_bumped() {
        let mut t = two_cameras("Main cam, bumped itself", "Side cam, held still");
        t.see((6, 1), (0, 0));
        t.two_checks();
        let w = &t.app.live.moved;
        assert_eq!(
            w.multicam_cause,
            Some(MoveCause::CameraMoved {
                camera_id: MAIN_CAMERA.into()
            })
        );
        assert!(w.notice().unwrap().starts_with("Main camera bumped"));
        assert!(
            !says_rig_moved(w.moved.as_ref(), w.multicam_cause.as_ref()),
            "a bumped camera is not a moved projector"
        );
    }

    #[test]
    fn only_the_side_camera_seeing_a_move_says_the_side_camera_was_bumped() {
        let mut t = two_cameras("Main cam, side bumped", "Side cam, bumped itself");
        t.see((0, 0), (-5, 2));
        t.two_checks();
        let w = &t.app.live.moved;
        assert_eq!(w.moved, None, "the main camera is where it was");
        assert_eq!(
            w.multicam_cause,
            Some(MoveCause::CameraMoved {
                camera_id: "Side".into()
            })
        );
        assert!(w.notice().unwrap().starts_with("Side camera bumped: Side"));
    }

    #[test]
    fn every_cause_has_a_plain_sentence_and_daylight_alone_says_nothing() {
        assert_eq!(diagnosis(&MoveCause::Steady), None);
        assert!(diagnosis(&MoveCause::MultipleCamerasMoved(vec![
            "A".into(),
            "B".into()
        ]))
        .unwrap()
        .contains("A, B"));
        assert!(diagnosis(&MoveCause::DaylightChanged)
            .unwrap()
            .starts_with("Daylight changed"));
        let mut w = Watch {
            multicam_cause: Some(MoveCause::DaylightChanged),
            ..Watch::default()
        };
        assert_eq!(w.notice(), None, "nothing moved, nothing to say");
        w.moved = Some(Seen::of(
            "p",
            Shift {
                dx: 5.0,
                dy: 0.0,
                score: 0.9,
            },
        ));
        assert!(w.notice().unwrap().starts_with("Daylight changed"));
    }
}
