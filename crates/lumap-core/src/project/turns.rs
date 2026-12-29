//! Photos and films that take turns on one surface.
//!
//! [`Turns`] names other sources of the show and says how long each is up. It draws nothing of
//! its own: whoever draws a surface asks [`Project::turn_at`] what is on now, and draws that.

use super::{Deserialize, Project, Serialize, SourceKind};

/// How long each picture stays when nobody chose.
pub const TURN_SECONDS: f64 = 8.0;

/// The shortest a turn can be: slower than any flashing, with time for the soft change.
pub const SHORTEST_TURN: f64 = 2.0;

/// The longest a turn can be: an hour.
pub const LONGEST_TURN: f64 = 3600.0;

/// Seconds one picture takes to change softly into the next, at the end of its turn.
pub const TURN_FADE: f64 = 1.5;

const fn default_seconds() -> f64 {
    TURN_SECONDS
}

/// Sources shown one after another, round and round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turns {
    /// The sources that take turns, in order (any kind but another of these or a room view).
    #[serde(default)]
    pub of: Vec<String>,
    /// Seconds each one is up.
    #[serde(default = "default_seconds")]
    pub seconds: f64,
    /// The show's clock when it was made, so the first picture comes first. Never saved: an
    /// opened show starts its clock again.
    #[serde(skip)]
    pub from: f64,
}

/// What a surface shows at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn<'a> {
    /// The source that is up.
    pub now: &'a str,
    /// The source that comes after it, when there is more than one.
    pub next: Option<&'a str>,
    /// How far the soft change to `next` is, 0 to 1. It is 0 for most of a turn.
    pub change: f64,
}

impl<'a> Turn<'a> {
    /// One source that is always up.
    #[must_use]
    pub const fn only(now: &'a str) -> Self {
        Self {
            now,
            next: None,
            change: 0.0,
        }
    }

    /// How strongly the one that is up is drawn while the next comes in on top of it at
    /// [`Turn::change`]. Laid `over` what is behind them it holds until the next all but covers
    /// it, so the light never dips, and is gone when its turn ends, so a picture with a clear
    /// background does not vanish at a stroke. Mixed into what is behind, the two add up to one.
    #[must_use]
    pub fn hold(&self, over: bool) -> f64 {
        if over {
            1.0 - self.change.powi(8)
        } else {
            1.0 - self.change
        }
    }
}

impl Turns {
    /// `of` in turn, `seconds` each, starting at `from` on the show's clock.
    #[must_use]
    pub const fn new(of: Vec<String>, seconds: f64, from: f64) -> Self {
        Self { of, seconds, from }
    }

    /// Seconds each picture is up, held to what a turn can be: a file can hold any number.
    #[must_use]
    pub fn every(&self) -> f64 {
        if self.seconds.is_finite() {
            self.seconds.clamp(SHORTEST_TURN, LONGEST_TURN)
        } else {
            TURN_SECONDS
        }
    }

    /// Whose turn it is at `time` on the show's clock. `None` when it names nothing.
    #[must_use]
    pub fn at(&self, time: f64) -> Option<Turn<'_>> {
        let count = self.of.len();
        if count < 2 {
            return self.of.first().map(|id| Turn::only(id));
        }
        let every = self.every();
        let round = every * count as f64;
        let since = time - self.from;
        let since = if since.is_finite() { since } else { 0.0 };
        // Euclid's remainder: a clock that was set back is still somewhere in the round.
        let into = since.rem_euclid(round);
        let index = ((into / every) as usize).min(count - 1);
        let left = every - (into - index as f64 * every);
        let change = (1.0 - left / TURN_FADE).clamp(0.0, 1.0);
        Some(Turn {
            now: self.of[index].as_str(),
            next: Some(self.of[(index + 1) % count].as_str()),
            // Eased at both ends, so it neither starts nor stops with a jolt.
            change: change * change * (3.0 - 2.0 * change),
        })
    }
}

impl SourceKind {
    /// True when this kind shows source `id` as its content: a room view over the room, or
    /// pictures that take turns.
    #[must_use]
    pub fn shows(&self, id: &str) -> bool {
        match self {
            Self::RoomView { content } => content == id,
            Self::BringToLife(b) => b.content == id,
            Self::Turns(turns) => turns.of.iter().any(|of| of == id),
            _ => false,
        }
    }
}

