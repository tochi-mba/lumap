//! One picture across several surfaces, the way the camera sees the room.
//!
//! Each surface draws its source on its own, so a film on three boxes is three small films.
//! Laid across them instead, each surface shows the part of the picture that falls where it
//! stands: its corners, seen by the camera through its face's plane, become where it reads its
//! source (`Surface::source_quad`). Across the room the picture is the camera's whole view;
//! shared by a group, it is the smallest box round the group. Nothing is drawn in the gaps
//! between surfaces, and the picture runs on behind them unbroken.

use super::super::scan::ScanData;
use super::super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;

/// What a picture is laid across.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// The camera's whole view of the room.
    Room,
    /// The smallest box round the surfaces it is laid on.
    Together,
}

/// What laying a picture did.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Laid {
    /// The surfaces that show a part of it now.
    pub surfaces: Vec<String>,
    /// Surfaces left as they were: no scan of their projector, or the camera saw too little.
    pub skipped: Vec<String>,
}

/// A surface's corners as the camera sees them, in camera pixels.
fn seen_corners(scan: &ScanData, warp: &WarpKind) -> Option<[Vec2; 4]> {
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let corners = match warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => {
            [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| b.evaluate(u, v))
        }
    };
    let px = corners.map(|p| Vec2::new(p.x * w, p.y * h));
    lumap_vision::square::seen(&scan.map, px).map(|(_, seen, _)| seen)
}

/// Lays one picture across `surfaces` (every surface on a scanned projector when empty), and
/// with `source` makes it theirs. One undo step.
pub fn lay(
    editor: &mut Editor,
    surfaces: &[String],
    frame: Frame,
    source: Option<&str>,
) -> Result<Laid, String> {
    if let Some(id) = source.filter(|id| editor.project.source(id).is_none()) {
        return Err(format!("No source {id}."));
    }
    let chosen: Vec<String> = if surfaces.is_empty() {
        editor
            .project
            .surfaces
            .iter()
            .map(|s| s.id.clone())
            .collect()
    } else {
        surfaces.to_vec()
    };
    if let Some(missing) = chosen
        .iter()
        .find(|id| editor.project.surface(id).is_none())
    {
        return Err(format!("No surface {missing}."));
    }
    let mut seen: Vec<(String, [Vec2; 4], (u32, u32))> = Vec::new();
    let mut skipped = Vec::new();
    for id in &chosen {
        let Some(s) = editor.project.surface(id) else {
            continue;
        };
        let found = editor.scans.get(&s.output).and_then(|scan| {
            let size = (scan.corr.cam_w, scan.corr.cam_h);
            seen_corners(&scan, &s.warp).map(|c| (c, size))
        });
        match found {
            Some((c, size)) => seen.push((id.clone(), c, size)),
            None => skipped.push(id.clone()),
        }
    }
    if seen.is_empty() {
        return Err("No surface here is on a scanned projector the camera saw: scan first.".into());
    }
    // The box the picture fills, in camera pixels: left, top, right, bottom.
    let (left, top, right, bottom) = match frame {
        Frame::Room => {
            let (w, h) = seen[0].2;
            (0.0, 0.0, f64::from(w), f64::from(h))
        }
        Frame::Together => seen.iter().flat_map(|(_, c, _)| c).fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(l, t, r, b), p| (l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y)),
        ),
    };
    let (bw, bh) = ((right - left).max(1e-6), (bottom - top).max(1e-6));
    let quads: Vec<(String, [Vec2; 4])> = seen
        .iter()
        .map(|(id, c, _)| {
            let q = c.map(|p| Vec2::new((p.x - left) / bw, (p.y - top) / bh));
            (id.clone(), q)
        })
        .collect();
    let source = source.map(str::to_string);
    let laid: Vec<String> = quads.iter().map(|(id, _)| id.clone()).collect();
    editor.edit(move |p| {
        for (id, q) in &quads {
            if let Some(s) = p.surface_mut(id) {
                s.source_quad = Some(*q);
                if let Some(src) = &source {
                    s.source.clone_from(src);
                }
            }
        }
    });
    editor.status = match frame {
        Frame::Room => format!(
            "One picture across the room on {surfaces}.",
            surfaces = count(laid.len(), "surface")
        ),
        Frame::Together => format!("{} surfaces share one picture.", laid.len()),
    };
    Ok(Laid {
        surfaces: laid,
        skipped,
    })
}

