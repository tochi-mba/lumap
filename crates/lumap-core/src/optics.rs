//! Projector/room optical measurement data shared between vision analysis, core renderers,
//! and session management without coupling `lumap-render` to `lumap-vision`.

use crate::warp::WarpMesh;

/// The projector's blur over its whole picture, on a coarse grid of equal cells that cover the
/// picture exactly (so a cell's place, as a share of the grid, is the same share of the
/// picture).
#[derive(Debug, Clone, PartialEq)]
pub struct BlurField {
    /// Cells across.
    pub width: u32,
    /// Cells down.
    pub height: u32,
    /// Each cell's blur radius in projector pixels, row by row; `None` where the scan did not
    /// read it.
    pub px: Vec<Option<f32>>,
}

impl BlurField {
    /// The cell at normalised picture position `(u, v)` (0 to 1 across the projector's
    /// picture); `None` outside it or where unread.
    pub fn at(&self, u: f64, v: f64) -> Option<f32> {
        if !(0.0..=1.0).contains(&u)
            || !(0.0..=1.0).contains(&v)
            || self.width == 0
            || self.height == 0
        {
            return None;
        }
        let i = ((u * f64::from(self.width)) as u32).min(self.width - 1);
        let j = ((v * f64::from(self.height)) as u32).min(self.height - 1);
        self.px
            .get(j as usize * self.width as usize + i as usize)
            .copied()
            .flatten()
    }

    /// Whether the scan read any of it.
    pub fn any(&self) -> bool {
        self.px.iter().any(Option::is_some)
    }
}

fn finite_max_blur(blur: &BlurField) -> f32 {
    blur.px
        .iter()
        .flatten()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0f32, f32::max)
}

/// Measured optics across a projector's picture: blur radius (`blur`), effective projector light
/// transmission / cast-shadow attenuation (`light`, `0..=1`), and ambient room light floor
/// (`ambient`, `0..=0.35`).
#[derive(Debug, Clone, PartialEq)]
pub struct RoomOptics {
    /// Blur radius in projector pixels, on the shared cell grid.
    pub blur: BlurField,
    /// How much of the projector's light survives here (`0.08` in deep shadows/occlusions, `1.0` cleanly lit).
    pub light: Vec<f32>,
    /// Ambient room-light washout lifted above pure black (`0.0` dark room .. `0.30` bright wash).
    pub ambient: Vec<f32>,
    /// Cached maximum finite blur radius across `blur.px`.
    max_blur: f32,
}

impl RoomOptics {
    /// Wraps a bare [`BlurField`] with full light transmission and zero ambient washout.
    #[must_use]
    pub fn from_blur(blur: BlurField) -> Self {
        let len = blur.px.len();
        let max_blur = finite_max_blur(&blur);
        Self {
            blur,
            light: vec![1.0; len],
            ambient: vec![0.0; len],
            max_blur,
        }
    }

    /// Constructs [`RoomOptics`] with cached blur maximum.
    #[must_use]
    pub fn new(blur: BlurField, light: Vec<f32>, ambient: Vec<f32>) -> Self {
        let max_blur = finite_max_blur(&blur);
        Self {
            blur,
            light,
            ambient,
            max_blur,
        }
    }

    /// Maximum finite blur radius across [`Self::blur`], in projector pixels.
    #[must_use]
    pub fn max_blur(&self) -> f32 {
        self.max_blur
    }

    /// Clears focus blur readings while preserving light transmission and ambient washout.
    pub fn clear_blur(&mut self) {
        self.blur.px.fill(None);
        self.max_blur = 0.0;
    }

    /// True if any blur, shadow attenuation, or ambient washout would visibly change the preview.
    #[must_use]
    pub fn has_effect(&self) -> bool {
        self.max_blur > 0.0
            || self.blur.any()
            || self.light.iter().any(|&l| l < 0.98)
            || self.ambient.iter().any(|&a| a > 0.01)
    }
}

/// Detected room-edge intensities (1 byte per camera pixel) extracted from a dark scan photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeImage {
    /// Width in camera pixels.
    pub width: u32,
    /// Height in camera pixels.
    pub height: u32,
    /// Edge magnitude per pixel (`width * height` bytes).
    pub data: Vec<u8>,
}

/// Pre-built room-view mesh and optional detected room edges for one scanned projector output.
#[derive(Debug, Clone)]
pub struct ScanMesh {
    /// Projector's share of the camera view as a [`WarpMesh`].
    pub mesh: WarpMesh,
    /// Number of projector cells omitted at depth steps.
    pub stepped: usize,
    /// Optional edge image for `SourceKind::RoomEdges` sources mapped to this projector.
    pub edges: Option<EdgeImage>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_field_at_handles_zero_height_and_filters_non_finite_max() {
        let empty = BlurField {
            width: 4,
            height: 0,
            px: Vec::new(),
        };
        assert_eq!(empty.at(0.5, 0.5), None);

        let mixed = BlurField {
            width: 3,
            height: 1,
            px: vec![Some(f32::NAN), Some(f32::INFINITY), Some(6.5)],
        };
        let optics = RoomOptics::from_blur(mixed.clone());
        assert!((optics.max_blur() - 6.5).abs() < 1e-6);
        let optics2 = RoomOptics::new(mixed, vec![1.0; 3], vec![0.0; 3]);
        assert!((optics2.max_blur() - 6.5).abs() < 1e-6);
    }
}
