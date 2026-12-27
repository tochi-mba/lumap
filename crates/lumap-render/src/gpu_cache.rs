//! What the renderer keeps on the graphics card, and when it lets it go.
//!
//! Every cached thing (a source's texture, a mask, a mesh, a composite) remembers when it was
//! last part of a picture. [`GpuRenderer::sweep`] drops what no picture has used for
//! `KEEP`, and, when the textures together are over `TEXTURE_BUDGET`, the least recently
//! used of the ones no picture needs now. Nothing has to say that a source is gone: an
//! overlay, an effect's own source or a panel that closed ages out by itself.

use super::gpu::GpuRenderer;
use crate::scene::Scene;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long something no picture uses is kept, in time spent drawing.
pub(crate) const KEEP: Duration = Duration::from_secs(20);
/// Textures used this recently are never dropped for the budget.
const IN_USE: Duration = Duration::from_secs(1);
/// The most the source textures may take together before unused ones go early, in bytes: about
/// sixty full-HD pictures.
const TEXTURE_BUDGET: u64 = 512 * 1024 * 1024;
/// How often the caches are looked through.
const SWEEP_EVERY: Duration = Duration::from_secs(1);
/// The longest one gap between pictures counts for, so a window that rests for an hour comes
/// back to everything it had.
const LONGEST_GAP: Duration = Duration::from_millis(200);

/// Time spent drawing: the clock the caches age by.
#[derive(Debug, Default)]
pub(crate) struct UseClock {
    now: Duration,
    last: Option<Instant>,
    swept: Duration,
}

impl UseClock {
    /// Moves the clock on to a picture drawn at `at`. True when the caches are due a look.
    pub(crate) fn tick(&mut self, at: Instant) -> bool {
        if let Some(last) = self.last {
            self.now += at.saturating_duration_since(last).min(LONGEST_GAP);
        }
        self.last = Some(at);
        let due = self.now.saturating_sub(self.swept) >= SWEEP_EVERY;
        if due {
            self.swept = self.now;
        }
        due
    }

    /// The time now.
    pub(crate) fn now(&self) -> Duration {
        self.now
    }
}

/// Which of `held` (name, bytes, how long unused) to drop: everything unused for longer than
/// [`KEEP`], then the longest unused of the rest until they fit in `budget`, but never one
/// used within [`IN_USE`].
fn stale(mut held: Vec<(String, u64, Duration)>, budget: u64) -> Vec<String> {
    held.sort_by_key(|h| std::cmp::Reverse(h.2));
    let mut total: u64 = held.iter().map(|h| h.1).sum();
    let mut out = Vec::new();
    for (id, bytes, unused) in held {
        if unused > KEEP || (total > budget && unused > IN_USE) {
            total = total.saturating_sub(bytes);
            out.push(id);
        }
    }
    out
}

impl GpuRenderer {
    /// Moves the caches' clock on to `at` and, about once a second, drops what no picture has
    /// used for a while. Every picture prepared does this.
    pub fn sweep(&mut self, at: Instant) {
        if !self.clock.tick(at) {
            return;
        }
        let now = self.clock.now();
        let held = self
            .textures
            .iter()
            .map(|(id, t)| {
                let bytes = u64::from(t.width) * u64::from(t.height) * 4;
                (id.clone(), bytes, now.saturating_sub(t.used))
            })
            .chain(self.look_textures.iter().map(|(id, t)| {
                let bytes = u64::from(t.width) * u64::from(t.height) * 4;
                (id.clone(), bytes, now.saturating_sub(t.used))
            }))
            .collect();
        for id in stale(held, TEXTURE_BUDGET) {
            self.textures.remove(&id);
            self.look_textures.remove(&id);
        }
        let fresh = |used: Duration| now.saturating_sub(used) <= KEEP;
        self.masks.retain(|_, m| fresh(m.used));
        self.meshes.retain(|_, m| fresh(m.used));
        self.composites.retain(|_, c| fresh(c.used));
        // A draw's bind group keeps its texture alive: one whose texture went goes too.
        let held: std::collections::HashSet<u64> = self
            .textures
            .values()
            .map(|t| t.gen)
            .chain(self.look_textures.values().map(|t| t.gen))
            .collect();
        for draws in self.draws.values_mut() {
            draws.retain(|_, d| fresh(d.used) && (d.src_gen == 0 || held.contains(&d.src_gen)));
        }
        self.draws.retain(|_, draws| !draws.is_empty());
        let composites = &self.composites;
        self.shared.retain(|_, from| composites.contains_key(from));
    }

    /// Marks everything `scene` is drawn from, in the composite named `key`, as used now.
    pub(super) fn touch(&mut self, key: &str, scene: &Scene) {
        let now = self.clock.now();
        if let Some(c) = self.composites.get_mut(key) {
            c.used = now;
        }
        let mut draws: Option<&mut HashMap<_, _>> = self.draws.get_mut(key);
        for d in &scene.draws {
            if let Some(t) = self.textures.get_mut(&d.source_id) {
                t.used = now;
            }
            if let Some(t) = self.look_textures.get_mut(&d.source_id) {
                t.used = now;
            }
            if let Some(m) = self.masks.get_mut(&d.id) {
                m.used = now;
            }
            if let Some(m) = self.meshes.get_mut(&d.id) {
                m.used = now;
            }
            if let Some(c) = draws.as_mut().and_then(|m| m.get_mut(&d.id)) {
                c.used = now;
            }
        }
    }

    /// Ids of the sources whose pictures are on the graphics card now.
    pub fn held_sources(&self) -> impl Iterator<Item = &str> {
        self.textures
            .keys()
            .chain(self.look_textures.keys())
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(id: &str, bytes: u64, unused: u64) -> (String, u64, Duration) {
        (id.into(), bytes, Duration::from_secs(unused))
    }

    #[test]
    fn what_no_picture_uses_goes_after_a_while() {
        let gone = stale(
            vec![
                held("now", 10, 0),
                held("old", 10, 21),
                held("lately", 10, 19),
            ],
            1000,
        );
        assert_eq!(gone, ["old"]);
    }

    #[test]
    fn over_the_budget_the_longest_unused_go_first_and_what_is_shown_never_does() {
        let all = vec![
            held("shown", 60, 0),
            held("oldest", 30, 15),
            held("older", 30, 10),
        ];
        assert_eq!(stale(all.clone(), 90), ["oldest"]);
        assert_eq!(stale(all.clone(), 10), ["oldest", "older"], "shown stays");
        assert!(stale(all, 120).is_empty());
    }

    #[test]
    fn a_rest_between_pictures_does_not_age_the_caches() {
        let mut clock = UseClock::default();
        let start = Instant::now();
        assert!(!clock.tick(start));
        assert!(!clock.tick(start + Duration::from_hours(1)));
        assert!(clock.now() <= LONGEST_GAP, "an hour's rest is one gap");
        let due = (1..=20)
            .filter(|i| {
                clock.tick(start + Duration::from_hours(1) + Duration::from_millis(100 * i))
            })
            .count();
        assert!((1..=2).contains(&due), "looked through {due} times in 2 s");
    }
}
