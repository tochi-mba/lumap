//! The ring from end to end without a window: the source draws it, a camera sees the wall it is
//! on, and somebody holds things in it.

#![allow(clippy::unwrap_used)]

use super::bench::{Bench, Held};
use super::*;
use crate::state::palette_sampler::RoomPaletteApply;
use lumap_core::borrow_colour::BorrowedColourState;
use lumap_core::project::{demo_project, Source};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::borrow_colour_src::mark_borrow_colour_source;

const HAND: [f32; 3] = [0.76, 0.56, 0.42];
const DENIM: [f32; 3] = [0.18, 0.42, 0.85];
const LEMON: [f32; 3] = [0.95, 0.88, 0.12];
const SOURCE: &str = "borrow-colour";

struct Room {
    e: Editor,
    bench: Bench,
    /// Seconds since the test began.
    clock: f64,
    from: Instant,
    /// What the projector showed in the last frame.
    shown: Arc<Frame>,
    /// Seconds between two pictures of the camera.
    every: f64,
    picture: Option<(f64, Arc<Frame>)>,
}

/// A wall filled by a Borrow a Colour that has borrowed nothing, with a scan of it or without.
fn room(scanned: bool) -> Room {
    let mut p = demo_project();
    p.surfaces.truncate(1);
    p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
    p.surfaces[0].source = SOURCE.into();
    p.sources.push(Source {
        id: SOURCE.into(),
        kind: SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        },
    });
    mark_borrow_colour_source(&mut p, SOURCE);
    let output = p.surfaces[0].output.clone();
    let mut e = Editor::new(p, None);
    if scanned {
        e.scans.put(crate::scan::leaning_scan(&output));
    }
    let mut r = Room {
        e,
        bench: Bench::default(),
        clock: 1.0,
        from: Instant::now(),
        shown: Arc::new(Frame::solid(16, 9, [0, 0, 0, 255])),
        every: 0.1,
        picture: None,
    };
    r.draw();
    r
}

impl Room {
    fn now(&self) -> Instant {
        self.from + Duration::from_secs_f64(self.clock)
    }

    fn draw(&mut self) {
        self.e.sources.set_time(self.clock);
        let _ = self.e.tick_ambient(self.clock);
        self.e.sync_live_sources();
        self.e.poll_sources_now(true);
        self.shown = Arc::clone(self.e.sources.frame(SOURCE).unwrap());
    }

    /// Where the ring is.
    fn ring(&self) -> [f32; 2] {
        self.e.sources.last_light_room().borrow[SOURCE]
            .spot
            .unwrap()
    }

    /// One frame, a tenth of a second on: the camera sees the wall as it was in the last one.
    fn frame(&mut self, thing: Option<([f32; 3], [f32; 3])>) {
        self.clock += 0.1;
        let due = self
            .picture
            .as_ref()
            .is_none_or(|(at, _)| self.clock - at >= self.every - 1e-6);
        if due {
            let ring = self.ring();
            let held = thing.map(|(paint, hand)| Held { paint, hand, ring });
            let seen = self.bench.picture(&self.shown, held.as_ref());
            self.picture = Some((self.clock, Arc::new(seen)));
        }
        let camera = CameraNow::Picture {
            camera: "cam".into(),
            frame: Arc::clone(&self.picture.as_ref().unwrap().1),
        };
        let now = self.now();
        self.e.tick_borrow(&camera, now);
        self.draw();
    }

    fn frames(&mut self, seconds: f64, thing: Option<([f32; 3], [f32; 3])>) {
        for _ in 0..(seconds * 10.0).round() as u32 {
            self.frame(thing);
        }
    }

    /// Shows the ring and lets it measure the empty wall.
    fn ready(&mut self, again: bool) {
        let now = self.now();
        self.e.show_ring(again, now).unwrap();
        for _ in 0..120 {
            self.frame(None);
            if self.e.borrow.seen().is_some() {
                assert_eq!(self.e.borrow.seen(), Some(Seen::Wall));
                return;
            }
        }
        panic!("never looked: {}", self.e.borrow.words());
    }

    /// Holds a thing until the ring is down again, and says how many seconds that took.
    fn hold(&mut self, paint: [f32; 3]) -> f64 {
        let from = self.clock;
        while self.e.borrow.up() {
            assert!(self.clock - from < 20.0, "{}", self.e.borrow.words());
            self.frame(Some((paint, HAND)));
        }
        self.clock - from
    }

