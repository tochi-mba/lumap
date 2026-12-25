//! The relief picture of a finished scan: every reading's depth by the room's one two-view
//! rule (`ReliefMap`), grey by how far it stands off the main wall, carried into the
//! projector's picture so it lies over the photo of the results. A door, a frame or a box face
//! is one even tone; misreads and unread pixels stay clear.

use super::super::super::scan::ScanData;
use lumap_vision::Rgba;

/// The toggle's label in the results.
pub const GREY_BY_DEPTH: &str = "Grey by depth";

/// The relief picture `across` pixels wide in the projector's shape. `None` when the scan has
/// no two-view rule (a flat room, a camera at the projector, or an older scan).
pub fn in_projector(scan: &ScanData, across: u32) -> Option<Rgba> {
    let grey = scan.relief_picture()?;
    let (pw, ph) = (scan.map.proj_w.max(1), scan.map.proj_h.max(1));
    let width = across.clamp(1, pw);
    let height = (u64::from(width) * u64::from(ph) / u64::from(pw)).max(1) as u32;
    let (mut out, mut any) = (Rgba::new(width, height), false);
    for y in 0..height {
        for x in 0..width {
            let px = (u64::from(x) * u64::from(pw) / u64::from(width)) as u32;
            let py = (u64::from(y) * u64::from(ph) / u64::from(height)) as u32;
            let Some(cam) = scan.map.get(px, py) else {
                continue;
            };
            if cam.x < 0.0 || cam.y < 0.0 {
                continue;
            }
            let (cx, cy) = (cam.x as u32, cam.y as u32);
            if cx >= grey.width || cy >= grey.height {
                continue;
            }
            let v = grey.get(cx, cy);
            if v > 0 {
                out.set(x, y, [v, v, v, 255]);
                any = true;
            }
        }
    }
    any.then_some(out)
}
