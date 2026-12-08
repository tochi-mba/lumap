//! Room views: a show designed on the camera's picture of the room, drawn by each projector
//! through its scan.
//!
//! The golden case `tests/golden/cases/room-view.lumap.toml` draws through the made-up scan in
//! `tests/golden/room-scan/`, which `write_room_scan` makes (run it with `--ignored` after
//! changing [`room`]).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use lumap_core::project::{Project, Source, SourceKind};
use lumap_render::room::{self, RoomScan};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::Gray;
use std::path::{Path, PathBuf};

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden")
}

/// Camera picture size of the made-up scan.
const CAM: (u32, u32) = (160, 90);
/// Projector size of the made-up scan.
const PROJ: (u32, u32) = (256, 144);
/// The box standing in front of the wall, in camera pixels: x, y ranges.
const BOX: (std::ops::Range<u32>, std::ops::Range<u32>) = (60..100, 30..65);
/// How far right of the wall behind it the projector lights the box, in projector pixels.
const PARALLAX: f64 = 32.0;

/// A camera looking at a wall a little askew, with a box in front of it. The projector lights
/// the box right of where it would light the wall behind, so the wall just right of the box
/// is in the box's shadow (the camera sees it, but it reads nothing) and the wall just left of
/// it is hidden from the camera (its projector pixels are seen nowhere).
fn room() -> (Correspondence, Gray) {
    let proj = (0..CAM.1)
        .flat_map(|y| (0..CAM.0).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let on_box = BOX.0.contains(&x) && BOX.1.contains(&y);
            let shift = if on_box { PARALLAX } else { 0.0 };
            let wall = |fx: f64| 14.0 + 1.42 * fx + 0.06 * fy;
            let px = wall(fx) + shift;
            let py = 6.0 + 1.44 * fy + 0.03 * fx;
            // The wall the box hides from the projector: the camera sees it, unlit.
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
    // The room with the projector dark: a dim wall, the box's lighter face, a picture frame.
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
#[ignore = "writes the golden room scan; run after changing room()"]
fn write_room_scan() {
    let (corr, black) = room();
    let dir = golden_dir().join("room-scan");
    std::fs::create_dir_all(&dir).unwrap();
    let map: image::ImageBuffer<image::Rgba<u16>, Vec<u16>> =
        image::ImageBuffer::from_raw(CAM.0, CAM.1, corr.to_rgba16()).unwrap();
    map.save(dir.join("cam2proj.png")).unwrap();
    image::GrayImage::from_raw(CAM.0, CAM.1, black.data)
        .unwrap()
        .save(dir.join("black.png"))
        .unwrap();
    std::fs::write(
        dir.join("scan.toml"),
        format!(
            "# A made-up scan for the room-view golden case (crates/lumap-render/tests/room.rs).\n\
             camera = \"made up\"\nprojector_size = [{}, {}]\ncamera_size = [{}, {}]\n\
             valid_fraction = 1.0\ncoverage = 0.9\nmean_contrast = 120.0\ntaken = 0\n",
            PROJ.0, PROJ.1, CAM.0, CAM.1
        ),
    )
    .unwrap();
    eprintln!("wrote {}", dir.display());
}

#[test]
fn the_golden_scan_is_the_one_room_makes() {
    let (corr, black) = room();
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

/// A show with one projector, `scan` beside it, and a room view of a white light on it.
fn show(scan: Option<&str>) -> Project {
    let scan = scan.map_or(String::new(), |s| {
        format!(
            "scan = \"{s}\"
"
        )
    });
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
{scan}         [[surfaces]]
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
    let (scans, warnings) = room::load_scans(project, &golden_dir());
    let stepped = room::attach(project, &scans, &mut sources);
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
    // Without a scan there is nothing to draw through.
    let (none, scene) = lit(&show(None));
    assert_eq!(none, 0);
    assert!(scene.draws.is_empty());
    let (_, warnings) = room::load_scans(&show(Some("no-such-scan")), &golden_dir());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    // A show with no room view reads no scans.
    let mut plain = show(Some("room-scan"));
    plain.surfaces.clear();
    plain.sources.retain(|s| s.id == "white");
    assert!(!room::wanted(&plain));
    assert!(room::load_scans(&plain, &golden_dir()).0.is_empty());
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
    assert_eq!(
        sources.frame("edges").map(|f| f.width),
        Some(16),
        "a stand-in until the scan is read"
    );
    let (scans, _) = room::load_scans(&p, &golden_dir());
    room::attach(&p, &scans, &mut sources);
    sources.poll();
    let f = sources.frame("edges").unwrap();
    assert_eq!((f.width, f.height), CAM);
    // The box's left side is an edge; the middle of its face is not.
    let on = (58..63).map(|x| f.pixel(x, 47)[3]).max().unwrap();
    assert!(on > 150, "{on}");
    assert_eq!(f.pixel(80, 47)[3], 0);
    assert_eq!(f.pixel(80, 47)[1], 0);
}
