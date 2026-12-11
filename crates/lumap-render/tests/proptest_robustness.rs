//! Property-based & fuzz robustness tests for `lumap-render` scene building and CPU rendering.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, Source, SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use proptest::prelude::*;
use std::path::Path;
use std::time::Instant;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn software_renderer_handles_extreme_quads_and_stays_under_frame_budget(
        x0 in -0.5_f64..1.5_f64,
        y0 in -0.5_f64..1.5_f64,
        x1 in -0.5_f64..1.5_f64,
        y1 in -0.5_f64..1.5_f64,
        opacity in -0.5_f64..2.0_f64,
        level in -0.5_f64..2.0_f64,
    ) {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "s".into(),
            kind: SourceKind::Solid { color: [0.3, 0.7, 0.9, 1.0] },
        });
        let tmpl = p.surfaces.remove(0);
        let out_id = p.outputs[0].id.clone();
        p.surfaces.clear();
        p.surfaces.push(Surface {
            id: "surf".into(),
            output: out_id.clone(),
            source: "s".into(),
            opacity: opacity.clamp(0.0, 1.0),
            level: level.clamp(0.0, 1.0),
            warp: WarpKind::Quad(Quad {
                corners: [
                    Vec2::new(x0, y0),
                    Vec2::new(x1, y0),
                    Vec2::new(x1, y1),
                    Vec2::new(x0, y1),
                ],
            }),
            ..tmpl
        });

        let (mut sources, _) = SourceSet::open(&p, Path::new("."));
        sources.poll_at(0.5);
        if let Ok(scene) = Scene::build(&p, &out_id, &sources, DEFAULT_MESH_DENSITY) {
            let start = Instant::now();
            let img = software::render_at(&scene, 160, 90);
            assert_eq!(img.dimensions(), (160, 90));
            assert_eq!(img.as_raw().len(), 160 * 90 * 4);
            assert!(start.elapsed().as_secs_f64() < 0.5);
        }
    }
}
