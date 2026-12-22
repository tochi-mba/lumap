//! *Test this spot* of the walkaround: whether a photo from where the camera stands now is worth
//! taking, measured with the projector's own light.
//!
//! The projector shows black, white, the part no look has read yet (when there is one), and white
//! once more. The four photos are judged by [`lumap_vision::walkaround::check_spot`]. Nothing is
//! saved. It lights the wall, so it only runs when somebody asks for it, never during a show, and
//! gives the wall back when it ends, is stopped or something else needs the projector.

use super::lab::photo::Taker;
use super::LumapApp;
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::next_place;
use lumap_vision::walkaround::{check_spot, Earlier, SpotCheck, SpotPhotos};
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a projector window that was closed gets to appear before the first photo.
const WINDOW: Duration = Duration::from_secs(3);

/// A test under way.
pub(crate) struct SpotTest {
    projector: String,
    size: (u32, u32),
    began: Instant,
    /// The projector's window was closed before.
    opened: bool,
    /// The part of the picture no look has read, and what it is called.
    missing: Option<(Gray, String)>,
    taker: Taker,
    /// Black, white, the missing part when there is one, and white again.
    photos: Vec<Gray>,
}

/// Why the wall may not be lit for a test now.
fn refused(app: &LumapApp) -> Option<&'static str> {
    if app.editor.show_mode {
        Some("The test lights the wall: leave show mode to test this spot.")
    } else if app.editor.project.blackout {
        Some("The wall is blacked out: end the blackout to test this spot.")
    } else {
        None
    }
}

impl SpotTest {
    fn start(app: &mut LumapApp, now: Instant) -> Result<Self, String> {
        if let Some(why) = refused(app) {
            return Err(why.into());
        }
        app.editor.exit_tool_stage();
        if app.optical_scan_active() || app.live.put_back.busy() {
            return Err("The projectors are busy: test this spot when that is done.".into());
        }
        if app.camera_device().is_none() {
            return Err(app.no_camera());
        }
        let Some(projector) = app.projectors_to_ask(None).into_iter().next() else {
            return Err(
                "No projector is on a display yet. In Rig, pick each projector's Display.".into(),
            );
        };
        let size = app
            .editor
            .project
            .output(&projector)
            .map_or((1280, 720), |o| (o.width, o.height));
        let missing = {
            let scan = app.editor.scans.get(&projector);
            let spots = app.panels.walkaround.spots.iter();
            let looks: Vec<&Correspondence> = (scan.iter().map(|s| &s.corr))
                .chain(spots.filter(|s| s.coverage > 0.0).map(|s| &s.corr))
                .collect();
            next_place::unread_parts(&looks)
        };
        let opened = !app.editor.open_outputs.contains(&projector);
        if opened {
            app.editor.open_outputs.push(projector.clone());
        }
        Ok(Self {
            projector,
            size,
            began: now,
            opened,
            missing,
            taker: Taker::default(),
            photos: Vec::new(),
        })
    }

    /// How many photos the whole test takes.
    fn shots(&self) -> usize {
        if self.missing.is_some() {
            4
        } else {
            3
        }
    }

    /// Where the test is, for the person holding the camera.
    fn says(&self) -> String {
        format!(
            "Testing this spot: photo {} of {}. Hold the camera still.",
            (self.photos.len() + 1).min(self.shots()),
            self.shots()
        )
    }

    /// Moves the test on: `None` while it runs, then what it found.
    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<SpotCheck>, String> {
        if let Some(why) = refused(app) {
            return Err(why.into());
        }
        let drawn = app
            .editor
            .scan_shown
            .as_ref()
            .is_some_and(|s| s.projector == self.projector);
        let waited = now.saturating_duration_since(self.began);
        if self.opened && self.photos.is_empty() && !drawn && waited < WINDOW {
            let black = Frame::from_fn(64, 36, |_, _| [0, 0, 0, 255]);
            app.editor.scan_pattern = Some((self.projector.clone(), Arc::new(black)));
            return Ok(None);
        }
        let (w, h) = self.size;
        let part = self.missing.as_ref().map(|(picture, _)| picture);
        let shot = self.photos.len();
        let picture = || match (shot, part) {
            (0, _) => Gray::new(w, h),
            (2, Some(part)) => part.clone(),
            _ => Gray::from_fn(w, h, |_, _| 255),
        };
        let Some(photo) = self.taker.take(app, now, &self.projector, picture)? else {
            return Ok(None);
        };
        self.photos.push(Gray::from_rgba(&photo));
        if self.photos.len() < self.shots() {
            return Ok(None);
        }
        Ok(self.judge(app))
    }

