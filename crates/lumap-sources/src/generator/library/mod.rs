//! The Library's newer looks, one file each. Every one is a pure function of the time and the
//! music's [`AudioPulse`] on a canvas of any shape. A new look adds its file, its `mod` line
//! and its arm in [`render`] here, and nothing else in this folder's parent.

mod midnight_over_the_shelf;

use super::canvas::Canvas;
use super::helpers::Tuning;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;

/// Renders one of the looks kept in this folder, or `None` for a kind it does not draw.
pub(super) fn render(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
) -> Option<Frame> {
    Some(match kind {
        GeneratorKind::MidnightOverTheShelf => midnight_over_the_shelf::draw(t, c, color, pulse),
        _ => return None,
    })
}

/// Renders a look of this folder that has a dial ([`GeneratorKind::dial`]) with the dial set
/// at `dial` (0 to 1), or `None` for a kind that has no dial here. A look with a dial adds its
/// arm here as well as in [`render`], which draws it at the dial's default.
pub(super) fn render_dialled(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Option<Frame> {
    // No look here has a dial yet: the first replaces this with a `match kind` like `render`'s.
    let _ = (kind, t, c, color, pulse, dial);
    None
}

/// Renders a look of this folder that is told something besides the time, the tint and the
/// music: its dial, the hour of the show, or both ([`Tuning`]). `None` for a kind that uses
/// neither here. A look that reads the hour adds its arm here; one with only a dial adds it in
/// [`render_dialled`].
pub(super) fn render_told(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    tuning: Tuning,
) -> Option<Frame> {
    match kind {
        GeneratorKind::MidnightOverTheShelf => {
            // As `render_live` hands it the music: nothing at all while nothing plays.
            let pulse = if pulse.is_quiet() {
                AudioPulse::QUIET
            } else {
                pulse
            };
            let Tuning { dial, hour } = tuning;
            Some(midnight_over_the_shelf::light(
                t, c, color, pulse, dial, hour,
            ))
        }
        _ => tuning
            .dial
            .and_then(|_| render_dialled(kind, t, c, color, pulse, tuning.dial)),
    }
}
