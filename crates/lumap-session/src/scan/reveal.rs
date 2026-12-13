//! Pure reveal timeline model shared between headless session state and wall/canvas UI painters.

use std::time::{Duration, Instant};

/// How long the whole reveal takes.
pub const LENGTH: Duration = Duration::from_millis(3600);
/// The show fades to black over this long, in seconds.
pub const DARK: f32 = 0.3;
/// The line of light has crossed the wall by this many seconds.
pub const SWEPT: f32 = 1.9;
/// The found outlines are drawn by this many seconds; then everything fades.
pub const DRAWN: f32 = 2.8;
/// How strongly the edges still glow once the outlines are drawn.
pub const EDGES_AFTER: f32 = 0.45;

/// A reveal in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reveal {
    started: Instant,
    /// The projectors it plays on.
    projectors: Vec<String>,
    /// Projector windows opened for it, to close when it ends.
    opened: Vec<String>,
}

/// One moment of a reveal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// How strongly the reveal covers the show: in over the first moments, out over the last.
    pub cover: f32,
    /// How far the line of light has crossed, 0 (left) to 1 (right).
    pub sweep: f32,
    /// How strongly the room's edges glow behind the line.
    pub edges: f32,
    /// How much of each found outline is drawn, 0 to 1.
    pub outlines: f32,
}

/// Slow, fast, slow, from 0 to 1.
pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Reveal {
    /// A reveal on `projectors` starting now; `opened` are the windows opened for it.
    pub fn new(projectors: Vec<String>, opened: Vec<String>, now: Instant) -> Self {
        Self {
            started: now,
            projectors,
            opened,
        }
    }

    /// True when it plays on this projector.
    pub fn covers(&self, projector: &str) -> bool {
        self.projectors.iter().any(|p| p == projector)
    }

    /// The projectors it plays on.
    pub fn projectors(&self) -> &[String] {
        &self.projectors
    }

    /// The projector windows opened for it.
    pub fn opened(&self) -> &[String] {
        &self.opened
    }

    /// The moment it has reached, or `None` once it is over.
    pub fn at(&self, now: Instant) -> Option<Moment> {
        let t = now.saturating_duration_since(self.started);
        (t < LENGTH).then(|| moment(t.as_secs_f32()))
    }
}

/// The reveal `t` seconds in.
pub fn moment(t: f32) -> Moment {
    let length = LENGTH.as_secs_f32();
    let out = 1.0 - ease((t - DRAWN) / (length - DRAWN));
    let outlines = ease((t - SWEPT) / (DRAWN - SWEPT));
    Moment {
        cover: ease(t / DARK) * out,
        sweep: ease((t - DARK) / (SWEPT - DARK)),
        edges: 1.0 - (1.0 - EDGES_AFTER) * outlines,
        outlines,
    }
}
