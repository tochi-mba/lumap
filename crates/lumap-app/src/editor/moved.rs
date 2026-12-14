//! "The camera has moved": the camera's picture now compared with each scan's photo of the room.
//!
//! A scan's map holds only while the camera stays where it was. When the camera is on anyway
//! (nothing here opens it), a picture is compared with the scans every [`EVERY`] on a thread
//! of its own; two checks in a row that agree on a shift of [`MOVED`] pixels or more put a
//! notice in the status bar with two ways out: shift the scans' maps by what was measured
//! (seconds, nothing projected), or scan again.

use super::scan::ScanData;
use super::LumapApp;
use lumap_sources::Frame;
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

/// The watch between frames.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    running: Option<Receiver<Vec<Seen>>>,
    last: Vec<Seen>,
    /// The camera's agreed shift since the scans, while it stands.
    pub moved: Option<Seen>,
    /// Disambiguated cause across multiple cameras, when available.
    pub multicam_cause: Option<lumap_vision::placed::MoveCause>,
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
            if let Some(s) = cause.sentence() {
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
        let Ok(seen) = rx.try_recv() else {
            return false;
        };
        self.running = None;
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
        before != self.moved
    }
}

impl LumapApp {
    /// Compares the camera with the scans now and then, when the camera is on anyway and no
    /// show or scan is running.
    pub(crate) fn watch_camera(&mut self, now: Instant) {
        let w = &mut self.live.moved;
        if w.receive() {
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
        let w = &mut self.live.moved;
        w.next = Some(now + EVERY);
        let (tx, rx) = channel();
        w.running = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(compare_for_camera(&scans, &main_cam, &frame));
        });
    }

    /// Shifts every scan taken at the camera's size by the camera's measured move, so they fit
    /// where it stands now. Returns how many are being shifted.
    pub(crate) fn follow_camera(&mut self, dx: f64, dy: f64) -> usize {
        let n = self.editor.scans.shift_all(dx, dy);
        self.live.moved.shifting = n > 0;
        self.editor.status = if n > 0 {
            format!("Re-aligning {n} scan(s) to where the camera is now.")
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
#[cfg(test)]
pub fn observe_camera(
    camera_id: &str,
    scan_white: &lumap_vision::Gray,
    now_frame: &Frame,
) -> Option<lumap_vision::placed::CameraObservation> {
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
    Some(lumap_vision::placed::CameraObservation {
        camera_id: camera_id.to_string(),
        dx: shift.dx,
        dy: shift.dy,
        sure: shift.sure(),
        light_changed,
    })
}

/// Disambiguates projector move, single-camera move, or daylight across multiple cameras.
#[cfg(test)]
pub fn diagnose_multicam_move(
    observations: &[lumap_vision::placed::CameraObservation],
) -> lumap_vision::placed::MoveCause {
    lumap_vision::placed::classify_two_camera_move(observations)
}

/// Whether a new agreed move means the rig no longer fits its scan (the `Projector moved`
/// rule trigger): a move is there, and two cameras do not say it was only one camera or only
/// the daylight.
#[must_use]
pub fn says_rig_moved(
    moved: Option<&Seen>,
    cause: Option<&lumap_vision::placed::MoveCause>,
) -> bool {
    use lumap_vision::placed::MoveCause;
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
        use lumap_vision::placed::MoveCause;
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
            tx.send(all).unwrap();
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
        assert_eq!(
            diagnose_multicam_move(&both),
            lumap_vision::placed::MoveCause::ProjectorMoved
        );

        // 2. Only side shifted -> side camera moved.
        let one = vec![
            observe_camera("main", &base, &to_frame(&base)).unwrap(),
            observe_camera("side", &base, &to_frame(&shifted)).unwrap(),
        ];
        assert_eq!(
            diagnose_multicam_move(&one),
            lumap_vision::placed::MoveCause::CameraMoved {
                camera_id: "side".into()
            }
        );

        // 3. Neither shifted, room brightness rose -> daylight.
        let day = vec![
            observe_camera("main", &base, &to_frame(&brighter)).unwrap(),
            observe_camera("side", &base, &to_frame(&brighter)).unwrap(),
        ];
        assert_eq!(
            diagnose_multicam_move(&day),
            lumap_vision::placed::MoveCause::DaylightChanged
        );
    }
}
