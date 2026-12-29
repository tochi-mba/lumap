//! The lab's actions on the rig: a show opened or made keeps the camera and the projector
//! windows the lab set up, `new` can keep the projectors themselves, the camera is chosen by
//! its alias and held open between photos, and a recording can be given a name.

use super::super::{Editor, LumapApp, Pending};
use lumap_control::lab::{alias, Hold, Keep};
use lumap_core::project::Project;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long `{"do": "camera", "hold": true}` keeps the camera open.
pub const LONGEST_HOLD: Duration = Duration::from_mins(30);

/// What the rig had before a show was opened or made.
struct Rig {
    /// The show's main camera key (from a `Main` slot in `views`, else legacy `device`).
    main: String,
    /// The `Main` slot when the main camera was chosen by role in `views`.
    main_slot: Option<lumap_core::project::CameraSlot>,
    /// How the camera's picture was set upright: the rig's phone is still on its side.
    view: lumap_core::camview::CameraView,
    windows: Vec<String>,
}

impl Rig {
    fn of(app: &LumapApp) -> Self {
        let camera = &app.editor.project.camera;
        let main = camera
            .camera_for(lumap_core::project::CameraRole::Main)
            .unwrap_or_default();
        let main_slot = camera
            .views
            .iter()
            .find(|v| v.role == lumap_core::project::CameraRole::Main)
            .cloned();
        let view = if main.is_empty() {
            camera.view
        } else {
            camera.view_of(&main)
        };
        Self {
            main,
            main_slot,
            view,
            windows: app.editor.open_outputs.clone(),
        }
    }

    /// Gives the new show the camera (when it names none), set upright the same way, and the
    /// windows of its projectors that were open.
    fn restore(self, app: &mut LumapApp) {
        if !self.main.is_empty() {
            app.camera.keep(&self.main);
        }
        let camera = &mut app.editor.project.camera;
        if camera
            .camera_for(lumap_core::project::CameraRole::Main)
            .is_none()
            && camera.view.is_plain()
        {
            camera.view = self.view;
            app.editor.scans.follow_cameras(&app.editor.project.camera);
        }
        let project = &app.editor.project;
        let windows: Vec<String> = self
            .windows
            .into_iter()
            .filter(|w| project.output(w).is_some())
            .collect();
        for w in windows {
            if !app.editor.open_outputs.contains(&w) {
                app.editor.open_outputs.push(w);
            }
        }
    }
}

/// `{"do": "open"}`: the show at `path`, keeping the camera and the projector windows. A show
/// that cannot be opened is an error, as the editor shows it; the show open stays.
pub fn open(app: &mut LumapApp, path: &str) -> Result<(), String> {
    app.end_the_party();
    let rig = Rig::of(app);
    let prev_ambient =
        crate::editor::state::ambient_room::RoomAmbient::capture(&app.editor.project);
    // An earlier error still showing is not this open's.
    app.panels.error = None;
    app.perform(Pending::Open(PathBuf::from(path)));
    if let Some(e) = app.panels.error.clone() {
        return Err(e);
    }
    if let Some(room) = prev_ambient {
        if room.apply_to(&mut app.editor.project) {
            app.editor.reload_sources();
        }
    }
    rig.restore(app);
    app.panels.home = false;
    Ok(())
}

