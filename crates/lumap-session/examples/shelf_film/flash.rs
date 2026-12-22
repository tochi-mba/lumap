//! How often a film flashes, counted the way `lumap-sources/src/generator/flash_tests.rs`
//! counts it for the built-in looks (the rule for photosensitive epilepsy): a place's light
//! goes up and down again by a tenth of full light or more while its darker side is under four
//! fifths, and it counts when a quarter of the picture does it.

use crate::wall::Picture;

/// Places across and down the picture, and points looked at across each.
const PLACES: usize = 8;
const POINTS: usize = 4;

/// How much light each place of a picture gives, 0 to 1, row by row.
pub(crate) fn places(picture: &Picture) -> Vec<f64> {
    let across = PLACES * POINTS;
    let mut lit = vec![0.0; PLACES * PLACES];
    for y in 0..across {
        for x in 0..across {
            let [r, g, b] = picture.at(
                x * picture.width as usize / across,
                y * picture.height as usize / across,
            );
            // WCAG's relative luminance.
            let light = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
            lit[y / POINTS * PLACES + x / POINTS] += light / (POINTS * POINTS) as f64;
        }
    }
    lit
}

/// The most flashes a place has in any one second of `rate` pictures.
fn worst_second(lit: &[f64], rate: usize) -> usize {
    let Some(&first) = lit.first() else { return 0 };
    let (mut low, mut high) = (first, first);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        // What the next turn is measured from is the last peak or the last dip.
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + rate).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

/// The most flashes a quarter of the picture has in any one second of a film that plays round
/// and round. `film` holds the [`places`] of each picture, `rate` pictures a second.
pub(crate) fn a_second(film: &[Vec<f64>], rate: usize) -> usize {
    let mut worst: Vec<usize> = (0..PLACES * PLACES)
        .map(|place| {
            // The first second again after the last, as the loop plays it.
            let round: Vec<f64> = film
                .iter()
                .chain(film.iter().take(rate))
                .map(|lit| lit[place])
                .collect();
            worst_second(&round, rate)
        })
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    worst[worst.len() / 4]
}
