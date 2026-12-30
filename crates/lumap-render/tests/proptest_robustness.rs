//! Property-based & robustness tests for `lumap-render` scene building, CPU oracle, and GPU parity.
#![allow(clippy::print_stderr)]

use lumap_core::geom::{HomographyError, Vec2};
use lumap_core::project::{demo_project, Project, Source, SourceKind, Surface, TestPattern};
use lumap_core::warp::{Quad, Warp, WarpKind};
use lumap_render::compare::{diff, Thresholds};
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use proptest::prelude::*;
use proptest::test_runner::TestRunner;
use std::path::Path;
use std::time::Instant;

const RENDER_W: u32 = 160;
const RENDER_H: u32 = 90;
const RAW_BYTES: usize = (RENDER_W * RENDER_H * 4) as usize;

#[derive(Debug, Clone, Copy)]
struct QuadCase {
    corners: [Vec2; 4],
    opacity: f64,
    level: f64,
}

#[derive(Debug, Default)]
struct RunStats {
    compared: usize,
    skipped_no_homography: usize,
    invisible: usize,
}

/// `LUMAP_REQUIRE_GPU` turns a missing adapter into a failure; an empty value counts as unset.
fn require_gpu() -> bool {
    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty())
}

fn gpu_renderer() -> Option<GpuRenderer> {
    match GpuContext::headless() {
        Ok(ctx) => Some(GpuRenderer::new(ctx.device, ctx.queue)),
        Err(e) => {
            let said = format!("no adapter: parity not proved here ({e})");
            assert!(!require_gpu(), "LUMAP_REQUIRE_GPU is set but: {said}");
            eprintln!("{said}");
            None
        }
    }
}

/// Explains why four corners genuinely have no finite unit-square homography warp, or returns
/// `None` when a valid homography warp exists and building it must succeed.
fn no_homography_reason(quad: &Quad) -> Option<&'static str> {
    let q = quad.corners;
    if !q.iter().all(|p| p.is_finite()) {
        return Some("non-finite corner");
    }
    for i in 0..4 {
        for j in (i + 1)..4 {
            if q[i].distance(q[j]) < 1e-9 {
                return Some("coincident corners");
            }
        }
    }
    let area = |a: Vec2, b: Vec2, c: Vec2| (b - a).cross(c - a);
    let triples = [
        (q[0], q[1], q[2]),
        (q[1], q[2], q[3]),
        (q[2], q[3], q[0]),
        (q[3], q[0], q[1]),
    ];
    if triples.iter().any(|&(a, b, c)| area(a, b, c).abs() < 1e-12) {
        return Some("collinear triple of corners");
    }
    let mut has_pos = false;
    let mut has_neg = false;
    for i in 0..4 {
        let (a, b, c) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]);
        let turn = (b - a).cross(c - b);
        if turn > 0.0 {
            has_pos = true;
        } else if turn < 0.0 {
            has_neg = true;
        }
    }
    if has_pos && has_neg {
        return Some("concave or self-intersecting corners (no finite unit-square homography)");
    }
    match quad.homography() {
        Ok(_) => None,
        Err(HomographyError::NonFinite) => Some("non-finite corner"),
        Err(HomographyError::Degenerate) => {
            Some("singular homography (degenerate corner configuration)")
        }
    }
}

struct Fixture {
    project: Project,
    template: Surface,
    out_id: String,
    sources: SourceSet,
}

impl Fixture {
    fn new() -> Self {
        let mut project = demo_project();
        project.sources.clear();
        project.sources.push(Source {
            id: "ramp".into(),
            kind: SourceKind::TestPattern {
                pattern: TestPattern::Ramp,
            },
        });
        let template = project.surfaces.remove(0);
        let out_id = project.outputs[0].id.clone();
        project.surfaces.clear();
        let (mut sources, errors) = SourceSet::open(&project, Path::new("."));
        assert!(errors.is_empty(), "fixture source errors: {errors:?}");
        sources.poll_at(0.5);
        Self {
            project,
            template,
            out_id,
            sources,
        }
    }

