//! The last step of [`Editor::output_scene`]: every projector's picture held to three flashes a
//! second and under full white, whatever made it. The rule is `lumap_core::flash_limit`.
//!
//! No project setting, address, cue, phone or outside program reaches it, so nothing that was
//! made or shared can lift it. The white cap alone has a switch, in this computer's settings.

use super::Editor;
use lumap_render::limiter::OutputLimiter;
use lumap_render::Scene;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// What is said while a picture is held.
pub const SOFTENED: &str = "Softened: too fast a flash. More than three flashes a second can \
                            trigger seizures in some people.";

/// The limit of every projector.
#[derive(Debug)]
pub struct OutputLimits {
    by_output: HashMap<String, OutputLimiter>,
    /// Large areas may go to full white: the owner's setting on this computer.
    pub full_white: bool,
    /// What the seconds are counted from. Not the show clock, which can stand still while the
    /// wall goes on flashing.
    since: Instant,
    /// The time in seconds, when a test holds the clock.
    pub fixed_now: Option<f64>,
}

impl Default for OutputLimits {
    fn default() -> Self {
        Self {
            by_output: HashMap::new(),
            full_white: false,
            since: Instant::now(),
            fixed_now: None,
        }
    }
}

impl Editor {
    /// `scene` as `output` may show it now. Says so in the status line when it begins to hold a
    /// picture that flashes too fast.
    pub(super) fn limited(&mut self, output: &str, scene: Arc<Scene>) -> Arc<Scene> {
        let limits = &mut self.stage.limits;
        let now = limits
            .fixed_now
            .unwrap_or_else(|| limits.since.elapsed().as_secs_f64());
        let limiter = limits.by_output.entry(output.to_string()).or_default();
        let was = limiter.flashes_too_fast();
        let held = limiter.hold(scene, now, !limits.full_white);
        if limiter.flashes_too_fast() && !was {
            self.status = SOFTENED.into();
        }
        held
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "output_limit_tests.rs"]
mod tests;
