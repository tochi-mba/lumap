//! Walkaround spots kept with the show's scans: `<show>.scan/walkaround/<spot>/` holds what the
//! camera saw from each spot (`white.png`, `black.png`), its map of the wall when it has one
//! (`cam2proj.png`) and the rest in `spot.toml`. Spots load back when the show opens again.

use super::store::{load_gray, same_size, sane_projector, save_gray};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::walkaround::WalkaroundSpot;
use lumap_vision::Gray;
use std::path::{Path, PathBuf};

/// Where a show's walkaround spots live, under its scan folder (`scan::scan_root`).
pub fn folder(scan_root: &Path) -> PathBuf {
    scan_root.join("walkaround")
}

/// Where the walkaround photos of `project` are, the show's folder being `base` and its scans
/// in `scan_root`: the folder the show names (after a Save As beside another show's photos),
/// otherwise [`folder`].
pub fn photos_of(project: &lumap_core::Project, base: &Path, scan_root: &Path) -> PathBuf {
    project.walkaround.as_deref().map_or_else(
        || folder(scan_root),
        |name| lumap_sources::resolve(name, base),
    )
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    label: String,
    /// Where the camera stood, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    azimuth_deg: Option<f32>,
    /// True when that was measured. Spots kept before it was hold the angle lumap had asked
    /// for, and not the one the photo was taken from.
    #[serde(default)]
    measured: bool,
    #[serde(default)]
    is_seat: bool,
    lag_ms: u32,
    lift_levels: f64,
    coverage: f64,
    /// The projector size the map is in.
    projector_size: (u32, u32),
    /// Where in the order the spot was taken.
    order: usize,
}

/// Forget a single recorded spot only on explicit removal. Keep unrelated files.
pub fn remove(dir: &Path, id: &str) -> Result<(), String> {
    if !id
        .strip_prefix("spot-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("Unknown spot name".into());
    }
    let at = dir.join(id);
    if at.is_symlink() || dir.is_symlink() {
        return Err("Cannot remove a linked spot".into());
    }
    for name in ["spot.toml", "white.png", "black.png", "cam2proj.png"] {
        if let Err(err) = std::fs::remove_file(at.join(name)) {
            if err.kind() != std::io::ErrorKind::NotFound {
                return Err(err.to_string());
            }
        }
    }
    let _ = std::fs::remove_dir(at);
    Ok(())
}

