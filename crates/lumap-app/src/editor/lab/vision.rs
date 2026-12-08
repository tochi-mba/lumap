//! `POST /lab/vision/to_projector` and `POST /lab/vision/snap`: the scan's eyes lent to a
//! caller that looks at the camera's picture itself (the assistant, the show skill). Points
//! seen in a camera photo become projector coordinates, and a rough outline drawn on that
//! photo is moved onto the edge the photo really has.

use super::LumapApp;
use crate::editor::scan::ScanData;
use lumap_control::lab::Reply;
use lumap_core::geom::Vec2;
use lumap_vision::outline::{self, Step};
use lumap_vision::Rgba;
use serde_json::json;
use std::sync::Arc;

/// How far round a hole a reading is looked for, in camera pixels.
const NEAREST_WITHIN: i64 = 64;

/// The projector's scan, or the `404` that says there is none.
fn scan_of(app: &LumapApp, projector: &str) -> Result<Arc<ScanData>, Reply> {
    app.editor
        .scans
        .get(projector)
        .ok_or_else(|| Reply::Error(404, format!("{projector} has no scan.")))
}

/// Rounded to `places` decimals, for answers a person reads.
fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

/// Camera pixels to normalised projector coordinates (0..1, origin top-left), through the
/// scan's camera-to-projector map. A point the scan did not read is an error that names the
/// nearest reading, so the caller can move it.
pub fn to_projector(app: &LumapApp, projector: &str, points: &[[f64; 2]]) -> Reply {
    let scan = match scan_of(app, projector) {
        Ok(s) => s,
        Err(reply) => return reply,
    };
    let corr = &scan.corr;
    let (pw, ph) = (f64::from(corr.proj_w), f64::from(corr.proj_h));
    let mut out = Vec::with_capacity(points.len());
    let mut pixels = Vec::with_capacity(points.len());
    for (i, &[x, y]) in points.iter().enumerate() {
        let (cw, ch) = (f64::from(corr.cam_w), f64::from(corr.cam_h));
        if !(0.0..cw).contains(&x) || !(0.0..ch).contains(&y) {
            return Reply::Error(
                400,
                format!(
                    "points[{i}] ({x}, {y}) is outside the camera's picture ({} x {}).",
                    corr.cam_w, corr.cam_h
                ),
            );
        }
        let Some(p) = corr.sample(Vec2::new(x, y)) else {
            return Reply::Error(422, hole(&scan, i, x, y));
        };
        out.push([round(p.x / pw, 5), round(p.y / ph, 5)]);
        pixels.push([round(p.x, 2), round(p.y, 2)]);
    }
    Reply::Json(json!({
        "projector": projector,
        "projector_size": [corr.proj_w, corr.proj_h],
        "points": out,
        "pixels": pixels,
    }))
}

/// Says that camera pixel (`x`, `y`) has no reading, and where the nearest one is.
fn hole(scan: &ScanData, i: usize, x: f64, y: f64) -> String {
    let corr = &scan.corr;
    let (cx, cy) = (x.round() as i64, y.round() as i64);
    let mut best: Option<(i64, i64, i64)> = None;
    // Square rings outward; the nearest by distance can sit in the ring after the first hit.
    for r in 1..=NEAREST_WITHIN {
        if best.is_some_and(|(d2, _, _)| d2 < r * r) {
            break;
        }
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let (px, py) = (cx + dx, cy + dy);
                let inside = (0..i64::from(corr.cam_w)).contains(&px)
                    && (0..i64::from(corr.cam_h)).contains(&py);
                let d2 = dx * dx + dy * dy;
                if inside
                    && best.is_none_or(|(b, _, _)| d2 < b)
                    && corr.get(px as u32, py as u32).is_some()
                {
                    best = Some((d2, px, py));
                }
            }
        }
    }
    let at = format!(
        "points[{i}] ({x}, {y}) is a hole in {}'s scan",
        scan.projector
    );
    match best {
        Some((d2, px, py)) => {
            let p = corr.get(px as u32, py as u32).unwrap_or_default();
            format!(
                "{at}; the nearest reading is at ({px}, {py}), {:.1} px away, projector ({:.4}, {:.4}).",
                (d2 as f64).sqrt(),
                p.x / f64::from(corr.proj_w),
                p.y / f64::from(corr.proj_h),
            )
        }
        None => format!("{at}, with no reading within {NEAREST_WITHIN} px."),
    }
}

/// The snap's work, ready to run off the frame: the scan's camera photo read from its folder
/// (its white photo when that is gone), and the outline moved onto its edges.
pub fn snap_job(
    app: &LumapApp,
    projector: &str,
    points: Vec<[f64; 2]>,
    reach: Option<f64>,
    step: &str,
) -> Result<impl FnOnce() -> Reply + Send + 'static, Reply> {
    let scan = scan_of(app, projector)?;
    let step = match step {
        "darker" => Step::Darker,
        "brighter" => Step::Brighter,
        _ => Step::Either,
    };
    let reach = reach.unwrap_or(outline::FARTHEST / 2.0);
    Ok(move || snap(&scan, &points, reach, step))
}