/// `{"do": "new"}`: an empty show; with `keep: "outputs"`, one with this show's projectors,
/// their scans, their open windows and its camera.
pub fn new(app: &mut LumapApp, keep: Option<Keep>) -> Value {
    app.end_the_party();
    let rig = Rig::of(app);
    if keep != Some(Keep::Outputs) {
        app.perform(Pending::New);
        app.panels.home = false;
        rig.restore(app);
        return json!({ "outputs": [] });
    }
    let base = app.editor.base_dir();
    let mut project = Project {
        outputs: app.editor.project.outputs.clone(),
        ..Project::default()
    };
    for o in &mut project.outputs {
        // The new show has no folder yet: its scans are named where they are.
        if let Some(scan) = &o.scan {
            let at = lumap_sources::resolve(scan, &base);
            let at = std::path::absolute(&at).unwrap_or(at);
            o.scan = Some(at.to_string_lossy().into_owned());
        }
    }
    if let Some(slot) = &rig.main_slot {
        project.camera.views.push(slot.clone());
    } else {
        project.camera.device.clone_from(&rig.main);
    }
    project
        .camera
        .draw_device
        .clone_from(&app.editor.project.camera.draw_device);
    let kept: Vec<String> = project.outputs.iter().map(|o| o.id.clone()).collect();
    app.record_ends_with_its_show();
    let fresh = Editor::with_cameras(project, None, app.editor.cameras.clone());
    let mut old = std::mem::replace(&mut app.editor, fresh);
    app.editor.adopt_services(&mut old);
    app.canvas.reset_view();
    app.panels.home = false;
    rig.restore(app);
    json!({ "outputs": kept })
}

/// The device an action names: a camera's name, or its alias in lab answers (`camera 2`).
pub fn device(app: &mut LumapApp, named: &str) -> Result<String, String> {
    let devices = app.camera.devices();
    if let Some(d) = devices
        .iter()
        .enumerate()
        .find(|(i, _)| alias::alias(*i).eq_ignore_ascii_case(named.trim()))
    {
        return Ok(d.1.name.clone());
    }
    let lower = named.trim().to_lowercase();
    let is_alias = lower
        .strip_prefix("camera ")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if is_alias {
        return Err(if app.camera.looking() {
            "Still looking for cameras. Try again in a moment.".into()
        } else {
            format!("There is no {named}: GET /lab/camera.json lists the cameras.")
        });
    }
    Ok(named.to_string())
}

/// The camera `named` means: its id, its role (`second_view`), or an action camera's bare
/// address (asked for by that, it would otherwise be opened twice).
pub fn slot_named<'a>(
    slots: &'a [lumap_core::project::CameraSlot],
    named: &str,
) -> Option<&'a lumap_core::project::CameraSlot> {
    slots.iter().find(|s| {
        s.id == named
            || (s.is_actioncam() && s.kind.device_name() == named)
            || match s.role {
                lumap_core::project::CameraRole::Main => "main",
                lumap_core::project::CameraRole::SecondView => "second_view",
                lumap_core::project::CameraRole::AudienceView => "audience_view",
                lumap_core::project::CameraRole::Drawing => "drawing",
                lumap_core::project::CameraRole::FilmOnly => "film_only",
            } == named
    })
}

/// The key the hub opens a camera target by (`id`, role slug, alias, or device name). Refused
/// when the camera is marked busy.
pub fn resolve_slot_device(app: &mut LumapApp, target: &str) -> Result<String, String> {
    if app.camera_is_busy(target) {
        return Err(crate::editor::live::BUSY.into());
    }
    let slots = app.editor.project.camera.all_slots();
    if let Some(slot) = slot_named(&slots, target) {
        let key = slot.hub_key();
        if app.camera_is_busy(&slot.id) || app.camera_is_busy(&key) {
            return Err(crate::editor::live::BUSY.into());
        }
        return Ok(key);
    }
    let dev = device(app, target)?;
    if app.camera_is_busy(&dev) {
        return Err(crate::editor::live::BUSY.into());
    }
    Ok(dev)
}

