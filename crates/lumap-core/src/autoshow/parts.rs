//! The moments of a song whose parts are known: the wall changes when the song does. Every
//! part opens with a scene, a part that comes back brings its scene back, and between two
//! parts nothing changes but the light on the bars of a big one. A part of over a minute (a
//! song that never changes is one part from end to end) still gets another look now and then,
//! slowly, so the wall is not one picture for a whole song.

use super::{Moment, Score, Song, Tier, What};
use crate::song_parts::PartKind;

/// A song this many decibels under the loudest of the evening is a gentle one: its big part
/// gets the looks of the middle and no hits.
const GENTLE: f64 = 9.0;
/// How long one look stays up inside a part, in seconds, before the next one comes in...
const STAYS: f64 = 60.0;
/// ...if there are at least this many seconds of the part left.
const LEFT: f64 = 20.0;
/// Bars a look that comes in inside a part is counted in: it starts on a phrase.
const PHRASE: usize = 8;

/// How loud the loudest song of the evening is, in decibels under full scale.
pub(super) fn loudest(score: &Score) -> f64 {
    score
        .songs
        .iter()
        .filter_map(|s| s.loudness)
        .filter(|l| l.is_finite())
        .fold(f64::NEG_INFINITY, f64::max)
}

/// The bar that begins nearest `at`.
fn nearest(bars: &[f64], at: f64) -> usize {
    let after = bars.partition_point(|b| *b < at);
    match after.checked_sub(1) {
        Some(before) if after == bars.len() || at - bars[before] <= bars[after] - at => before,
        _ => after,
    }
}

/// How lively a part is lit, its bars being as loud as `energy`.
fn tier(kind: PartKind, energy: &[f64], gentle: bool) -> Tier {
    match kind {
        PartKind::Big if gentle => Tier::Mid,
        PartKind::Big => Tier::High,
        PartKind::Steady | PartKind::Rising => Tier::Mid,
        PartKind::Quiet | PartKind::Break => Tier::Calm,
        // A song may begin or end on its drums, or on almost nothing.
        PartKind::Start | PartKind::End => {
            let loud = energy.iter().filter(|e| **e >= 0.5).count();
            if loud * 2 > energy.len() {
                Tier::Mid
            } else {
                Tier::Calm
            }
        }
    }
}

/// How many seconds a part's scene takes to come in, with beats of `beat` seconds.
fn fade(kind: PartKind, tier: Tier, beat: Option<f64>) -> f64 {
    let Some(beat) = beat else {
        return match tier {
            Tier::Calm => 4.0,
            Tier::Mid => 2.5,
            Tier::High => 1.5,
        };
    };
    match (kind, tier) {
        // The drums stop at once: so does the light, nearly.
        (PartKind::Break, _) => beat,
        (PartKind::Rising, _) => beat * 4.0,
        (_, Tier::Calm) => beat * 8.0,
        (_, Tier::Mid) => beat * 2.0,
        (_, Tier::High) => beat * 0.5,
    }
}

/// Adds the moments of `song` by its parts; `false`, adding nothing, when its parts or its
/// bars are not known.
pub(super) fn moments(
    song: &Song,
    index: usize,
    evening: f64,
    opening_fade: f64,
    out: &mut Vec<Moment>,
) -> bool {
    if song.bars.is_empty() || song.parts.is_empty() {
        return false;
    }
    let gentle = song.loudness.is_some_and(|l| l < evening - GENTLE);
    let has_beat = song.has_clear_beat();
    let count = song.parts.len();
    // The first scene comes in with the song, which may start before its first bar.
    let mut opens = true;
    for (i, part) in song.parts.iter().enumerate() {
        // On the bars there are now: a tempo put right by hand moved them, not the parts.
        let from = if i == 0 {
            0
        } else {
            nearest(&song.bars, part.from)
        };
        let to = if i + 1 == count {
            song.bars.len()
        } else {
            nearest(&song.bars, part.to)
        };
        if from >= to {
            continue;
        }
        let tier = tier(part.kind, song.energy.get(from..to).unwrap_or(&[]), gentle);
        let bpm = song.local_bpm(from);
        let beat = 60.0 / bpm;
        out.push(Moment {
            at: if opens {
                song.start.max(0.0)
            } else {
                song.bars[from]
            },
            what: What::Scene(tier),
            fade: if opens {
                opening_fade
            } else {
                fade(part.kind, tier, has_beat.then_some(beat))
            },
            bpm,
            part: Some((index, part.group)),
        });
        inside(song, part.kind, (from, to), tier, out);
        opens = false;
    }
    !opens
}

/// What happens inside a part (bars `from` until `to`), on its bars after the first: hits, and
/// another look in a long one.
fn inside(
    song: &Song,
    kind: PartKind,
    (from, to): (usize, usize),
    tier: Tier,
    out: &mut Vec<Moment>,
) {
    let has_beat = song.has_clear_beat();
    let gathers = from + (to - from).div_ceil(2);
    let end = song.bars.get(to).copied().unwrap_or(song.end);
    let mut since = song.bars[from];
    for k in from + 1..to {
        let at = song.bars[k];
        let bpm = song.local_bpm(k);
        let beat = 60.0 / bpm;
        let phrase = (k - from).is_multiple_of(PHRASE);
        if phrase && at - since >= STAYS && end - at >= LEFT {
            since = at;
            out.push(Moment {
                at,
                what: What::Scene(tier),
                fade: if has_beat { beat * 8.0 } else { 4.0 },
                bpm,
                part: None,
            });
        } else if has_beat && (tier == Tier::High || (kind == PartKind::Rising && k >= gathers)) {
            // Every bar of a big part, and the second half of a rise, which gathers to it.
            out.push(Moment {
                at,
                what: What::Hit,
                fade: beat,
                bpm,
                part: None,
            });
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "parts_tests.rs"]
mod tests;
