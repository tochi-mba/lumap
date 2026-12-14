//! A frame-budget guard: building the demo show's draw lists must stay far inside a frame.
//!
//! Every projector window rebuilds its scene every frame, so a change that makes
//! `Scene::build_with` many times slower drops the show's frame rate on the wall. This builds
//! the demo project's scene for each output a few hundred times and fails only on a gross
//! regression: the budget is an average of 50 ms a build, where a debug build of the demo on a
//! slow, shared CI runner (with coverage instrumentation) is expected to take well under
//! 2.5 ms. Twenty times that margin keeps the test from ever flaking on a busy machine.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use lumap_core::project::demo_project;
use lumap_render::scene::{MaskCache, Scene, DEFAULT_MESH_DENSITY};
use lumap_sources::SourceSet;
use std::path::Path;
use std::time::{Duration, Instant};

/// How many times each output's scene is built.
const BUILDS: u32 = 300;
/// The most one build may take on average before the test fails.
const BUDGET_PER_BUILD: Duration = Duration::from_millis(50);

#[test]
fn building_the_demo_scene_stays_far_inside_a_frame() {
    let project = demo_project();
    let (mut sources, _) = SourceSet::open(&project, Path::new("."));
    sources.poll_at(0.5);
    let mut cache = MaskCache::default();
    let mut builds = 0u32;
    let mut draws = 0usize;
    let start = Instant::now();
    for _ in 0..BUILDS {
        for output in &project.outputs {
            let scene = Scene::build_with(
                &project,
                &output.id,
                &sources,
                DEFAULT_MESH_DENSITY,
                &mut cache,
                true,
            )
            .unwrap();
            draws += scene.draws.len();
            builds += 1;
        }
    }
    let spent = start.elapsed();
    assert!(builds > 0, "the demo project has no outputs");
    assert!(draws > 0, "the demo project's scenes drew nothing");
    let average = spent / builds;
    eprintln!("{builds} scene builds in {spent:?}: {average:?} each");
    assert!(
        average < BUDGET_PER_BUILD,
        "building the demo scene took {average:?} on average, over the {BUDGET_PER_BUILD:?} \
         budget: something made Scene::build_with much slower"
    );
}
