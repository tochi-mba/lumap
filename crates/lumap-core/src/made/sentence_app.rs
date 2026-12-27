//! **Make your own Wall app in a sentence**: builds a simple, no-score interactive Wall app
//! from one plain sentence with four gaps:
//!
//! `"When [who] [verb] [where], [action]."`
//!
//! Reuses [`super::safety::SafetyPolicy`] so even a clap driving "change the colour" stays
//! strictly within 3 flashes per second and below full white. Provides three built-in starters
//! (Endless canvas, Whiteboard, Photo wall), exhaustive checking of combinations that can do
//! nothing (with a plain reason and suggested swap), missing-hardware hints, and JSON
//! persistence for save/open and Ctrl+K search.

use super::safety::{SafetyPolicy, MAX_FLASHES_PER_SECOND, MAX_WHITE_LUMA};
use serde::{Deserialize, Serialize};

/// Primary button label for naming the sentence app.
pub const NAME_IT_LABEL: &str = "Name it";
/// Primary button label for keeping the app in the show.
pub const KEEP_APP_LABEL: &str = "Keep this app";
/// Button label for removing a kept app (one undo step).
pub const REMOVE_APP_LABEL: &str = "Remove this app";

/// Who triggers the Wall app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    /// One tracked hand.
    OneHand,
    /// Two tracked hands together.
    TwoHands,
    /// A game controller.
    Controller,
    /// The phone remote.
    Phone,
    /// A clap or loud sound peak.
    Clap,
}

impl Who {
    /// Every choice in menu order.
    pub const ALL: [Self; 5] = [
        Self::OneHand,
        Self::TwoHands,
        Self::Controller,
        Self::Phone,
        Self::Clap,
    ];

    /// Plain-word label shown in the gap dropdown.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OneHand => "a hand",
            Self::TwoHands => "two hands",
            Self::Controller => "a controller",
            Self::Phone => "the phone",
            Self::Clap => "a clap",
        }
    }

    /// Optional plain hint naming missing hardware for this choice.
    #[must_use]
    pub const fn missing_hint(self, avail: &InputAvailability) -> Option<&'static str> {
        match self {
            Self::OneHand | Self::TwoHands if !avail.has_camera => Some("needs the camera"),
            Self::Controller if !avail.has_controller => Some("none connected"),
            Self::Clap if !avail.has_audio_in => Some("needs sound input"),
            _ => None,
        }
    }

    /// Spoken/menu label including missing hardware hint when relevant.
    #[must_use]
    pub fn menu_label(self, avail: &InputAvailability) -> String {
        match self.missing_hint(avail) {
            Some(hint) => format!("{} ({hint})", self.label()),
            None => self.label().to_string(),
        }
    }
}

/// How the input acts on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    /// Touches or triggers.
    Touches,
    /// Draws continuously while held.
    DrawsOn,
    /// Pinches or grabs.
    Pinches,
    /// Points from a distance.
    PointsAt,
}

impl Verb {
    /// Every choice in menu order.
    pub const ALL: [Self; 4] = [Self::Touches, Self::DrawsOn, Self::Pinches, Self::PointsAt];

    /// Plain-word label shown in the gap dropdown (singular subject).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Touches => "touches",
            Self::DrawsOn => "draws on",
            Self::Pinches => "pinches",
            Self::PointsAt => "points at",
        }
    }

    /// Natural-English label paired with `who` (for example `"two hands pinch"`).
    #[must_use]
    pub const fn label_for(self, who: Who) -> &'static str {
        match (who, self) {
            (Who::TwoHands, Self::Touches) => "touch",
            (Who::TwoHands, Self::DrawsOn) => "draw on",
            (Who::TwoHands, Self::Pinches) => "pinch",
            (Who::TwoHands, Self::PointsAt) => "point at",
            _ => self.label(),
        }
    }
}

/// Where the Wall app listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Where {
    /// Restricted to one named surface.
    ThisSurface,
    /// Across the entire wall.
    Anywhere,
}

impl Where {
    /// Every choice in menu order.
    pub const ALL: [Self; 2] = [Self::ThisSurface, Self::Anywhere];

    /// Plain-word label shown in the gap dropdown.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ThisSurface => "this surface",
            Self::Anywhere => "anywhere",
        }
    }
}

/// What the Wall app does when triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Draws a smooth stroke.
    DrawLine,
    /// Places a picture or stamp.
    PlacePicture,
    /// Zooms the content in or out.
    Zoom,
    /// Moves the content across the wall.
    Move,
    /// Changes the wall colour (strictly capped to 3 changes/s).
    ChangeColour,
    /// Plays a gentle sound cue.
    PlaySound,
    /// Shows the current clock time.
    WriteTime,
}

impl Action {
    /// Every choice in menu order.
    pub const ALL: [Self; 7] = [
        Self::DrawLine,
        Self::PlacePicture,
        Self::Zoom,
        Self::Move,
        Self::ChangeColour,
        Self::PlaySound,
        Self::WriteTime,
    ];