    fn build_scene(&mut self, case: QuadCase) -> Result<Scene, lumap_render::scene::SceneError> {
        self.project.surfaces.clear();
        self.project.surfaces.push(Surface {
            id: "surf".into(),
            output: self.out_id.clone(),
            source: "ramp".into(),
            visible: true,
            opacity: case.opacity.clamp(0.0, 1.0),
            level: case.level.clamp(0.0, 1.0),
            warp: WarpKind::Quad(Quad {
                corners: case.corners,
            }),
            ..self.template.clone()
        });
        Scene::build(
            &self.project,
            &self.out_id,
            &self.sources,
            DEFAULT_MESH_DENSITY,
        )
    }
}

fn check_quad_case(
    fixture: &mut Fixture,
    gpu: Option<&mut GpuRenderer>,
    case: QuadCase,
    stats: &mut RunStats,
) -> Result<(), TestCaseError> {
    let quad = Quad {
        corners: case.corners,
    };
    let warp_result = WarpKind::Quad(quad).tessellate(DEFAULT_MESH_DENSITY);
    let scene_result = fixture.build_scene(case);

    if let Err(warp_err) = warp_result {
        return match no_homography_reason(&quad) {
            Some(reason) => {
                stats.skipped_no_homography += 1;
                eprintln!(
                    "skipping warp with no homography ({reason}): {:?} ({warp_err})",
                    quad.corners
                );
                Ok(())
            }
            None => Err(TestCaseError::fail(format!(
                "quad {:?} has a homography, yet its warp could not be built: {warp_err}",
                quad.corners
            ))),
        };
    }

    let scene = scene_result.map_err(|err| {
        TestCaseError::fail(format!(
            "Scene::build failed for valid quad {:?}: {err}",
            quad.corners
        ))
    })?;

    let opacity = case.opacity.clamp(0.0, 1.0);
    if opacity > 0.0 {
        if !scene.draws.iter().any(|d| d.id == "surf") {
            return Err(TestCaseError::fail(format!(
                "Scene::build dropped valid quad {:?} (opacity {opacity})",
                quad.corners
            )));
        }
    } else {
        stats.invisible += 1;
    }

    let start = Instant::now();
    let oracle = software::render_at(&scene, RENDER_W, RENDER_H);
    let elapsed = start.elapsed().as_secs_f64();
    if oracle.dimensions() != (RENDER_W, RENDER_H) || oracle.as_raw().len() != RAW_BYTES {
        return Err(TestCaseError::fail(format!(
            "unexpected oracle image size {:?} ({} bytes) for {:?}",
            oracle.dimensions(),
            oracle.as_raw().len(),
            quad.corners
        )));
    }
    if elapsed >= 0.5 {
        return Err(TestCaseError::fail(format!(
            "software render exceeded 0.5s budget ({elapsed:.3}s) for {:?}",
            quad.corners
        )));
    }

    if let Some(renderer) = gpu {
        let actual = renderer
            .render_to_image(&scene, RENDER_W, RENDER_H)
            .map_err(|err| {
                TestCaseError::fail(format!(
                    "GPU render failed for quad {:?}: {err}",
                    quad.corners
                ))
            })?;
        let d = diff(&oracle, &actual, Thresholds::GPU.tolerance).ok_or_else(|| {
            TestCaseError::fail(format!(
                "GPU image dimensions {:?} != oracle {:?} for quad {:?}",
                actual.dimensions(),
                oracle.dimensions(),
                quad.corners
            ))
        })?;
        if !Thresholds::GPU.accepts(&d) {
            return Err(TestCaseError::fail(format!(
                "GPU/software mismatch for quad {:?} (opacity {opacity}, level {}): {d:?}",
                quad.corners,
                case.level.clamp(0.0, 1.0)
            )));
        }
    }

    stats.compared += 1;
    Ok(())
}

fn free_corner_strategy() -> impl Strategy<Value = QuadCase> {
    let corner = || (-0.5_f64..1.5_f64, -0.5_f64..1.5_f64);
    (
        corner(),
        corner(),
        corner(),
        corner(),
        -0.5_f64..2.0_f64,
        -0.5_f64..2.0_f64,
    )
        .prop_map(|(p0, p1, p2, p3, opacity, level)| QuadCase {
            corners: [
                Vec2::new(p0.0, p0.1),
                Vec2::new(p1.0, p1.1),
                Vec2::new(p2.0, p2.1),
                Vec2::new(p3.0, p3.1),
            ],
            opacity,
            level,
        })
}

