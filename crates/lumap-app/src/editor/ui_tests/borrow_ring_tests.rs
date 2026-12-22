//! Borrow a Colour from its tile to the wall, through the real library: a fake camera looks at
//! what the projector really shows, with somebody holding a thing in the ring.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::{fakes::listed, CameraHub};
use egui_kittest::kittest::NodeT;
use lumap_core::borrow_colour::read_borrow_colour_state;
use lumap_core::warp::Quad;
use lumap_session::borrow_ring::bench::{Bench, Held};
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
use lumap_sources::Frame;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DENIM: [f32; 3] = [0.18, 0.42, 0.85];
const HAND: [f32; 3] = [0.76, 0.56, 0.42];

struct Rig {
    h: Harness<'static, LumapApp>,
    seen: Arc<Mutex<Frame>>,
    camera: Arc<FakeCamera>,
}

/// The library beside one wall that fills its projector's picture, with a camera or without.
fn rig(name: &str, camera: bool) -> Rig {
    let mut p = demo_project();
    p.surfaces.truncate(1);
    p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
    if camera {
        p.camera.device = name.into();
    }
    let output = p.surfaces[0].output.clone();
    let mut h = harness(Editor::new(p, None));
    let seen = Arc::new(Mutex::new(Frame::solid(320, 180, [60, 60, 60, 255])));
    let from = Arc::clone(&seen);
    let cameras = if camera {
        vec![CameraInfo::new(name, name)]
    } else {
        Vec::new()
    };
    let camera = Arc::new(FakeCamera::stepped(
        cameras,
        Arc::new(move |_| from.lock().unwrap().clone()),
    ));
    let backend: Arc<dyn CameraBackend> = camera.clone();
    let app = h.state_mut();
    app.editor.cameras = Arc::clone(&backend);
    app.camera = listed(CameraHub::new(backend));
    app.editor.open_outputs = vec![output];
    tool_tests::windows_apart(&h.ctx);
    design_library(&mut h);
    Rig { h, seen, camera }
}

/// The wall's picture. Content is drawn on a thread of its own, so there is none for a moment
/// after it is put on the wall.
fn shown(e: &Editor) -> Option<&Arc<Frame>> {
    e.sources.frame(&e.project.surfaces[0].source)
}

impl Rig {
    fn editor(&self) -> &Editor {
        &self.h.state().editor
    }

    /// What the wall shows.
    fn wall(&self) -> Arc<Frame> {
        Arc::clone(shown(self.editor()).unwrap())
    }