    fn state(&self) -> BorrowedColourState {
        read_borrow_colour_state(&self.e.project)
    }

    fn name(&self) -> Option<String> {
        self.state().primary.map(|s| s.name)
    }

    /// The wall beside the ring, towards the middle.
    fn beside(&self) -> [u8; 4] {
        let [u, v] = self.ring();
        let (w, h) = (f64::from(self.shown.width), f64::from(self.shown.height));
        let u = f64::from(u) - 0.16;
        self.shown.pixel((u * w) as i64, (f64::from(v) * h) as i64)
    }
}

#[test]
fn a_thing_held_in_the_ring_lends_the_wall_its_colour_in_one_undo_step() {
    for scanned in [false, true] {
        let mut r = room(scanned);
        assert_eq!(r.e.borrow_knows_edges(), scanned);
        assert_eq!(
            r.beside(),
            [0, 0, 0, 255],
            "dark until something is borrowed"
        );
        r.ready(false);
        let steps = r.e.history.undo_len();
        let took = r.hold(DENIM);
        assert!((1.0..3.0).contains(&took), "{took} s with scan {scanned}");
        assert_eq!(r.name().as_deref(), Some("blue"));
        assert_eq!(r.e.history.undo_len(), steps + 1);
        assert_eq!(r.e.status, "Borrowed blue.");
        assert_eq!(r.e.borrow.words(), "Borrowed blue.");
        // It is on the wall, and stays there when the thing is gone.
        r.frames(12.0, None);
        let px = r.beside();
        assert!(px[2] > 90 && px[2] > px[0] + 40, "{px:?}");
        // The colour is the thing's own, not the lamp's or the camera's.
        let got = r.state().primary.unwrap().rgb;
        for (a, b) in got.iter().zip(DENIM) {
            assert!((a - b).abs() < 0.15, "{got:?}");
        }
        assert!(r.e.undo());
        r.frames(3.0, None);
        assert_eq!(r.name(), None);
        assert_eq!(r.beside(), [0, 0, 0, 255], "undone");
    }
}

#[test]
fn a_hand_grey_and_black_are_left_until_somebody_says_so() {
    let mut r = room(false);
    r.ready(false);
    let held = |r: &mut Room, paint: [f32; 3], word: &str| {
        r.frames(4.0, Some((paint, paint)));
        assert!(r.e.borrow.up() && r.name().is_none(), "{word}");
        let words = r.e.borrow.words();
        assert!(words.contains(word), "{words}");
    };
    held(&mut r, HAND, "a hand");
    held(&mut r, [0.04; 3], "black");
    assert!(!r.e.take_as_it_is(), "black is no light");
    held(&mut r, [0.5; 3], "grey");
    assert!(r.e.take_as_it_is());
    assert_eq!(r.name().as_deref(), Some("grey"));
    assert!(!r.e.borrow.up());
}

#[test]
fn a_slow_camera_takes_longer_and_still_takes_it() {
    let mut r = room(false);
    r.every = 1.5;
    r.ready(false);
    let took = r.hold(LEMON);
    assert!(took >= 3.0, "one picture is not a held thing: {took}");
    assert_eq!(r.name().as_deref(), Some("yellow"));
}

#[test]
fn the_wrong_colour_is_replaced_and_a_second_one_is_kept_beside_the_first() {
    let mut r = room(false);
    r.ready(false);
    r.hold(DENIM);
    r.ready(true);
    r.hold(LEMON);
    assert_eq!(r.name().as_deref(), Some("yellow"));
    assert_eq!(r.state().secondary, None, "the wrong one is gone");
    r.ready(false);
    r.hold(DENIM);
    let s = r.state();
    assert_eq!(s.primary.unwrap().name, "blue");
    assert_eq!(s.secondary.unwrap().name, "yellow");
}

