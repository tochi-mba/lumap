//! Room views end-to-end: reading `room-scan/`, attaching meshes & room edges via
//! `lumap-session::room_scan`, and verifying software + GPU golden parity for `room-view`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use lumap_core::project::{Project, Source, SourceKind};
use lumap_render::compare::{diff, Thresholds};
use lumap_render::gpu::{GpuContext, GpuRenderer};
use lumap_render::room;
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_session::room_scan::{self, RoomScan};
use lumap_sources::SourceSet;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::Gray;
use std::path::{Path, PathBuf};

fn require_gpu() -> bool {
    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty())
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden")
}

const CAM: (u32, u32) = (160, 90);
const PROJ: (u32, u32) = (256, 144);
const GOLDEN_W: u32 = 256;
const GOLDEN_H: u32 = 144;
const BOX: (std::ops::Range<u32>, std::ops::Range<u32>) = (60..100, 30..65);
const PARALLAX: f64 = 32.0;

fn synthetic_room() -> (Correspondence, Gray) {
    let proj = (0..CAM.1)
        .flat_map(|y| (0..CAM.0).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let on_box = BOX.0.contains(&x) && BOX.1.contains(&y);
            let shift = if on_box { PARALLAX } else { 0.0 };
            let wall = |fx: f64| 14.0 + 1.42 * fx + 0.06 * fy;
            let px = wall(fx) + shift;
            let py = 6.0 + 1.44 * fy + 0.03 * fx;
            let lit_on_box = wall(f64::from(BOX.0.start) + 0.5) + PARALLAX
                ..wall(f64::from(BOX.0.end) - 0.5) + PARALLAX;
            let shadow = !on_box && BOX.1.contains(&y) && lit_on_box.contains(&px);
            if shadow || px >= f64::from(PROJ.0) || py >= f64::from(PROJ.1) {
                [f32::NAN; 2]
            } else {
                [px as f32, py as f32]
            }
        })
        .collect();
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        proj,
        confidence: vec![220; (CAM.0 * CAM.1) as usize],
        band: Vec::new(),
    };
    let black = Gray::from_fn(CAM.0, CAM.1, |x, y| {
        let frame = (115..150).contains(&x)
            && (15..45).contains(&y)
            && !((118..147).contains(&x) && (18..42).contains(&y));
        if BOX.0.contains(&x) && BOX.1.contains(&y) {
            44
        } else if frame {
            34
        } else {
            12 + (y / 30) as u8
        }
    });
    (corr, black)
}

#[test]
fn the_golden_scan_is_the_one_room_makes() {
    let (corr, black) = synthetic_room();
    let saved = RoomScan::load(&golden_dir().join("room-scan")).unwrap();
    assert_eq!(saved.camera, CAM);
    assert_eq!(saved.black.data, black.data);
    let made = RoomScan::new(&corr, black);
    assert_eq!(saved.steps.size, made.steps.size);
    let share = lumap_vision::room_view::mesh(&saved.map, &saved.steps, CAM.0, CAM.1);
    assert!(share.stepped > 0, "the box's sides are steps: {share:?}");
    assert!(share.cells > 1000, "{share:?}");
    assert!(share.mesh.is_well_formed());
}

