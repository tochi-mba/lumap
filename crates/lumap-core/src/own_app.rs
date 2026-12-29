//! Pure sentence grammar, validation, starters, safety caps, and TOML persistence for
//! *Make your own app* (`Wall apps`).
//!
//! No I/O, no GPU, no `SCHEMA_VERSION` bump (stored optionally in `Project::extra` under
//! [`OWN_APPS_KEY`]). Every combination of gaps is either runnable or produces a plain-English
//! explanation telling the person what to change.

use serde::{Deserialize, Serialize};

/// Key in `Project::extra` storing user-created Wall apps (omitted when empty).
pub const OWN_APPS_KEY: &str = "own_apps";

/// Flash-safety cap for `"change the colour"` driven by a clap (changes per second).
pub const CLAP_COLOUR_MAX_HZ: f64 = 3.0;

/// Minimum interval (seconds) between clap-driven colour changes.
pub const CLAP_COLOUR_MIN_GAP_SECS: f64 = 1.0 / CLAP_COLOUR_MAX_HZ;

/// Peak brightness ceiling for clap-driven colour changes (never full white).
pub const CLAP_COLOUR_MAX_LEVEL: f32 = 0.88;

/// Who triggers the Wall app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppWho {
    /// One hand seen by the camera.
    #[default]
    Hand,
    /// Two hands seen by the camera.
    TwoHands,
    /// A tracked controller.
    Controller,
    /// The paired phone remote.
    Phone,
    /// A clap heard by the microphone.
    Clap,
}

impl AppWho {
    /// All choices in menu order.
    pub const ALL: [Self; 5] = [
        Self::Hand,
        Self::TwoHands,
        Self::Controller,
        Self::Phone,
        Self::Clap,
    ];

    /// Plain-English label shown in the sentence menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hand => "a hand",
            Self::TwoHands => "two hands",
            Self::Controller => "a controller",
            Self::Phone => "the phone",
            Self::Clap => "a clap",
        }
    }

    /// True when this input supplies a 2D position on the wall.
    #[must_use]
    pub const fn has_position(self) -> bool {
        !matches!(self, Self::Clap)
    }
}

/// How the input acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppVerb {
    /// Brief tap or touch.
    Touches,
    /// Continuous stroke.
    #[default]
    DrawsOn,
    /// Pinch gesture.
    Pinches,
    /// Aiming pointer.
    PointsAt,
}

impl AppVerb {
    /// All choices in menu order.
    pub const ALL: [Self; 4] = [Self::Touches, Self::DrawsOn, Self::Pinches, Self::PointsAt];

    /// Plain-English label shown in the sentence menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Touches => "touches",
            Self::DrawsOn => "draws on",
            Self::Pinches => "pinches",
            Self::PointsAt => "points at",
        }
    }
}

/// Which part of the room responds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppWhere {
    /// Only the selected surface.
    #[default]
    ThisSurface,
    /// Anywhere on the wall.
    Anywhere,
}

impl AppWhere {
    /// All choices in menu order.
    pub const ALL: [Self; 2] = [Self::ThisSurface, Self::Anywhere];

    /// Plain-English label shown in the sentence menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ThisSurface => "this surface",
            Self::Anywhere => "anywhere",
        }
    }
}

/// What the app does when triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppDoes {
    /// Leaves a drawn stroke on the wall.
    #[default]
    DrawLine,
    /// Drops a picture at the spot.
    PlacePicture,
    /// Zooms the view in or out.
    Zoom,
    /// Moves the picture across the surface.
    Move,
    /// Shifts the colour (rate-limited and capped below full white on a clap).
    ChangeColour,
    /// Plays a short sound.
    PlaySound,
    /// Shows the current time.
    WriteTime,
}

impl AppDoes {
    /// All choices in menu order.
    pub const ALL: [Self; 7] = [
        Self::DrawLine,
        Self::PlacePicture,
        Self::Zoom,
        Self::Move,
        Self::ChangeColour,
        Self::PlaySound,
        Self::WriteTime,
    ];

    /// Plain-English label shown in the sentence menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DrawLine => "draw a line",
            Self::PlacePicture => "place a picture",
            Self::Zoom => "zoom",
            Self::Move => "move",
            Self::ChangeColour => "change the colour",
            Self::PlaySound => "play a sound",
            Self::WriteTime => "write the time",
        }
    }
}

/// A Wall app described as one sentence with four gaps (no score, no winner).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnApp {
    /// User-facing name used in the show and command palette.
    pub name: String,
    /// Who triggers the app.
    pub who: AppWho,
    /// How the input acts.
    pub verb: AppVerb,
    /// Where it reacts.
    pub place: AppWhere,
    /// What it does.
    pub does: AppDoes,
}

impl OwnApp {
    /// Three built-in starting points for *Start from*.
    #[must_use]
    pub fn starting_points() -> Vec<Self> {
        vec![
            Self {
                name: "Endless canvas".into(),
                who: AppWho::Hand,
                verb: AppVerb::DrawsOn,
                place: AppWhere::Anywhere,
                does: AppDoes::DrawLine,
            },
            Self {
                name: "Whiteboard".into(),
                who: AppWho::Hand,
                verb: AppVerb::DrawsOn,
                place: AppWhere::ThisSurface,
                does: AppDoes::DrawLine,
            },
            Self {
                name: "Photo wall".into(),
                who: AppWho::Phone,
                verb: AppVerb::Touches,
                place: AppWhere::Anywhere,
                does: AppDoes::PlacePicture,
            },
        ]
    }

