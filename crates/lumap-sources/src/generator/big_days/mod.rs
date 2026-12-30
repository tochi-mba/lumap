//! Looks for the big days of the year. Each is a whole little place rather than a pattern: a
//! window onto a winter night, a tree somebody has dressed, a fire in its hearth.
//!
//! They are drawn at a size of their own ([`size_for`]), three times what a plain pattern
//! has, so that a frost feather or a fir needle is sharp from three metres. What does not move
//! is worked out once for a size and kept ([`kept`]); a frame lights it, which is what makes a
//! room believable: the snow on the sill is warm beside the candle and blue away from it.
//!
//! Like every look they are pure: the same time, music, dial and big moment draw the same
//! picture, whatever was drawn before.

mod fireside;
mod greenery;
mod sheet;
mod sleigh;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
mod tree;
mod winter_window;

use super::canvas::Canvas;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The side of the square with as many pixels as these looks are drawn with: 960 by 540 on a
/// wide wall.
const SIDE: u32 = 720;
/// How many steps of shape there are from one to twice as wide. A surface being dragged changes
/// its shape on every frame, and what is kept is worked out for a shape: it is worked out again
/// only at the next step, and never drawn more than a twentieth too wide.
const SHAPES: f64 = 7.0;

/// What a look for a big day is told besides the time, the tint and the music.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Told {
    /// Where its dial is set, 0 to 1 (`None`: the look's own default).
    pub dial: Option<f32>,
    /// How many seconds ago its big moment was asked for, while that lasts.
    pub moment: Option<f64>,
}

/// Whether `kind` is drawn here.
pub(super) fn draws(kind: GeneratorKind) -> bool {
    matches!(
        kind,
        GeneratorKind::WinterWindow
            | GeneratorKind::ChristmasTree
            | GeneratorKind::ChristmasFireside
    )
}

/// The size one of these looks is drawn at for a place `aspect` times as wide as it is tall.
pub(super) fn size_for(aspect: f64) -> (u32, u32) {
    let shape = if aspect.is_finite() && aspect > 0.0 {
        ((aspect.log2() * SHAPES).round() / SHAPES).exp2()
    } else {
        1.0
    };
    crate::size_at_aspect(shape, SIDE)
}

/// Renders one of these looks, or `None` for a kind this module does not draw.
pub(super) fn render(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    told: Told,
) -> Option<Frame> {
    let draw = match kind {
        GeneratorKind::WinterWindow => winter_window::draw,
        GeneratorKind::ChristmasTree => tree::draw,
        GeneratorKind::ChristmasFireside => fireside::draw,
        _ => return None,
    };
    let dial = kind
        .dial()
        .map_or(0.5, |d| told.dial.unwrap_or(d.default).clamp(0.0, 1.0));
    Some(draw(&Scene {
        t,
        c,
        color,
        pulse,
        dial,
        moment: told.moment.map(|m| m as f32),
    }))
}

/// All a look needs to draw one frame.
#[derive(Debug, Clone, Copy)]
struct Scene {
    /// The time in seconds, already scaled by the speed.
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    /// Where the look's dial is, 0 to 1.
    dial: f32,
    /// Seconds into the big moment, while there is one.
    moment: Option<f32>,
}

impl Scene {
    /// Seconds into the big moment: the one asked for, or the one the look has by itself for
    /// `lasts` seconds at the end of every `every`, so that a whole evening has a few.
    fn moment_or_own(&self, every: f64, lasts: f64) -> Option<f32> {
        self.moment.or_else(|| {
            let into = self.t.rem_euclid(every) - (every - lasts);
            (into >= 0.0).then_some(into as f32)
        })
    }
}

/// What is kept: which look (and which of its variants), its size, when it was last used, and
/// the thing itself.
struct Kept {
    of: (&'static str, u32, u32),
    used: Instant,
    what: Arc<dyn Any + Send + Sync>,
}

/// What the looks shown now have worked out for their sizes.
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
/// How long something nothing shows any more is kept, and how many things at the most.
const REST: Duration = Duration::from_secs(20);
const MOST: usize = 16;

/// What `make` works out for the look `name` on canvas `c`: worked out once and then kept for
/// as long as something shows it.
fn kept<T: Any + Send + Sync>(name: &'static str, c: &Canvas, make: impl FnOnce() -> T) -> Arc<T> {
    let of = (name, c.w, c.h);
    let now = Instant::now();
    let found = {
        let mut all = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter_mut().find(|k| k.of == of).map(|k| {
            k.used = now;
            Arc::clone(&k.what)
        })
    };
    if let Some(Ok(what)) = found.map(Arc::downcast::<T>) {
        return what;
    }
    let made = Arc::new(make());
    let mut all = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|k| k.of != of && now.duration_since(k.used) < REST);
    if all.len() >= MOST {
        all.sort_by_key(|k| std::cmp::Reverse(k.used));
        all.truncate(MOST - 1);
    }
    all.push(Kept {
        of,
        used: Instant::now(),
        what: Arc::clone(&made) as Arc<dyn Any + Send + Sync>,
    });
    made
}