/// `{"do": "camera"}`: chooses the camera, holds it open, or marks it (or one slot) busy.
pub fn camera(
    app: &mut LumapApp,
    named: Option<&str>,
    slot_target: Option<&str>,
    hold: Option<Hold>,
    busy: Option<bool>,
    now: Instant,
) -> Result<Value, String> {
    if let Some(b) = busy {
        app.set_camera_busy(slot_target, b);
    }
    if let Some(named) = named {
        let d = device(app, named)?;
        app.camera.keep(&d);
        if let Some(target) = slot_target {
            app.editor.edit(|p| {
                if let Some(slot) = p.camera.views.iter_mut().find(|s| s.id == target) {
                    slot.kind = lumap_core::project::CameraKind::Device { device: d.clone() };
                }
            });
        } else {
            app.editor.edit(move |p| p.camera.choose_main_camera(d));
        }
        app.camera.refresh();
    }
    let target_busy = slot_target.map_or(app.live.camera_busy, |t| app.camera_is_busy(t));
    match hold {
        Some(_) if target_busy => {
            return Err("The camera is held off as busy: release it with \"busy\": false.".into())
        }
        Some(Hold::On(true)) => app.hold_camera(now, LONGEST_HOLD),
        Some(Hold::On(false)) => app.live.camera_hold = None,
        Some(Hold::For(s)) if s.is_finite() && s >= 0.0 => {
            app.live.camera_hold = None;
            app.hold_camera(now, Duration::from_secs_f64(s).min(LONGEST_HOLD));
        }
        Some(Hold::For(_)) => return Err("hold is true, false or a number of seconds.".into()),
        None => {}
    }
    Ok(json!({ "held_for": app.camera_held_for(now), "busy": target_busy }))
}

/// `{"do": "camera_rotation", "degrees": 90}`: sets the camera's picture upright, turned that
/// far clockwise from the picture as the camera sends it, with its black bars measured again.
pub fn rotate_camera(
    app: &mut LumapApp,
    degrees: i32,
    mirror: Option<bool>,
    now: Instant,
) -> Result<Value, String> {
    use crate::editor::camera::upright;
    if degrees.rem_euclid(90) != 0 {
        return Err("degrees is 0, 90, 180 or 270.".into());
    }
    let old = app.editor.project.camera.view;
    let mut view = upright::CameraView {
        turn: 0,
        mirror: mirror.unwrap_or(old.mirror),
        crop: old.crop,
    }
    .turned(degrees);
    if let Some(device) = app.camera_device() {
        view = upright::measured(view, upright::raw_bars(&mut app.camera, &device, now));
    }
    if view != old {
        let raw_size = app
            .camera_device()
            .and_then(|d| app.camera.ensure(&d, now).and_then(|s| s.raw()))
            .map(|f| (f.width, f.height));
        app.editor.set_camera_view(view, raw_size);
    }
    Ok(json!({
        "degrees": view.degrees(),
        "mirror": view.mirror,
        "crop": view.crop,
    }))
}

/// `{"do": "recording", "name": ...}`: the name the next recording's file starts with.
pub fn name_recording(app: &mut LumapApp, name: Option<&str>) {
    app.live.record_name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string);
}

impl LumapApp {
    /// Keeps the camera open until at least `now + for_`. Reopening a phone's camera can frame
    /// the room a little differently, which a scan does not survive, so the lab's photos and
    /// the Map step keep it open rather than opening it afresh each time.
    pub(crate) fn hold_camera(&mut self, now: Instant, for_: Duration) {
        let until = now + for_;
        if self.live.camera_hold.is_none_or(|t| t < until) {
            self.live.camera_hold = Some(until);
        }
    }

    /// Seconds the camera is held open for from `now`, 0 when it is not.
    pub(crate) fn camera_held_for(&self, now: Instant) -> f64 {
        self.live.camera_hold.map_or(0.0, |t| {
            t.saturating_duration_since(now).as_secs_f64().round()
        })
    }