    /// Plain-word label shown in the gap dropdown.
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

/// Available hardware used to annotate gap choices without blocking selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputAvailability {
    /// True when a camera is connected and allowed.
    pub has_camera: bool,
    /// True when at least one game controller is connected.
    pub has_controller: bool,
    /// True when sound input is available.
    pub has_audio_in: bool,
}

/// Why a sentence combination can do nothing, paired with a plain next step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceIssue {
    /// Plain explanation shown directly under the sentence.
    pub reason: String,
    /// Concrete change the user can pick.
    pub suggestion: String,
}

/// A saved or live-edited sentence Wall app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentenceApp {
    /// Plain name shown in the Library, phone remote, and Ctrl+K search.
    pub name: String,
    /// Trigger source.
    pub who: Who,
    /// Interaction verb.
    pub verb: Verb,
    /// Listening region.
    pub where_target: Where,
    /// Output action.
    pub action: Action,
    /// Optional target surface id when `where_target` is [`Where::ThisSurface`].
    #[serde(default)]
    pub surface_id: Option<String>,
}

impl SentenceApp {
    /// Creates a new sentence app with an automatic name derived from the sentence.
    #[must_use]
    pub fn new(who: Who, verb: Verb, where_target: Where, action: Action) -> Self {
        let mut app = Self {
            name: String::new(),
            who,
            verb,
            where_target,
            action,
            surface_id: None,
        };
        app.name = app.auto_name();
        app
    }

    /// Formats the app as a single readable English sentence.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "When {} {} {}, {}.",
            self.who.label(),
            self.verb.label_for(self.who),
            self.where_target.label(),
            self.action.label()
        )
    }

    /// Suggests a short default name built from the sentence.
    #[must_use]
    pub fn auto_name(&self) -> String {
        let who = match self.who {
            Who::OneHand => "Hand",
            Who::TwoHands => "Two hands",
            Who::Controller => "Controller",
            Who::Phone => "Phone",
            Who::Clap => "Clap",
        };
        format!("{who} {}", self.action.label())
    }

    /// True if this app should appear on the phone remote under its own name.
    #[must_use]
    pub const fn shows_on_phone_remote(&self) -> bool {
        matches!(self.who, Who::Phone)
    }

    /// Shared strict safety policy enforced for this app (3 Hz flash cap + white cap).
    #[must_use]
    pub const fn safety_policy(&self) -> SafetyPolicy {
        SafetyPolicy::strict()
    }

    /// Maximum whole-frame colour changes per second allowed for this app.
    #[must_use]
    pub const fn max_colour_changes_per_sec(&self) -> usize {
        MAX_FLASHES_PER_SECOND
    }

    /// Maximum large-area luminance allowed for this app.
    #[must_use]
    pub const fn max_white_luma(&self) -> f64 {
        MAX_WHITE_LUMA
    }

    /// Accessible label for one gap dropdown (for example `"Who: a hand"`).
    #[must_use]
    pub fn accessible_gap_label(&self, gap: &str, avail: &InputAvailability) -> String {
        match gap {
            "Who" => format!("Who: {}", self.who.menu_label(avail)),
            "How" => format!("How: {}", self.verb.label_for(self.who)),
            "Where" => format!("Where: {}", self.where_target.label()),
            "What" => format!("What: {}", self.action.label()),
            _ => format!("{gap}: {}", self.sentence()),
        }
    }

    /// Serialises this app to JSON for saving inside a show.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Restores a sentence app from JSON.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let app: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Ok(app)
    }
}

/// Checks whether a sentence can actually do something on the wall.
///
/// Sentences that can do nothing return a plain explanation and a concrete alternative to pick.
pub fn validate_sentence(app: &SentenceApp) -> Result<(), SentenceIssue> {
    if app.who == Who::Clap && matches!(app.action, Action::DrawLine | Action::Zoom | Action::Move)
    {
        return Err(SentenceIssue {
            reason: format!("A clap cannot {}.", app.action.label()),
            suggestion: "Choose 'a hand' or 'change the colour'.".to_string(),
        });
    }
    if app.who == Who::Clap && app.verb != Verb::Touches {
        return Err(SentenceIssue {
            reason: format!("A clap cannot do '{}'.", app.verb.label()),
            suggestion: "Choose 'touches' or pick 'a hand'.".to_string(),
        });
    }
    if app.action == Action::Zoom && app.who != Who::TwoHands && app.who != Who::Phone {
        return Err(SentenceIssue {
            reason: "Zoom needs two hands or the phone.".to_string(),
            suggestion: "Choose 'two hands' or 'move'.".to_string(),
        });
    }
    if app.verb == Verb::DrawsOn && matches!(app.action, Action::PlaySound | Action::WriteTime) {
        return Err(SentenceIssue {
            reason: format!("Drawing does not suit '{}'.", app.action.label()),
            suggestion: "Choose 'draw a line' or 'touches'.".to_string(),
        });
    }
    Ok(())
}

