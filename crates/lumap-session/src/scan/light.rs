//! A scan's direct light and its bounced-light glow, kept beside its other files so what the
//! projector reaches is decided by direct light after a reload too.
//!
//! The decoder (`lumap_vision::graycode`) measures, at every camera pixel, the light that came
//! straight from the projector (`direct`) and where light bounced off a bright wall switched
//! wide stripes (`glow`). `direct.png` and `glow.png` keep them as 8-bit grey pictures, exactly
//! as the decoder makes them. Both are optional: a scan saved without them decides "reached" by
//! brightness, as it always did. The bounced rest (`indirect`) is not kept: nothing reads it,
//! and it is the white-minus-black brightness less the direct light.
//!
//! How far off each reading may be (`lumap_vision::reading_error`) travels with them, kept as
//! `cam2proj-error.png` beside `cam2proj.png`: it is measured by the same decode, pixel for
//! pixel, and moves with the camera picture in the same ways. A scan saved without it takes
//! each reading's error from its band, as before.

use super::store::{load_gray, load_rgba, save_gray, save_rgba};
use super::ScanData;
use lumap_vision::reading_error::{self, ReadingError};
use lumap_vision::unreached::{self, UnreachedReport};
use lumap_vision::{Gray, Rgba};
use std::path::Path;

/// The direct light file, beside `sharp.png`.
pub const DIRECT_FILE: &str = "direct.png";
/// The glow file, beside `sharp.png`.
pub const GLOW_FILE: &str = "glow.png";
/// The error of every reading, beside `cam2proj.png`.
pub const ERROR_FILE: &str = "cam2proj-error.png";

/// What the decoder measured of the projector's light at each camera pixel. Empty pictures
/// (`0 x 0`) for a scan made before they were kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanLight {
    /// The light straight from the projector, brightness levels (`graycode::Scan::direct`).
    pub direct: Gray,
    /// `255` where bounced light switched the sign of a wide stripe (`Scan::glow`).
    pub glow: Gray,
    /// How far off each reading may be, four bytes a camera pixel (`Scan::error`, see
    /// `lumap_vision::reading_error`); empty for a scan made before it was kept.
    pub error: Rgba,
}

impl ScanLight {
    /// Whether the direct light is known.
    #[must_use]
    pub fn is_known(&self) -> bool {
        known(&self.direct)
    }

    /// The glow mask, when it was kept for a camera picture of `size`.
    #[must_use]
    pub fn glow_for(&self, size: (u32, u32)) -> Option<&Gray> {
        ((self.glow.width, self.glow.height) == size && known(&self.glow)).then_some(&self.glow)
    }

    /// The camera pixels inside `lit` the projector does not reach: by direct light when it is
    /// known, by brightness (`white - black`) otherwise.
    #[must_use]
    pub fn unreached(&self, white: &Gray, black: &Gray, lit: Option<[u32; 4]>) -> UnreachedReport {
        unreached::compute_with_direct(
            white,
            black,
            self.is_known().then_some(&self.direct),
            lit,
            unreached::DEFAULT_MIN_DIRECT,
        )
    }

    /// How far off camera pixel `i`'s reading in `corr` may be: from the kept errors, or from
    /// its band where they are not kept; `None` where there is no reading.
    #[must_use]
    pub fn error_at(
        &self,
        corr: &lumap_vision::correspondence::Correspondence,
        i: usize,
    ) -> Option<ReadingError> {
        reading_error::error_at(&self.error, corr, i)
    }

    /// These measurements with the error of every reading that differs between `before` and
    /// `after` forgotten: a reading a filter replaced or a close-up put in falls back to its band.
    #[must_use]
    pub fn forget_moved(&self, before: &[[f32; 2]], after: &[[f32; 2]]) -> Self {
        Self {
            error: reading_error::forget_moved(&self.error, before, after),
            ..self.clone()
        }
    }

    /// Writes the pictures into `folder`; a picture not known removes the file a scan saved
    /// there before, so it is never read against another scan's photos.
    pub(super) fn save(&self, folder: &Path) -> Result<(), String> {
        for (name, img) in [(DIRECT_FILE, &self.direct), (GLOW_FILE, &self.glow)] {
            let path = folder.join(name);
            if known(img) {
                save_gray(&path, img)?;
            } else {
                remove(&path)?;
            }
        }
        let path = folder.join(ERROR_FILE);
        if self.error.width > 0 && self.error.height > 0 {
            save_rgba(&path, &self.error)
        } else {
            remove(&path)
        }
    }

    /// Reads both pictures from `folder`, each only when it fits a camera picture of `size`:
    /// a missing or misfitting file reads as not known.
    pub(super) fn load(folder: &Path, size: (u32, u32)) -> Self {
        let read = |name: &str| {
            load_gray(&folder.join(name))
                .ok()
                .filter(|g| (g.width, g.height) == size)
                .unwrap_or_default()
        };
        let error = load_rgba(&folder.join(ERROR_FILE))
            .ok()
            .filter(|g| (g.width, g.height) == size)
            .unwrap_or_default();
        Self {
            direct: read(DIRECT_FILE),
            glow: read(GLOW_FILE),
            error,
        }
    }

    /// Both pictures moved to a camera picture of `new` size: new pixel `(x, y)` takes old
    /// pixel `src(x, y)` (an index into a picture of `old` size), `0` where it has none. A
    /// picture not kept at `old` size stays not known.
    pub(super) fn remap(
        &self,
        old: (u32, u32),
        new: (u32, u32),
        src: impl Fn(u32, u32) -> Option<usize>,
    ) -> Self {
        let one = |g: &Gray| {
            if (g.width, g.height) == old && known(g) {
                Gray::from_fn(new.0, new.1, |x, y| {
                    src(x, y).and_then(|j| g.data.get(j)).copied().unwrap_or(0)
                })
            } else {
                Gray::default()
            }
        };
        let error = if (self.error.width, self.error.height) == old && old.0 > 0 && old.1 > 0 {
            Rgba::from_fn(new.0, new.1, |x, y| {
                src(x, y)
                    .and_then(|j| self.error.data.get(j * 4..j * 4 + 4))
                    .map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
            })
        } else {
            Rgba::default()
        };
        Self {
            direct: one(&self.direct),
            glow: one(&self.glow),
            error,
        }
    }
}

fn known(g: &Gray) -> bool {
    g.width > 0 && g.height > 0
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

impl ScanData {
    /// Keeps the decoder's direct light and glow, and decides again which camera pixels the
    /// projector reaches: a shadow that only glows with bounced light is not reached, dark wood
    /// the projector lights is.
    pub fn set_light(&mut self, light: ScanLight) {
        self.light = light;
        self.unreached = self.light.unreached(&self.white, &self.black, self.lit);
    }
}

#[cfg(test)]
#[path = "light_tests.rs"]
mod tests;
