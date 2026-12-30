//! Scanning the room. Each projector in turn shows Gray-code stripes while the camera watches;
//! decoding the photos tells lumap where every projector pixel lands on the wall. From that come
//! the projector's-eye photo under the Map canvas, the surfaces lumap finds, corners that snap
//! to real edges, measured edge blends, and re-alignment after a projector is bumped.
//!
//! A scan runs as a small state machine ticked once per frame: show a pattern, wait for the
//! camera to see it and settle, take the median of a few frames, move on. Decoding and the
//! analysis afterwards run on worker threads, so the editor never waits.

pub mod beacon;
pub mod calib;
pub mod choose;
pub mod data;
pub mod detail;
pub mod extra_cams;
pub mod eyes;
pub mod fine_grid;
mod fits;
pub mod folders;
pub mod guard_spots;
pub mod home;
pub mod light;
pub mod map_room;
pub mod multicam;
pub(crate) mod names;
pub mod placement;
pub mod planes_job;
pub mod preview;
pub mod rematch;
pub mod reorient;
pub mod reveal;
pub mod rig;
pub mod room3d;
mod room_edges;
pub mod session;
mod store;
pub mod stream;
pub mod surface;
pub mod sync;
pub mod tag;
pub mod takes;
pub mod tape;
mod tape_writer;
pub mod text_bands;
pub mod times;
pub mod unused;
mod unused_back;
mod unused_names;
mod unused_removed;
pub mod walk_views;
pub mod walkaround_store;
pub mod wall_return_io;
mod whole;
pub use lumap_vision::walkaround;
pub(crate) use store::room_model_io::effective_valid_fraction;
pub use store::room_model_io::{load_room_model, save_room_model};

pub use data::{CloseupNote, Coarse, ScanData, ScanInfo, ScanStore, Trouble};
pub use light::ScanLight;
pub use reorient::Misfit;
pub use session::careful::Care;
pub use session::how_long;
pub use session::story::{Pair, RepeatReason, Stage, SuspectPair, AIM_HOLD};
pub use session::{DriftReport, Kind, Phase, Progress, Purpose, ScanSession, CAMERA_MOVED};
pub use whole::Way;

/// Where the scans of the show saved at `project` live: `<show>.scan/` beside its file. A show
/// never saved has a folder of its own (`Editor::scan_root`) until then.
pub fn scan_root(project: &std::path::Path) -> std::path::PathBuf {
    let stem = project
        .file_name()
        .and_then(|n| n.to_str())
        .map_or("show", |n| {
            n.trim_end_matches(".toml").trim_end_matches(".lumap")
        });
    project.with_file_name(format!("{stem}.scan"))
}

/// Synthetic leaning-projector scan helper shared by unit and integration tests across crates.
#[cfg(any(test, feature = "test-sandbox"))]
#[doc(hidden)]
#[allow(clippy::unwrap_used)]
pub fn leaning_scan(projector: &str) -> ScanData {
    use lumap_core::geom::{Homography, Vec2};
    let (cw, ch, pw, ph) = (160u32, 90u32, 320.0, 180.0);
    let in_camera = [
        Vec2::new(20.0, 15.0),
        Vec2::new(145.0, 6.0),
        Vec2::new(150.0, 85.0),
        Vec2::new(15.0, 70.0),
    ];
    let frame = [
        Vec2::new(0.0, 0.0),
        Vec2::new(pw, 0.0),
        Vec2::new(pw, ph),
        Vec2::new(0.0, ph),
    ];
    let to_projector = Homography::from_points(in_camera, frame).unwrap();
    let proj: Vec<[f32; 2]> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x), f64::from(y))))
        .map(|c| match to_projector.map(c) {
            Some(p) if (0.0..pw).contains(&p.x) && (0.0..ph).contains(&p.y) => {
                [p.x as f32, p.y as f32]
            }
            _ => [f32::NAN, f32::NAN],
        })
        .collect();
    let corr = lumap_vision::correspondence::Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw as u32,
        proj_h: ph as u32,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let grey = lumap_vision::Gray::from_fn(cw, ch, |_, _| 120);
    ScanData::build(
        projector,
        std::env::temp_dir().join("lumap-wall-tests"),
        "cam",
        corr,
        grey.clone(),
        lumap_vision::Gray::new(cw, ch),
        &lumap_vision::Rgba::from_gray(&grey),
        &lumap_vision::graycode::ScanStats::default(),
    )
}

/// A flat wall lit by a 640 by 360 projector, seen by a 720 by 420 camera well past the
/// projector's light (one camera pixel to a projector pixel, the light from camera x 40 and
/// y 30), for tests of the border of the light. Every camera pixel in the light reads, but in
/// the photo its outer `fringe` pixels are as dim as the unlit wall, the way the light fades at
/// its border through a phone's lens. With `box_at`, a pale box stands from that projector x to
/// the right of the picture and from projector y 22 down to the floor.
#[doc(hidden)]
#[must_use]
pub fn beam_wall(folder: std::path::PathBuf, fringe: u32, box_at: Option<u32>) -> ScanData {
    let (cw, ch, pw, ph, ox, oy) = (720u32, 420u32, 640u32, 360u32, 40u32, 30u32);
    let lit = |x: u32, y: u32| (ox..ox + pw).contains(&x) && (oy..oy + ph).contains(&y);
    let proj: Vec<[f32; 2]> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| (x, y)))
        .map(|(x, y)| {
            if lit(x, y) {
                [(x - ox) as f32 + 0.5, (y - oy) as f32 + 0.5]
            } else {
                [f32::NAN, f32::NAN]
            }
        })
        .collect();
    let corr = lumap_vision::correspondence::Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let grey = lumap_vision::Gray::from_fn(cw, ch, |x, y| {
        if !lit(x, y) {
            return 30;
        }
        let (px, py) = (x - ox, y - oy);
        let rim = px.min(py).min(pw - 1 - px).min(ph - 1 - py);
        if rim < fringe {
            30
        } else if box_at.is_some_and(|b| px >= b && py >= 22) {
            220
        } else {
            160
        }
    });
    ScanData::build(
        "left",
        folder,
        "cam",
        corr,
        grey.clone(),
        lumap_vision::Gray::from_fn(cw, ch, |_, _| 20),
        &lumap_vision::Rgba::from_gray(&grey),
        &lumap_vision::graycode::ScanStats::default(),
    )
}

/// A scan of a drawn room with real depth ([`lumap_vision::testroom`]), for tests and for the
/// pictures they draw.
#[doc(hidden)]
#[must_use]
pub fn drawn_scan(projector: &str, drawn: lumap_vision::testroom::DrawnScan) -> ScanData {
    let mut scan = ScanData::build(
        projector,
        std::env::temp_dir().join("lumap-drawn-room"),
        "cam",
        drawn.corr,
        drawn.white,
        drawn.black,
        &drawn.color,
        &lumap_vision::graycode::ScanStats::default(),
    );
    scan.set_sharp(drawn.sharp);
    scan
}

#[cfg(test)]
mod spot_copy_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn scans_live_beside_the_show() {
        let root = scan_root(Path::new("/shows/gala.lumap.toml"));
        assert!(root.ends_with("gala.scan"), "{}", root.display());
    }
}
#[cfg(test)]
mod turn_tests;
