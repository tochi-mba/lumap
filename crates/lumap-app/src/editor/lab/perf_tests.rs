//! `/lab/state.perf`: the 50th, 95th and 99th percentile of the editor's recent frame times.

#![allow(clippy::unwrap_used)]

use crate::editor::Editor;
use lumap_core::project::demo_project;
use std::time::{Duration, Instant};

#[test]
fn the_lab_state_says_how_long_recent_frames_took() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let state = super::images::state(&mut app);
    assert!(state["perf"].is_null(), "no frame yet: {}", state["perf"]);

    let mut at = Instant::now();
    app.pace.begin(at, false);
    for _ in 0..20 {
        at += Duration::from_millis(10);
        app.pace.begin(at, false);
    }
    at += Duration::from_millis(50);
    app.pace.begin(at, false);
    let perf = &super::images::state(&mut app)["perf"];
    assert_eq!(perf["frames"], 21);
    let ms = |key: &str| perf[key].as_f64().unwrap();
    assert!((ms("p50_ms") - 10.0).abs() < 0.01, "{perf}");
    // One frame in 21 took 50 ms: by nearest rank the 95th percentile is the 20th of the 21
    // (still 10 ms) and the 99th is the 21st, the slow one.
    assert!((ms("p95_ms") - 10.0).abs() < 0.01, "{perf}");
    assert!((ms("p99_ms") - 50.0).abs() < 0.01, "{perf}");
}
