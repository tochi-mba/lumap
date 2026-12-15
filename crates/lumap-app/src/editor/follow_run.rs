//! Projector Follow at run time: while the ambient scene is on the wall, a quiet position check
//! of one scanned projector every [`follow::WATCH_EVERY`] (its white, then its black, the way
//! `lab/placed.rs` checks a projector). A small slide moves the anchored surfaces back onto the
//! room by themselves, with a toast; a big one, or a face that fell off the picture, stops the
//! pieces it carried and raises the moved-projector alert with its Redesign wizard.

use super::follow::{self, FollowOutcome};
use super::lab::placed;
use super::panels::shell::Toast;
use super::LumapApp;
use lumap_core::words::count;
use serde_json::Value;
use std::sync::Arc;
use std::time::Instant;

/// How many toasts are kept on screen at once.
const TOASTS: usize = 3;

impl LumapApp {
    /// The ambient scene is on the wall: the room idles in it, or it is previewed there.
    fn ambient_on_wall(&self) -> bool {
        !self.editor.project.ambient.pieces.is_empty() && self.editor.ambient_wall_mix() > 0.5
    }

    /// Nothing else has the wall or the camera: a check may put its white up.
    fn wall_free_for_follow(&mut self) -> bool {
        self.editor.wall_can_be_borrowed()
            && !self.scan_running()
            && self.live.auto_placed.is_none()
            && !self.lab.checking_the_wall()
            && !self.live.align.busy()
            && self.live.beacon.is_none()
            && self.editor.scan_pattern.is_none()
            // Its full white would light whoever the dimming keeps out of the light.
            && self.editor.beams.is_empty()
            && self.camera_device().is_some()
    }

    /// Advances the quiet check under way, or starts the next one when it is due. Call it every
    /// frame.
    pub(crate) fn tick_follow(&mut self, now: Instant) {
        if let Some(mut run) = self.live.follow_run.take() {
            match run.tick(self, now) {
                None => self.live.follow_run = Some(run),
                Some(Ok(answer)) => {
                    let projector = run.projector().to_string();
                    self.take_follow_check(&projector, &answer, now);
                }
                Some(Err(why)) => {
                    log::info!("projector follow: cannot check {}: {why}", run.projector());
                }
            }
            return;
        }
        // An alert answered (Re-fit, Redesign or Ignore) settles the slide it was about.
        if self.live.moved_alert.is_none() {
            if let Some((projector, scan_id, total)) = self.live.follow_watch.pending.take() {
                self.live
                    .follow_watch
                    .followed_now(&projector, scan_id, total);
            }
        }
        let active = self.ambient_on_wall() && self.live.moved_alert.is_none();
        if !self.live.follow_watch.due(active, now) {
            return;
        }
        if !self.wall_free_for_follow() {
            // Due still: tried again as soon as the wall is free.
            self.live.follow_watch.next_check = Some(now);
            return;
        }
        let Some(projector) = self.next_follow_projector() else {
            return;
        };
        match placed::Run::start(self, &projector) {
            Ok(run) => self.live.follow_run = Some(run),
            Err(why) => log::info!("projector follow: cannot check {projector}: {why}"),
        }
    }

    /// The next scanned projector, with its window open and ambient pieces on it, to check:
    /// each in turn.
    fn next_follow_projector(&mut self) -> Option<String> {
        let p = &self.editor.project;
        let ready: Vec<String> = p
            .outputs
            .iter()
            .filter(|o| self.editor.open_outputs.contains(&o.id))
            .filter(|o| self.editor.scans.get(&o.id).is_some())
            .filter(|o| {
                p.ambient
                    .pieces
                    .iter()
                    .any(|pc| p.surface(&pc.surface).is_some_and(|s| s.output == o.id))
            })
            .map(|o| o.id.clone())
            .collect();
        if ready.is_empty() {
            return None;
        }
        let w = &mut self.live.follow_watch;
        let pick = ready[w.turn % ready.len()].clone();
        w.turn = w.turn.wrapping_add(1);
        Some(pick)
    }

    /// Takes in a finished check's answer (the lab's projector check JSON).
    fn take_follow_check(&mut self, projector: &str, answer: &Value, now: Instant) {
        // Too little of its light seen to tell (daylight), or none at all: nothing to follow.
        if answer["moved"].as_bool().is_none() {
            log::info!("projector follow: {}", answer["say"].as_str().unwrap_or(""));
            return;
        }
        let (Some(dx), Some(dy)) = (answer["dx"].as_f64(), answer["dy"].as_f64()) else {
            return;
        };
        self.follow_slide(projector, dx, dy, now);
    }