fn deterministic_convex_cases() -> Vec<QuadCase> {
    vec![
        // Tilted perspective quad (CCW).
        QuadCase {
            corners: [
                Vec2::new(0.08, 0.14),
                Vec2::new(0.92, 0.05),
                Vec2::new(0.84, 0.94),
                Vec2::new(0.18, 0.78),
            ],
            opacity: 1.0,
            level: 1.0,
        },
        // Mirrored quad (CW winding).
        QuadCase {
            corners: [
                Vec2::new(0.9, 0.12),
                Vec2::new(0.1, 0.2),
                Vec2::new(0.16, 0.88),
                Vec2::new(0.86, 0.82),
            ],
            opacity: 0.85,
            level: 0.9,
        },
        // Overflowing beyond output bounds.
        QuadCase {
            corners: [
                Vec2::new(-0.4, -0.2),
                Vec2::new(1.35, 0.1),
                Vec2::new(1.2, 1.4),
                Vec2::new(-0.3, 1.15),
            ],
            opacity: 0.75,
            level: 0.8,
        },
        // Steep perspective trapezoid.
        QuadCase {
            corners: [
                Vec2::new(0.35, 0.08),
                Vec2::new(0.65, 0.1),
                Vec2::new(0.95, 0.95),
                Vec2::new(0.05, 0.92),
            ],
            opacity: 1.0,
            level: 0.65,
        },
    ]
}

#[test]
fn software_and_gpu_match_across_four_free_corners() {
    let mut fixture = Fixture::new();
    let mut gpu = gpu_renderer();
    let mut stats = RunStats::default();

    for case in deterministic_convex_cases() {
        if let Err(err) = check_quad_case(&mut fixture, gpu.as_mut(), case, &mut stats) {
            panic!("deterministic four-corner check failed: {err}");
        }
    }

    let state = std::cell::RefCell::new((fixture, gpu, stats));
    let mut runner = TestRunner::new(ProptestConfig::with_cases(48));
    let result = runner.run(&free_corner_strategy(), |case| {
        let (fixture, gpu, stats) = &mut *state.borrow_mut();
        check_quad_case(fixture, gpu.as_mut(), case, stats)
    });
    let (_, gpu, stats) = state.into_inner();
    assert!(
        result.is_ok(),
        "four-corner property test failed: {:?}",
        result.err()
    );
    assert!(
        stats.compared > 0,
        "expected at least one buildable four-corner quad"
    );
    eprintln!(
        "four-corner parity: {} compared (gpu={}), {} skipped without homography, {} invisible",
        stats.compared,
        gpu.is_some(),
        stats.skipped_no_homography,
        stats.invisible
    );
}

#[test]
fn homography_less_corners_are_classified_honestly() {
    let cases = [
        (
            "coincident",
            [
                Vec2::new(0.2, 0.2),
                Vec2::new(0.2, 0.2),
                Vec2::new(0.8, 0.8),
                Vec2::new(0.2, 0.8),
            ],
        ),
        (
            "collinear",
            [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.4, 0.4),
                Vec2::new(0.8, 0.8),
                Vec2::new(0.2, 0.9),
            ],
        ),
        (
            "concave dart",
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.2, 0.2),
                Vec2::new(0.0, 1.0),
            ],
        ),
        (
            "bow-tie",
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
            ],
        ),
        (
            "non-finite",
            [
                Vec2::new(f64::NAN, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        ),
    ];
    for (name, corners) in cases {
        let quad = Quad { corners };
        assert!(
            quad.tessellate(DEFAULT_MESH_DENSITY).is_err(),
            "{name} should fail tessellation"
        );
        let reason = no_homography_reason(&quad);
        assert!(
            reason.is_some(),
            "{name} should be classified as homography-less"
        );
        eprintln!("{name}: {:?}", reason.unwrap_or("unknown"));
    }

    let valid = Quad {
        corners: [
            Vec2::new(0.1, 0.15),
            Vec2::new(0.9, 0.05),
            Vec2::new(0.85, 0.9),
            Vec2::new(0.15, 0.82),
        ],
    };
    assert!(valid.tessellate(DEFAULT_MESH_DENSITY).is_ok());
    assert_eq!(no_homography_reason(&valid), None);
}
