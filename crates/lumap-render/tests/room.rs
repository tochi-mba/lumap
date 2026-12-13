//! Room views inside `lumap-render`: attaching pre-built [`ScanMesh`] room-view meshes and
//! room-edge textures without coupling `lumap-render` to vision or TOML parsing. (End-to-end
//! `room-scan` loading and golden comparison live in `lumap-session/tests/room_golden.rs`.)

#![allow(clippy::unwrap_used, clippy::expect_used)]

use lumap_core::geom::Vec2;
use lumap_core::optics::{EdgeImage, ScanMesh};
use lumap_core::project::{Project, Source, SourceKind};
use lumap_core::warp::{Quad, Warp};
use lumap_render::room;
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use std::collections::HashMap;

const CAM: (u32, u32) = (32, 18);
const PROJ: (u32, u32) = (64, 36);

fn show() -> Project {
    let p = Project::from_toml(&format!(
        "schema_version = 2
[[sources]]
id = \"white\"
kind = \"solid\"
color = [1.0, 1.0, 1.0, 1.0]
[[sources]]
id = \"room\"
kind = \"room_view\"
content = \"white\"
[[outputs]]
id = \"main\"
width = {}
height = {}
[[surfaces]]
id = \"on-room\"
output = \"main\"
source = \"room\"
",
        PROJ.0, PROJ.1
    ))
    .unwrap();
    assert!(p.is_valid(), "{:?}", p.validate());
    p
}

fn synthetic_scan_mesh() -> ScanMesh {
    let half = Quad {
        corners: [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.6, 0.1),
            Vec2::new(0.6, 0.9),
            Vec2::new(0.1, 0.9),
        ],
    };
    let mut edges = vec![0u8; (CAM.0 * CAM.1) as usize];
    for y in 0..CAM.1 {
        edges[(y * CAM.0 + 4) as usize] = 220;
    }
    ScanMesh {
        mesh: half.tessellate(2).unwrap(),
        stepped: 3,
        edges: Some(EdgeImage {
            width: CAM.0,
            height: CAM.1,
            data: edges,
        }),
    }
}

#[test]
fn attach_wires_pre_built_room_mesh_and_edges_into_sources() {
    let mut p = show();
    assert!(room::wanted(&p));
    p.sources.push(Source {
        id: "edges".into(),
        kind: SourceKind::RoomEdges {
            projector: "main".into(),
            color: [1.0, 0.0, 0.0, 1.0],
            speed: 1.0,
        },
    });

    let (mut sources, errs) = SourceSet::open(&p, std::path::Path::new("."));
    assert!(errs.is_empty(), "{errs:?}");
    sources.poll();
    assert_eq!(sources.frame("edges").map(|f| f.width), Some(16));

    let mut scans = HashMap::new();
    scans.insert("main".to_string(), synthetic_scan_mesh());
    let stepped = room::attach(&p, &scans, &mut sources);
    assert_eq!(stepped.get("main"), Some(&3));
    sources.poll();

    let scene = Scene::build(&p, "main", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let image = software::render_at(&scene, PROJ.0, PROJ.1);
    let lit = image.pixels().filter(|px| px.0[0] > 128).count();
    let total = (PROJ.0 * PROJ.1) as usize;
    assert!(lit > 0 && lit < total, "{lit} of {total}");

    let f = sources.frame("edges").unwrap();
    assert_eq!((f.width, f.height), CAM);
    assert!(f.pixel(4, 9)[3] > 150);
    assert_eq!(f.pixel(15, 9)[3], 0);

    let mut plain = show();
    plain.surfaces.clear();
    plain.sources.retain(|s| s.id == "white");
    assert!(!room::wanted(&plain));
}