#[test]
fn without_a_camera_it_says_what_to_do_and_never_waits_for_ever() {
    let mut r = room(false);
    let now = r.now();
    r.e.show_ring(false, now).unwrap();
    let none = CameraNow::Missing("There is no camera.".into());
    r.e.tick_borrow(&none, now);
    assert!(!r.e.borrow.up());
    let words = r.e.borrow.words();
    assert!(
        words.contains("no camera") && words.contains("Match object") && words.contains("Pick"),
        "{words}"
    );
    // One that never sends a picture.
    r.e.show_ring(false, now).unwrap();
    r.e.tick_borrow(&CameraNow::Starts(None), now + Duration::from_secs(5));
    assert!(r.e.borrow.up());
    r.e.tick_borrow(&CameraNow::Starts(None), now + Duration::from_secs(26));
    assert!(!r.e.borrow.up() && r.e.borrow.words().contains("no picture"));
    // One that says why.
    r.e.show_ring(false, now).unwrap();
    let stuck = CameraNow::Starts(Some("Another app has the camera.".into()));
    r.e.tick_borrow(&stuck, now + Duration::from_secs(9));
    assert!(
        !r.e.borrow.up()
            && r.e
                .borrow
                .words()
                .starts_with("Another app has the camera.")
    );
    // One that looks somewhere else: it says so after three tries.
    r.e.show_ring(false, now).unwrap();
    let away = |v: u8| CameraNow::Picture {
        camera: "cam".into(),
        frame: Arc::new(Frame::solid(320, 180, [v, v, v, 255])),
    };
    for i in 0..100 {
        let at = now + Duration::from_millis(30_000 + i * 200);
        r.e.tick_borrow(&away(60 + (i % 3) as u8), at);
    }
    assert!(!r.e.borrow.up() && r.e.borrow.words().contains("does not see the ring"));
    // Nobody comes.
    r.ready(false);
    r.every = 5.0;
    r.frames(91.0, None);
    assert!(!r.e.borrow.up() && r.e.borrow.words().contains("Nobody"));
    assert_eq!(r.name(), None);
}

#[test]
fn a_show_and_a_blackout_send_the_ring_away_and_the_phone_hears_the_same() {
    let mut r = room(false);
    r.ready(false);
    r.e.project.blackout = true;
    r.frame(None);
    assert!(!r.e.borrow.up() && r.e.borrow.words().contains("blacked out"));
    r.e.project.blackout = false;
    r.ready(false);
    r.e.store_cue("One", 0.0);
    r.e.store_cue("Two", 0.0);
    r.e.show_mode = true;
    assert!(r.e.cue_go(0, r.clock));
    r.frame(None);
    assert!(!r.e.borrow.up());
    assert_eq!(r.e.borrow.words(), SHOW_ON);
    let now = r.now();
    assert_eq!(r.e.show_ring(false, now), Err(SHOW_ON.into()));
    assert!(!r.e.borrow_colour(LEMON, BorrowOrigin::ManualPick, false));
    r.e.status.clear();
    assert!(!r.e.apply_room_palette(&palette()).changed);
    assert_eq!(r.e.status, SHOW_ON);
    assert_eq!(r.name(), None, "the colours stay as they are");
}

fn palette() -> RoomPaletteApply {
    RoomPaletteApply {
        primary: [46, 107, 217],
        accent: [242, 224, 31],
        shadow: [20, 20, 40],
        apply_lamp: false,
        apply_edge: false,
        apply_ambient: true,
    }
}

#[test]
fn the_phone_and_the_picker_lend_a_colour_in_the_same_words() {
    let mut r = room(false);
    r.ready(false);
    assert!(r.e.apply_room_palette(&palette()).changed);
    assert!(!r.e.borrow.up(), "the ring has nothing left to do");
    assert_eq!(r.e.status, "Borrowed blue.");
    let s = r.state();
    assert_eq!(s.primary.unwrap().name, "blue");
    assert_eq!(s.secondary.unwrap().name, "yellow");
    r.frames(10.0, None);
    let px = r.beside();
    assert!(px[2] > 60 && px[2] > px[0], "on the wall: {px:?}");
    assert!(r.e.undo());
    assert!(r.e.borrow_colour(DENIM, BorrowOrigin::ManualPick, false));
    assert_eq!(r.e.status, "Borrowed blue.");
    assert_eq!(r.state().primary.unwrap().origin, BorrowOrigin::ManualPick);
}

#[test]
fn boost_and_the_seam_change_a_colour_without_a_new_flood() {
    let mut r = room(false);
    assert!(r.e.borrow_colour(DENIM, BorrowOrigin::ManualPick, false));
    r.frames(0.2, None);
    let spill = |r: &Room| r.e.sources.last_light_room().borrow[SOURCE].spill;
    let first = spill(&r);
    assert!(first.is_some());
    r.e.edit(|p| {
        let mut s = read_borrow_colour_state(p);
        s.set_boost(90.0);
        s.set_seam(0.7);
        write_borrow_colour_state(p, &s);
    });
    r.frames(0.2, None);
    assert_eq!(spill(&r), first);
}
