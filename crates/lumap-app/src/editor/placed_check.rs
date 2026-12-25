//! The projector position check of the go-live sheet and of *Check position*: the
//! white-then-black camera comparison of `lab/placed.rs`, one projector after another. It lights
//! the whole wall, so it starts only when somebody presses one of them, or *Put last night's
//! show back on the wall* (`last_night.rs`): opening a show by itself never does.

use super::lab::placed;
use super::state::PlacedReport;
use super::LumapApp;
use std::time::Instant;

impl LumapApp {
    /// Clears cached projector-position verdicts and cancels any pending automatic check
    /// (called when opening/creating a show or finishing a fresh scan).
    pub(crate) fn reset_placed_check(&mut self) {
        self.stop_placed_check();
        self.stop_spot_test();
        if self.live.follow_run.take().is_some() {
            self.editor.scan_pattern = None;
        }
        if self
            .scan
            .as_ref()
            .is_some_and(|s| *s.purpose() != crate::editor::scan::Purpose::Room)
        {
            self.scan = None;
            self.editor.scan_pattern = None;
            self.panels.scan_sheet = false;
        }
        self.panels.walkaround = crate::editor::scan::walkaround::WalkaroundState::default();
        self.panels.walk_depth = crate::editor::panels::scan::WalkDepth::default();
        self.live.light_notice = None;
        self.live.auto_placed_queue.clear();
        self.live.placed_reports.clear();
        self.live.placed_checked_for_show = false;
        self.editor.stage.last_night = None;
    }

    /// Drops the check under way and gives its projector back.
    fn stop_placed_check(&mut self) {
        if self.live.auto_placed.take().is_some() {
            self.editor.scan_pattern = None;
        }
    }

    /// Queues a projector-position check across every scanned projector whose window is open.
    pub(crate) fn queue_placed_check(&mut self, force: bool) {
        if force {
            self.stop_placed_check();
            self.live.auto_placed_queue.clear();
            self.live.placed_reports.clear();
        }
        self.live.placed_checked_for_show = true;
        self.editor.exit_tool_stage();
        for out in &self.editor.project.outputs {
            if out.scan.is_some()
                && self.editor.scans.get(&out.id).is_some()
                && !self.live.auto_placed_queue.contains(&out.id)
            {
                self.live.auto_placed_queue.push_back(out.id.clone());
            }
        }
    }

    /// Starts the check once per scanned show, when its go-live sheet is opened, and advances
    /// the one under way.
    pub(crate) fn tick_placed_check(&mut self, now: Instant) {
        self.tick_last_night_note();
        let has_ready_scan = self.editor.project.outputs.iter().any(|o| {
            o.scan.is_some()
                && self.editor.scans.get(&o.id).is_some()
                && self.editor.open_outputs.contains(&o.id)
        });
        if !self.live.placed_checked_for_show
            && self.panels.golive
            && has_ready_scan
            && self.camera_device().is_some()
            && !self.editor.show_mode
            // Something else has the projector (Place by light's patches, the lab's picture):
            // the check waits instead of putting its white over it. A Set up tool makes way.
            && (self.editor.scan_pattern.is_none() || self.editor.tool_stage_active())
        {
            self.queue_placed_check(false);
        }

        if let Some(mut run) = self.live.auto_placed.take() {
            match run.tick_report(self, now) {
                None => {
                    self.live.auto_placed = Some(run);
                }
                Some(Ok(report)) => {
                    if report.moved == Some(true) {
                        self.editor.status.clone_from(&report.say);
                    }
                    upsert_report(&mut self.live.placed_reports, report);
                }
                Some(Err(why)) => {
                    upsert_report(
                        &mut self.live.placed_reports,
                        PlacedReport {
                            projector: run.projector().to_string(),
                            moved: None,
                            say: format!("Cannot check {} right now: {why}", run.projector()),
                        },
                    );
                }
            }
            return;
        }

        if self.live.auto_placed_queue.is_empty()
            || !self.editor.wall_can_be_borrowed()
            || self.scan_running()
            || self.lab.checking_the_wall()
            || self.live.align.busy()
            || self.live.beacon.is_some()
            || self.live.follow_run.is_some()
            || self.editor.scan_pattern.is_some()
            || self.live.put_back.busy()
        {
            return;
        }
        while let Some(id) = self.live.auto_placed_queue.pop_front() {
            // A window waiting for its display is not on the wall: its white would land nowhere.
            let waiting = !super::displays::missing(
                &self.editor.project,
                std::slice::from_ref(&id),
                &self.monitors,
            )
            .is_empty();
            if !self.editor.open_outputs.iter().any(|o| o == &id) || waiting {
                continue;
            }
            // A scan still loading (just after a show opened) is waited for, not failed.
            if self.editor.scans.loading(&id) {
                self.live.auto_placed_queue.push_front(id);
                break;
            }
            match placed::Run::start(self, &id) {
                Ok(run) => {
                    self.live.auto_placed = Some(run);
                    break;
                }
                Err(why) => {
                    upsert_report(
                        &mut self.live.placed_reports,
                        PlacedReport {
                            projector: id.clone(),
                            moved: None,
                            say: format!("Cannot check {id}: {why}"),
                        },
                    );
                }
            }
        }
    }
}