/// Save only listed spots. A missing entry may simply have failed to load.
pub fn save(dir: &Path, spots: &[WalkaroundSpot]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (order, spot) in spots.iter().enumerate() {
        if spot.id.is_empty() || spot.id.contains(['/', '\\', '.']) {
            return Err(format!(
                "{:?} is not a name a spot can be saved under",
                spot.id
            ));
        }
        let at = dir.join(&spot.id);
        if at.is_symlink() || dir.is_symlink() {
            return Err("Cannot save a linked spot".into());
        }
        std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
        for (name, g) in [("white.png", &spot.white), ("black.png", &spot.black)] {
            if g.width > 0 && g.height > 0 {
                save_gray(&at.join(name), g)?;
            }
        }
        let map = at.join("cam2proj.png");
        if spot.coverage > 0.0 && spot.corr.cam_w > 0 && spot.corr.cam_h > 0 {
            let img: image::ImageBuffer<image::Rgba<u16>, Vec<u16>> = image::ImageBuffer::from_raw(
                spot.corr.cam_w,
                spot.corr.cam_h,
                spot.corr.to_rgba16(),
            )
            .ok_or("a spot's map has the wrong size")?;
            img.save(&map).map_err(|e| e.to_string())?;
        } else {
            let _ = std::fs::remove_file(&map);
        }
        let meta = Stored {
            label: spot.label.clone(),
            azimuth_deg: spot.azimuth_deg,
            measured: true,
            is_seat: spot.is_seat,
            lag_ms: spot.lag_ms,
            lift_levels: spot.lift_levels,
            coverage: spot.coverage,
            projector_size: (spot.corr.proj_w, spot.corr.proj_h),
            order,
        };
        let text = toml::to_string(&meta).map_err(|e| e.to_string())?;
        std::fs::write(at.join("spot.toml"), text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A map that knows nothing, `cam` pixels by `proj` projector pixels.
fn blank(cam: (u32, u32), proj: (u32, u32)) -> Correspondence {
    let n = cam.0 as usize * cam.1 as usize;
    Correspondence {
        cam_w: cam.0,
        cam_h: cam.1,
        proj_w: proj.0,
        proj_h: proj.1,
        proj: vec![[f32::NAN, f32::NAN]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    }
}

/// The spots saved under `dir`, in the order they were taken. A spot whose files are damaged is
/// left out; no folder is no spots.
pub fn load(dir: &Path) -> Vec<WalkaroundSpot> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(usize, WalkaroundSpot)> = Vec::new();
    for entry in entries.flatten() {
        let at = entry.path();
        let Some(id) = at.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(at.join("spot.toml")) else {
            continue;
        };
        let Ok(meta) = toml::from_str::<Stored>(&text) else {
            continue;
        };
        // A spot that is only a photo has no map and so no projector size (0 by 0): only a spot
        // with a map is held to a real one.
        let has_map = at.join("cam2proj.png").is_file();
        let (pw, ph) = match sane_projector(meta.projector_size) {
            Ok(size) => size,
            Err(_) if !has_map && meta.projector_size.0.max(meta.projector_size.1) <= 16_384 => {
                meta.projector_size
            }
            Err(_) => {
                log::warn!("walkaround spot {id} is left out: its projector size is wrong");
                continue;
            }
        };
        let picture = |name: &str| load_gray(&at.join(name)).unwrap_or_else(|_| Gray::new(0, 0));
        let (white, black) = (picture("white.png"), picture("black.png"));
        let mapped = image::open(at.join("cam2proj.png"))
            .ok()
            .map(image::DynamicImage::into_rgba16)
            .and_then(|img| {
                Correspondence::from_rgba16(img.width(), img.height(), pw, ph, img.as_raw())
            });
        // A picture that is there is read at the map's camera pixels; one that is not stays
        // empty, as a spot photographed without it does. Without a map the two pictures only
        // have to agree with each other.
        let first = [&white, &black]
            .into_iter()
            .find(|g| g.width > 0 && g.height > 0);
        let size = match (&mapped, first) {
            (Some(map), _) => (map.cam_w, map.cam_h),
            (None, Some(g)) => (g.width, g.height),
            (None, None) => (0, 0),
        };
        let corr = mapped.unwrap_or_else(|| blank((white.width, white.height), (pw, ph)));
        let sized = [("white.png", &white), ("black.png", &black)]
            .into_iter()
            .filter(|(_, g)| g.width > 0 && g.height > 0)
            .try_for_each(|(name, g)| same_size(name, (g.width, g.height), size));
        if let Err(e) = sized {
            log::warn!("walkaround spot {id} is left out: {e}");
            continue;
        }
        let coverage = if corr.proj.iter().any(|p| p[0].is_finite()) {
            meta.coverage
        } else {
            0.0
        };
        let azimuth_deg = if meta.measured {
            meta.azimuth_deg
        } else {
            lumap_vision::next_place::stood_at(&corr)
        };
        out.push((
            meta.order,
            WalkaroundSpot {
                id,
                label: meta.label,
                azimuth_deg,
                is_seat: meta.is_seat,
                lag_ms: meta.lag_ms,
                lift_levels: meta.lift_levels,
                corr,
                white,
                black,
                coverage,
            },
        ));
    }
    out.sort_by_key(|(order, _)| *order);
    out.into_iter().map(|(_, s)| s).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode};
    use lumap_vision::walkaround::{fuse_spots, WalkaroundState};

    /// A spot whose camera sees projector pixel `(x + dx, y)` at camera pixel `(x, y)`.
    fn scanned(id: &str, dx: u32, az: f32) -> WalkaroundSpot {
        let code = GrayCode::new(32, 32);
        let mut dec = Decoder::new(&code, 32, 32);
        for (i, p) in code.frames().iter().enumerate() {
            let pf = code.render(p);
            dec.add(
                i,
                &Gray::from_fn(32, 32, |x, y| pf.get((x + dx).min(31), y)),
            );
        }
        let corr = dec.finish(&DecodeSettings::default()).correspondence;
        WalkaroundSpot {
            id: id.into(),
            label: format!("Spot {id}"),
            azimuth_deg: Some(az),
            is_seat: false,
            lag_ms: 420,
            lift_levels: 35.0,
            corr,
            white: Gray::from_fn(32, 32, |x, _| 100 + x as u8),
            black: Gray::from_fn(32, 32, |_, _| 15),
            coverage: 0.9,
        }
    }

    #[test]
    fn spots_are_saved_with_the_scan_loaded_back_in_order_and_fused() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = folder(tmp.path());
        let mut seat = scanned("spot-2", 2, 35.0);
        seat.is_seat = true;
        // A spot the camera took from somewhere unscanned: its photo, and no map.
        let mut moved = scanned("spot-3", 0, -35.0);
        moved.corr = blank((32, 32), (32, 32));
        moved.coverage = 0.0;
        moved.azimuth_deg = None;
        let spots = vec![scanned("spot-1", 0, 0.0), seat, moved];
        save(&dir, &spots).unwrap();
        assert!(dir.join("spot-1").join("cam2proj.png").is_file());
        assert!(!dir.join("spot-3").join("cam2proj.png").exists());

        let back = load(&dir);
        let ids: Vec<&str> = back.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["spot-1", "spot-2", "spot-3"]);
        assert!(back[1].is_seat);
        assert_eq!(back[1].lag_ms, 420);
        assert_eq!(back[1].azimuth_deg, Some(35.0));
        assert_eq!(back[0].white, spots[0].white);
        let read = |c: &Correspondence| c.proj.iter().filter(|p| p[0].is_finite()).count();
        assert_eq!(read(&back[0].corr), read(&spots[0].corr));
        assert!(read(&back[0].corr) > 500);
        assert_eq!(read(&back[2].corr), 0);
        assert!(back[2].coverage.abs() < f64::EPSILON);
        assert_eq!(back[2].azimuth_deg, None);
        // A spot kept before angles were measured holds the angle it was asked for: forgotten.
        let old = dir.join("spot-3").join("spot.toml");
        let text = std::fs::read_to_string(&old).unwrap();
        let text = text.replace("measured = true", "azimuth_deg = -35.0");
        std::fs::write(&old, text).unwrap();
        assert_eq!(load(&dir)[2].azimuth_deg, None);

        // The views fuse: the two mapped spots, not the unmapped one.
        let merged = fuse_spots(&back).unwrap();
        assert_eq!(merged.camera_ids, ["spot-1", "spot-2"]);
        let mut state = WalkaroundState::default();
        for s in back {
            state.record_spot(s);
        }
        assert!(state.preview.points_3d.iter().any(|(_, v)| *v >= 2));

        // Saving fewer spots keeps the others on disk; explicit remove deletes only that spot,
        // and a bad name is refused.
        save(&dir, &spots[..1]).unwrap();
        assert_eq!(load(&dir).len(), 3);
        remove(&dir, "spot-2").unwrap();
        remove(&dir, "spot-3").unwrap();
        assert_eq!(load(&dir).len(), 1);
        assert!(remove(&dir, "../x").is_err());
        let mut bad = scanned("../x", 0, 0.0);
        bad.id = "../x".into();
        assert!(save(&dir, &[bad]).is_err());
        assert!(load(&tmp.path().join("nothing")).is_empty());
    }
}
