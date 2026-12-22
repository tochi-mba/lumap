//! The Library's newer looks, one file each. Every one is a pure function of the time and the
//! music's [`AudioPulse`] on a canvas of any shape. A new look adds its file, its `mod` line
//! and its arm in [`render`] here, and nothing else in this folder's parent.

mod colours_you_made_up;

use super::canvas::Canvas;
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
        GeneratorKind::ColoursYouMadeUp => colours_you_made_up::draw(t, c, color, pulse, None),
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
    Some(match kind {
        GeneratorKind::ColoursYouMadeUp => colours_you_made_up::draw(t, c, color, pulse, dial),
        _ => return None,
    })
}
