//! A scan's direct light and its bounced-light glow, kept beside its other files so what the
//! projector reaches is decided by direct light after a reload too.
//!
//! The decoder (`lumap_vision::graycode`) measures, at every camera pixel, the light that came
//! straight from the projector (`direct`) and where light bounced off a bright wall switched
//! wide stripes (`glow`). `direct.png` and `glow.png` keep them as 8-bit grey pictures, exactly
//! as the decoder makes them. Both are optional: a scan saved without them decides "reached" by
//! brightness, as it always did. The bounced rest (`indirect`) is not kept: nothing reads it,
//! and it is the white-minus-black brightness less the direct light.

use super::store::{load_gray, save_gray};
use super::ScanData;
use lumap_vision::unreached::{self, UnreachedReport};
use lumap_vision::Gray;
use std::path::Path;

/// The direct light file, beside `sharp.png`.
pub const DIRECT_FILE: &str = "direct.png";
/// The glow file, beside `sharp.png`.
pub const GLOW_FILE: &str = "glow.png";

/// What the decoder measured of the projector's light at each camera pixel. Empty pictures
/// (`0 x 0`) for a scan made before they were kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanLight {
    /// The light straight from the projector, brightness levels (`graycode::Scan::direct`).
    pub direct: Gray,
    /// `255` where bounced light switched the sign of a wide stripe (`Scan::glow`).
    pub glow: Gray,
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

    /// Writes both pictures into `folder`; a picture not known removes the file a scan saved
    /// there before, so it is never read against another scan's photos.
    pub(super) fn save(&self, folder: &Path) -> Result<(), String> {
        for (name, img) in [(DIRECT_FILE, &self.direct), (GLOW_FILE, &self.glow)] {
            let path = folder.join(name);
            if known(img) {
                save_gray(&path, img)?;
            } else {
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("{}: {e}", path.display())),
                }
            }
        }
        Ok(())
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
        Self {
            direct: read(DIRECT_FILE),
            glow: read(GLOW_FILE),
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
        Self {
            direct: one(&self.direct),
            glow: one(&self.glow),
        }
    }
}

fn known(g: &Gray) -> bool {
    g.width > 0 && g.height > 0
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
