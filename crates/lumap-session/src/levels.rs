//! "Even out bright and pale": each surface's level set from how much light it sent back in the scan.
//!
//! The scan photographed the room with the projector white and with it black; the difference
//! at a point is how much of the projector's light that point sends back to the camera. A
//! white box beside dark furniture sends back several times as much, and drawn at the same
//! level it glares flat white. The rule that turns those brightnesses into levels is
//! [`lumap_core::levels::balance`].

use super::scan::ScanData;
use super::Editor;
use lumap_core::project::Surface;
use std::collections::BTreeMap;

/// Points per side of the grid each surface is sampled on.
const GRID: u32 = 12;
/// Fewest readable points for a surface to count as measured.
const LEAST: usize = 6;

/// How much of the projector's light a surface sends back: the median, over points spread on
/// it, of the scan's white less its black where the camera sees them. `None` when too few of
/// its points were seen.
pub fn brightness(scan: &ScanData, surface: &Surface) -> Option<f64> {
    let (w, h) = scan.stats.projector_size;
    let mut seen: Vec<f64> = lumap_core::levels::spread(surface, GRID)
        .into_iter()
        .filter_map(|p| {
            let (x, y) = (p.x * f64::from(w), p.y * f64::from(h));
            if x < 0.0 || y < 0.0 || x >= f64::from(w) || y >= f64::from(h) {
                return None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let cam = scan.map.get(x as u32, y as u32)?;
            let inside = |g: &lumap_vision::Gray| {
                cam.x >= 0.0
                    && cam.y >= 0.0
                    && cam.x < f64::from(g.width)
                    && cam.y < f64::from(g.height)
            };
            if !inside(&scan.white) || !inside(&scan.black) {
                return None;
            }
            Some(scan.white.sample(cam.x, cam.y) - scan.black.sample(cam.x, cam.y))
        })
        .collect();
    if seen.len() < LEAST {
        return None;
    }
    seen.sort_by(f64::total_cmp);
    Some(seen[seen.len() / 2])
}

/// One surface's part in a balance.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Balanced {
    /// The surface.
    pub surface: String,
    /// What it sent back, 0 to 255 (`None`: not seen in a scan).
    pub brightness: Option<f64>,
    /// The level it was given.
    pub level: f64,
}

/// Sets every surface's level from the scans, in one undo step, and says what it did. Surfaces
/// on a projector without a scan, or that the camera did not see, are put back to full.
/// Surfaces are balanced against those on the same projector.
pub fn balance(editor: &mut Editor) -> Result<Vec<Balanced>, String> {
    let mut by_output: BTreeMap<String, Vec<(String, Option<f64>)>> = BTreeMap::new();
    let mut any_scan = false;
    for s in &editor.project.surfaces {
        let measured = editor.scans.get(&s.output).and_then(|scan| {
            any_scan = true;
            brightness(&scan, s)
        });
        by_output
            .entry(s.output.clone())
            .or_default()
            .push((s.id.clone(), measured));
    }
    if !any_scan {
        return Err("Balancing needs a scan: scan the room first.".into());
    }
    let mut out = Vec::new();
    for surfaces in by_output.values() {
        let seen: Vec<f64> = surfaces
            .iter()
            .map(|(_, b)| b.unwrap_or(f64::NAN))
            .collect();
        for ((id, b), level) in surfaces.iter().zip(lumap_core::levels::balance(&seen)) {
            out.push(Balanced {
                surface: id.clone(),
                brightness: b.map(|b| (b * 10.0).round() / 10.0),
                level,
            });
        }
    }
    let levels: Vec<(String, f64)> = out.iter().map(|b| (b.surface.clone(), b.level)).collect();
    editor.edit(move |p| {
        for (id, level) in &levels {
            if let Some(s) = p.surface_mut(id) {
                s.level = *level;
            }
        }
    });
    let lowered: Vec<&str> = out
        .iter()
        .filter(|b| b.level < 1.0)
        .map(|b| b.surface.as_str())
        .collect();
    editor.status = if lowered.is_empty() {
        "Nothing is too pale: every surface stays at full.".into()
    } else {
        format!("Lowered {}. Undo brings it back.", lowered.join(", "))
    };
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_pale_surface_comes_down_beside_a_dark_one_in_one_undo_step() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        assert!(balance(&mut editor).unwrap_err().contains("scan"));
        let output = editor.project.outputs[0].id.clone();
        editor.project.surfaces.retain(|s| s.output != output);
        let box_at = |x: f64| [[x, 0.3], [x + 0.25, 0.3], [x + 0.25, 0.7], [x, 0.7]];
        let add = crate::outline_surface::add_outline_surface;
        let pale = add(&mut editor, &output, "box", &box_at(0.05)).unwrap();
        let dark = add(&mut editor, &output, "chair", &box_at(0.7)).unwrap();
        // The camera sees the left of the picture pale and the right dark.
        let mut scan = crate::scan::leaning_scan(&output);
        scan.white = lumap_vision::Gray::from_fn(160, 90, |x, _| if x < 80 { 230 } else { 60 });
        editor.scans.put(scan);
        let done = balance(&mut editor).unwrap();
        let of = |id: &str| done.iter().find(|b| b.surface == id).unwrap().clone();
        assert!(
            (of(&pale).brightness.unwrap() - 230.0).abs() < 1.0,
            "{:?}",
            of(&pale)
        );
        assert!((of(&pale).level - 0.26).abs() < 0.011, "{:?}", of(&pale));
        assert_eq!(of(&dark).level, 1.0);
        assert!((editor.project.surface(&pale).unwrap().level - 0.26).abs() < 0.011);
        // Surfaces on a projector with no scan are left at full and say they were not seen.
        let elsewhere = done.iter().find(|b| b.brightness.is_none()).unwrap();
        assert_eq!(elsewhere.level, 1.0);
        editor.undo();
        assert_eq!(editor.project.surface(&pale).unwrap().level, 1.0);
    }
}