fn upsert_report(reports: &mut Vec<PlacedReport>, report: PlacedReport) {
    if let Some(existing) = reports.iter_mut().find(|r| r.projector == report.projector) {
        *existing = report;
    } else {
        reports.push(report);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::Editor;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use lumap_sources::Frame;
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::{Gray, Rgba};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn room_frame(w: u32, h: u32, lit: Option<[u32; 4]>) -> Frame {
        Frame::from_fn(w, h, |x, y| {
            let block = (x / 9).wrapping_mul(2_654_435_761) ^ (y / 7).wrapping_mul(40_503);
            let room = (20 + (block.wrapping_mul(2_246_822_519) >> 27) * 2) as u8;
            let on = lit.is_some_and(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]);
            let v = if on { room.saturating_add(150) } else { room };
            [v, v, v, 255]
        })
    }

    #[test]
    fn going_live_checks_the_projectors_position_and_opening_a_show_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = demo_project();
        p.outputs[0].scan = Some(dir.path().display().to_string());
        let name = "auto-placed-check-cam";
        p.camera.device = name.into();

        let (cw, ch) = (200u32, 120u32);
        let white_f = room_frame(cw, ch, Some([40, 20, 160, 100]));
        let black_f = room_frame(cw, ch, None);
        let white_rgba = Rgba {
            width: cw,
            height: ch,
            data: white_f.rgba.clone(),
        };
        let white_g = Gray::from_rgba(&white_rgba);
        let black_g = Gray::from_rgba(&Rgba {
            width: cw,
            height: ch,
            data: black_f.rgba.clone(),
        });
        let corr = lumap_vision::correspondence::Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 160,
            proj_h: 90,
            proj: vec![[f32::NAN; 2]; (cw * ch) as usize],
            confidence: vec![255; (cw * ch) as usize],
            band: Vec::new(),
        };
        let scan = crate::editor::scan::ScanData::build(
            "left",
            dir.path().to_path_buf(),
            name,
            corr,
            white_g,
            black_g,
            &white_rgba,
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

        let shown = Arc::new(Mutex::new(black_f.clone()));
        let src = Arc::clone(&shown);
        let cam = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| src.lock().unwrap().clone()),
        ));
        // Simulate a projector bumped 12 px across whenever the scan_pattern is white.
        let shifted_white = room_frame(cw, ch, Some([28, 20, 148, 100]));
        let backend: Arc<dyn CameraBackend> = cam.clone();
        app.editor.cameras = Arc::clone(&backend);
        app.camera =
            crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
        // Ensure fake camera is open.
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.camera.ensure(name, Instant::now()).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }

        // The show is open with its projector's window up. Nothing flashes on the wall.
        let opened = Instant::now();
        for step in 0..10 {
            app.tick_placed_check(opened + Duration::from_millis(step * 400));
            assert!(app.live.auto_placed.is_none() && app.editor.scan_pattern.is_none());
        }
        // Somebody presses Go live: now is a good moment.
        app.panels.golive = true;
        let t0 = Instant::now();
        for step in 0..80 {
            let now = t0 + Duration::from_millis(step * 400);
            if let Some((_, pat)) = &app.editor.scan_pattern {
                let is_white = pat.rgba.first().copied().unwrap_or(0) > 127;
                *shown.lock().unwrap() = if is_white {
                    shifted_white.clone()
                } else {
                    black_f.clone()
                };
            } else {
                *shown.lock().unwrap() = black_f.clone();
            }
            cam.advance();
            app.tick_placed_check(now);
            if !app.live.placed_reports.is_empty() && app.live.auto_placed.is_none() {
                break;
            }
        }

        assert_eq!(app.live.placed_reports.len(), 1);
        assert_eq!(app.live.placed_reports[0].moved, Some(true));
        let preflight = app
            .editor
            .preflight_placed(&app.live.placed_reports, false)
            .unwrap();
        assert!(!preflight.ok);
        assert_eq!(preflight.fix, Some(crate::editor::state::Fix::Realign));
        assert!(app.editor.scan_pattern.is_none());
    }
}
