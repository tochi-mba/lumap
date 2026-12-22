//! The show of a party: one that goes round until somebody ends it. It never fades to dark by
//! itself, it goes on for as long as the music does (longer than the hour a made show lasts),
//! and for music lumap cannot know beforehand (what another app plays) it is a slow swell of
//! looks that lean on the beat they hear, with no hit of light at a moment nobody chose.

use super::{build_with, Made, Score, Song, MIN_SECONDS, PREFIX};
use crate::cues::{start_times, Cue};
use crate::project::Project;

/// How long the show for unheard music is before it starts again, in seconds.
pub const PARTY_SECONDS: f64 = 1800.0;
/// How long one swell of a show for unheard music takes, from calm over loud to calm.
const SWELL: f64 = 240.0;
/// How far apart its energy is noted, in seconds.
const STEP: f64 = 4.0;
/// How long a look stays on in the music past the first hour, in seconds, at least.
const LATER_EVERY: f64 = 30.0;
/// How long such a look takes to fade in, in seconds.
const LATER_FADE: f64 = 2.0;

impl Score {
    /// The score of music nobody has heard yet: no tempo, so the show made to it has no hits of
    /// light, and an energy that swells every few minutes. It starts in the middle, on the way
    /// up: people are at the door. A whole number of swells fits, so it starts again unseen.
    #[must_use]
    pub fn unheard(seconds: f64) -> Self {
        let seconds = if seconds.is_finite() {
            seconds.max(MIN_SECONDS)
        } else {
            PARTY_SECONDS
        };
        let swell = seconds / (seconds / SWELL).round().max(1.0);
        let count = (seconds / STEP).floor().max(1.0) as usize;
        let bars: Vec<f64> = (0..count).map(|i| i as f64 * STEP).collect();
        let energy = bars
            .iter()
            .map(|t| 0.55 + 0.45 * (std::f64::consts::TAU * t / swell).sin())
            .collect();
        Self {
            songs: vec![Song {
                start: 0.0,
                end: seconds,
                bpm: 0.0,
                bars,
                energy,
                per_bar: 0,
            }],
        }
    }
}

/// Makes the show of a party in `project`, to `score`: as long as the score, and starting again
/// when it ends. `soft` names the surfaces out of the projector's focus (see [`build_with`]).
/// Fails, leaving the project as it was, when there is no visible surface.
pub fn build_party(project: &mut Project, score: &Score, soft: &[String]) -> Result<Made, String> {
    let whole = score.seconds();
    let mut draft = project.clone();
    let mut made = build_with(&mut draft, whole, Some(score), soft)?;
    let whole = whole.max(made.seconds);
    // The fade to dark goes: the look before it stays on until the list comes round.
    if draft
        .cues
        .last()
        .is_some_and(|c| c.follow_seconds.is_none())
    {
        draft.cues.pop();
        made.scenes = made.scenes.saturating_sub(1);
    }
    made.scenes += go_on(&mut draft.cues, score, whole);
    made.cues = draft.cues.len();
    made.seconds = whole;
    *project = draft;
    Ok(made)
}

