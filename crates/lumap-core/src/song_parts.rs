//! The parts of a song: its quiet start, the rise, the big part, the break, and that the big
//! part comes back. Listening finds them once (`lumap_sources::audio`), the project keeps them
//! with the song's beat, and the show maker changes the wall where they change.
//!
//! Times are seconds, not bar numbers, so a tempo that is put right by hand moves the bars and
//! leaves the parts where the song has them; whoever uses a part takes the bar nearest to it.

use serde::{Deserialize, Serialize};

/// What a part of a song is, told from what was measured in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    /// The song before it has properly begun.
    Start,
    /// Much quieter and thinner than the song's big part.
    Quiet,
    /// Neither quiet nor big: a verse, or the whole of a song that never changes.
    #[default]
    Steady,
    /// Filling up towards a louder part.
    Rising,
    /// As full as the song gets.
    Big,
    /// The drums are gone in the middle of the song.
    Break,
    /// The song after its last full part.
    End,
}

impl PartKind {
    /// Its name in plain words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Quiet => "Quiet",
            Self::Steady => "Steady",
            Self::Rising => "Rising",
            Self::Big => "Big",
            Self::Break => "Break",
            Self::End => "End",
        }
    }
}

/// One part of a song. The parts of a song follow one another without a gap, from the start
/// of its file to the end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct SongPart {
    /// When it begins, in seconds.
    pub from: f64,
    /// When it ends, in seconds: where the next one begins.
    pub to: f64,
    /// Parts that sound alike have the same number, counted from `0` in the order they are
    /// first heard: a big part that comes back has the number it had the first time.
    #[serde(default)]
    pub group: u16,
    /// What it is.
    #[serde(default)]
    pub kind: PartKind,
    /// How clear the change into it is, `0..=1` (for the first part, the change out of it).
    #[serde(default)]
    pub sure: f64,
}

/// True when `parts` could have been heard: every time a time, each part after the one before.
#[must_use]
pub fn plausible(parts: &[SongPart]) -> bool {
    parts
        .iter()
        .all(|p| p.from.is_finite() && p.to.is_finite() && p.from >= 0.0 && p.to > p.from)
        && parts.windows(2).all(|w| w[1].from >= w[0].to - 1e-3)
}

/// The parts of a song that plays from `start` to `end` on a show's timeline: moved there, and
/// cut where the next song comes in.
#[must_use]
pub fn placed(parts: &[SongPart], start: f64, end: f64) -> Vec<SongPart> {
    parts
        .iter()
        .map(|p| SongPart {
            from: start + p.from,
            to: (start + p.to).min(end),
            ..*p
        })
        .filter(|p| p.to > p.from)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn part(from: f64, to: f64, group: u16, kind: PartKind) -> SongPart {
        SongPart {
            from,
            to,
            group,
            kind,
            sure: 1.0,
        }
    }

    #[test]
    fn parts_move_to_the_timeline_and_stop_where_the_next_song_comes_in() {
        let parts = [
            part(0.0, 16.0, 0, PartKind::Start),
            part(16.0, 48.0, 1, PartKind::Big),
            part(48.0, 60.0, 0, PartKind::End),
        ];
        let on = placed(&parts, 100.0, 140.0);
        assert_eq!(on.len(), 2, "the end is never heard");
        assert_eq!((on[0].from, on[0].to), (100.0, 116.0));
        assert_eq!((on[1].from, on[1].to), (116.0, 140.0));
        assert_eq!((on[1].group, on[1].kind), (1, PartKind::Big));
        assert!(placed(&[], 0.0, 10.0).is_empty());
    }

    #[test]
    fn damaged_parts_are_told_from_heard_ones() {
        let good = [
            part(0.0, 8.0, 0, PartKind::Start),
            part(8.0, 16.0, 1, PartKind::Big),
        ];
        assert!(plausible(&good) && plausible(&[]));
        for bad in [
            part(f64::NAN, 16.0, 1, PartKind::Big),
            part(8.0, f64::INFINITY, 1, PartKind::Big),
            part(8.0, 8.0, 1, PartKind::Big),
            part(4.0, 16.0, 1, PartKind::Big),
        ] {
            assert!(!plausible(&[good[0], bad]), "{bad:?}");
        }
        assert!(!plausible(&[part(-1.0, 8.0, 0, PartKind::Start)]));
    }

    #[test]
    fn every_kind_has_a_name_and_is_written_in_the_file_by_it() {
        let kinds = [
            PartKind::Start,
            PartKind::Quiet,
            PartKind::Steady,
            PartKind::Rising,
            PartKind::Big,
            PartKind::Break,
            PartKind::End,
        ];
        for kind in kinds {
            let kept = part(1.5, 9.25, 3, kind);
            let text = toml::to_string(&kept).unwrap();
            let name = kind.label().to_lowercase();
            assert!(text.contains(&format!("kind = \"{name}\"")), "{text}");
            assert_eq!(toml::from_str::<SongPart>(&text).unwrap(), kept);
        }
    }
}