    /// What the photos say, next to the looks taken before.
    fn judge(&self, app: &LumapApp) -> Option<SpotCheck> {
        let [black, white, rest @ ..] = self.photos.as_slice() else {
            return None;
        };
        let scans = app.editor.scans.ready();
        let spots = &app.panels.walkaround.spots;
        let mut photos: Vec<&Gray> = scans.iter().map(|s| &s.white).collect();
        photos.extend(spots.iter().map(|s| &s.white));
        let earlier = Earlier {
            photos,
            missing: self.missing.as_ref().map(|(_, name)| name.clone()),
            mapped: !scans.is_empty() || spots.iter().any(|s| s.coverage > 0.0),
        };
        let photos = SpotPhotos {
            white,
            black,
            later: rest.last(),
            missing: rest.first().filter(|_| rest.len() > 1),
        };
        Some(check_spot(&photos, &earlier))
    }
}

impl LumapApp {
    /// What was asked of the test: start it, or stop it.
    pub(super) fn run_spot_test(&mut self, wanted: Option<bool>, now: Instant) {
        let Some(on) = wanted else {
            return;
        };
        self.stop_spot_test();
        self.panels.walkaround.last_check = None;
        if !on {
            self.panels.walkaround.status = "The test was stopped. Nothing was saved.".into();
            return;
        }
        match SpotTest::start(self, now) {
            Ok(test) => {
                self.panels.walkaround.status.clear();
                self.panels.walkaround.testing = Some(test.says());
                self.live.spot_test = Some(test);
            }
            Err(why) => self.panels.walkaround.status = why,
        }
    }

    /// Ends a test under way and gives the wall back.
    pub(super) fn stop_spot_test(&mut self) {
        if let Some(test) = self.live.spot_test.take() {
            self.end_spot_test(&test);
        }
    }

    fn end_spot_test(&mut self, test: &SpotTest) {
        self.editor.scan_pattern = None;
        self.panels.walkaround.testing = None;
        // In a show the window is the show's.
        if test.opened && !self.editor.show_mode {
            self.editor.open_outputs.retain(|o| *o != test.projector);
        }
    }