impl Project {
    /// What source `id` shows at `time` on the show's clock: itself, or whichever of its
    /// pictures is up when it is one whose pictures take turns.
    #[must_use]
    pub fn turn_at<'a>(&'a self, id: &'a str, time: f64) -> Turn<'a> {
        match self.source(id).map(|s| &s.kind) {
            Some(SourceKind::Turns(turns)) => turns.at(time).unwrap_or(Turn::only(id)),
            _ => Turn::only(id),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::{demo_project, Source};
    use super::*;

    fn three() -> Turns {
        Turns::new(vec!["a".into(), "b".into(), "c".into()], 8.0, 100.0)
    }

    #[test]
    fn each_picture_has_its_turn_and_the_first_comes_first() {
        let t = three();
        let up = |time| t.at(time).unwrap();
        assert_eq!(up(100.0).now, "a");
        assert_eq!(up(100.0).next, Some("b"));
        assert_eq!(up(100.0).change, 0.0);
        assert_eq!(up(108.1).now, "b");
        assert_eq!(up(117.0).now, "c");
        assert_eq!(up(117.0).next, Some("a"), "round again");
        assert_eq!(up(124.5).now, "a");
        assert_eq!(up(99.0).now, "c", "a clock set back is still in the round");
    }

    #[test]
    fn the_change_is_soft_and_only_at_the_end_of_a_turn() {
        let t = three();
        let change = |time| t.at(time).unwrap().change;
        assert_eq!(change(106.4), 0.0);
        assert!((change(107.25) - 0.5).abs() < 1e-9);
        let half = t.at(107.25).unwrap();
        assert!(
            half.hold(true) > 0.99,
            "the light holds: {}",
            half.hold(true)
        );
        assert!((half.hold(false) - 0.5).abs() < 1e-9);
        assert!(change(107.99) > 0.99);
        assert_eq!(change(108.0), 0.0, "the next one is up, and holds");
        let mut last = 0.0;
        for step in 0..150 {
            let now = change(106.5 + f64::from(step) * 0.01);
            assert!(now >= last && now - last < 0.02, "no jump at {step}");
            last = now;
        }
    }

    #[test]
    fn a_bad_number_of_seconds_never_flashes() {
        for (said, held) in [
            (0.0, SHORTEST_TURN),
            (-4.0, SHORTEST_TURN),
            (f64::NAN, TURN_SECONDS),
            (1e9, LONGEST_TURN),
        ] {
            assert_eq!(Turns::new(vec![], said, 0.0).every(), held);
        }
        assert!(Turns::new(vec![], 8.0, 0.0).at(3.0).is_none());
        let one = Turns::new(vec!["a".into()], 8.0, 0.0);
        assert_eq!(one.at(7.9), Some(Turn::only("a")));
    }

    #[test]
    fn a_show_keeps_them_and_what_takes_turns_is_in_use() {
        let mut p = demo_project();
        let grid = p.sources[0].id.clone();
        let other = p.sources[1].id.clone();
        p.sources.push(Source {
            id: "photos".into(),
            kind: SourceKind::Turns(Turns::new(vec![grid.clone(), other.clone()], 5.0, 42.0)),
        });
        for s in &mut p.surfaces {
            s.source = "photos".into();
        }
        assert!(p.source_in_use(&grid) && p.source_in_use(&other));
        assert_eq!(p.turn_at("photos", 42.0).now, grid);
        assert_eq!(p.turn_at(&grid, 42.0), Turn::only(&grid));
        assert!(p.validate().iter().all(|i| !i.message.contains("photos")));

        let text = toml::to_string(&p.sources.last().unwrap()).unwrap();
        let back: Source = toml::from_str(&text).unwrap();
        let SourceKind::Turns(turns) = back.kind else {
            panic!("{text}");
        };
        assert_eq!((turns.of.len(), turns.seconds, turns.from), (2, 5.0, 0.0));

        p.rename_source(&grid, "renamed").unwrap();
        assert!(p.source("photos").unwrap().kind.shows("renamed"));
    }

    #[test]
    fn a_missing_or_nested_picture_is_told() {
        let mut p = demo_project();
        for (id, of) in [("one", "nowhere"), ("two", "one")] {
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Turns(Turns::new(vec![of.into()], 5.0, 0.0)),
            });
        }
        let said: Vec<String> = p.validate().into_iter().map(|i| i.message).collect();
        assert!(said
            .iter()
            .any(|m| m.contains("\"one\"") && m.contains("nowhere")));
        assert!(said
            .iter()
            .any(|m| m.contains("\"two\"") && m.contains("one")));
    }
}