/// Returns the three built-in starter Wall apps: Endless canvas, Whiteboard, and Photo wall.
#[must_use]
pub fn starter_apps() -> [SentenceApp; 3] {
    [
        SentenceApp {
            name: "Endless canvas".to_string(),
            who: Who::OneHand,
            verb: Verb::DrawsOn,
            where_target: Where::Anywhere,
            action: Action::DrawLine,
            surface_id: None,
        },
        SentenceApp {
            name: "Whiteboard".to_string(),
            who: Who::OneHand,
            verb: Verb::DrawsOn,
            where_target: Where::ThisSurface,
            action: Action::DrawLine,
            surface_id: None,
        },
        SentenceApp {
            name: "Photo wall".to_string(),
            who: Who::TwoHands,
            verb: Verb::Pinches,
            where_target: Where::Anywhere,
            action: Action::Zoom,
            surface_id: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_in_every_gap_is_either_valid_or_explained() {
        let mut valid = 0usize;
        let mut rejected = 0usize;
        for &who in &Who::ALL {
            for &verb in &Verb::ALL {
                for &where_target in &Where::ALL {
                    for &action in &Action::ALL {
                        let app = SentenceApp::new(who, verb, where_target, action);
                        assert!(!app.sentence().is_empty());
                        match validate_sentence(&app) {
                            Ok(()) => valid += 1,
                            Err(issue) => {
                                assert!(!issue.reason.is_empty());
                                assert!(!issue.suggestion.is_empty());
                                rejected += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(valid > 0 && rejected > 0);
        assert_eq!(
            valid + rejected,
            Who::ALL.len() * Verb::ALL.len() * Where::ALL.len() * Action::ALL.len()
        );
    }

    #[test]
    fn three_starters_are_valid_and_read_like_plain_english() {
        let starters = starter_apps();
        assert_eq!(starters.len(), 3);
        assert_eq!(starters[0].name, "Endless canvas");
        assert_eq!(starters[1].name, "Whiteboard");
        assert_eq!(starters[2].name, "Photo wall");
        assert_eq!(
            starters[0].sentence(),
            "When a hand draws on anywhere, draw a line."
        );
        assert_eq!(
            starters[2].sentence(),
            "When two hands pinch anywhere, zoom."
        );
        for app in &starters {
            assert!(validate_sentence(app).is_ok(), "{} invalid", app.name);
        }
    }

    #[test]
    fn clap_cannot_draw_line_and_phone_app_shows_on_remote() {
        let clap = SentenceApp::new(Who::Clap, Verb::Touches, Where::Anywhere, Action::DrawLine);
        let issue = validate_sentence(&clap)
            .err()
            .unwrap_or_else(|| panic!("expected clap draw line to fail"));
        assert!(issue.reason.contains("A clap cannot draw a line"));
        assert!(issue.suggestion.contains("a hand"));

        let clap_colour = SentenceApp::new(
            Who::Clap,
            Verb::Touches,
            Where::Anywhere,
            Action::ChangeColour,
        );
        assert!(validate_sentence(&clap_colour).is_ok());
        assert_eq!(clap_colour.max_colour_changes_per_sec(), 3);

        let phone = SentenceApp::new(
            Who::Phone,
            Verb::Touches,
            Where::Anywhere,
            Action::PlacePicture,
        );
        assert!(phone.shows_on_phone_remote());
        assert!(validate_sentence(&phone).is_ok());
    }

    #[test]
    fn json_round_trip_preserves_made_app() {
        let app = SentenceApp {
            name: "Door sketch".to_string(),
            who: Who::OneHand,
            verb: Verb::DrawsOn,
            where_target: Where::ThisSurface,
            action: Action::DrawLine,
            surface_id: Some("door".to_string()),
        };
        let json = app
            .to_json()
            .unwrap_or_else(|e| panic!("encode failed: {e}"));
        let back = SentenceApp::from_json(&json).unwrap_or_else(|e| panic!("decode failed: {e}"));
        assert_eq!(back, app);
    }

    #[test]
    fn missing_hardware_hints_and_safety_policy_strict() {
        let none = InputAvailability::default();
        assert_eq!(Who::OneHand.menu_label(&none), "a hand (needs the camera)");
        assert_eq!(
            Who::Controller.menu_label(&none),
            "a controller (none connected)"
        );
        let app = SentenceApp::new(
            Who::OneHand,
            Verb::DrawsOn,
            Where::Anywhere,
            Action::DrawLine,
        );
        assert_eq!(
            app.accessible_gap_label("Who", &none),
            "Who: a hand (needs the camera)"
        );
        assert!(app.safety_policy().eye_patches_on());
        assert!(!app.safety_policy().allow_fast_strobe);
    }
}
