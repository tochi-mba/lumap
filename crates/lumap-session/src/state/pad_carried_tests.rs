#![allow(clippy::unwrap_used)]
use super::*;
use std::time::Duration;

const DOWN: [f32; 3] = [0.0, 1.0, 0.0];

/// A watch fed a hundred readings a second.
struct Shelf {
    watch: Watch,
    now: Instant,
    ticks: u32,
}

impl Shelf {
    /// A controller that has just been put somewhere and lies there for five seconds.
    fn stood() -> Self {
        let mut shelf = Self::placed(false);
        assert!(!shelf.lies(DOWN, 5.0));
        shelf
    }

    fn placed(in_hand: bool) -> Self {
        let mut watch = Watch::default();
        watch.placed(in_hand);
        Self {
            watch,
            now: Instant::now(),
            ticks: 0,
        }
    }

    /// Feeds `secs` seconds of `reading`, which is given the time in seconds. Whether it was
    /// moved.
    fn feel(&mut self, secs: f32, reading: impl Fn(f32) -> ([f32; 3], [f32; 3])) -> bool {
        let mut moved = false;
        for _ in 0..(secs * 100.0) as u32 {
            self.ticks += 1;
            self.now += Duration::from_millis(10);
            let (gyro, accel) = reading(self.ticks as f32 * 0.01);
            moved |= self.watch.feel(gyro, accel, self.now);
        }
        moved
    }

    fn lies(&mut self, down: [f32; 3], secs: f32) -> bool {
        self.feel(secs, |_| ([0.0; 3], down))
    }
}

fn wave(t: f32, hz: f32) -> f32 {
    (t * hz * std::f32::consts::TAU).sin()
}

#[test]
fn what_only_shakes_the_shelf_is_not_a_move() {
    // The bass of a loudspeaker beside it, for a minute.
    let mut shelf = Shelf::stood();
    let bass = |t: f32| {
        let w = wave(t, 13.0);
        ([40.0 * w, 0.0, 25.0 * w], [0.05 * w, 1.0 + 0.2 * w, 0.0])
    };
    assert!(!shelf.feel(60.0, bass), "music");
    // Somebody walks past: the floor gives a little, twice a second.
    let steps = |t: f32| {
        (
            [12.0 * wave(t, 2.0), 0.0, 0.0],
            [0.03 * wave(t, 2.0), 1.0, 0.0],
        )
    };
    assert!(!shelf.feel(20.0, steps), "somebody walking past");
    // A knock: hard, and over in a tenth of a second.
    assert!(!shelf.feel(0.1, |_| ([250.0, 0.0, 0.0], [1.5, 1.0, 0.0])));
    assert!(!shelf.lies(DOWN, 5.0), "a knock");
    // A gyro that was never steadied says it turns slowly all the time.
    let mut shelf = Shelf::placed(false);
    assert!(!shelf.feel(60.0, |_| ([6.0, 0.0, 0.0], DOWN)));
}

#[test]
fn being_picked_up_carried_or_tipped_is_a_move() {
    // Lifted and turned in the hand, no faster than a careful person does.
    let mut shelf = Shelf::stood();
    assert!(shelf.feel(3.0, |t| ([0.0, 45.0 + 10.0 * wave(t, 1.0), 0.0], DOWN)));
    // Swung about.
    let mut shelf = Shelf::stood();
    assert!(shelf.feel(1.0, |_| ([160.0, 0.0, 0.0], DOWN)));
    // Tipped over, and left lying on its side.
    let mut shelf = Shelf::stood();
    assert!(shelf.lies([1.0, 0.0, 0.0], 3.0));
}

#[test]
fn one_pointed_at_its_place_is_carried_there_before_it_is_watched() {
    let mut shelf = Shelf::placed(true);
    assert!(shelf.watch.is_in_hand());
    // The hand still holds it, then carries it over and stands it on its end.
    let held = |t: f32| {
        (
            [4.0 * wave(t, 3.0), 3.0, 0.0],
            [0.04 * wave(t, 5.0), 1.0, 0.0],
        )
    };
    assert!(!shelf.feel(2.0, held));
    assert!(shelf.watch.is_in_hand());
    assert!(!shelf.feel(3.0, |_| ([0.0, 70.0, 0.0], DOWN)), "on its way");
    assert!(!shelf.watch.is_in_hand());
    let on_its_end = [0.0, 0.0, 1.0];
    assert!(
        !shelf.lies(on_its_end, 6.0),
        "it stands where it was pointed"
    );
    // From now on a move is a move.
    assert!(shelf.lies(DOWN, 3.0));
    // One that was pointed at the spot from where it lies is watched too, only later.
    let mut shelf = Shelf::placed(true);
    assert!(!shelf.lies(DOWN, 12.0));
    assert!(!shelf.watch.is_in_hand());
    assert!(shelf.feel(2.0, |_| ([0.0, 70.0, 0.0], DOWN)));
}

#[test]
fn one_that_slept_is_held_against_how_it_lay() {
    // Woken by a press of its button, which moves it about a little: still there.
    let mut shelf = Shelf::stood();
    shelf.watch.back();
    assert!(!shelf.feel(1.0, |_| ([60.0, 0.0, 0.0], [0.3, 0.9, 0.0])));
    assert!(!shelf.lies(DOWN, 6.0));
    // Put away in a drawer, on its side, while it slept.
    shelf.watch.back();
    assert!(shelf.lies([1.0, 0.0, 0.0], 6.0));
}

#[test]
fn nonsense_and_a_long_gap_say_nothing() {
    let mut shelf = Shelf::stood();
    assert!(!shelf.feel(1.0, |_| ([f32::NAN; 3], DOWN)));
    assert!(!shelf.feel(1.0, |_| ([0.0; 3], [f32::INFINITY; 3])));
    // The computer slept: one reading after an hour is one reading.
    shelf.now += Duration::from_secs(3600);
    assert!(!shelf.feel(0.02, |_| ([90.0, 0.0, 0.0], DOWN)));
    assert!(!shelf.lies(DOWN, 5.0));
}
