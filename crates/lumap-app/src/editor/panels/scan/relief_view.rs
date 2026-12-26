//! The relief picture of a finished scan: every reading's depth by the room's one two-view
//! rule (`ReliefMap`), grey by how far it stands off the main wall, carried into the
//! projector's picture so it lies over the photo of the results. A door, a frame or a box face
//! is one even tone; misreads and unread pixels stay clear.

use super::super::super::scan::ScanData;
use lumap_vision::Rgba;

/// The toggle's label in the results.
pub const GREY_BY_DEPTH: &str = "Grey by depth";
/// The toggle's label for the hatched unsure-reading overlay.
pub const SHOW_UNSURE: &str = "Show where the scan is unsure";

/// Plain-English summary line for *Show where the scan is unsure*, or `None` when the scan has
/// no saved error picture.
#[must_use]
pub fn unsure_summary(scan: &ScanData) -> Option<String> {
    scan.light
        .unsure_summary(&scan.corr, &scan.white, &scan.black)
        .map(|s| s.line)
}

/// Plain-English tooltip for camera pixel `(cam_x, cam_y)` (appending the pixel error when
/// `expert` is `true`); `None` without an error picture or when the reading is reliable.
#[must_use]
pub fn unsure_hint(scan: &ScanData, cam_x: u32, cam_y: u32, expert: bool) -> Option<String> {
    let (why, px) =
        scan.light
            .unsure_reason_at(&scan.corr, &scan.white, &scan.black, cam_x, cam_y)?;
    Some(if expert {
        format!("{} ({px})", why.words())
    } else {
        why.words().to_string()
    })
}

/// Hatched unsure-reading overlay `across` pixels wide in the projector's shape (a diagonal
/// hatch pattern, never colour alone). `None` when the scan has no saved error picture.
#[must_use]
pub fn unsure_in_projector(scan: &ScanData, across: u32) -> Option<Rgba> {
    let mask = scan
        .light
        .unsure_hatch(&scan.corr, &scan.white, &scan.black)?;
    let (pw, ph) = (scan.map.proj_w.max(1), scan.map.proj_h.max(1));
    let width = across.clamp(1, pw);
    let height = (u64::from(width) * u64::from(ph) / u64::from(pw)).max(1) as u32;
    let mut out = Rgba::new(width, height);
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
            if cx >= mask.width || cy >= mask.height {
                continue;
            }
            if mask.get(cx, cy) > 0 {
                out.set(x, y, [255, 255, 255, 190]);
            }
        }
    }
    Some(out)
}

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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_session::scan::ScanLight;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::reading_error::{ReadingError, KIND_EDGE, KIND_FIT};
    use lumap_vision::Gray;

    fn test_scan(with_error: bool) -> ScanData {
        let (cw, ch, pw, ph) = (32u32, 24u32, 64u32, 48u32);
        let n = (cw * ch) as usize;
        let mut proj = Vec::with_capacity(n);
        let mut white = Gray::from_fn(cw, ch, |_, _| 200);
        let black = Gray::from_fn(cw, ch, |_, _| 20);
        let mut error = Rgba::new(cw, ch);
        let mut glow = Gray::new(cw, ch);
        for y in 0..ch {
            for x in 0..cw {
                let i = (y * cw + x) as usize;
                proj.push([f32::from(x as u16) * 2.0, f32::from(y as u16) * 2.0]);
                if x < 10 {
                    // Clean stripe edge: must NOT be hatched.
                    let e = ReadingError {
                        sigma: [0.4, 0.4],
                        wrong: 0.0,
                        reason: KIND_EDGE,
                    };
                    error.set(x, y, e.encode());
                } else if x < 20 {
                    // Dark patch: MUST be hatched with plain wording.
                    white.data[i] = 24;
                    let e = ReadingError {
                        sigma: [1.5, 1.5],
                        wrong: 0.0,
                        reason: KIND_FIT,
                    };
                    error.set(x, y, e.encode());
                } else {
                    // Shiny/bounced patch.
                    glow.data[i] = 255;
                    let e = ReadingError {
                        sigma: [1.5, 1.5],
                        wrong: 0.0,
                        reason: KIND_FIT,
                    };
                    error.set(x, y, e.encode());
                }
            }
        }
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence: vec![200; n],
            band: vec![1; n],
        };
        let color = Rgba::from_gray(&white);
        let dir = tempfile::tempdir().unwrap();
        let mut scan = ScanData::build(
            "left",
            dir.path().join("left"),
            "cam",
            corr,
            white,
            black,
            &color,
            &ScanStats::default(),
        );
        if with_error {
            scan.set_light(ScanLight {
                glow,
                error,
                ..ScanLight::default()
            });
        }
        scan
    }

    #[test]
    fn unsure_view_hatches_dark_and_shiny_skips_clean_edges_and_hides_without_errors() {
        let without = test_scan(false);
        assert_eq!(unsure_summary(&without), None);
        assert_eq!(unsure_in_projector(&without, 64), None);
        assert_eq!(unsure_hint(&without, 15, 12, false), None);

        let scan = test_scan(true);
        let line = unsure_summary(&scan).unwrap();
        assert!(line.starts_with("Unsure: ") && line.contains("shiny") && line.contains("dark"));
        assert!(!line.to_ascii_lowercase().contains("sigma"));
        assert!(!line.to_ascii_lowercase().contains("band"));

        assert_eq!(
            unsure_hint(&scan, 4, 12, false),
            None,
            "clean edge is solid"
        );
        assert_eq!(
            unsure_hint(&scan, 15, 12, false).as_deref(),
            Some("Too dark to read")
        );
        assert_eq!(
            unsure_hint(&scan, 25, 12, false).as_deref(),
            Some("Shiny: the light bounced")
        );
        let expert = unsure_hint(&scan, 15, 12, true).unwrap();
        assert!(expert.contains("about 1.5 projector pixels"), "{expert}");

        let overlay = unsure_in_projector(&scan, 64).unwrap();
        let any_left = (0..18u32).any(|x| overlay.get(x, 24)[3] > 0);
        let any_mid = (22..38u32).any(|x| overlay.get(x, 24)[3] > 0);
        assert!(!any_left, "clean edge region must stay unhatched");
        assert!(any_mid, "dark patch must show hatch pattern");
    }
}
