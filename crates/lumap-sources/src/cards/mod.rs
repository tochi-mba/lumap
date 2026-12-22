//! The four cards of Set up. Each answers one question about a projector's picture, for somebody
//! standing at the wall and not at the computer: the question in large letters, what good looks
//! like, what to press when it does not, and which projector it is on.
//!
//! A card is drawn at the size of the place it is shown in, a pixel of it for a pixel of the
//! projector, whatever the shape: a wall, a door, a shelf, a mug. The ground is black, nothing
//! moves, and the same place always gives the same picture. They are not content: what a show
//! saves is a [`TestPattern`](lumap_core::project::TestPattern), which is drawn as it always was.

mod drawing;
mod sheet;

use crate::Frame;
use drawing::Plan;
use sheet::{Role, Sheet};

/// A card, named by the question it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Card {
    /// Square cells and circles, a line on all four edges, and the middle marked.
    Straight,
    /// Stars and fine lines, for the lens.
    Sharp,
    /// The darkest greys on black and the brightest on white.
    DarkAndBright,
    /// Colours with their names, plain greys and skin.
    Colours,
}

impl Card {
    /// Every card, in the order a projector is set up in.
    pub const ALL: [Self; 4] = [
        Self::Straight,
        Self::Sharp,
        Self::DarkAndBright,
        Self::Colours,
    ];

    /// Its question, which is its name everywhere.
    #[must_use]
    pub const fn question(self) -> &'static str {
        match self {
            Self::Straight => "Is it straight?",
            Self::Sharp => "Is it sharp?",
            Self::DarkAndBright => "Dark and bright?",
            Self::Colours => "Are the colours right?",
        }
    }

    /// What it shows, for whoever is about to put it up.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::Straight => {
                "Square cells, round circles and a white line on all four edges: shows a picture \
                 that leans, is stretched or runs off the wall."
            }
            Self::Sharp => {
                "Stars and fine lines in the middle and the corners, to look at while you turn \
                 the focus ring."
            }
            Self::DarkAndBright => {
                "Dark squares on black and bright ones on white: shows what this projector loses \
                 at both ends."
            }
            Self::Colours => {
                "Each colour with its name on it, plain greys and skin: shows a tint, or a colour \
                 that is wrong."
            }
        }
    }

    /// Other words people look for it by.
    #[must_use]
    pub const fn found_by(self) -> &'static str {
        match self {
            Self::Straight => {
                "set up test pattern card calibration grid shape square circle crosshair aim \
                 keystone corners"
            }
            Self::Sharp => {
                "set up test pattern card calibration focus blur lens star lines checker"
            }
            Self::DarkAndBright => {
                "set up test pattern card calibration grey ramp steps black white contrast \
                 brightness gamma"
            }
            Self::Colours => {
                "set up test pattern card calibration colour bars white balance tint grey skin"
            }
        }
    }

    /// The card after this one; the first comes after the last.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Straight => Self::Sharp,
            Self::Sharp => Self::DarkAndBright,
            Self::DarkAndBright => Self::Colours,
            Self::Colours => Self::Straight,
        }
    }

    /// Whether it is shown through the projector's *Colour & white balance*. The two about light
    /// and colour are, because those settings are what puts them right.
    #[must_use]
    pub const fn through_colour(self) -> bool {
        matches!(self, Self::DarkAndBright | Self::Colours)
    }
}

/// The place a card is shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// The projector.
    pub projector: &'a str,
    /// The surface, when the card is on one and not over the whole picture. Such a card is
    /// bent into the surface's shape, so its finest lines are wider.
    pub surface: Option<&'a str>,
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

/// `card` drawn for `place`.
#[must_use]
pub fn draw(card: Card, place: &Place<'_>) -> Frame {
    drawn(card, place).into_frame()
}

fn drawn(card: Card, place: &Place<'_>) -> Sheet {
    let plan = Plan::new(place.width, place.height, place.surface.is_some());
    let whole = plan.lines_told();
    let said = [
        (Role::Where, where_it_is(place)),
        (Role::Question, card.question().to_string()),
        (Role::Good, good(card, place, whole)),
    ];
    let if_not: Vec<(Role, &str)> = if_not(card, place)
        .iter()
        .map(|text| (Role::IfNot, *text))
        .collect();
    let said: Vec<(Role, &str)> = said.iter().map(|(role, t)| (*role, t.as_str())).collect();
    drawing::card(card, &plan, &said, &if_not)
}

/// `card` with no words but the names in the picture, for a small preview of it.
#[must_use]
pub fn preview(card: Card, width: u32, height: u32) -> Frame {
    let plan = Plan::new(width, height, false);
    drawing::card(card, &plan, &[], &[]).into_frame()
}

fn where_it_is(place: &Place<'_>) -> String {
    match place.surface {
        Some(surface) => format!("{surface}, on projector {}", place.projector),
        None => format!(
            "Projector {}, {} x {}",
            place.projector, place.width, place.height
        ),
    }
}

/// What good looks like. `lines` is the two widths of lines that ought to be seen, when the card
/// has room for its boxes of lines.
fn good(card: Card, place: &Place<'_>, lines: Option<(u32, u32)>) -> String {
    match (card, lines) {
        (Card::Straight, _) if place.surface.is_some() => {
            "Good: the white line lies on the real edge all round.".into()
        }
        (Card::Straight, _) => {
            "Good: the circles are round and the white edge is on the wall all round.".into()
        }
        (Card::Sharp, Some((fine, wide))) => format!(
            "Good: you see lines, not grey, in boxes {fine} and {wide}, and the grey dot in every \
             star is tiny."
        ),
        (Card::Sharp, None) => "Good: the grey dot in every star is tiny.".into(),
        (Card::DarkAndBright, _) => "Good: you can count 5 squares or more on each side.".into(),
        (Card::Colours, _) => {
            "Good: each bar is the colour it says, and the greys have no tint.".into()
        }
    }
}

/// What to press when it is not good.
fn if_not(card: Card, place: &Place<'_>) -> &'static [&'static str] {
    match card {
        Card::Straight if place.surface.is_some() => {
            &["If not: drag the corners of this surface in Design until it does."]
        }
        Card::Straight => {
            &["If not: turn the projector to face the wall. Then drag the corners in Design."]
        }
        Card::Sharp => {
            &["If not: turn the ring on the lens, or press Focus on the projector's remote."]
        }
        Card::DarkAndBright => &[
            "Dark ones missing: darken the room, or turn the projector's Brightness up.",
            "Bright ones missing: turn its Contrast down.",
        ],
        Card::Colours => &[
            "If not: pick Standard or Movie on the projector. Then set Colour & white balance in \
             Rig.",
        ],
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
