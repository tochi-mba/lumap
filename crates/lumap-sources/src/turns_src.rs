//! What pictures that take turns are to the frame loop.
//!
//! The pictures are sources of the show themselves, and the renderer draws whichever is up
//! ([`lumap_core::project::Project::turn_at`]). This one has nothing to draw: it is a clear
//! frame that says something is moving, so the wall is drawn again when the next one comes.

use crate::{Frame, FrameSource};
use std::sync::Arc;

/// The clear stand-in of a [`lumap_core::project::Turns`] source.
pub(crate) struct TurnsSource(Arc<Frame>);

impl TurnsSource {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Frame::solid(16, 16, [0; 4])))
    }
}

impl FrameSource for TurnsSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(Arc::clone(&self.0))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_draws_nothing_and_keeps_the_wall_moving() {
        let mut s = TurnsSource::new();
        assert!(s.is_live() && s.rests());
        assert!(s
            .frame(3.0)
            .is_some_and(|f| f.rgba.iter().all(|&byte| byte == 0)));
    }
}
