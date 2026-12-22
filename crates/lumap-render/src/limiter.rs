//! The last step before a projector: the finished picture held to three flashes a second and
//! under full white. [`lumap_core::flash_limit`] decides how far; this reads the picture for it
//! and turns the scene's master brightness down by the answer. Both renderers draw the master
//! already, so nothing about the drawing changes and they cannot disagree.
//!
//! What is read is what the projector is sent: every surface summed, then the whole of
//! [`Scene::finish`] (contrast, gain, gamma, edge blend, beam dimming, tile). The master comes
//! after contrast, gain and gamma in `Post::apply`, so none of them can make a held flash bigger.

use crate::scene::Scene;
use lumap_core::flash_limit::{FlashLimiter, Look, LOOK_SIDE};
use std::sync::Arc;

/// Holds the picture of one projector, picture after picture.
#[derive(Debug, Default)]
pub struct OutputLimiter {
    limiter: FlashLimiter,
    /// The last picture asked for and its look, so one that stands still is read once.
    last: Option<(Arc<Scene>, Look)>,
}

impl OutputLimiter {
    /// `scene` as it may be shown at `now`: the same one, or a copy with its brightness held.
    /// It has to be asked about every picture that is shown, with everything already in the
    /// scene. `now` is in seconds on a clock that never stops or goes back. `white_cap` also
    /// holds large areas of white, but never under a calibration overlay.
    pub fn hold(&mut self, scene: Arc<Scene>, now: f64, white_cap: bool) -> Arc<Scene> {
        let same = |last: &Scene| last.same_draws(&scene) && last.same_finish(&scene);
        let look = match self.last.take() {
            Some((last, look)) if same(&last) => look,
            _ => look_of(&scene),
        };
        let calibrating = scene.draws.iter().any(|d| d.id.starts_with("overlay:"));
        let gain = self.limiter.hold(now, &look, white_cap && !calibrating);
        self.last = Some((Arc::clone(&scene), look));
        if gain >= 1.0 {
            return scene;
        }
        let mut held = (*scene).clone();
        held.post.master = held.post.master.clamp(0.0, 1.0) * gain;
        Arc::new(held)
    }

    /// Whether the last picture was held because it flashes too fast.
    #[must_use]
    pub fn flashes_too_fast(&self) -> bool {
        self.limiter.flashes_too_fast()
    }
}

/// The small copy of `scene` the limit is judged by.
fn look_of(scene: &Scene) -> Look {
    let seen = scene.small_picture((LOOK_SIDE, LOOK_SIDE), |_| false);
    Look::new(|x, y| {
        let [r, g, b, _] = seen.get_pixel(x, y).0;
        [r, g, b]
    })
}