    /// Follows `projector`'s light having moved `(dx_cam, dy_cam)` camera pixels since its scan:
    /// a small slide moves its anchored surfaces back with a toast, a big one (or a face off its
    /// picture) raises the moved-projector alert.
    pub(crate) fn follow_slide(
        &mut self,
        projector: &str,
        dx_cam: f64,
        dy_cam: f64,
        now: Instant,
    ) -> FollowOutcome {
        let Some(scan) = self.editor.scans.get(projector) else {
            return FollowOutcome::Unchanged;
        };
        let Some(out) = self.editor.project.output(projector) else {
            return FollowOutcome::Unchanged;
        };
        let Some(total) = follow::projector_slide(
            &scan.corr,
            scan.lit,
            dx_cam,
            dy_cam,
            (out.width, out.height),
        ) else {
            return FollowOutcome::Unchanged;
        };
        let scan_id = Arc::as_ptr(&scan) as usize;
        let (dx, dy) = self.live.follow_watch.unfollowed(projector, scan_id, total);
        let missing = follow::fallen_faces(&self.editor, projector, dx, dy);
        let candidates = follow::candidates_from_scan(&scan);
        let outcome =
            follow::evaluate_slide(&mut self.editor, projector, dx, dy, missing, &candidates);
        match &outcome {
            FollowOutcome::Unchanged => {}
            FollowOutcome::AutoRefitted { surfaces, px } => {
                self.live
                    .follow_watch
                    .followed_now(projector, scan_id, total);
                let text = format!(
                    "{projector} slid {px:.0} px: lumap moved {surfaces} back onto \
                     the room.",
                    surfaces = count(*surfaces, "surface")
                );
                log::info!("{text}");
                self.editor.status.clone_from(&text);
                self.panels.toasts.push(Toast { text, born: now });
                let excess = self.panels.toasts.len().saturating_sub(TOASTS);
                self.panels.toasts.drain(..excess);
            }
            FollowOutcome::Alerted(alert) => {
                log::warn!(
                    "{projector} moved {:.0} px since its scan: asking to re-fit or redesign",
                    alert.px
                );
                self.live.follow_watch.pending = Some((projector.to_string(), scan_id, total));
                self.live.moved_alert = Some(alert.clone());
            }
        }
        outcome
    }
}

