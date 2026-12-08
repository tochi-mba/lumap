//! How a clock source is drawn.

use serde::{Deserialize, Serialize};

/// The face of a clock source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockFace {
    /// Hands on a dial: reads at a glance on a round object.
    #[default]
    Analog,
    /// Seven-stroke digits.
    Digital,
}

impl ClockFace {
    /// Every face, in menu order.
    pub const ALL: [Self; 2] = [Self::Analog, Self::Digital];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Analog => "Hands",
            Self::Digital => "Digits",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_have_distinct_names() {
        assert_eq!(ClockFace::default(), ClockFace::Analog);
        assert_ne!(ClockFace::ALL[0].label(), ClockFace::ALL[1].label());
    }
}