fn show(scan: Option<&str>) -> Project {
    let scan = scan.map_or(String::new(), |s| format!("scan = \"{s}\"\n"));
    let p = Project::from_toml(&format!(
        "schema_version = 1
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
{scan}[[surfaces]]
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

fn lit(project: &Project) -> (usize, Scene) {
    let (mut sources, errors) = SourceSet::open(project, &golden_dir());
    assert!(errors.is_empty(), "{errors:?}");
    let (scans, warnings) = room_scan::load_scans(project, &golden_dir());
    let stepped = room_scan::attach(project, &scans, &mut sources);
    assert!(warnings.is_empty() || scans.is_empty(), "{warnings:?}");
    sources.poll();
    let scene = Scene::build(project, "main", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let image = software::render_at(&scene, PROJ.0, PROJ.1);
    let n = image.pixels().filter(|p| p.0[0] > 128).count();
    eprintln!("stepped {stepped:?}");
    (n, scene)
}

#[test]
fn a_room_view_lights_what_the_camera_saw_and_leaves_the_steps_dark() {
    let (n, scene) = lit(&show(Some("room-scan")));
    let all = (PROJ.0 * PROJ.1) as usize;
    assert!(n > all / 2, "{n} of {all}");
    assert!(n < all, "the steps and what the camera missed stay dark");
    assert_eq!(scene.draws[0].source_id, "white", "drawn from its content");

    let (none, scene) = lit(&show(None));
    assert_eq!(none, 0);
    assert!(scene.draws.is_empty());

    let (_, warnings) = room_scan::load_scans(&show(Some("no-such-scan")), &golden_dir());
    assert_eq!(warnings.len(), 1, "{warnings:?}");

    let mut plain = show(Some("room-scan"));
    plain.surfaces.clear();
    plain.sources.retain(|s| s.id == "white");
    assert!(!room::wanted(&plain));
    assert!(room_scan::load_scans(&plain, &golden_dir()).0.is_empty());
}

#[test]
fn room_edges_come_from_the_dark_photo_of_their_projector() {
    let mut p = show(Some("room-scan"));
    p.sources.push(Source {
        id: "edges".into(),
        kind: SourceKind::RoomEdges {
            projector: "main".into(),
            color: [1.0, 0.0, 0.0, 1.0],
            speed: 1.0,
        },
    });
    let (mut sources, _) = SourceSet::open(&p, &golden_dir());
    sources.poll();
    assert_eq!(sources.frame("edges").map(|f| f.width), Some(16));
    let (scans, _) = room_scan::load_scans(&p, &golden_dir());
    room_scan::attach(&p, &scans, &mut sources);
    sources.poll();
    let f = sources.frame("edges").unwrap();
    assert_eq!((f.width, f.height), CAM);
    let on = (58..63).map(|x| f.pixel(x, 47)[3]).max().unwrap();
    assert!(on > 150, "{on}");
    assert_eq!(f.pixel(80, 47)[3], 0);
    assert_eq!(f.pixel(80, 47)[1], 0);
}

#[test]
fn room_view_golden_matches_software_and_gpu() {
    let case_path = golden_dir().join("cases/room-view.lumap.toml");
    let project = Project::load(&case_path).unwrap();
    assert!(project.is_valid(), "{:?}", project.validate());
    let (mut sources, errors) = SourceSet::open(&project, &golden_dir());
    assert!(errors.is_empty(), "{errors:?}");
    let (scans, warnings) = room_scan::load_scans(&project, &golden_dir().join("cases"));
    assert!(warnings.is_empty(), "{warnings:?}");
    room_scan::attach(&project, &scans, &mut sources);
    sources.poll();

    for out in &project.outputs {
        let scene = Scene::build(&project, &out.id, &sources, DEFAULT_MESH_DENSITY).unwrap();
        let golden = golden_dir().join(format!("room-view.{}.png", scene.output_id));
        let expected = image::open(&golden).unwrap().to_rgba8();
        let actual = software::render_at(&scene, GOLDEN_W, GOLDEN_H);
        let d = diff(&expected, &actual, Thresholds::EXACT.tolerance).unwrap();
        assert!(Thresholds::EXACT.accepts(&d), "{}: {d:?}", golden.display());

        match GpuContext::headless() {
            Ok(ctx) => {
                let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
                let gpu_img = gpu.render_to_image(&scene, GOLDEN_W, GOLDEN_H).unwrap();
                let gd = diff(&actual, &gpu_img, Thresholds::GPU.tolerance).unwrap();
                assert!(Thresholds::GPU.accepts(&gd), "gpu vs software: {gd:?}");
            }
            Err(e) => {
                assert!(!require_gpu(), "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping GPU comparison: {e}");
            }
        }
    }
}
