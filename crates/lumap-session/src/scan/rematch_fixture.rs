//! A flat wall with things on it, scanned by a camera that stands still, for headless tests of
//! scanning a room again: the projector can have moved between two scans, and things can have
//! gone, come or been moved.

use super::ScanData;
use crate::scan::store::room_model_io::{scan_id, RoomState};
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::room_model::{build_model, CandidateFace};
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// The projector's size, in pixels.
pub const PROJECTOR: (u32, u32) = (320, 180);
/// The camera's size: one of its pixels is two of the projector's.
const CAMERA: (u32, u32) = (160, 90);

/// One thing on the wall.
#[derive(Debug, Clone, Copy)]
pub struct Thing {
    /// What the scan calls it.
    pub name: &'static str,
    /// What kind of thing it is.
    pub kind: &'static str,
    /// Its left, top, right and bottom in camera pixels.
    pub at: [f64; 4],
    /// Its colour.
    pub colour: [u8; 3],
}

impl Thing {
    /// Its corners in the picture of a projector that moved by `moved` projector pixels, 0 to 1.
    #[must_use]
    pub fn corners(&self, moved: Vec2) -> [Vec2; 4] {
        let [l, t, r, b] = self.at;
        let (w, h) = (f64::from(PROJECTOR.0), f64::from(PROJECTOR.1));
        [(l, t), (r, t), (r, b), (l, b)]
            .map(|(x, y)| Vec2::new((x * 2.0 + moved.x) / w, (y * 2.0 + moved.y) / h))
    }
}

/// The scan of a wall with `things` on it, by a projector that moved by `moved` projector pixels,
/// kept in `folder`.
#[must_use]
pub fn wall_scan(projector: &str, folder: PathBuf, things: &[Thing], moved: Vec2) -> ScanData {
    let ((cw, ch), (pw, ph)) = (CAMERA, PROJECTOR);
    let mut photo = Rgba::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let on = things.iter().find(|t| {
                let (x, y) = (f64::from(x), f64::from(y));
                (t.at[0]..t.at[2]).contains(&x) && (t.at[1]..t.at[3]).contains(&y)
            });
            // Plaster: a grain that is the same in every photo of the wall.
            let grain = (x.wrapping_mul(7919) ^ y.wrapping_mul(6007)).wrapping_mul(31) % 41;
            let [r, g, b] = on.map_or([120, 118, 112], |t| t.colour);
            let shade = |v: u8| v.saturating_add(grain as u8);
            photo.set(x, y, [shade(r), shade(g), shade(b), 255]);
        }
    }
    let proj = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| (f64::from(x) + 0.5, f64::from(y) + 0.5)))
        .map(|(x, y)| {
            let p = Vec2::new(x * 2.0 + moved.x, y * 2.0 + moved.y);
            let lit = (0.0..f64::from(pw)).contains(&p.x) && (0.0..f64::from(ph)).contains(&p.y);
            if lit {
                [p.x as f32, p.y as f32]
            } else {
                [f32::NAN; 2]
            }
        })
        .collect();
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj,
        confidence: vec![255; (cw * ch) as usize],
        band: Vec::new(),
    };
    let mut scan = ScanData::build(
        projector,
        folder,
        "Test camera",
        corr,
        Gray::from_rgba(&photo),
        Gray::new(cw, ch),
        &photo,
        &lumap_vision::graycode::ScanStats::default(),
    );
    let faces = things.iter().map(|t| CandidateFace {
        id: None,
        outline: t
            .corners(moved)
            .map(|c| Vec2::new(c.x * f64::from(pw), c.y * f64::from(ph)))
            .to_vec(),
        curve: None,
        kind: t.kind.into(),
        name: t.name.into(),
        name_from: "finder".into(),
        size: None,
        sure: 0.9,
        plane_fit: None,
        edge_hints: Vec::new(),
    });
    let model = build_model(&scan_id(projector, &scan.stats), None, faces.collect());
    scan.room = OnceLock::from(Mutex::new(RoomState {
        model,
        notice: None,
    }));
    scan
}