/// Projector Follow through the app: the ambient scene up, a projector's light seen moved by
/// the camera during the quiet check, and what follows.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::{Editor, LumapApp};
    use eframe::egui;
    use egui_kittest::kittest::Queryable;
    use lumap_core::geom::Vec2;
    use lumap_core::project::{demo_project, Piece};
    use lumap_core::warp::{Quad, WarpKind};
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use lumap_sources::Frame;
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::{Gray, Rgba};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const W: u32 = 200;
    const H: u32 = 120;
    /// Where the projector lit the room at the scan, in the camera's picture.
    const LIT: [u32; 4] = [40, 20, 160, 100];

    fn room_frame(lit: Option<[u32; 4]>) -> Frame {
        Frame::from_fn(W, H, |x, y| {
            let block = (x / 9).wrapping_mul(2_654_435_761) ^ (y / 7).wrapping_mul(40_503);
            let room = (20 + (block.wrapping_mul(2_246_822_519) >> 27) * 2) as u8;
            let on = lit.is_some_and(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]);
            let v = if on { room.saturating_add(150) } else { room };
            [v, v, v, 255]
        })
    }

    fn gray(f: &Frame) -> Gray {
        Gray::from_rgba(&Rgba {
            width: f.width,
            height: f.height,
            data: f.rgba.clone(),
        })
    }

    /// The scan's map: `LIT` holds a 160 by 90 projector, 4/3 projector pixels a camera pixel
    /// across and 9/8 down.
    fn linear_map() -> lumap_vision::correspondence::Correspondence {
        let mut proj = vec![[f32::NAN; 2]; (W * H) as usize];
        for y in LIT[1]..LIT[3] {
            for x in LIT[0]..LIT[2] {
                proj[(y * W + x) as usize] = [
                    (x - LIT[0]) as f32 * 4.0 / 3.0,
                    (y - LIT[1]) as f32 * 9.0 / 8.0,
                ];
            }
        }
        lumap_vision::correspondence::Correspondence {
            cam_w: W,
            cam_h: H,
            proj_w: 160,
            proj_h: 90,
            proj,
            confidence: vec![255; (W * H) as usize],
            band: Vec::new(),
        }
    }

    struct Room {
        app: LumapApp,
        shown: Arc<Mutex<Frame>>,
        camera: Arc<FakeCamera>,
        _dir: tempfile::TempDir,
    }

    /// The left projector (160 by 90) scanned, its window open, an ambient piece on a surface
    /// in the middle of its picture, and the scene up on the wall.
    fn room(name: &str) -> Room {
        let dir = tempfile::tempdir().unwrap();
        let mut p = demo_project();
        p.camera.device = name.into();
        let left = p.outputs.iter_mut().find(|o| o.id == "left").unwrap();
        left.width = 160;
        left.height = 90;
        left.scan = Some(dir.path().display().to_string());
        let src = p.sources[0].id.clone();
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.4, 0.4),
                Vec2::new(0.6, 0.4),
                Vec2::new(0.6, 0.6),
                Vec2::new(0.4, 0.6),
            ],
        });
        p.ambient.put(Piece::new("leaves", "wall-left", &src));
        p.ambient.fade_seconds = 1.0;

        let (white, black) = (room_frame(Some(LIT)), room_frame(None));
        let scan = crate::editor::scan::ScanData::build(
            "left",
            dir.path().to_path_buf(),
            name,
            linear_map(),
            gray(&white),
            gray(&black),
            &Rgba {
                width: W,
                height: H,
                data: white.rgba.clone(),
            },
            &ScanStats {
                valid_fraction: 1.0,
                mean_contrast: 0.8,
                bits_x: 7,
                bits_y: 6,
            },
        );
        let mut e = Editor::new(p, None);
        e.scans.put(scan);
        let mut app = crate::editor::ui_tests::app(e);
        app.editor.open_outputs = vec!["left".into()];

        let shown = Arc::new(Mutex::new(black));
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

        // The ambient scene comes up on the wall.
        app.editor.ambient_show(true);
        let mut t = 0.0;
        while t < 3.0 {
            app.editor.tick_show(t);
            t += 0.1;
        }
        assert!(app.editor.ambient_wall_mix() > 0.5, "the scene is not up");
        Room {
            app,
            shown,
            camera,
            _dir: dir,
        }
    }

    impl Room {
        /// Runs one quiet check, due now, with the projector's light landing on `lit` in the
        /// camera's picture while it shows white.
        fn check(&mut self, lit: [u32; 4]) {
            let (white, black) = (room_frame(Some(lit)), room_frame(None));
            let t0 = Instant::now();
            self.app.live.follow_watch.next_check = Some(t0);
            let mut started = false;
            for step in 0..120 {
                let now = t0 + Duration::from_millis(step * 400);
                let is_white = self
                    .app
                    .editor
                    .scan_pattern
                    .as_ref()
                    .is_some_and(|(_, pat)| pat.rgba.first().copied().unwrap_or(0) > 127);
                *self.shown.lock().unwrap() = if is_white {
                    white.clone()
                } else {
                    black.clone()
                };
                self.camera.advance();
                self.app.tick_follow(now);
                if self.app.live.follow_run.is_some() {
                    started = true;
                } else if started {
                    break;
                }
            }
            assert!(started, "no check started");
            assert!(self.app.live.follow_run.is_none(), "the check never ended");
            assert!(
                self.app.editor.scan_pattern.is_none(),
                "the projector was given back"
            );
        }

        fn corners(&self) -> [Vec2; 4] {
            match &self.app.editor.project.surface("wall-left").unwrap().warp {
                WarpKind::Quad(q) => q.corners,
                WarpKind::Bezier(b) => b.outer_quad().corners,
            }
        }
    }

    #[test]
    fn a_small_slide_moves_the_surfaces_back_by_themselves() {
        let mut r = room("Camera watching a projector slide a little");
        // Bumped 9 camera pixels right: 12 of its own pixels, 7.5 % of its picture.
        r.check([LIT[0] + 9, LIT[1], LIT[2] + 9, LIT[3]]);
        let moved = 0.4 - r.corners()[0].x;
        assert!((0.05..0.1).contains(&moved), "moved {moved}");
        assert!((r.corners()[0].y - 0.4).abs() < 0.02);
        assert!(
            r.app.live.moved_alert.is_none(),
            "no alert for a small slide"
        );
        assert!(r
            .app
            .panels
            .toasts
            .last()
            .is_some_and(|t| t.text.contains("slid")));
        assert!(r.app.editor.project.ambient.pieces[0].visible);

        // The next check sees the same slide against the scan: already followed, nothing moves.
        let before = r.corners();
        r.check([LIT[0] + 9, LIT[1], LIT[2] + 9, LIT[3]]);
        assert!((r.corners()[0].x - before[0].x).abs() < 0.015);
        assert!(r.app.live.moved_alert.is_none());
    }

    #[test]
    fn a_big_slide_stops_the_pieces_and_asks_through_the_redesign_prompt() {
        let mut r = room("Camera watching a projector slide a lot");
        // Bumped 30 camera pixels right: 40 of its own pixels.
        r.check([LIT[0] + 30, LIT[1], LIT[2] + 30, LIT[3]]);
        let alert = r.app.live.moved_alert.clone().unwrap();
        assert_eq!(alert.projector, "left");
        assert!(alert.px > 20.0, "{}", alert.px);
        assert_eq!(alert.stopped_pieces, vec!["leaves".to_string()]);
        assert!(!r.app.editor.project.ambient.pieces[0].visible);
        assert!(
            (r.corners()[0].x - 0.4).abs() < 1e-9,
            "nothing moved by itself"
        );
        // No further check while the alert stands.
        r.app.live.follow_watch.next_check = Some(Instant::now());
        r.app.tick_follow(Instant::now() + Duration::from_secs(1));
        assert!(r.app.live.follow_run.is_none());

        // The editor shows the prompt with its way into the Redesign wizard.
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), r.app);
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        assert!(h.query_by_label("The projector moved").is_some());
        assert!(h.query_by_label("Redesign").is_some());
        // Ignored, the slide counts as answered: the next check does not ask again.
        h.get_by_label("Ignore").click();
        h.run_steps(3);
        assert!(h.state().live.moved_alert.is_none());
        h.state_mut().tick_follow(Instant::now());
        assert!(h.state().live.follow_watch.pending.is_none());
        assert!(h.state().live.follow_watch.followed.contains_key("left"));
    }
}