    /// Goes on with the test, once a frame.
    pub(super) fn tick_spot_test(&mut self, now: Instant) {
        let Some(mut test) = self.live.spot_test.take() else {
            return;
        };
        match test.step(self, now) {
            Ok(None) => {
                self.panels.walkaround.testing = Some(test.says());
                self.live.spot_test = Some(test);
            }
            Ok(Some(found)) => {
                self.end_spot_test(&test);
                self.panels.walkaround.last_check = Some(found);
            }
            Err(why) => {
                self.end_spot_test(&test);
                self.panels.walkaround.status = format!("The test stopped. {why}");
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::camera::fakes::listed;
    use crate::editor::camera::CameraHub;
    use crate::editor::{Editor, LumapApp};
    use lumap_core::project::{demo_project, Placement};
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use lumap_sources::Frame;
    use lumap_vision::walkaround::Verdict;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const NAME: &str = "Camera to carry";
    /// What the camera sees when the projector is black, white, and nothing but.
    type Look = fn(lit: bool) -> Frame;

    /// A room of blocks with the projector's light on `lit`: left, top, right, bottom.
    fn room(lit: Option<[u32; 4]>) -> Frame {
        Frame::from_fn(320, 180, |x, y| {
            let block = ((x / 37) * 7 + (y / 29) * 13) % 5 * 14 + 20;
            let on = lit.is_some_and(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]);
            let v = (block + if on { 120 } else { 0 }) as u8;
            [v, v, v, 255]
        })
    }

    fn facing_the_wall(lit: bool) -> Frame {
        room(lit.then_some([60, 30, 260, 150]))
    }

    fn at_the_ceiling(_lit: bool) -> Frame {
        room(None)
    }

    /// The app with a projector on the second display and a camera that sees `look`.
    fn carried(look: Look) -> (LumapApp, Arc<FakeCamera>, Arc<Mutex<Frame>>) {
        let mut project = demo_project();
        project.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        project.camera.device = NAME.into();
        let mut app = crate::editor::ui_tests::app(Editor::new(project, None));
        app.editor.open_outputs = vec!["left".into()];
        let shown = Arc::new(Mutex::new(look(false)));
        let source = Arc::clone(&shown);
        let camera = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new(NAME, NAME)],
            Arc::new(move |_| source.lock().unwrap().clone()),
        ));
        let backend: Arc<dyn CameraBackend> = camera.clone();
        app.editor.cameras = Arc::clone(&backend);
        app.camera = listed(CameraHub::new(backend));
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.camera.ensure(NAME, Instant::now()).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        (app, camera, shown)
    }

    /// Runs a test to its end, the camera seeing what the projector shows.
    fn test_here(app: &mut LumapApp, camera: &FakeCamera, shown: &Mutex<Frame>, look: Look) {
        let start = Instant::now();
        app.run_spot_test(Some(true), start);
        for step in 0..200 {
            if app.live.spot_test.is_none() {
                return;
            }
            let lit = (app.editor.scan_pattern.as_ref())
                .is_some_and(|(_, p)| p.rgba.first().is_some_and(|v| *v > 127));
            *shown.lock().unwrap() = look(lit);
            camera.advance();
            app.tick_spot_test(start + Duration::from_millis(step * 400));
        }
        panic!("the test never ended: {:?}", app.panels.walkaround.testing);
    }

    #[test]
    fn a_camera_at_the_wall_is_praised_and_one_at_the_ceiling_never_is() {
        let (mut app, camera, shown) = carried(facing_the_wall);
        test_here(&mut app, &camera, &shown, facing_the_wall);
        let found = app.panels.walkaround.last_check.clone().unwrap();
        assert_eq!(found.verdict, Verdict::Good, "{found:?}");
        assert_eq!(found.head(), "Good spot - take the photo");
        assert!(app.editor.scan_pattern.is_none() && !app.optical_scan_active());
        assert_eq!(app.editor.open_outputs, ["left"], "its window stays open");

        let (mut app, camera, shown) = carried(at_the_ceiling);
        app.editor.open_outputs.clear();
        test_here(&mut app, &camera, &shown, at_the_ceiling);
        let found = app.panels.walkaround.last_check.clone().unwrap();
        assert_eq!(found.verdict, Verdict::NotYet, "{found:?}");
        assert_eq!(found.head(), "Not here yet");
        assert!(!found.lines.is_empty());
        assert!(app.editor.open_outputs.is_empty(), "closed as it was");
    }

    #[test]
    fn a_test_never_lights_the_wall_during_a_show_and_can_be_stopped() {
        let (mut app, _camera, _shown) = carried(facing_the_wall);
        app.editor.show_mode = true;
        app.run_spot_test(Some(true), Instant::now());
        assert!(app.live.spot_test.is_none() && app.editor.scan_pattern.is_none());
        assert!(app.panels.walkaround.status.contains("leave show mode"));

        app.editor.show_mode = false;
        app.run_spot_test(Some(true), Instant::now());
        assert!(app.optical_scan_active());
        let testing = app.panels.walkaround.testing.clone().unwrap();
        assert_eq!(
            testing,
            "Testing this spot: photo 1 of 3. Hold the camera still."
        );
        app.run_spot_test(Some(false), Instant::now());
        assert!(!app.optical_scan_active());
        assert_eq!(app.panels.walkaround.testing, None);

        // A show that starts in the middle gets its wall at once.
        app.run_spot_test(Some(true), Instant::now());
        app.editor.show_mode = true;
        app.tick_spot_test(Instant::now());
        assert!(app.live.spot_test.is_none() && app.editor.scan_pattern.is_none());
    }
}
