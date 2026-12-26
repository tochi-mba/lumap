//! The show of a party: one that goes round until somebody ends it. It never fades to dark by
//! itself, it goes on for as long as the music does (longer than the hour a made show lasts),
//! and for music lumap cannot know beforehand (what another app plays) it is a slow swell of
//! looks that lean on the beat they hear, with no hit of light at a moment nobody chose.

use super::{make, Made, Moment, Score, Song, SurfacePart, What, MAX_SECONDS, MIN_SECONDS};
use crate::cues::start_times;
use crate::project::Project;
use std::collections::BTreeMap;

/// How long the show for unheard music is before it starts again, in seconds.
pub const PARTY_SECONDS: f64 = 1800.0;
/// How long one swell of a show for unheard music takes, from calm over loud to calm.
const SWELL: f64 = 240.0;
/// How far apart its energy is noted, in seconds.
const STEP: f64 = 4.0;
/// How long a look stays on past the first hour in a song whose parts are not known, in
/// seconds, at least.
const LATER_EVERY: f64 = 30.0;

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
                ..Song::default()
            }],
        }
    }
}

/// Makes the show of a party in `project`, to `score`: as long as the score, and starting again
/// when it ends. A song whose parts are known changes the wall where it changes itself, all
/// evening long. `soft` names the surfaces out of the projector's focus (see
/// [`super::build_with`]). Fails, leaving the project as it was, when there is no visible surface.
pub fn build_party(
    project: &mut Project,
    score: &Score,
    soft: &[String],
    parts: &BTreeMap<String, SurfacePart>,
) -> Result<Made, String> {
    let whole = Some(score.seconds()).filter(|s| s.is_finite());
    let whole = whole.unwrap_or(PARTY_SECONDS).max(MIN_SECONDS);
    let mut draft = project.clone();
    let mut made = make(&mut draft, whole, Some(score), soft, parts, false)?;
    // The fade to dark goes: the look before it stays on until the list comes round.
    let dark = draft.cues.get(made.cues - 1);
    if dark.is_some_and(|c| c.follow_seconds.is_none()) {
        draft.cues.remove(made.cues - 1);
        made.cues -= 1;
        made.scenes = made.scenes.saturating_sub(1);
    }
    let at = start_times(&draft.cues).last().copied();
    if let (Some(at), Some(last)) = (at, draft.cues.last_mut()) {
        last.follow_seconds = Some((whole - at).max(1.0));
    }
    *project = draft;
    Ok(made)
}

/// Eases what happens after the first hour, where only a party's show goes on: no hits any more,
/// which would make a list of thousands of cues, and in a song whose parts are not known a look
/// stays for a while. A part of a song still opens with its own scene.
pub(super) fn ease_late(moments: &mut Vec<Moment>) {
    let mut last = f64::NEG_INFINITY;
    moments.retain(|m| {
        let late = m.at > MAX_SECONDS;
        match m.what {
            What::Dark => true,
            What::Hit => !late,
            What::Scene(_) => {
                let keep = !late || m.part.is_some() || m.at - last >= LATER_EVERY;
                if keep {
                    last = m.at;
                }
                keep
            }
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::autoshow::cast;
    use crate::cues::{run_seconds, Cue};
    use crate::project::demo_project;
    use crate::song_parts::{PartKind, SongPart};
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
            ..Song::default()
        }
    }

    #[test]
    fn a_show_for_unheard_music_goes_round_without_a_single_hit() {
        let mut p = demo_project();
        let parts = cast::cast_surfaces(&cast::surface_cards(&p));
        let made = build_party(&mut p, &Score::unheard(PARTY_SECONDS), &[], &parts).unwrap();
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
        let parts = cast::cast_surfaces(&cast::surface_cards(&p));
        build_party(&mut p, &score, &[], &parts).unwrap();
        goes_round(&p, 396.0);
        assert!(p.cues.iter().any(Cue::is_hit));
    }

    #[test]
    fn music_longer_than_an_hour_has_looks_to_its_end() {
        let mut p = demo_project();
        let score = Score {
            songs: (0..30).map(|i| song(f64::from(i) * 200.0, 200.0)).collect(),
        };
        let parts = cast::cast_surfaces(&cast::surface_cards(&p));
        build_party(&mut p, &score, &[], &parts).unwrap();
        goes_round(&p, 6000.0);
        let starts = start_times(&p.cues);
        let late = starts.iter().filter(|t| **t > MAX_SECONDS).count();
        assert!(late > 40, "only {late} looks after the first hour");
        let longest = starts.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(longest < 60.0, "one look stood for {longest} s");
    }

    #[test]
    fn the_wall_changes_with_the_parts_of_a_song_also_after_the_first_hour() {
        let songs = (0..20).map(|i| {
            let start = f64::from(i) * 200.0;
            let part = |from: f64, to: f64, group, kind| SongPart {
                from: start + from,
                to: start + to,
                group,
                kind,
                sure: 1.0,
            };
            Song {
                parts: vec![
                    part(0.0, 40.0, 0, PartKind::Quiet),
                    part(40.0, 100.0, 1, PartKind::Big),
                    part(100.0, 140.0, 0, PartKind::Quiet),
                    part(140.0, 200.0, 1, PartKind::Big),
                ],
                ..song(start, 200.0)
            }
        });
        let score = Score {
            songs: songs.collect(),
        };
        let mut p = demo_project();
        let parts = cast::cast_surfaces(&cast::surface_cards(&p));
        build_party(&mut p, &score, &[], &parts).unwrap();
        goes_round(&p, 4000.0);
        let starts = start_times(&p.cues);
        for song in [1000.0, 3800.0] {
            let looks: Vec<(f64, &str)> = starts
                .iter()
                .zip(&p.cues)
                .filter(|(t, c)| **t > song - 1.0 && **t < song + 199.0 && !c.is_hit())
                .map(|(t, c)| (*t, c.name.as_str()))
                .collect();
            let at = [0.0, 40.0, 100.0, 140.0];
            assert_eq!(looks.len(), at.len(), "{looks:?}");
            for ((t, _), due) in looks.iter().zip(at) {
                assert!((t - song - due).abs() < 0.01, "{t} for {due}");
            }
            assert_eq!(looks[0].1, looks[2].1, "the quiet part has its look back");
            assert_eq!(looks[1].1, looks[3].1, "and so has the big one");
            assert_ne!(looks[0].1, looks[1].1);
        }
        let last_hit = starts.iter().zip(&p.cues).rfind(|(_, c)| c.is_hit());
        assert!(*last_hit.unwrap().0 < MAX_SECONDS + 10.0);
    }

    #[test]
    fn a_short_song_and_an_empty_room() {
        let mut p = demo_project();
        let score = Score {
            songs: vec![song(0.0, 12.0)],
        };
        let parts = cast::cast_surfaces(&cast::surface_cards(&p));
        build_party(&mut p, &score, &[], &parts).unwrap();
        goes_round(&p, MIN_SECONDS);

        let mut empty = Project::default();
        let before = empty.clone();
        let parts = cast::cast_surfaces(&cast::surface_cards(&empty));
        assert!(build_party(&mut empty, &Score::unheard(60.0), &[], &parts).is_err());
        assert_eq!(empty, before);
    }
}