/// Has a list whose cues all follow on last until `whole`, bringing the looks it has round again
/// where the music goes on without any. Returns how many it added.
fn go_on(cues: &mut Vec<Cue>, score: &Score, whole: f64) -> usize {
    let Some(mut at) = start_times(cues).last().copied() else {
        return 0;
    };
    let mut bars: Vec<f64> = score
        .songs
        .iter()
        .flat_map(|s| s.bars.iter().copied())
        .filter(|b| b.is_finite())
        .collect();
    bars.sort_by(f64::total_cmp);
    // The first look is how the evening begins: it is not one of those that come again.
    let looks: Vec<Cue> = cues
        .iter()
        .skip(1)
        .filter(|c| !c.is_hit())
        .cloned()
        .collect();
    let mut added = 0;
    if !looks.is_empty() {
        loop {
            let due = at + LATER_EVERY;
            let next = bars
                .get(bars.partition_point(|b| *b < due))
                .copied()
                .unwrap_or(due);
            if next > whole - LATER_EVERY / 2.0 {
                break;
            }
            if let Some(last) = cues.last_mut() {
                last.follow_seconds = Some(next - at);
            }
            let look = &looks[added % looks.len()];
            added += 1;
            cues.push(Cue {
                id: format!("{PREFIX}later-{added:03}"),
                fade_seconds: LATER_FADE,
                follow_seconds: None,
                ..look.clone()
            });
            at = next;
        }
    }
    if let Some(last) = cues.last_mut() {
        last.follow_seconds = Some((whole - at).max(1.0));
    }
    added
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::autoshow::MAX_SECONDS;
    use crate::cues::run_seconds;
    use crate::project::demo_project;
    use std::collections::BTreeSet;

    /// A list that goes round, exactly as long as its music, and never dark.
    fn goes_round(project: &Project, whole: f64) {
        assert!(project.cues.iter().all(|c| c.follow_seconds.is_some()));
        assert!(run_seconds(&project.cues).is_none(), "it starts again");
        assert!(project.cues.iter().all(|c| c.name != "Dark"));
        let starts = start_times(&project.cues);
        assert_eq!(starts.len(), project.cues.len());
        let end = starts.last().unwrap() + project.cues.last().unwrap().follow_seconds.unwrap();
        assert!((end - whole).abs() < 0.01, "{end} for {whole}");
        let ids: BTreeSet<&str> = project.cues.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), project.cues.len(), "every cue has its own id");
        assert!(project.validate().iter().all(|i| !i.error));
    }

    fn song(start: f64, seconds: f64) -> Song {
        let bars: Vec<f64> = (0..(seconds / 2.0) as usize)
            .map(|i| start + i as f64 * 2.0)
            .collect();
        let energy = (0..bars.len())
            .map(|i| if (i / 16) % 2 == 0 { 0.2 } else { 1.0 })
            .collect();
        Song {
            start,
            end: start + seconds,
            bpm: 120.0,
            bars,
            energy,
            per_bar: 4,
        }
    }

    #[test]
    fn a_show_for_unheard_music_goes_round_without_a_single_hit() {
        let mut p = demo_project();
        let made = build_party(&mut p, &Score::unheard(PARTY_SECONDS), &[]).unwrap();
        goes_round(&p, PARTY_SECONDS);
        assert!((made.seconds - PARTY_SECONDS).abs() < 0.01);
        assert!(p.cues.iter().all(|c| !c.is_hit()), "nobody chose a moment");
        assert!(made.scenes > 20, "it keeps changing: {}", made.scenes);
        assert_eq!(made.scenes, p.cues.len());
        // Something is lit by every look.
        for cue in &p.cues {
            assert!(cue.values.values().any(|v| matches!(
                v,
                crate::params::ParamValue::Number(n) if *n > 0.0
            )));
        }
    }

    #[test]
    fn a_show_to_songs_ends_where_they_do_and_keeps_its_hits() {
        let mut p = demo_project();
        let score = Score {
            songs: vec![song(0.0, 200.0), song(196.0, 200.0)],
        };
        build_party(&mut p, &score, &[]).unwrap();
        goes_round(&p, 396.0);
        assert!(p.cues.iter().any(Cue::is_hit));
    }

    #[test]
    fn music_longer_than_an_hour_has_looks_to_its_end() {
        let mut p = demo_project();
        let score = Score {
            songs: (0..30).map(|i| song(f64::from(i) * 200.0, 200.0)).collect(),
        };
        build_party(&mut p, &score, &[]).unwrap();
        goes_round(&p, 6000.0);
        let starts = start_times(&p.cues);
        let late = starts.iter().filter(|t| **t > MAX_SECONDS).count();
        assert!(late > 40, "only {late} looks after the first hour");
        let longest = starts.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(longest < 60.0, "one look stood for {longest} s");
    }

    #[test]
    fn a_short_song_and_an_empty_room() {
        let mut p = demo_project();
        let score = Score {
            songs: vec![song(0.0, 12.0)],
        };
        build_party(&mut p, &score, &[]).unwrap();
        goes_round(&p, MIN_SECONDS);

        let mut empty = Project::default();
        let before = empty.clone();
        assert!(build_party(&mut empty, &Score::unheard(60.0), &[]).is_err());
        assert_eq!(empty, before);
    }
}