    /// Keeps the camera running while it is held, during the 15 s warm grace window, or while the
    /// Map step is in use on a scanned rig (the camera-moved check runs then too). Never during a
    /// show: nothing opens a camera the show does not use.
    pub(crate) fn keep_camera_held(&mut self, now: Instant) {
        if self.live.camera_hold.is_some_and(|t| t <= now) {
            self.live.camera_hold = None;
        }
        if self.live.camera_warm_until.is_some_and(|t| t <= now) {
            self.live.camera_warm_until = None;
        }
        if self.editor.show_mode || self.live.camera_busy {
            self.live.camera_warm_until = None;
            return;
        }
        let mapping = self.panels.workspace == super::super::panels::shell::Workspace::Design
            && !self.panels.home
            && !self.editor.scans.ready().is_empty();
        if !(self.live.camera_hold.is_some() || self.live.camera_warm_until.is_some() || mapping) {
            return;
        }
        if let Some(device) = self.camera_device() {
            self.camera.ensure(&device, now);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::camera::CameraStatus;
    use lumap_control::lab::Reply;

    fn app() -> LumapApp {
        crate::editor::ui_tests::app(Editor::new(lumap_core::project::demo_project(), None))
    }

    #[test]
    fn the_camera_is_chosen_by_alias_and_held_open_between_photos() {
        let mut app = app();
        let now = Instant::now();
        // By its alias, as lab answers name it; a real name passes through.
        assert_eq!(device(&mut app, "camera 1").unwrap(), "Test camera");
        assert_eq!(device(&mut app, "Test camera").unwrap(), "Test camera");
        assert!(device(&mut app, "camera 9")
            .unwrap_err()
            .contains("no camera 9"));
        let held = camera(
            &mut app,
            Some("camera 1"),
            None,
            Some(Hold::On(true)),
            None,
            now,
        )
        .unwrap();
        assert_eq!(app.editor.project.camera.device, "Test camera");
        assert_eq!(held["held_for"], 1800.0);
        // Held, it runs though nothing else asks for it, frame after frame.
        for _ in 0..3 {
            app.keep_camera_held(now);
            app.camera.tick();
        }
        assert_ne!(app.camera.status(), CameraStatus::Off);
        // A shorter hold does not cut a longer one; `false` lets it go.
        camera(&mut app, None, None, Some(Hold::For(5.0)), None, now).unwrap();
        assert_eq!(app.camera_held_for(now), 5.0, "a number sets the hold");
        app.hold_camera(now, Duration::from_secs(2));
        assert_eq!(app.camera_held_for(now), 5.0);
        assert!(camera(&mut app, None, None, Some(Hold::For(f64::NAN)), None, now).is_err());
        camera(&mut app, None, None, Some(Hold::On(false)), None, now).unwrap();
        assert_eq!(app.camera_held_for(now), 0.0);
        app.keep_camera_held(now);
        app.camera.tick();
        app.camera.tick();
        assert_eq!(app.camera.status(), CameraStatus::Off);
        // A hold runs out by itself.
        app.hold_camera(now, Duration::from_secs(1));
        app.keep_camera_held(now + Duration::from_secs(2));
        assert_eq!(app.live.camera_hold, None);
        // Never during a show.
        app.hold_camera(now, LONGEST_HOLD);
        app.editor.show_mode = true;
        app.camera.tick();
        app.keep_camera_held(now);
        app.camera.tick();
        assert_eq!(app.camera.status(), CameraStatus::Off);
    }

    #[test]
    fn a_camera_held_off_as_busy_is_let_go_and_used_by_nothing_until_released() {
        let mut app = app();
        let now = Instant::now();
        camera(
            &mut app,
            Some("camera 1"),
            None,
            Some(Hold::On(true)),
            None,
            now,
        )
        .unwrap();
        app.keep_camera_held(now);
        app.camera.tick();
        assert_ne!(app.camera.status(), CameraStatus::Off);
        // The phone takes a call: the camera closes, the hold goes, nothing opens it again.
        let busy = camera(&mut app, None, None, None, Some(true), now).unwrap();
        assert_eq!(busy["busy"], true);
        assert_eq!(app.camera_held_for(now), 0.0);
        app.keep_camera_held(now);
        app.camera.tick();
        assert_eq!(app.camera.status(), CameraStatus::Off);
        assert_eq!(app.camera_device(), None);
        assert_eq!(app.no_camera(), crate::editor::live::BUSY);
        assert_eq!(
            app.start_scan(crate::editor::scan::Kind::Full, None, now)
                .unwrap_err(),
            crate::editor::live::BUSY
        );
        assert!(camera(&mut app, None, None, Some(Hold::On(true)), None, now).is_err());
        // Released, it is the camera it was.
        camera(&mut app, None, None, None, Some(false), now).unwrap();
        assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
    }

    #[test]
    fn a_new_show_can_keep_the_rig() {
        let mut app = app();
        let ids: Vec<String> = app
            .editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.clone())
            .collect();
        app.editor.open_outputs.push(ids[0].clone());
        app.editor.project.camera.device = "Test camera".into();
        let kept = new(&mut app, Some(Keep::Outputs));
        assert_eq!(kept["outputs"], json!(ids));
        assert!(app.editor.project.surfaces.is_empty(), "a new show");
        assert_eq!(app.editor.open_outputs, vec![ids[0].clone()]);
        assert_eq!(app.editor.project.camera.device, "Test camera");
        // Without `keep`, an empty show, still with the camera it used.
        let kept = new(&mut app, None);
        assert_eq!(kept["outputs"], json!([]));
        assert!(app.editor.project.outputs.is_empty());
        assert!(app.editor.open_outputs.is_empty());
        assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
        // A recording's name is kept for the next one, trimmed; a blank one is none.
        name_recording(&mut app, Some("  take one "));
        assert_eq!(app.live.record_name.as_deref(), Some("take one"));
        name_recording(&mut app, Some(" "));
        assert_eq!(app.live.record_name, None);
    }

    #[test]
    fn a_projector_is_drawn_when_its_window_cannot_be_photographed() {
        let mut app = app();
        let output = app.editor.project.outputs[0].clone();
        let (pending, answer) =
            lumap_control::lab::Pending::new(lumap_control::lab::LabRequest::Projector {
                id: output.id.clone(),
            });
        super::super::drawn::answer(&mut app, &output.id, pending);
        let reply = answer.recv_timeout(Duration::from_mins(1)).unwrap();
        let Reply::Png(png) = reply else {
            panic!("{reply:?}")
        };
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (output.width, output.height));
        let (pending, answer) =
            lumap_control::lab::Pending::new(lumap_control::lab::LabRequest::State);
        super::super::drawn::answer(&mut app, "nope", pending);
        assert!(matches!(answer.recv().unwrap(), Reply::Error(404, _)));
    }

