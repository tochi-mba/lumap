//! Regression tests for smooth per-letter fade-out on expiring resting words.

use super::super::face::dots;
use super::*;
use crate::room_fx::nature::fixture::fields;

#[test]
fn oldest_resting_letters_fade_out_one_by_one() {
    let room = Gray::from_fn(320, 180, |x, y| {
        if y == 120 && (20..300).contains(&x) {
            255
        } else {
            0
        }
    });
    let f = fields((320, 180), Some(&room), None, None, &[]);
    let mut rain = LetterRain::new(&f, Some(&room), "LISTENING", &dots, 7);
    let mut out = Rgba::default();
    // Wait until a full word stands on the ledge (avoiding the big-moment call).
    for i in 0..120 {
        rain.moments = BigMoments::new(99, 999.0, 999.0);
        rain.render(
            &mut out,
            &f,
            &Drive {
                t: f64::from(i) / 30.0,
                dt: 1.0 / 30.0,
                ..Drive::default()
            },
        );
    }
    let initial_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
    assert!(
        initial_home >= 9,
        "expected resting word, got {initial_home}"
    );

    // Force expiration of the standing word and step frame-by-frame.
    for w in &mut rain.standing {
        if w.whole >= 0.0 {
            w.whole = w.stands + 0.01;
        }
    }
    let mut max_delta = 0usize;
    let mut total_released = 0usize;
    for step in 0..60 {
        rain.moments = BigMoments::new(99, 999.0, 999.0);
        let before_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
        rain.render(
            &mut out,
            &f,
            &Drive {
                t: 4.0 + f64::from(step) / 30.0,
                dt: 1.0 / 30.0,
                ..Drive::default()
            },
        );
        let after_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
        let dropped = before_home.saturating_sub(after_home);
        assert!(
            dropped <= 1,
            "expected at most 1 resting letter to leave per frame, got {dropped} at step {step}"
        );
        max_delta = max_delta.max(dropped);
        total_released += dropped;
    }
    assert!(
        total_released >= 5,
        "expected expiring letters to release gradually, released {total_released}"
    );
    assert_eq!(max_delta, 1, "letters should depart one at a time");
}