    /// Frames of the app, with `thing` in the ring, until `done` or for a minute at most.
    fn until(&mut self, thing: Option<[f32; 3]>, done: impl Fn(&Editor) -> bool) {
        let end = Instant::now() + Duration::from_mins(1);
        while !done(self.editor()) {
            assert!(Instant::now() < end, "{}", self.editor().borrow.words());
            let spot = {
                let e = self.editor();
                let room = e.sources.last_light_room();
                room.borrow
                    .get(&e.project.surfaces[0].source)
                    .and_then(|told| told.spot)
            };
            let held = thing.zip(spot).map(|(paint, ring)| Held {
                paint,
                hand: HAND,
                ring,
            });
            if let Some(wall) = shown(self.editor()) {
                *self.seen.lock().unwrap() = Bench::default().picture(wall, held.as_ref());
            }
            self.camera.advance();
            self.h.step();
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn borrowed(&self) -> Option<String> {
        read_borrow_colour_state(&self.editor().project)
            .primary
            .map(|s| s.name)
    }

    /// The middle of the wall.
    fn middle(&self) -> [u8; 4] {
        let f = self.wall();
        f.pixel(i64::from(f.width / 2), i64::from(f.height / 2))
    }
}

#[test]
fn the_tile_puts_a_ring_up_and_the_thing_held_in_it_colours_the_wall() {
    let mut r = rig("borrow-ring-cam", true);
    click(&mut r.h, "Borrow a Colour");
    assert!(r.editor().borrow.up(), "{}", r.editor().status);
    r.until(None, |e| e.borrow.seen().is_some());
    let asks = r.editor().borrow.words();
    assert!(asks.starts_with("Hold something with a colour"), "{asks}");
    settle(&mut r.h);
    assert!(r.h.query_by_label(&asks).is_some(), "the card says it");
    assert_eq!(r.borrowed(), None);

    r.until(Some(DENIM), |e| !e.borrow.up());
    assert_eq!(r.borrowed().as_deref(), Some("blue"));
    assert_eq!(r.editor().borrow.words(), "Borrowed blue.");
    let blue = |px: [u8; 4]| px[2] > 40 && px[2] > px[0] + 15;
    r.until(None, |e| {
        shown(e).is_some_and(|f| blue(f.pixel(i64::from(f.width / 2), i64::from(f.height / 2))))
    });

    // Another shape of the same wall keeps the colour: it does not go back to a yellow one.
    r.h.state_mut().editor.edit(|p| {
        let mut half = Quad::full_frame();
        half.corners[1].x = 0.5;
        half.corners[2].x = 0.5;
        p.surfaces[0].warp = WarpKind::Quad(half);
    });
    // Drawn at the new shape.
    r.until(None, |e| {
        shown(e).is_some_and(|f| f.width < f.height * 3 / 2)
    });
    assert!(blue(r.middle()), "{:?}", r.middle());

    // Undo: the wall's old shape, and then no colour.
    r.h.state_mut().editor.undo();
    r.h.state_mut().editor.undo();
    settle(&mut r.h);
    assert_eq!(r.borrowed(), None);
}

#[test]
fn without_a_camera_the_card_says_so_and_a_picked_colour_does_the_same() {
    let mut r = rig("no-camera", false);
    click(&mut r.h, "Borrow a Colour");
    r.until(None, |e| !e.borrow.up());
    let words = r.editor().borrow.words();
    assert!(
        words.starts_with("There is no camera.") && words.contains("Match object"),
        "{words}"
    );
    settle(&mut r.h);
    assert!(r.h.query_all_by_label(&words).next().is_some());
    let button = r.h.get_by_label("Show the ring");
    assert!(button.accesskit_node().is_disabled());
    click(&mut r.h, "Use this colour");
    assert_eq!(r.borrowed().as_deref(), Some("red"));
    assert_eq!(r.editor().status, "Borrowed red.");
}

#[test]
fn a_running_show_keeps_its_colours_and_the_ring_waits() {
    let mut r = rig("borrow-ring-show", true);
    click(&mut r.h, "Borrow a Colour");
    click(&mut r.h, "Use this colour");
    assert!(!r.editor().borrow.up(), "a picked colour ends the ring");
    let e = &mut r.h.state_mut().editor;
    e.store_cue("One", 0.0);
    e.store_cue("Two", 0.0);
    e.show_mode = true;
    let now = e.sources.time();
    assert!(e.cue_go(0, now));
    let before = e.project.clone();
    assert!(e.show_ring(false, Instant::now()).is_err());
    assert!(e.status.contains("A show is running"), "{}", e.status);
    let rgb = [0.1, 0.8, 0.2];
    let picked = lumap_core::borrow_colour::BorrowOrigin::ManualPick;
    assert!(!e.borrow_colour(rgb, picked, false));
    assert_eq!(e.project, before);
}

#[test]
fn a_camera_in_night_vision_lends_no_colour_and_the_card_says_why() {
    use crate::editor::camera::fakes::watch_room;
    let name = "borrow-ring-night";
    let mut r = rig(name, true);
    click(&mut r.h, "Borrow a Colour");
    r.until(None, |e| e.borrow.seen().is_some());
    let (seen, camera) = (Arc::clone(&r.seen), Arc::clone(&r.camera));
    let mut show = |f| {
        *seen.lock().unwrap() = f;
        camera.advance();
    };
    let start = Instant::now();
    let hub = &mut r.h.state_mut().camera;
    watch_room(hub, name, start, 1..21, false, &mut show);
    watch_room(hub, name, start, 21..36, true, &mut show);
    r.h.step();
    assert!(!r.editor().borrow.up());
    let words = r.editor().borrow.words();
    assert!(
        words.contains("black and white") && words.contains("Pick a colour"),
        "{words}"
    );
    settle(&mut r.h);
    assert!(r.h.query_all_by_label(&words).next().is_some());
    assert_eq!(r.borrowed(), None);
}