/// Gives `surfaces` (every surface when empty) a picture of their own again. One undo step.
/// Returns how many had shared one.
pub fn own(editor: &mut Editor, surfaces: &[String]) -> usize {
    let ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source_quad.is_some())
        .filter(|s| surfaces.is_empty() || surfaces.contains(&s.id))
        .map(|s| s.id.clone())
        .collect();
    if ids.is_empty() {
        return 0;
    }
    let n = ids.len();
    editor.edit(move |p| {
        for id in &ids {
            if let Some(s) = p.surface_mut(id) {
                s.source_quad = None;
            }
        }
    });
    n
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn two_boxes() -> (Editor, String, String) {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        editor.project.surfaces.retain(|s| s.output != output);
        let add = crate::outline_surface::add_outline_surface;
        let square = |x: f64| [[x, 0.3], [x + 0.2, 0.3], [x + 0.2, 0.6], [x, 0.6]];
        let a = add(&mut editor, &output, "a", &square(0.1)).unwrap();
        let b = add(&mut editor, &output, "b", &square(0.6)).unwrap();
        let mut scan = crate::scan::leaning_scan(&output);
        scan.projector.clone_from(&output);
        editor.scans.put(scan);
        (editor, a, b)
    }

    #[test]
    fn a_shared_picture_runs_on_from_one_surface_to_the_next() {
        let (mut editor, a, b) = two_boxes();
        let source = editor.project.sources[0].id.clone();
        let done = lay(
            &mut editor,
            &[a.clone(), b.clone()],
            Frame::Together,
            Some(&source),
        )
        .unwrap();
        assert_eq!(done.surfaces, [a.clone(), b.clone()]);
        let qa = editor.project.surface(&a).unwrap().source_quad.unwrap();
        let qb = editor.project.surface(&b).unwrap().source_quad.unwrap();
        // Together they fill the picture: the left box starts at its left, the right one ends
        // at its right, with the gap between them in the middle.
        let xs = |q: &[Vec2; 4]| {
            q.iter()
                .fold((f64::MAX, f64::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)))
        };
        let ((a_left, a_right), (b_left, b_right)) = (xs(&qa), xs(&qb));
        assert!(
            a_left.abs() < 1e-6 && (b_right - 1.0).abs() < 1e-6,
            "{qa:?} {qb:?}"
        );
        assert!(a_right < b_left, "{qa:?} {qb:?}");
        assert_eq!(editor.project.surface(&b).unwrap().source, source);
        // Across the room each is a smaller part of the camera's whole view.
        lay(&mut editor, &[], Frame::Room, None).unwrap();
        let room = editor.project.surface(&a).unwrap().source_quad.unwrap();
        let (room_left, room_right) = xs(&room);
        assert!(
            room_left > 0.0 && room_right - room_left < a_right - a_left,
            "{room:?}"
        );
        // A picture of their own again, in one undo step each way.
        assert_eq!(own(&mut editor, &[]), 2);
        assert!(editor.project.surface(&a).unwrap().source_quad.is_none());
        assert_eq!(own(&mut editor, &[]), 0);
        editor.undo();
        assert!(editor.project.surface(&a).unwrap().source_quad.is_some());
    }

    #[test]
    fn surfaces_without_a_scan_are_skipped_and_named() {
        let (mut editor, a, _) = two_boxes();
        let elsewhere = editor
            .project
            .surfaces
            .iter()
            .find(|s| editor.scans.get(&s.output).is_none())
            .map(|s| s.id.clone())
            .unwrap();
        let done = lay(
            &mut editor,
            &[a.clone(), elsewhere.clone()],
            Frame::Room,
            None,
        )
        .unwrap();
        assert_eq!(done.surfaces, [a]);
        assert_eq!(done.skipped, std::slice::from_ref(&elsewhere));
        assert!(lay(&mut editor, &[elsewhere], Frame::Room, None).is_err());
        assert!(lay(&mut editor, &["nope".into()], Frame::Room, None).is_err());
        assert!(lay(&mut editor, &[], Frame::Room, Some("nope")).is_err());
    }
}