/// [`snap_job`]'s work.
fn snap(scan: &ScanData, points: &[[f64; 2]], reach: f64, step: Step) -> Reply {
    let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
    let photo = crate::editor::scan::load_rgba(&scan.folder.join("camera.png"))
        .ok()
        .filter(|p| (p.width, p.height) == (cw, ch));
    let from = if photo.is_some() { "camera" } else { "white" };
    let photo = photo.unwrap_or_else(|| Rgba::from_gray(&scan.white));
    let rough: Vec<Vec2> = points.iter().map(|&[x, y]| Vec2::new(x, y)).collect();
    let dense = outline::densify(&rough, outline::SPACING);
    let snapped = outline::snap_outline(&photo, &rough, reach, step);
    let n = snapped.points.len().max(1);
    let rms = (dense
        .iter()
        .zip(&snapped.points)
        .map(|(a, b)| a.distance(*b).powi(2))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    Reply::Json(json!({
        "projector": scan.projector,
        "points": snapped
            .points
            .iter()
            .map(|p| [round(p.x, 1), round(p.y, 1)])
            .collect::<Vec<_>>(),
        "rms": round(rms, 2),
        "moved": round(snapped.moved, 2),
        "found": round(snapped.found as f64 / n as f64, 3),
        "photo": from,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_core::project::demo_project;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::Gray;

    /// A 160 x 90 camera seeing a 320 x 180 projector at twice its size, with a hole at
    /// (40..48, 40..48) and the photo bright inside (50..110, 20..70).
    fn fixture(dir: &std::path::Path) -> (LumapApp, String) {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let output = app.editor.project.outputs[0].id.clone();
        let (cw, ch) = (160u32, 90u32);
        let proj = (0..cw * ch)
            .map(|i| {
                let (x, y) = (i % cw, i / cw);
                if (40..48).contains(&x) && (40..48).contains(&y) {
                    [f32::NAN, f32::NAN]
                } else {
                    [x as f32 * 2.0, y as f32 * 2.0]
                }
            })
            .collect::<Vec<_>>();
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 320,
            proj_h: 180,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        let lit = |x: u32, y: u32| (50..110).contains(&x) && (20..70).contains(&y);
        let grey = Gray::from_fn(cw, ch, |x, y| if lit(x, y) { 220 } else { 30 });
        let photo = Rgba::from_gray(&grey);
        image::RgbaImage::from_raw(cw, ch, photo.data.clone())
            .unwrap()
            .save(dir.join("camera.png"))
            .unwrap();
        let mut scan = ScanData::build(
            &output,
            dir.to_path_buf(),
            "cam",
            corr,
            Gray::from_fn(cw, ch, |_, _| 120),
            Gray::new(cw, ch),
            &photo,
            &lumap_vision::graycode::ScanStats::default(),
        );
        // The median filter fills a small hole: put it back.
        for y in 40..48 {
            for x in 40..48 {
                scan.corr.proj[(y * cw + x) as usize] = [f32::NAN, f32::NAN];
            }
        }
        app.editor.scans.put(scan);
        (app, output)
    }

    #[test]
    fn camera_points_become_projector_coordinates_and_a_hole_names_its_neighbour() {
        let dir = tempfile::tempdir().unwrap();
        let (app, output) = fixture(dir.path());
        let Reply::Json(v) = to_projector(&app, &output, &[[80.0, 45.0], [0.0, 0.0]]) else {
            panic!("an answer")
        };
        assert_eq!(v["points"], json!([[0.5, 0.5], [0.0, 0.0]]));
        assert_eq!(v["pixels"][0], json!([160.0, 90.0]));
        let Reply::Error(422, why) = to_projector(&app, &output, &[[43.0, 41.0]]) else {
            panic!("a hole is an error")
        };
        assert!(why.contains("nearest reading is at (43, 39)"), "{why}");
        assert!(why.contains("2.0 px away"), "{why}");
        assert!(matches!(
            to_projector(&app, &output, &[[500.0, 1.0]]),
            Reply::Error(400, _)
        ));
        assert!(matches!(
            to_projector(&app, "nope", &[[1.0, 1.0]]),
            Reply::Error(404, _)
        ));
    }

    #[test]
    fn a_rough_outline_snaps_onto_the_edge_in_the_camera_photo() {
        let dir = tempfile::tempdir().unwrap();
        let (app, output) = fixture(dir.path());
        // Three pixels inside the bright box all round.
        let rough = vec![[53.0, 23.0], [107.0, 23.0], [107.0, 67.0], [53.0, 67.0]];
        let Ok(job) = snap_job(&app, &output, rough, Some(6.0), "darker") else {
            panic!("a job")
        };
        let Reply::Json(v) = job() else {
            panic!("an answer")
        };
        assert_eq!(v["photo"], "camera");
        assert!(v["rms"].as_f64().unwrap() > 2.0, "{v}");
        assert!(v["found"].as_f64().unwrap() > 0.8, "{v}");
        let xs: Vec<f64> = v["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_f64().unwrap())
            .collect();
        let left = xs.iter().copied().fold(f64::INFINITY, f64::min);
        assert!((left - 50.0).abs() < 1.5, "left side at {left}");
        assert!(snap_job(&app, "nope", vec![], None, "either").is_err());
        // Without its camera photo, the white photo is used.
        std::fs::remove_file(dir.path().join("camera.png")).unwrap();
        let job = snap_job(
            &app,
            &output,
            vec![[1.0, 1.0], [9.0, 1.0], [5.0, 9.0]],
            None,
            "x",
        );
        let Reply::Json(v) = job.ok().unwrap()() else {
            panic!("an answer")
        };
        assert_eq!(v["photo"], "white");
    }
}
