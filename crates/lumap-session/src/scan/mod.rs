//! Scanning the room. Each projector in turn shows Gray-code stripes while the camera watches;
//! decoding the photos tells lumap where every projector pixel lands on the wall. From that come
//! the projector's-eye photo under the Map canvas, the surfaces lumap finds, corners that snap
//! to real edges, measured edge blends, and re-alignment after a projector is bumped.
//!
//! A scan runs as a small state machine ticked once per frame: show a pattern, wait for the
//! camera to see it and settle, take the median of a few frames, move on. Decoding and the
//! analysis afterwards run on worker threads, so the editor never waits.

pub mod beacon;
#[cfg(test)]
mod before;
pub mod data;
pub mod detail;
pub mod extra_cams;
pub mod eyes;
pub mod multicam;
pub mod placement;
pub mod preview;
pub mod reorient;
pub mod reveal;
pub mod room3d;
mod room_edges;
pub mod session;
mod store;
pub mod surface;
pub mod sync;
pub mod text_bands;
pub mod times;
pub mod walkaround_store;
pub use lumap_vision::walkaround;

pub use data::{CloseupNote, Coarse, ScanData, ScanInfo, ScanStore, Trouble, TURNED};
pub use session::careful::Care;
pub use session::story::{Pair, Stage, AIM_HOLD};
pub use session::{DriftReport, Kind, Phase, Progress, ScanSession, CAMERA_MOVED};

/// Where a show's scans live: `<show>.scan/` beside the project file, or a temporary folder for
/// a show that has not been saved yet (moved beside it on the first save).
pub fn scan_root(project: Option<&std::path::Path>) -> std::path::PathBuf {
    match project {
        Some(p) => {
            let stem = p.file_name().and_then(|n| n.to_str()).map_or("show", |n| {
                n.trim_end_matches(".toml").trim_end_matches(".lumap")
            });
            p.with_file_name(format!("{stem}.scan"))
        }
        None => std::env::temp_dir()
            .join("lumap-scans")
            .join(format!("unsaved-{}", std::process::id())),
    }
}

/// Synthetic leaning-projector scan helper shared by unit and integration tests across crates.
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
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn scans_live_beside_the_show_or_in_a_temporary_folder() {
        let root = scan_root(Some(Path::new("/shows/gala.lumap.toml")));
        assert!(root.ends_with("gala.scan"), "{}", root.display());
        let unsaved = scan_root(None);
        assert!(unsaved.to_string_lossy().contains("lumap-scans"));
    }
}
