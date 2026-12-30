//! Projector Follow at run time. For whoever switched it on, a position check of one scanned
//! projector every [`follow::WATCH_EVERY`] while the ambient scene is on the wall (its white, then
//! its black, the way `lab/placed.rs` checks a projector), unless the room is better left alone
//! ([`crate::editor::Editor::check_waits`]).
//!
//! Only a projector that really moved moves anything: a small slide takes the anchored surfaces
//! back onto the room, with a toast; a big one, or a face that fell off the picture, stops the
//! pieces it carried and raises the moved-projector alert with its Redesign wizard. Somebody in
//! the light leaves everything where it is; something that stays in it is asked about.

use super::follow::{self, FollowOutcome, LightNotice};
use super::lab::placed;
use super::panels::shell::Toast;
use super::LumapApp;
use lumap_core::bumped_pieces::{BumpChoice, PieceVisibilitySnapshot};
use lumap_core::words::count;
use lumap_vision::sides::Answer;
use std::sync::Arc;
use std::time::Instant;

/// How many toasts are kept on screen at once.
const TOASTS: usize = 3;
/// Two checks of a projector that stands still may differ by this many camera pixels.
const SAME_CAMERA_PX: f64 = 1.5;

/// What lumap asks about once something has stayed in the light of `projector`.
pub(crate) fn new_in_the_light(projector: &str) -> String {
    format!("Something new stands in the light of the projector {projector}.")
}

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
            // A put-back asked for has the wall next: its dots are not photographed under white.
            && !self.live.put_back.busy()
            // A ring somebody holds a thing in is read by its light.
            && !self.editor.borrow.up()
            // Its full white would light whoever the dimming keeps out of the light.
            && self.editor.beams.is_empty()
            && self.camera_device().is_some()
    }

    /// Advances the quiet check under way, or starts the next one when it is due. Call it every
    /// frame.
    pub(crate) fn tick_follow(&mut self, now: Instant) {
        self.live
            .follow_watch
            .step_bump_fade(now, self.editor.project.blackout);
        let waits = self.editor.check_waits();
        if let Some(mut run) = self.live.follow_run.take() {
            if let Some(why) = waits {
                // Blacked out, switched off: the white goes at once.
                self.editor.scan_pattern = None;
                log::info!(
                    "projector follow: stopped checking {}: {why}",
                    run.projector()
                );
                return;
            }
            match run.tick_found(self, now) {
                None => self.live.follow_run = Some(run),
                Some(Ok(found)) => self.take_follow_check(&found, now),
                Some(Err(why)) => {
                    log::info!("projector follow: cannot check {}: {why}", run.projector());
                }
            }
            return;
        }
        // An alert answered (Put it back, Choose new places or Leave it) settles the slide it
        // was about.
        if self.live.moved_alert.is_none() {
            if self.live.follow_watch.bump_hide.is_waiting() && !self.live.put_back.under_way() {
                self.live
                    .follow_watch
                    .answer_bump_alert(BumpChoice::PutItBack);
            }
            if let Some((projector, scan_id, total)) = self.live.follow_watch.pending.take() {
                self.live
                    .follow_watch
                    .followed_now(&projector, scan_id, total);
            }
        }
        let asked = self.live.moved_alert.is_some() || self.live.light_notice.is_some();
        let active = waits.is_none() && self.ambient_on_wall() && !asked;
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
            .filter(|o| {
                self.editor.scans.get(&o.id).is_some_and(|scan| {
                    let id = Arc::as_ptr(&scan) as usize;
                    !self.live.follow_watch.is_left(&o.id, id)
                })
            })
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

    /// Takes in a finished check: moves the scene only when the projector moved.
    fn take_follow_check(&mut self, found: &placed::Found, now: Instant) {
        let projector = found.report.projector.as_str();
        log::info!("projector follow: {}", found.report.say);
        let (Some(p), Some(scan)) = (&found.placed, self.editor.scans.get(projector)) else {
            return;
        };
        let scan_id = Arc::as_ptr(&scan) as usize;
        let ask = |say: String| {
            Some(LightNotice {
                projector: projector.to_string(),
                scan_id,
                say,
            })
        };
        let slide = match p.answer {
            // Where it was at the scan: a slide followed earlier has been put back.
            Answer::Still => (0.0, 0.0),
            Answer::Moved { dx, dy } => (dx, dy),
            Answer::InTheWay => {
                // Somebody is there: nothing moves, and it is looked at again later.
                if self.live.follow_watch.in_the_way(projector, scan_id) {
                    self.live.light_notice = ask(new_in_the_light(projector));
                }
                return;
            }
            Answer::Reshaped => {
                self.live.light_notice = ask(found.report.say.clone());
                return;
            }
            Answer::CannotTell => return,
        };
        self.live.follow_watch.way_is_free(projector);
        let Some(out) = self.editor.project.output(projector) else {
            return;
        };
        let size = (out.width, out.height);
        let corr = &scan.corr;
        let total = follow::in_output_pixels(slide, (corr.proj_w, corr.proj_h), size);
        let left = self.live.follow_watch.unfollowed(projector, scan_id, total);
        let far = left.0.hypot(left.1);
        if self.live.follow_watch.followed.contains_key(projector) {
            let same = follow::in_output_pixels(
                (p.grain * SAME_CAMERA_PX, 0.0),
                (corr.proj_w, corr.proj_h),
                size,
            );
            if far <= same.0 {
                return;
            }
        }
        if !found.camera_known && far >= lumap_vision::follow::IGNORE_PX {
            // It may be the camera that was nudged: nothing moves on a guess.
            self.live.light_notice = ask(found.report.say.clone());
            return;
        }
        self.follow_slide(projector, total, now);
    }

    /// The light notice was answered: the projector's light stays as it is now (`stays`), or it
    /// is scanned again.
    pub(crate) fn answer_light_notice(&mut self, stays: bool) {
        let Some(n) = self.live.light_notice.take() else {
            return;
        };
        if stays {
            self.live.follow_watch.leave_it(&n.projector, n.scan_id);
            self.editor.status = format!(
                "lumap leaves {} as it is until you scan again.",
                n.projector
            );
        }
    }

    /// Follows `projector`'s picture having slid `total` of its own pixels since its scan: a
    /// small slide moves its anchored surfaces back with a toast, a big one (or a face off its
    /// picture) raises the moved-projector alert.
    pub(crate) fn follow_slide(
        &mut self,
        projector: &str,
        total: (f64, f64),
        now: Instant,
    ) -> FollowOutcome {
        let Some(scan) = self.editor.scans.get(projector) else {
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
                let snapshots: Vec<PieceVisibilitySnapshot> = self
                    .editor
                    .project
                    .ambient
                    .pieces
                    .iter()
                    .filter_map(|piece| {
                        let s = self.editor.project.surface(&piece.surface)?;
                        Some(PieceVisibilitySnapshot {
                            id: piece.id.clone(),
                            projector: s.output.clone(),
                            saved_visible: piece.visible,
                        })
                    })
                    .collect();
                self.live
                    .follow_watch
                    .begin_bump_alert(projector, &snapshots);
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
        p.ambient.check_position = true;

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
        e.fixed_clock_secs = Some(14.0 * 3600.0);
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
            self.check_seeing(&room_frame(Some(lit)));
        }

        /// Runs one quiet check with somebody sitting at the left of the projector's light.
        fn check_past_somebody(&mut self) {
            let (lit, dark) = (room_frame(Some(LIT)), room_frame(None));
            self.check_seeing(&Frame::from_fn(W, H, |x, y| {
                let from = if x < LIT[0] + 25 && y >= LIT[1] + 20 {
                    &dark
                } else {
                    &lit
                };
                let i = ((y * W + x) * 4) as usize;
                [from.rgba[i], from.rgba[i + 1], from.rgba[i + 2], 255]
            }));
        }

        /// Runs one quiet check, due now, with the camera seeing `white` while it is up.
        fn check_seeing(&mut self, white: &Frame) {
            let black = room_frame(None);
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
    fn somebody_in_the_light_moves_nothing_and_is_asked_about_the_third_time() {
        let mut r = room("Camera watching somebody sit down");
        let before = r.corners();
        for _ in 0..2 {
            r.check_past_somebody();
            assert!(r.app.live.moved_alert.is_none() && r.app.live.light_notice.is_none());
        }
        assert!(r.app.panels.toasts.is_empty(), "nothing is said");
        // They got up: what was counted is forgotten.
        r.check(LIT);
        for _ in 0..3 {
            assert!(r.app.live.light_notice.is_none());
            r.check_past_somebody();
        }
        assert_eq!(r.corners(), before, "no surface moved");
        assert!(r.app.editor.project.ambient.pieces[0].visible);
        let notice = r.app.live.light_notice.clone().unwrap();
        assert!(notice.say.contains("Something new stands"), "{notice:?}");
        // No further check while it is asked.
        let later = Instant::now() + Duration::from_hours(1);
        r.app.live.follow_watch.next_check = Some(Instant::now());
        r.app.tick_follow(later);
        assert!(r.app.live.follow_run.is_none());

        // "It stays there": the projector is left alone until it is scanned again.
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), r.app);
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        assert!(h.query_by_label("Scan again").is_some());
        h.get_by_label("It stays there").click();
        h.run_steps(3);
        assert!(h.state().live.light_notice.is_none());
        assert_eq!(h.state_mut().next_follow_projector(), None);
    }

    #[test]
    fn no_white_goes_up_unless_it_was_asked_for_nor_through_a_blackout() {
        let mut r = room("Camera in a room nobody asked to check");
        let due = |r: &mut Room| {
            let now = Instant::now();
            r.app.live.follow_watch.next_check = Some(now);
            for step in 0..5 {
                r.app.tick_follow(now + Duration::from_millis(step * 100));
            }
            r.app.live.follow_run.is_some() || r.app.editor.scan_pattern.is_some()
        };
        r.app.editor.project.ambient.check_position = false;
        assert!(!due(&mut r), "switched off, as a new show has it");
        r.app.editor.project.ambient.check_position = true;
        r.app.editor.project.blackout = true;
        assert!(!due(&mut r), "blacked out");
        r.app.editor.project.blackout = false;
        r.app.editor.fixed_clock_secs = Some(3.0 * 3600.0);
        assert!(!due(&mut r), "three in the morning");
        r.app.editor.fixed_clock_secs = Some(14.0 * 3600.0);
        assert!(due(&mut r), "asked for, and a good moment");
        // A blackout in the middle of it takes the white away at once.
        r.app.editor.project.blackout = true;
        r.app.tick_follow(Instant::now());
        assert!(r.app.live.follow_run.is_none() && r.app.editor.scan_pattern.is_none());
    }

    #[test]
    fn no_white_goes_up_while_a_put_back_is_asked_for_or_under_way() {
        let mut r = room("Camera watching a put-back");
        r.app.ask_put_back(Some("left".into()));
        assert!(r.app.live.put_back.busy());
        let now = Instant::now();
        r.app.live.follow_watch.next_check = Some(now);
        r.app.tick_follow(now);
        assert!(r.app.live.follow_run.is_none() && r.app.editor.scan_pattern.is_none());
        // Started, the camera still waking: its dots are not up yet, and no white goes up.
        r.app.tick_put_back(now);
        assert!(r.app.live.put_back.under_way());
        assert!(r.app.editor.scan_pattern.is_none());
        r.app.tick_follow(now + Duration::from_millis(100));
        assert!(r.app.live.follow_run.is_none(), "the put-back has the wall");
        // Without it, the check that was due starts.
        r.app.live.put_back = crate::editor::put_back::PutBack::default();
        r.app.tick_follow(now + Duration::from_millis(200));
        assert!(r.app.live.follow_run.is_some());
    }

    #[test]
    fn a_big_slide_stops_the_pieces_and_asks_through_the_redesign_prompt() {
        let mut r = room("Camera watching a projector slide a lot");
        // A second piece already hidden by hand must stay hidden through the alert and answer.
        let src = r.app.editor.project.sources[0].id.clone();
        let mut hidden = Piece::new("hidden-by-hand", "wall-left", &src);
        hidden.visible = false;
        r.app.editor.project.ambient.put(hidden);
        let undo_before_alert = r.app.editor.history.undo_len();
        // Bumped 30 camera pixels right: 40 of its own pixels.
        r.check([LIT[0] + 30, LIT[1], LIT[2] + 30, LIT[3]]);
        let alert = r.app.live.moved_alert.clone().unwrap();
        assert_eq!(alert.projector, "left");
        assert!(alert.px > 20.0, "{}", alert.px);
        assert_eq!(alert.stopped_pieces, vec!["leaves".to_string()]);
        let visible = |app: &LumapApp, id: &str| {
            app.editor
                .project
                .ambient
                .pieces
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .visible
        };
        // Alert tracks paused pieces without mutating saved project visibility or Undo history.
        assert!(visible(&r.app, "leaves"));
        assert!(!visible(&r.app, "hidden-by-hand"));
        assert_eq!(r.app.editor.history.undo_len(), undo_before_alert);
        // Save and reload while the alert stands: no piece is lost as permanently hidden.
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("mid-alert.lumap.toml");
        r.app.editor.project.save(&saved).unwrap();
        let reopened = lumap_core::Project::load(&saved).unwrap();
        assert!(
            reopened
                .ambient
                .pieces
                .iter()
                .find(|p| p.id == "leaves")
                .unwrap()
                .visible
        );
        assert!(
            !reopened
                .ambient
                .pieces
                .iter()
                .find(|p| p.id == "hidden-by-hand")
                .unwrap()
                .visible
        );
        let before = r.corners();
        assert!((before[0].x - 0.4).abs() < 1e-9, "nothing moved by itself");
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
        assert!(h.query_by_label(crate::editor::put_back::BUMPED).is_some());
        assert!(h
            .query_by_label("The pieces on left are hidden until you choose.")
            .is_some());
        assert!(h.query_by_label("Choose new places").is_some());
        // Ignored, the slide counts as answered: no extra Undo entry is added, the piece stays
        // visible, the hand-hidden piece stays hidden, and no corner moves.
        h.get_by_label("Leave it where it is").click();
        h.run_steps(3);
        assert!(h.state().live.moved_alert.is_none());
        assert!(visible(h.state(), "leaves"));
        assert!(!visible(h.state(), "hidden-by-hand"));
        assert_eq!(h.state().editor.history.undo_len(), undo_before_alert);
        // One Undo after Leave it where it is never hides the piece again.
        let _ = h.state_mut().editor.undo();
        assert!(visible(h.state(), "leaves"));
        let after = match &h.state().editor.project.surface("wall-left").unwrap().warp {
            WarpKind::Quad(q) => q.corners,
            WarpKind::Bezier(b) => b.outer_quad().corners,
        };
        assert_eq!(after, before, "no surface moved");
        h.state_mut().tick_follow(Instant::now());
        assert!(h.state().live.follow_watch.pending.is_none());
        assert!(h.state().live.follow_watch.followed.contains_key("left"));
        assert!(!h.state().live.follow_watch.bump_hide.is_waiting());
        assert!(
            !h.state()
                .live
                .follow_watch
                .bump_hide
                .render_state("hidden-by-hand", false, false)
                .draw
        );
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "verifies all three bump choices in one test"
    )]
    fn all_three_bump_answers_keep_manual_hidden_piece_off_and_respect_blackout() {
        use lumap_core::bumped_pieces::BumpChoice;
        for choice in [
            BumpChoice::LeaveIt,
            BumpChoice::PutItBack,
            BumpChoice::ApplyRedesign,
        ] {
            let mut r = room("Camera checking all three bump choices");
            let src = r.app.editor.project.sources[0].id.clone();
            let mut hidden = Piece::new("hidden-by-hand", "wall-left", &src);
            hidden.visible = false;
            r.app.editor.project.ambient.put(hidden);

            r.check([LIT[0] + 30, LIT[1], LIT[2] + 30, LIT[3]]);
            let alert = r.app.live.moved_alert.take().unwrap();
            assert_eq!(alert.stopped_pieces, vec!["leaves".to_string()]);
            assert!(
                !r.app
                    .live
                    .follow_watch
                    .bump_hide
                    .render_state("leaves", true, false)
                    .draw
            );
            assert!(
                !r.app
                    .live
                    .follow_watch
                    .bump_hide
                    .render_state("hidden-by-hand", false, false)
                    .draw
            );

            match choice {
                BumpChoice::LeaveIt => {
                    r.app.live.follow_watch.answer_bump_alert(choice);
                    crate::editor::follow::ignore_alert(&mut r.app.editor, &alert);
                }
                BumpChoice::PutItBack => {
                    r.app.live.follow_watch.answer_bump_alert(choice);
                    crate::editor::follow::refit_from_alert(&mut r.app.editor, &alert);
                }
                BumpChoice::ApplyRedesign => {
                    r.app.live.follow_watch.answer_bump_alert(choice);
                    crate::editor::follow::apply_redesign(&mut r.app.editor, &alert);
                }
            }

            // Under Blackout, nothing lights prematurely.
            let t0 = Instant::now();
            r.app.editor.project.blackout = true;
            r.app.live.follow_watch.step_bump_fade(t0, true);
            r.app
                .live
                .follow_watch
                .step_bump_fade(t0 + Duration::from_secs(5), true);
            assert!(
                !r.app
                    .live
                    .follow_watch
                    .bump_hide
                    .render_state("leaves", true, true)
                    .draw
            );

            // Once Blackout lifts, the previously visible piece fades back softly; manual-hidden stays off.
            r.app.editor.project.blackout = false;
            r.app
                .live
                .follow_watch
                .step_bump_fade(t0 + Duration::from_secs(6), false);
            let mid = r
                .app
                .live
                .follow_watch
                .bump_hide
                .render_state("leaves", true, false);
            assert!(mid.draw && mid.gain > 0.0 && mid.gain < 1.0);
            r.app
                .live
                .follow_watch
                .step_bump_fade(t0 + Duration::from_secs(8), false);
            let done = r
                .app
                .live
                .follow_watch
                .bump_hide
                .render_state("leaves", true, false);
            assert!(done.draw && (done.gain - 1.0).abs() < 1e-9);
            assert!(
                !r.app
                    .editor
                    .project
                    .ambient
                    .piece("hidden-by-hand")
                    .unwrap()
                    .visible
            );
            assert!(
                r.app
                    .editor
                    .project
                    .ambient
                    .piece("leaves")
                    .unwrap()
                    .visible
            );
        }
    }
}