    #[test]
    fn a_lab_photo_says_how_its_framing_stands() {
        let frames = vec![std::sync::Arc::new(lumap_sources::Frame::solid(
            8,
            4,
            [9, 9, 9, 255],
        ))];
        let Reply::Photo {
            png,
            framing,
            captured_at_ms,
            frame_seq,
        } = super::super::images::photo_reply(&frames, &[], 42)
        else {
            panic!("a photo")
        };
        assert!(!png.is_empty());
        assert_eq!(frame_seq, 42);
        assert!(captured_at_ms > 0);
        assert_eq!(framing, json!({}), "no scan to compare with");
        assert!(matches!(
            super::super::images::photo_reply(&[], &[], 0),
            Reply::Error(500, _)
        ));
    }

    #[test]
    fn frozen_and_lagging_fake_cameras_report_frozen_and_require_fresh_frames() {
        use lumap_control::lab::LabRequest;
        use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
        use lumap_sources::Frame;
        use std::sync::Arc;

        let now = Instant::now();
        let pattern_frame = Frame::from_fn(32, 24, |x, y| {
            [
                (40 + (x * 5) % 180) as u8,
                (50 + (y * 7) % 180) as u8,
                120,
                255,
            ]
        });
        let cam = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new("Test camera", "Test camera")],
            Arc::new(move |_| pattern_frame.clone()),
        ));
        let mut p = lumap_core::project::demo_project();
        p.camera.device = "Test camera".into();
        let e = Editor::with_cameras(p, None, Arc::clone(&cam) as _);
        let mut app = crate::editor::ui_tests::app(e);
        app.camera = crate::editor::camera::CameraHub::new(Arc::clone(&cam) as _);
        let ctx = egui::Context::default();

        // Wait until the background camera stream opens cleanly before advancing frame_seq = 1.
        let open_deadline = Instant::now() + Duration::from_secs(3);
        while app.camera.ensure("Test camera", now).is_none() {
            assert!(
                Instant::now() < open_deadline,
                "fake camera stream did not open"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = cam.advance();
        app.camera.ensure("Test camera", now);
        let rx = app.lab.submit(LabRequest::Camera {
            settle_ms: Some(0),
            frames: Some(1),
            camera: None,
        });
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, now);
        app.lab = lab;
        assert!(
            rx.try_recv().is_err(),
            "stale pre-request frame must not satisfy GET /lab/camera.png"
        );

        // Deliver two post-request frames so warm::take establishes steady level and captures.
        let _ = cam.advance();
        app.camera
            .ensure("Test camera", now + Duration::from_millis(10));
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, now + Duration::from_millis(15));
        app.lab = lab;

        let _ = cam.advance();
        app.camera
            .ensure("Test camera", now + Duration::from_millis(20));
        let deadline = Instant::now() + Duration::from_secs(5);
        let reply = loop {
            let mut lab = std::mem::take(&mut app.lab);
            lab.tick(&mut app, &ctx, now + Duration::from_millis(30));
            app.lab = lab;
            if let Ok(r) = rx.try_recv() {
                break r;
            }
            assert!(Instant::now() < deadline, "lagging photo timed out");
            std::thread::sleep(Duration::from_millis(5));
        };
        let Reply::Photo {
            frame_seq,
            captured_at_ms,
            ..
        } = reply
        else {
            panic!("expected fresh photo, got {reply:?}");
        };
        assert!(frame_seq >= 2);
        assert!(captured_at_ms > 0);

        // The same picture for seconds: the status flips to Frozen and /lab/camera.png -> 503.
        for i in 0..100 {
            if app.camera.is_frozen("Test camera") {
                break;
            }
            let _ = cam.advance();
            app.camera
                .ensure("Test camera", now + Duration::from_millis(40 + i * 110));
        }
        assert!(matches!(app.camera.status(), CameraStatus::Frozen { .. }));
        let state = super::super::images::state(&mut app);
        assert_eq!(state["camera"]["status"]["state"], "frozen");

        let frozen_rx = app.lab.submit(LabRequest::Camera {
            settle_ms: Some(0),
            frames: Some(1),
            camera: None,
        });
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, now + Duration::from_millis(100));
        app.lab = lab;
        assert!(matches!(
            frozen_rx.try_recv().unwrap(),
            Reply::Error(503, _)
        ));
    }

    #[test]
    fn per_camera_busy_and_cameras_json_route_work() {
        use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
        let mut app = app();
        let now = Instant::now();
        app.editor.edit(|p| {
            p.camera.device = "Test camera".into();
            p.camera.views.push(CameraSlot {
                id: "side".into(),
                name: "Side Cam".into(),
                kind: CameraKind::Device {
                    device: "Side device".into(),
                },
                role: CameraRole::SecondView,
                view: lumap_core::camview::CameraView::default(),
                beam_dimming: false,
                looks_at: None,
                night_vision: lumap_core::project::NightVisionMode::default(),
            });
        });

        let list = super::super::images::cameras_json(&mut app);
        assert_eq!(list["cameras"].as_array().unwrap().len(), 2);

        // Holding `side` busy does not block main camera.
        let b = camera(&mut app, None, Some("side"), None, Some(true), now).unwrap();
        assert_eq!(b["busy"], true);
        assert!(app.camera_is_busy("side"));
        assert!(!app.live.camera_busy);
        assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
        assert!(resolve_slot_device(&mut app, "side").is_err());

        camera(&mut app, None, Some("side"), None, Some(false), now).unwrap();
        assert_eq!(
            resolve_slot_device(&mut app, "side").unwrap(),
            "Side device"
        );
    }
    #[test]
    fn an_action_camera_is_asked_about_and_opened_by_its_one_key() {
        use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
        use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
        let now = Instant::now();
        let mut app = app();
        let slot = CameraSlot {
            id: "sofa".into(),
            name: "Sofa".into(),
            kind: CameraKind::ActionCam {
                address: "127.0.0.1".into(),
                adapter: Some("127.0.0.2".into()),
                exposure: None,
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        };
        let key = slot.hub_key();
        let fake = FakeCamera::new(
            vec![CameraInfo::new(&key, &key)],
            30,
            std::sync::Arc::new(|n| lumap_sources::Frame::solid(16, 9, [90, 90, n as u8, 255])),
        );
        app.camera = crate::editor::camera::CameraHub::new(std::sync::Arc::new(fake));
        app.editor.edit(|p| {
            p.camera.device = "Test camera".into();
            p.camera.views.push(slot);
        });
        // Its id, its role and its bare address all lead to the one stream.
        for target in ["sofa", "second_view", "127.0.0.1"] {
            assert_eq!(resolve_slot_device(&mut app, target).unwrap(), key);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.camera.ensure(&key, Instant::now()).is_none() {
            assert!(Instant::now() < deadline, "the camera never opened");
            std::thread::sleep(Duration::from_millis(5));
        }
        let list = super::super::images::cameras_json(&mut app);
        let sofa = &list["cameras"][1];
        assert_eq!(sofa["id"], "sofa");
        assert_eq!(sofa["status"]["state"], "on");
        assert_eq!(sofa["device"], "127.0.0.1");

        // The phone is wanted elsewhere: held off by its id it really closes, and opens again
        // once it is given back.
        camera(&mut app, None, Some("sofa"), None, Some(true), now).unwrap();
        assert_eq!(app.camera.status_for(&key), CameraStatus::Off);
        assert!(app.camera.ensure(&key, Instant::now()).is_none());
        assert_eq!(app.camera.status_for(&key), CameraStatus::Off, "not asked");
        assert!(app.camera_is_busy("sofa") && app.camera_is_busy(&key));
        camera(&mut app, None, Some("sofa"), None, Some(false), now).unwrap();
        app.camera.ensure(&key, Instant::now());
        assert_ne!(app.camera.status_for(&key), CameraStatus::Off);
    }

    #[test]
    fn main_role_slot_only_is_kept_updated_and_named_by_the_lab_rig() {
        use lumap_core::project::{CameraKind, CameraRole, CameraSlot, NightVisionMode};

        let now = Instant::now();
        let mut app = app();
        app.editor.edit(|p| {
            p.camera.device.clear();
            p.camera.views.push(CameraSlot {
                id: "main-role".into(),
                name: "Wall Main".into(),
                kind: CameraKind::Device {
                    device: "Test camera".into(),
                },
                role: CameraRole::Main,
                view: lumap_core::camview::CameraView {
                    turn: 90,
                    ..lumap_core::camview::CameraView::default()
                },
                beam_dimming: false,
                looks_at: None,
                night_vision: NightVisionMode::default(),
            });
        });

        let rig_json = super::super::images::rig_status(&mut app, now);
        assert_eq!(rig_json["camera"]["configured"], true);
        let cam_json = super::super::images::camera_info(&mut app);
        assert_eq!(cam_json["chosen"], "Test camera");

        // `new` with `keep: outputs` retains the `Main` role slot without populating legacy `device`.
        new(&mut app, Some(Keep::Outputs));
        assert!(app.editor.project.camera.device.is_empty());
        assert_eq!(
            app.editor
                .project
                .camera
                .camera_for(CameraRole::Main)
                .as_deref(),
            Some("Test camera")
        );
        assert_eq!(app.editor.project.camera.view_of("Test camera").turn, 90);

        // `new` without `keep` still remembers the `Main` role camera and its rotation.
        new(&mut app, None);
        assert!(app.editor.project.camera.device.is_empty());
        assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
        assert_eq!(app.editor.project.camera.view.turn, 90);

        // Choosing a camera without a slot target updates the `Main` role slot when one exists.
        app.editor.edit(|p| {
            p.camera.views.push(CameraSlot {
                id: "main-role".into(),
                name: "Wall Main".into(),
                kind: CameraKind::Device {
                    device: "Old role cam".into(),
                },
                role: CameraRole::Main,
                view: lumap_core::camview::CameraView::default(),
                beam_dimming: false,
                looks_at: None,
                night_vision: NightVisionMode::default(),
            });
        });
        camera(&mut app, Some("New role cam"), None, None, None, now).unwrap();
        assert!(app.editor.project.camera.device.is_empty());
        assert_eq!(
            app.editor
                .project
                .camera
                .camera_for(CameraRole::Main)
                .as_deref(),
            Some("New role cam")
        );
    }
}
