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
    /// A modern dial: dots for the hours, two hands, and the minute counting down round the
    /// rim as a ring of dots that a bright one eats, one a second.
    Orbit,
    /// Hours and minutes in seven-stroke digits with a colon that ticks and tocks, and the
    /// minute counting down underneath as a row of dots going out.
    Pulse,
}

impl ClockFace {
    /// Every face, in menu order.
    pub const ALL: [Self; 4] = [Self::Analog, Self::Digital, Self::Orbit, Self::Pulse];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Analog => "Hands",
            Self::Digital => "Digits",
            Self::Orbit => "Orbit",
            Self::Pulse => "Pulse",
        }
    }
}

/// For serde: a glow of nothing is left out of the file.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn no_glow(v: &f32) -> bool {
    *v <= 0.0
}

/// For serde: a switch that is off is left out of the file.
#[allow(clippy::trivially_copy_pass_by_ref)] // as above
pub(super) fn not(v: &bool) -> bool {
    !*v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_have_distinct_names() {
        assert_eq!(ClockFace::default(), ClockFace::Analog);
        let names: std::collections::HashSet<_> =
            ClockFace::ALL.iter().map(|f| f.label()).collect();
        assert_eq!(names.len(), ClockFace::ALL.len());
    }
}
