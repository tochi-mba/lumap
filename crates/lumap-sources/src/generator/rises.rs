//! Counts how often the light of one place rises, for the tests of single looks. It is
//! stricter than `flash_tests`, which asks for a quarter of the picture: here every pixel is a
//! place, because a person may stand close to one.

use super::super::hash;
use crate::{AudioPulse, Frame};

/// Pictures a second, and how many seconds are looked at.
pub(in crate::generator) const RATE: usize = 60;
const SECONDS: usize = 3;
/// How much more of full light is a rise.
const RISE: f64 = 0.1;

/// Music that keeps to no beat: every part is all or nothing on every picture.
pub(in crate::generator) fn hostile(picture: usize) -> AudioPulse {
    let part = |k: i64| {
        if hash(picture as i64, k, 9) < 0.5 {
            0.0
        } else {
            1.0
        }
    };
    AudioPulse {
        env: part(1),
        bass: part(2),
        beat_phase: 0.0,
        beat_hit: part(3),
    }
}

/// How much light a pixel gives, `0..=1` (WCAG's relative luminance), from what each step of
/// a colour gives.
fn light(steps: &[f64; 256], p: &[u8]) -> f64 {
    let part = |i: usize| steps[usize::from(p[i])];
    0.2126 * part(0) + 0.7152 * part(1) + 0.0722 * part(2)
}

/// Where the light of one pixel has been.
struct Place {
    low: f64,
    high: f64,
    rising: Option<bool>,
    /// The pictures at which it had risen.
    rose: Vec<usize>,
}

/// The most times any one pixel's light rises by a tenth of full light in any one second, in
/// the pictures `draw` gives, [`RATE`] a second.
pub(in crate::generator) fn most_rises(draw: impl Fn(usize) -> Frame) -> usize {
    let steps: [f64; 256] = std::array::from_fn(|i| {
        let c = i as f64 / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut places: Vec<Place> = Vec::new();
    for picture in 0..RATE * SECONDS {
        let frame = draw(picture);
        let lit = frame.rgba.chunks_exact(4).map(|p| light(&steps, p));
        if places.is_empty() {
            places.extend(lit.map(|v| Place {
                low: v,
                high: v,
                rising: None,
                rose: Vec::new(),
            }));
            continue;
        }
        for (place, v) in places.iter_mut().zip(lit) {
            place.low = place.low.min(v);
            place.high = place.high.max(v);
            if place.rising != Some(true) && v - place.low >= RISE {
                place.rising = Some(true);
                place.high = v;
                place.rose.push(picture);
            } else if place.rising != Some(false) && place.high - v >= RISE {
                place.rising = Some(false);
                place.low = v;
            }
            // The next turn is measured from the last peak or the last dip.
            match place.rising {
                Some(true) => place.low = v,
                Some(false) => place.high = v,
                None => {}
            }
        }
    }
    places
        .iter()
        .map(|place| {
            let within = |from: usize| {
                let second = from..from + RATE;
                place.rose.iter().filter(|i| second.contains(*i)).count()
            };
            place.rose.iter().map(|i| within(*i)).max().unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn the_count_sees_a_flash_and_not_a_ripple() {
    // Light and dark by turns, five times a second.
    let square = |low: u8, high: u8| {
        move |i: usize| {
            let v = if i % 12 < 6 { low } else { high };
            Frame::solid(2, 2, [v, v, v, 255])
        }
    };
    assert_eq!(most_rises(square(0, 200)), 5);
    assert_eq!(most_rises(square(0, 80)), 0, "under a tenth of full light");
    assert_eq!(most_rises(square(90, 90)), 0);
}