    /// Plain sentence describing the app.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "When {} {} {}, {}.",
            self.who.label(),
            self.verb.label(),
            self.place.label(),
            self.does.label()
        )
    }

    /// Short default name derived from the sentence.
    #[must_use]
    pub fn default_name(&self) -> String {
        let who = match self.who {
            AppWho::Hand => "Hand",
            AppWho::TwoHands => "Two hands",
            AppWho::Controller => "Controller",
            AppWho::Phone => "Phone",
            AppWho::Clap => "Clap",
        };
        format!("{who} {}", self.does.label())
    }

    /// Plain-English explanation when the chosen sentence cannot do anything, with what to change.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        if self.who == AppWho::Clap {
            if matches!(self.does, AppDoes::DrawLine | AppDoes::Zoom | AppDoes::Move) {
                return Some(format!(
                    "A clap cannot {}. Choose 'a hand' or 'change the colour'.",
                    self.does.label()
                ));
            }
            if matches!(
                self.verb,
                AppVerb::DrawsOn | AppVerb::Pinches | AppVerb::PointsAt
            ) {
                return Some(format!(
                    "A clap cannot {} a wall. Choose 'a hand' or 'touches'.",
                    self.verb.label()
                ));
            }
        }
        if self.verb == AppVerb::Pinches && self.who == AppWho::Controller {
            return Some("A controller cannot pinch. Choose 'a hand' or 'points at'.".into());
        }
        if self.verb == AppVerb::Pinches && self.who == AppWho::Phone {
            return Some("Use 'two hands' for pinches, or choose 'touches' for the phone.".into());
        }
        None
    }

    /// True when the clap colour-change safety cap applies.
    #[must_use]
    pub const fn needs_clap_safety_cap(&self) -> bool {
        matches!(self.who, AppWho::Clap) && matches!(self.does, AppDoes::ChangeColour)
    }
}

/// Clamps a clap-driven colour brightness safely below full white.
#[must_use]
pub fn safe_clap_colour_level(level: f32) -> f32 {
    if !level.is_finite() {
        return 0.0;
    }
    level.clamp(0.0, CLAP_COLOUR_MAX_LEVEL)
}

/// Reads user-created Wall apps from `Project::extra`.
#[must_use]
pub fn read_own_apps(extra: &toml::Table) -> Vec<OwnApp> {
    let Some(raw) = extra.get(OWN_APPS_KEY) else {
        return Vec::new();
    };
    raw.clone().try_into().unwrap_or_default()
}

/// Writes user-created Wall apps into `Project::extra` (omits the key when empty).
pub fn write_own_apps(extra: &mut toml::Table, apps: &[OwnApp]) {
    if apps.is_empty() {
        extra.remove(OWN_APPS_KEY);
        return;
    }
    if let Ok(value) = toml::Value::try_from(apps.to_vec()) {
        extra.insert(OWN_APPS_KEY.to_string(), value);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn three_starters_are_valid_and_readable() {
        let starters = OwnApp::starting_points();
        assert_eq!(starters.len(), 3);
        for app in &starters {
            assert_eq!(app.problem(), None, "{}", app.name);
            assert!(app.sentence().starts_with("When "));
            assert!(!app.sentence().contains('\u{2014}'));
        }
    }

    #[test]
    fn every_combination_runs_or_explains_why_not() {
        for who in AppWho::ALL {
            for verb in AppVerb::ALL {
                for place in AppWhere::ALL {
                    for does in AppDoes::ALL {
                        let app = OwnApp {
                            name: "Test".into(),
                            who,
                            verb,
                            place,
                            does,
                        };
                        if let Some(why) = app.problem() {
                            assert!(why.contains("Choose"), "{app:?}: {why}");
                            assert!(!why.contains('\u{2014}'), "{why}");
                        }
                    }
                }
            }
        }
        let bad = OwnApp {
            name: "Bad".into(),
            who: AppWho::Clap,
            verb: AppVerb::Touches,
            place: AppWhere::Anywhere,
            does: AppDoes::DrawLine,
        };
        assert_eq!(
            bad.problem().as_deref(),
            Some("A clap cannot draw a line. Choose 'a hand' or 'change the colour'.")
        );
    }

    #[test]
    fn clap_colour_cap_and_extra_round_trip() {
        let app = OwnApp {
            name: "Clap glow".into(),
            who: AppWho::Clap,
            verb: AppVerb::Touches,
            place: AppWhere::Anywhere,
            does: AppDoes::ChangeColour,
        };
        assert!(app.needs_clap_safety_cap());
        assert!(safe_clap_colour_level(1.0) <= CLAP_COLOUR_MAX_LEVEL);
        const { assert!(CLAP_COLOUR_MAX_HZ <= 3.0) };

        let mut extra = toml::Table::new();
        write_own_apps(&mut extra, std::slice::from_ref(&app));
        assert_eq!(read_own_apps(&extra), vec![app]);
        write_own_apps(&mut extra, &[]);
        assert!(!extra.contains_key(OWN_APPS_KEY));
    }
}
