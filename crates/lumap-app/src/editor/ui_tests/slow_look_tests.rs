//! A look that is too heavy for the computer is named, in the editor and in a live show: it
//! slows only itself, so the frame rate says nothing of it.

use super::*;
use lumap_sources::{Frame, FrameSource};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A look that takes as many milliseconds to draw as it is told to.
struct Takes(Arc<AtomicU64>);

impl FrameSource for Takes {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        std::thread::sleep(Duration::from_millis(self.0.load(Ordering::Relaxed)));
        Some(Arc::new(Frame::solid(4, 4, [80, 80, 80, 255])))
    }

    fn is_live(&self) -> bool {
        true
    }
}

fn until(h: &mut Harness<'static, LumapApp>, what: &str, words: &str, there: bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while h.query_by_label_contains(words).is_some() != there {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

#[test]
fn a_slow_look_is_named_in_the_editor_and_live_until_it_is_quick_again() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(h.query_by_label_contains("slow here").is_none());

    // The demo's bars, on a wall already, drawn by something heavy.
    let takes = Arc::new(AtomicU64::new(120));
    h.state_mut()
        .editor
        .sources
        .insert("bars".into(), Box::new(Takes(Arc::clone(&takes))));
    until(&mut h, "never named", "bars is slow here", true);

    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label_contains("bars is slow here").is_some());
    assert!(
        h.query_by_label_contains("· Smooth ·").is_none(),
        "a wall with a stuttering look is not smooth"
    );

    takes.store(0, Ordering::Relaxed);
    until(&mut h, "still named", "bars is slow here", false);
    assert!(h.query_by_label_contains("· Smooth ·").is_some());
}
