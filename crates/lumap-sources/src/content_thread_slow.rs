//! Which content draws too slowly to look like it moves, on this computer.
//!
//! One slow picture is nothing: a look builds its tables on the first, and a widget redraws
//! once a second. So the time slow pictures took is added up and quick ones take it down again,
//! and content is slow once it has gone on for about a second.

use std::collections::HashMap;

/// Content that takes longer than this to draw, in milliseconds, gives fewer than 24 pictures a
/// second, where a film begins to look like a row of stills.
const SLOW_LOOK_MS: f32 = 1000.0 / 24.0;
/// How much slow drawing, in milliseconds, makes content slow.
const SAID_AFTER_MS: f32 = 1000.0;
/// The most that is remembered, so that content that is quick again is soon said to be.
const MOST_MS: f32 = 2000.0;
/// The most one picture counts for: a single long one is not a slow look.
const ONE_PICTURE_MS: f32 = 250.0;

/// How long each source has been drawing slowly, by id.
#[derive(Default)]
pub(super) struct Slowness {
    owed: HashMap<String, f32>,
}

impl Slowness {
    /// Source `id` took `ms` milliseconds to draw a picture.
    pub(super) fn drew(&mut self, id: &str, ms: f32) {
        let before = self.owed.get(id).copied().unwrap_or(0.0);
        let now = if ms > SLOW_LOOK_MS {
            (before + ms.min(ONE_PICTURE_MS)).min(MOST_MS)
        } else {
            before - SLOW_LOOK_MS
        };
        if now > 0.0 {
            self.owed.insert(id.to_string(), now);
        } else {
            self.owed.remove(id);
        }
    }

    /// Source `id` was replaced, removed, or is not being drawn.
    pub(super) fn forget(&mut self, id: &str) {
        self.owed.remove(id);
    }

    /// Forgets every source but those `kept` says are still the same content.
    pub(super) fn keep(&mut self, kept: impl Fn(&str) -> bool) {
        self.owed.retain(|id, _| kept(id));
    }

    /// The slow ones, by id.
    pub(super) fn slow(&self) -> Vec<String> {
        self.owed
            .iter()
            .filter(|(_, ms)| **ms >= SAID_AFTER_MS)
            .map(|(id, _)| id.clone())
            .collect()
    }
}

impl crate::SourceSet {
    /// Content that has been drawing slower than 24 pictures a second for about a second, with
    /// the milliseconds a picture takes, slowest first. Only known while content is drawn on
    /// the content thread, where a slow look slows itself alone, so no frame rate shows it.
    #[must_use]
    pub fn slow_looks(&self) -> Vec<(&str, f32)> {
        let Some(content) = &self.content else {
            return Vec::new();
        };
        let mut slow: Vec<(&str, f32)> = content
            .state
            .slow_looks
            .iter()
            .filter_map(|id| Some((id.as_str(), *self.core.source_ms.get(id)?)))
            .collect();
        slow.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        slow
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live_input::camera::{CameraBackend, FakeCamera};
    use crate::{Frame, FrameSource, SourceSet};
    use lumap_core::project::{Project, Source, SourceKind};
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn one_long_picture_is_not_a_slow_look_and_a_second_of_them_is() {
        let mut s = Slowness::default();
        s.drew("look", 3000.0);
        assert!(s.slow().is_empty(), "its first picture");
        for _ in 0..10 {
            s.drew("look", 10.0);
        }
        // Sixteen pictures a second: said within the second, not before.
        for _ in 0..15 {
            s.drew("look", 62.5);
        }
        assert!(s.slow().is_empty());
        s.drew("look", 62.5);
        assert_eq!(s.slow(), ["look"]);
        // A quick picture among slow ones does not take the word back.
        s.drew("look", 62.5);
        s.drew("look", 10.0);
        assert_eq!(s.slow(), ["look"]);
        // However long it was slow, it is soon said to be quick again.
        for _ in 0..500 {
            s.drew("look", 62.5);
        }
        for _ in 0..30 {
            s.drew("look", 10.0);
        }
        assert!(s.slow().is_empty());
        for _ in 0..30 {
            s.drew("look", 62.5);
        }
        s.forget("look");
        assert!(s.slow().is_empty());
    }

    #[test]
    fn a_widget_that_redraws_once_a_second_is_not_slow() {
        let mut s = Slowness::default();
        for _ in 0..60 {
            s.drew("clock", 200.0);
            for _ in 0..59 {
                s.drew("clock", 0.1);
            }
        }
        assert!(s.slow().is_empty());
    }

    /// A look that takes as long to draw as it is told to.
    struct Takes(Arc<AtomicU64>);
    impl FrameSource for Takes {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            std::thread::sleep(Duration::from_millis(self.0.load(Ordering::Relaxed)));
            Some(Arc::new(Frame::solid(2, 2, [5, 5, 5, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    fn run_until(set: &mut SourceSet, t: &mut f64, done: impl Fn(&SourceSet) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            *t += 0.016;
            set.set_time(*t);
            set.poll();
            if done(set) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        false
    }

    #[test]
    fn a_set_names_the_look_that_is_slow_and_stops_when_it_is_quick() {
        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let takes = Arc::new(AtomicU64::new(120));
        set.insert("winter".into(), Box::new(Takes(Arc::clone(&takes))));
        set.enable_content_thread();
        let mut t = 0.0;
        assert!(set.slow_looks().is_empty());
        assert!(run_until(&mut set, &mut t, |s| !s.slow_looks().is_empty()));
        let slow = set.slow_looks();
        assert_eq!(slow.len(), 1);
        assert_eq!(slow[0].0, "winter");
        assert!(slow[0].1 >= 100.0, "{slow:?}");
        takes.store(0, Ordering::Relaxed);
        assert!(run_until(&mut set, &mut t, |s| s.slow_looks().is_empty()));
    }

    #[test]
    fn a_quick_one_put_in_place_of_a_slow_look_is_never_named_for_it() {
        let show = |kind| {
            let mut p = Project::default();
            p.sources.push(Source {
                id: "winter".into(),
                kind,
            });
            p
        };
        let cameras: Arc<dyn CameraBackend> =
            Arc::new(FakeCamera::solid("fake", 4, 4, [9, 9, 9, 255]));
        let before = show(SourceKind::Solid { color: [1.0; 4] });
        let (mut set, _) = SourceSet::open_with(&before, Path::new("."), &cameras);
        set.insert(
            "winter".into(),
            Box::new(Takes(Arc::new(AtomicU64::new(120)))),
        );
        set.enable_content_thread();
        let mut t = 0.0;
        assert!(run_until(&mut set, &mut t, |s| !s.slow_looks().is_empty()));
        // Slow for a good while longer, so that one quick picture would not clear it.
        let named = Instant::now();
        assert!(run_until(&mut set, &mut t, |_| {
            named.elapsed() > Duration::from_millis(1200)
        }));

        let after = show(SourceKind::Camera {
            device: "fake".into(),
        });
        set.reload_diff(&after, Path::new("."), &cameras);
        assert!(run_until(&mut set, &mut t, |s| s.frame("winter").is_some()));
        assert!(set.slow_looks().is_empty(), "{:?}", set.slow_looks());
    }
}
