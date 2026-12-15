//! The answers in words, the same wherever they are shown.

use super::{Answer, Doubt, Sighting, Square, COLS, ROWS};
use crate::framing::Side;

/// Said of a projection that is mirrored in the picture.
const MIRRORED: &str = "The picture is mirrored: the camera looks into a mirror or a window, or \
                        its picture is set to be flipped.";

/// The places of a projection, row by row.
const AREAS: [[&str; 3]; 3] = [
    ["at the upper left", "at the top", "at the upper right"],
    ["on the left", "in the middle", "on the right"],
    ["at the lower left", "at the bottom", "at the lower right"],
];

impl Doubt {
    /// Why it cannot be told, and what to do.
    pub fn advice(self) -> &'static str {
        match self {
            Self::FewPictures => {
                "Too few new pictures came from the camera. If it is on Wi-Fi, bring it nearer."
            }
            Self::Stuck => "The camera sends the same picture again and again. Start it again.",
            Self::TooBright => "Too much light. Close the curtains or try after dark.",
            Self::Restless => {
                "The picture changes too much to tell. Hold the camera still and keep people out \
                 of its view."
            }
            Self::Unclear => {
                "Something in the picture follows the projector's light. Turn the camera to the \
                 wall, or move it back."
            }
        }
    }
}

impl Sighting {
    /// The answer in the few words of a pill.
    pub fn pill(&self) -> &'static str {
        match self.answer {
            Answer::All => "Sees all of it",
            Answer::Part => "Sees part of it",
            Answer::No => "Does not see it",
            Answer::Unsure(_) => "Cannot tell",
        }
    }

    /// The one thing to do about it, or `None` when there is nothing to do.
    pub fn advice(&self) -> Option<String> {
        match self.answer {
            Answer::All => self
                .turn
                .is_some_and(|t| t.mirrored)
                .then(|| MIRRORED.to_string()),
            Answer::Part => Some(self.missing()),
            Answer::No => Some("Turn the camera to the wall where the projector shines.".into()),
            Answer::Unsure(doubt) => Some(doubt.advice().into()),
        }
    }

    /// What is missing of a projection that is seen in part.
    fn missing(&self) -> String {
        let has = |s: Side| self.off.contains(&s);
        if (has(Side::Left) && has(Side::Right)) || (has(Side::Top) && has(Side::Bottom)) {
            return "Move the camera back: the projection is larger than its picture.".into();
        }
        if !self.off.is_empty() {
            let turns: Vec<&str> = self
                .off
                .iter()
                .map(|s| match s {
                    Side::Left => "to the left",
                    Side::Right => "to the right",
                    Side::Top => "up",
                    Side::Bottom => "down",
                })
                .collect();
            return format!("Turn the camera {}.", turns.join(" and "));
        }
        let dark: Vec<usize> = self
            .squares
            .iter()
            .flat_map(|all| all.iter().enumerate())
            .filter(|(_, s)| **s == Square::Dark)
            .map(|(i, _)| i)
            .collect();
        if dark.is_empty() {
            return "Move the camera back, so that it sees more of the projection.".into();
        }
        format!(
            "Something is in the light, or very dark, {} of the projection.",
            area(&dark)
        )
    }
}

/// Where these squares are in the projection.
fn area(squares: &[usize]) -> &'static str {
    let n = squares.len().max(1) as f64;
    let x = squares.iter().map(|i| i % COLS).sum::<usize>() as f64 / n;
    let y = squares.iter().map(|i| i / COLS).sum::<usize>() as f64 / n;
    let third = |v: f64| usize::from(v > 0.36) + usize::from(v > 0.64);
    AREAS[third((y + 0.5) / ROWS as f64)][third((x + 0.5) / COLS as f64)]
}
