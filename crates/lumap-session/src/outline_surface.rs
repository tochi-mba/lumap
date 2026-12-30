//! Headless outline/suggestion surface builders and depth-edge step guards. What shape an outline
//! gets on the wall is worked out in `shape`.

use crate::scan::ScanData;
use crate::state::Editor;
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::project::Surface;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::find::Suggestion;
use lumap_vision::wand::Outline;
use shape::Shape;
pub(crate) use shape::{apply_shape, lit_box, lit_outline, make_true, Ruler};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod drawn_room;
mod shape;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod shape_tests;

/// How far in, in projector pixels, the sides of a new surface that run along a step back in the
/// room are pulled: about the scan map's error right at such an edge.
pub const GUARD: f64 = 4.0;

/// Whether, and against which scan, a new surface's sides are kept off depth edges.
#[derive(Clone, Copy)]
pub struct Guard<'a> {
    /// The scan whose steps and size are used.
    pub scan: &'a ScanData,
    /// False leaves the outline as found.
    pub on: bool,
}

impl Guard<'_> {
    /// An outline in projector pixels, guarded when on, as normalised output coordinates.
    pub fn apply(&self, px: &[Vec2]) -> Vec<Vec2> {
        let size = (
            f64::from(self.scan.photo.width),
            f64::from(self.scan.photo.height),
        );
        let pts = if self.on {
            guard(self.scan, px, GUARD).0
        } else {
            px.to_vec()
        };
        pts.iter()
            .map(|p| Vec2::new(p.x / size.0, p.y / size.1))
            .collect()
    }
}

/// An outline in projector pixels with the sides that run along a step back in the room pulled
/// in by `by` pixels, and which sides those were. A side is on a step when most of it, seen by
/// the camera, is.
pub fn guard(scan: &ScanData, px: &[Vec2], by: f64) -> (Vec<Vec2>, Vec<usize>) {
    guard_with_joins(scan, px, by, &[], false)
}

/// Like [`guard`], but honors optional join-derived step ownership metadata when provided.
///
/// When a side matches a [`lumap_vision::depth::JoinStep`] edge and `is_nearer` agrees with the
/// face standing nearer the projector, that side is kept exact (never pulled in). Otherwise a
/// far-side step edge or any unmatched step edge falls back to pulling in by `by` pixels.
#[must_use]
pub fn guard_with_joins(
    scan: &ScanData,
    px: &[Vec2],
    by: f64,
    joins: &[lumap_vision::depth::JoinStep],
    is_nearer: bool,
) -> (Vec<Vec2>, Vec<usize>) {
    let n = px.len();
    if n < 3 || by <= 0.0 {
        return (px.to_vec(), Vec::new());
    }
    let on_step: Vec<usize> = (0..n)
        .filter(|&i| {
            let (a, b) = (px[i], px[(i + 1) % n]);
            let parts = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
            let seen: Vec<Vec2> = (0..=parts)
                .filter_map(|k| scan.map.sample(a + (b - a) * (k as f64 / parts as f64)))
                .collect();
            if seen.len() * 2 <= parts {
                return false;
            }
            if let (Some(&first), Some(&last)) = (seen.first(), seen.last()) {
                if let Some(nearer_is_a) = lumap_vision::depth::step_owner_for_segment(
                    joins,
                    first,
                    last,
                    f64::from(lumap_vision::depth::SPACING),
                ) {
                    return nearer_is_a != is_nearer;
                }
            }
            scan.steps.along(&seen) >= 0.5
        })
        .collect();
    let mut sides = vec![0.0; n];
    for i in &on_step {
        sides[*i] = by;
    }
    (lumap_core::inset::inset(px, &sides), on_step)
}

/// Normalises a quad's corner winding to clockwise in Y-down screen coordinates and rotates the
/// corners so the top-most edge becomes `corners[0] -> corners[1]`.
///
/// This keeps upright text and labels from turning 90 degrees sideways on tall or narrow faces.
#[must_use]
pub(crate) fn normalize_top_edge(mut corners: [Vec2; 4]) -> [Vec2; 4] {
    let area2: f64 = (0..4).map(|i| corners[i].cross(corners[(i + 1) % 4])).sum();
    if area2 < 0.0 {
        corners.swap(1, 3);
    }
    let best = (0..4)
        .min_by(|&a, &b| {
            let mid_y = |i: usize| f64::midpoint(corners[i].y, corners[(i + 1) % 4].y);
            mid_y(a)
                .total_cmp(&mid_y(b))
                .then_with(|| corners[a].x.total_cmp(&corners[b].x))
        })
        .unwrap_or(0);
    [
        corners[best],
        corners[(best + 1) % 4],
        corners[(best + 2) % 4],
        corners[(best + 3) % 4],
    ]
}

/// A found area's name as a surface id: `"Tall panel, left 2"` gives `tall-panel-left-2`.
/// Letters and digits are kept, every run of anything else becomes one `-`.
#[must_use]
pub fn slug(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Adds the biggest straight screen the scan allows on `output`: a surface that looks upright
/// and rectangular from where the camera stood. `clear` keeps it to wall with nothing standing
/// in front; otherwise it is the whole picture squared up. One undo step. Returns the new
/// surface's id.
pub fn add_straight_screen(
    editor: &mut Editor,
    output: &str,
    clear: bool,
) -> Result<String, String> {
    use lumap_vision::screen::Cover;
    let scan = editor.scans.get(output).ok_or_else(|| {
        if editor.scans.loading(output) {
            format!("{output}'s scan is still loading. Try again in a moment.")
        } else {
            format!("{output} has no scan yet. Scan the room first.")
        }
    })?;
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let cover = if clear {
        Cover::ClearWall
    } else {
        Cover::Picture
    };
    let screen = lumap_vision::screen::straight(&scan.corr, w / h, cover).ok_or(
        "The scan shows no flat wall big enough for a screen. Aim the camera so it sees more of \
         the wall, then scan again.",
    )?;
    let quad = Quad {
        corners: screen.corners.map(|p| Vec2::new(p.x / w, p.y / h)),
    };
    editor
        .add_surface_shaped(output, "screen", WarpKind::Quad(quad), Vec::new())
        .ok_or_else(|| "Leave show mode to add a surface.".into())
}

/// Turns every detected area into one connected surface: the level rectangle round them on their
/// wall when nearly all of them are on one, else the upright box round them in the projector's
/// picture, since no one wall's rectangle holds them. One undo step. Says which it made.
pub fn add_all_as_one(
    editor: &mut Editor,
    output: &str,
    suggestions: &[Suggestion],
    size: (f64, f64),
) {
    let place = |p: &Vec2| Vec2::new(p.x / size.0, p.y / size.1);
    let places: Vec<Vec<Vec2>> = suggestions
        .iter()
        .map(|s| s.points.iter().map(place).collect())
        .collect();
    let scan = editor.scans.get(output);
    if let Some(shape) = scan.and_then(|scan| Ruler::of(&scan).shape_round(&places)) {
        if let Some(id) = add_shape(editor, output, "scanned-wall", &shape) {
            editor.status = made_words(editor, &id);
        }
    } else if let Some((quad, _)) = bounding_quad(&places.concat()) {
        let warp = WarpKind::Quad(quad);
        if let Some(id) = editor.add_surface_shaped(output, "scanned-wall", warp, Vec::new()) {
            editor.status = format!(
                "Made {id}, a plain box round them all: they are not on one flat wall, so a \
                 picture on it may lean."
            );
        }
    }
}

/// What was made, and whether its shape is a guess.
fn made_words(editor: &Editor, id: &str) -> String {
    match editor.project.surface(id).and_then(Surface::shape_guess) {
        Some(guess) => format!("Made {id}. {}", guess.words()),
        None => format!("Made {id}, square and level on the wall it is on."),
    }
}

/// Adds a surface for a picked outline: pinned to its corners when it has four clear ones, else
/// its true shape on the wall it is on. Says what it made.
pub fn add_outline(editor: &mut Editor, output: &str, o: &Outline, guard: Guard<'_>) {
    if let Some(q) = &o.quad {
        let c = guard.apply(q);
        let quad = Quad {
            corners: [c[0], c[1], c[2], c[3]],
        };
        editor.add_surface_shaped(output, "object", WarpKind::Quad(quad), Vec::new());
    } else {
        let pts = guard.apply(&o.points);
        let shape = Ruler::of(guard.scan).shape(&pts);
        if let Some(id) = shape.and_then(|shape| add_shape(editor, output, "object", &shape)) {
            editor.status = made_words(editor, &id);
        }
    }
}

/// The upright box round an outline, and the outline in shares of that box. `None` for fewer
/// than three points.
pub(crate) fn bounding_quad(pts: &[Vec2]) -> Option<(Quad, Vec<Vec2>)> {
    if pts.len() < 3 {
        return None;
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in pts {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let (w, h) = ((hi.x - lo.x).max(1e-6), (hi.y - lo.y).max(1e-6));
    let quad = Quad {
        corners: [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)],
    };
    let local: Vec<Vec2> = pts
        .iter()
        .map(|p| Vec2::new((p.x - lo.x) / w, (p.y - lo.y) / h))
        .collect();
    Some((quad, local))
}

/// Adds a surface with an outline's shape. One undo step. Returns its id, or `None` while the show
/// is live.
fn add_shape(editor: &mut Editor, output: &str, name: &str, shape: &Shape) -> Option<String> {
    let (masks, guessed) = (shape.masks(), shape.guessed());
    editor.add_surface_guessed(output, name, WarpKind::Quad(shape.quad), masks, guessed)
}

/// Adds a surface for an outline of any shape, given in the output's 0..1 space, as
/// [`add_outline_surface`] does. When the projector has a scan, the sides that run along a step
/// back in the room are first pulled in by `guard_px` projector pixels (0: not at all). One undo
/// step. Returns its id and the sides pulled in.
pub fn add_guarded_outline_surface(
    editor: &mut Editor,
    output: &str,
    name: &str,
    points: &[[f64; 2]],
    guard_px: f64,
) -> Result<(String, Vec<usize>), String> {
    let Some(scan) = editor.scans.get(output).filter(|_| guard_px > 0.0) else {
        return add_outline_surface(editor, output, name, points).map(|id| (id, Vec::new()));
    };
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let px: Vec<Vec2> = points
        .iter()
        .map(|[x, y]| Vec2::new(x * w, y * h))
        .collect();
    let (moved, sides) = guard(&scan, &px, guard_px);
    let back: Vec<[f64; 2]> = moved.iter().map(|p| [p.x / w, p.y / h]).collect();
    add_outline_surface(editor, output, name, &back).map(|id| (id, sides))
}

/// Adds a surface for an outline of any shape, given in the output's 0..1 space: a level
/// rectangle on the wall the outline is on, that shows only inside the outline. Without a scan it
/// is the upright box round the outline, and the surface says its shape is a guess. One undo step.
/// Returns its id.
pub fn add_outline_surface(
    editor: &mut Editor,
    output: &str,
    name: &str,
    points: &[[f64; 2]],
) -> Result<String, String> {
    if editor.project.output(output).is_none() {
        return Err(format!("No projector {output}."));
    }
    if editor.show_mode {
        return Err("Leave show mode to add a surface.".into());
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("An outline's corners are numbers from 0 to 1.".into());
    }
    let pts: Vec<Vec2> = points.iter().map(|[x, y]| Vec2::new(*x, *y)).collect();
    let (lo, hi) = pts.iter().fold(
        (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    if pts.len() < 3 || hi.x - lo.x < 1e-4 || hi.y - lo.y < 1e-4 {
        return Err("An outline needs three corners at least, and some area.".into());
    }
    let shape = match editor.scans.get(output) {
        Some(scan) => Ruler::of(&scan).shape(&pts),
        None => Shape::boxed(&pts),
    };
    shape
        .and_then(|shape| add_shape(editor, output, name, &shape))
        .ok_or_else(|| "An outline needs three corners at least.".into())
}

/// Projects a child polygon given in normalised output space (`0..1`) into a parent quad
/// surface's local `0..1` space, returning a hard-edged [`Mask::hole`] ready to push onto
/// `parent.masks`. Returns `None` if `parent` is not a quad, its homography is degenerate,
/// or fewer than three vertices unmap cleanly.
#[must_use]
pub fn cutout_in_surface(parent: &Surface, child_outline_norm: &[Vec2]) -> Option<Mask> {
    let WarpKind::Quad(q) = &parent.warp else {
        return None;
    };
    let h = q.homography().ok()?;
    let local: Vec<Vec2> = child_outline_norm
        .iter()
        .filter_map(|&p| h.unmap(p))
        .filter(|p| p.is_finite())
        .collect();
    if local.len() < 3 || lumap_vision::features::polygon_area(&local) < 1e-6 {
        return None;
    }
    Some(Mask::hole(local))
}

/// Builds a hard-edged [`Mask::window`] rounding the four corners of a convex quad (in the
/// quad's pixel coordinate frame) while keeping the four extrapolated crossings as the warp's
/// corners. Uses an inscribed polyline of circular arcs so no pixel outside the round is lit
/// and existing project files need no schema change.
#[must_use]
pub fn rounded_window_mask(corners: &[Vec2; 4], radii_px: &[f64; 4]) -> Option<Mask> {
    if radii_px.iter().all(|&r| !r.is_finite() || r <= 0.0) {
        return None;
    }
    let h = Quad { corners: *corners }.homography().ok()?;
    let outline = lumap_vision::side::crossings_quad::rounded_quad_outline(corners, radii_px, 12);
    let local: Vec<Vec2> = outline
        .into_iter()
        .map(|p| h.unmap(p).filter(|q| q.is_finite()))
        .collect::<Option<_>>()?;
    (local.len() >= 3).then(|| Mask::window(local))
}

/// Cuts an outline out of a surface (a hole where the object is).
pub fn cut_out(editor: &mut Editor, surface: &str, o: &Outline, size: (f64, f64)) {
    let Some(s) = editor.project.surface(surface).cloned() else {
        return;
    };
    let WarpKind::Quad(q) = &s.warp else {
        editor.status = "Cut-outs from the wall photo need a four-corner surface.".into();
        return;
    };
    let Ok(h) = q.homography() else { return };
    let local: Vec<Vec2> = o
        .points
        .iter()
        .filter_map(|p| h.unmap(Vec2::new(p.x / size.0, p.y / size.1)))
        .collect();
    if local.len() < 3 {
        return;
    }
    let id = surface.to_string();
    editor.edit(move |p| {
        if let Some(s) = p.surface_mut(&id) {
            s.masks.push(Mask::hole(local));
        }
    });
}

/// Re-rectifies an existing surface onto its scan's level physical wall plane in one undo step,
/// keeping its visible outline and any existing cutouts. Returns `Err` if live, locked, missing
/// a scan, or not a four-corner surface.
pub fn remake_surface_true(editor: &mut Editor, id: &str) -> Result<(), String> {
    if editor.show_mode {
        return Err("Cannot change shapes while the show is live.".into());
    }
    let Some(surface) = editor.project.surface(id).cloned() else {
        return Err(format!("Surface {id} was not found."));
    };
    if surface.locked {
        return Err("Locked. Press L to unlock.".into());
    }
    if !matches!(surface.warp, WarpKind::Quad(_)) {
        return Err("Only four-corner surfaces can be remade true.".into());
    }
    let scan = editor
        .scans
        .get(&surface.output)
        .ok_or_else(|| format!("{} has no scan yet. Scan the room first.", surface.output))?;
    let ruler = Ruler::of(&scan);
    let mut updated = surface;
    let before_warp = updated.warp.clone();
    let before_masks = updated.masks.clone();
    let before_guess = updated.guessed.clone();
    make_true(&mut updated, &ruler);
    if updated.warp == before_warp
        && updated.masks == before_masks
        && updated.guessed == before_guess
    {
        return Ok(());
    }
    let target = id.to_string();
    let label = format!("Remake {target} true");
    let done = editor.edit_named(label, |p| {
        if let Some(s) = p.surface_mut(&target) {
            s.warp = updated.warp.clone();
            s.masks.clone_from(&updated.masks);
            s.guessed.clone_from(&updated.guessed);
        }
    });
    if done {
        Ok(())
    } else {
        Err("Cannot change shapes while the show is live.".into())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_found_areas_name_becomes_a_valid_surface_id() {
        for (label, id) in [
            ("Tall panel, left", "tall-panel-left"),
            ("Wide panel, top right 2", "wide-panel-top-right-2"),
            ("Round, middle", "round-middle"),
            ("  Flat face!  ", "flat-face"),
        ] {
            let got = slug(label);
            assert_eq!(got, id);
            assert!(lumap_core::project::is_valid_id(&got), "{got}");
        }
        // Nothing usable gives nothing, and the surface falls back to a plain name.
        assert_eq!(slug(", ,"), "");
        assert!(!lumap_core::project::is_valid_id(&slug(", ,")));
    }

    #[test]
    fn an_outline_becomes_a_surface_over_its_box_that_shows_only_inside_it() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let before = editor.project.surfaces.len();
        let tri = [[0.2, 0.2], [0.6, 0.3], [0.4, 0.7]];
        let id = add_outline_surface(&mut editor, &output, "bowl", &tri).unwrap();
        assert!(id.starts_with("bowl"), "{id}");
        let surface = editor.project.surface(&id).unwrap();
        let WarpKind::Quad(q) = &surface.warp else {
            panic!("an outline's surface is a quad over its box");
        };
        assert_eq!(q.corners[0], Vec2::new(0.2, 0.2));
        assert_eq!(q.corners[2], Vec2::new(0.6, 0.7));
        assert_eq!(
            surface.shape_guess(),
            Some(lumap_core::project::ShapeGuess::Upright),
            "with no scan it says that it is a guess"
        );
        assert_eq!(surface.masks.len(), 1);
        assert!(!surface.masks[0].subtract);
        let m = &surface.masks[0].points;
        assert!(
            (m[1].x - 1.0).abs() < 1e-9 && (m[1].y - 0.2).abs() < 1e-9,
            "{m:?}"
        );
        assert!(
            (m[2].x - 0.5).abs() < 1e-9 && (m[2].y - 1.0).abs() < 1e-9,
            "{m:?}"
        );
        editor.undo();
        assert_eq!(editor.project.surfaces.len(), before);
        for (points, why) in [
            (&[[0.1, 0.1], [0.5, 0.5]][..], "three corners"),
            (&[[0.1, 0.1], [0.5, 0.1], [0.9, 0.1]][..], "some area"),
            (&[[0.1, f64::NAN], [0.5, 0.1], [0.9, 0.5]][..], "numbers"),
        ] {
            let said = add_outline_surface(&mut editor, &output, "x", points).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        let said = add_outline_surface(&mut editor, "nowhere", "x", &tri).unwrap_err();
        assert!(said.contains("No projector"), "{said}");
    }

    #[test]
    fn a_straight_screen_is_one_undoable_surface_and_needs_a_scan() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let before = editor.project.surfaces.len();
        let why = add_straight_screen(&mut editor, &output, false).unwrap_err();
        assert!(why.contains("no scan yet"), "{why}");
        editor.scans.put(crate::scan::leaning_scan(&output));
        for clear in [false, true] {
            let id = add_straight_screen(&mut editor, &output, clear).unwrap();
            let surface = editor.project.surface(&id).unwrap();
            assert_eq!(surface.output, output);
            let WarpKind::Quad(q) = &surface.warp else {
                panic!("a straight screen is a corner-pinned quad");
            };
            assert!(q
                .corners
                .iter()
                .all(|c| (0.0..=1.0).contains(&c.x) && (0.0..=1.0).contains(&c.y)));
            let (top, bottom) = (
                q.corners[1].x - q.corners[0].x,
                q.corners[2].x - q.corners[3].x,
            );
            assert!((top - bottom).abs() > 0.01, "{:?}", q.corners);
        }
        assert_eq!(editor.project.surfaces.len(), before + 2);
        editor.undo();
        assert_eq!(editor.project.surfaces.len(), before + 1);
    }

    #[test]
    fn only_the_sides_on_a_step_back_in_the_room_are_pulled_in() {
        let mut scan = crate::scan::leaning_scan("p");
        let (cols, rows) = (160usize.div_ceil(6), 90usize.div_ceil(6));
        scan.steps = lumap_vision::depth::Steps {
            spacing: 6,
            size: (cols, rows),
            jump: (0..rows)
                .flat_map(|_| (0..cols).map(|x| Some(if x * 6 > 100 { 20.0 } else { 0.0 })))
                .collect(),
        };
        let rect = [
            Vec2::new(100.0, 40.0),
            Vec2::new(224.0, 40.0),
            Vec2::new(224.0, 140.0),
            Vec2::new(100.0, 140.0),
        ];
        let (moved, sides) = guard(&scan, &rect, GUARD);
        assert_eq!(sides, [1], "{moved:?}");
        assert!((moved[1].x - 220.0).abs() < 1e-6 && (moved[2].x - 220.0).abs() < 1e-6);
        assert_eq!(moved[0], rect[0]);
        assert_eq!(guard(&scan, &rect, 0.0), (rect.to_vec(), Vec::new()));

        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        scan.projector.clone_from(&output);
        editor.scans.put(scan);
        let n = |p: Vec2| [p.x / 320.0, p.y / 180.0];
        let points: Vec<[f64; 2]> = rect.iter().map(|p| n(*p)).collect();
        let (id, sides) =
            add_guarded_outline_surface(&mut editor, &output, "box", &points, GUARD).unwrap();
        assert_eq!(sides, [1]);
        // What it lights ends short of the step; its corners are square to the wall.
        let lit = lit_outline(editor.project.surface(&id).unwrap()).unwrap();
        assert!((lit[1].x - 220.0 / 320.0).abs() < 1e-6, "{lit:?}");
        assert!((lit[0].x - 100.0 / 320.0).abs() < 1e-6, "{lit:?}");
        let (_, none) =
            add_guarded_outline_surface(&mut editor, &output, "box", &points, 0.0).unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn cutout_in_surface_maps_child_polygon_to_parent_uv_space() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let parent_id = editor
            .add_surface_shaped(
                &output,
                "wall",
                WarpKind::Quad(Quad {
                    corners: [
                        Vec2::new(0.1, 0.2),
                        Vec2::new(0.9, 0.2),
                        Vec2::new(0.9, 0.8),
                        Vec2::new(0.1, 0.8),
                    ],
                }),
                Vec::new(),
            )
            .unwrap();
        let parent = editor.project.surface(&parent_id).unwrap();
        let child = [
            Vec2::new(0.3, 0.35),
            Vec2::new(0.5, 0.35),
            Vec2::new(0.5, 0.65),
            Vec2::new(0.3, 0.65),
        ];
        let hole = cutout_in_surface(parent, &child).unwrap();
        assert!(hole.subtract);
        assert!((hole.points[0].x - 0.25).abs() < 1e-9);
        assert!((hole.points[0].y - 0.25).abs() < 1e-9);
        assert!((hole.points[2].x - 0.5).abs() < 1e-9);
        assert!((hole.points[2].y - 0.75).abs() < 1e-9);

        let mut curved = parent.clone();
        curved.warp = WarpKind::Bezier(lumap_core::warp::BezierMesh::flat(2, 2).unwrap());
        assert!(cutout_in_surface(&curved, &child).is_none());
    }

    #[test]
    fn guard_with_joins_keeps_nearer_side_and_pulls_in_far_side() {
        let mut scan = crate::scan::leaning_scan("p");
        let (cols, rows) = (160usize.div_ceil(6), 90usize.div_ceil(6));
        scan.steps = lumap_vision::depth::Steps {
            spacing: 6,
            size: (cols, rows),
            jump: (0..rows)
                .flat_map(|_| (0..cols).map(|x| Some(if x * 6 > 100 { 20.0 } else { 0.0 })))
                .collect(),
        };
        let rect = [
            Vec2::new(100.0, 40.0),
            Vec2::new(224.0, 40.0),
            Vec2::new(224.0, 140.0),
            Vec2::new(100.0, 140.0),
        ];
        let p0 = scan.map.sample(rect[1]).unwrap();
        let p1 = scan.map.sample(rect[2]).unwrap();
        let joins = [lumap_vision::depth::JoinStep {
            p0,
            p1,
            nearer_is_a: true,
            uncertainty_px: 0.5,
        }];
        let (near_pts, near_sides) = guard_with_joins(&scan, &rect, GUARD, &joins, true);
        assert!(near_sides.is_empty(), "{near_sides:?}");
        assert_eq!(near_pts, rect);

        let (far_pts, far_sides) = guard_with_joins(&scan, &rect, GUARD, &joins, false);
        assert_eq!(far_sides, [1], "{far_sides:?}");
        assert!((far_pts[1].x - 220.0).abs() < 1e-6);
    }

    #[test]
    fn normalize_top_edge_keeps_tall_narrow_quad_upright() {
        let tl = Vec2::new(0.40, 0.10);
        let tr = Vec2::new(0.55, 0.10);
        let br = Vec2::new(0.55, 0.90);
        let bl = Vec2::new(0.40, 0.90);

        // Rotated 90 degrees (starts at TR) -> rotated back to [TL, TR, BR, BL].
        assert_eq!(normalize_top_edge([tr, br, bl, tl]), [tl, tr, br, bl]);
        // Counter-clockwise winding (starts at TL, goes down first) -> flipped clockwise.
        assert_eq!(normalize_top_edge([tl, bl, br, tr]), [tl, tr, br, bl]);
    }

    #[test]
    fn rounded_box_mask_roundtrips_toml_and_software_render_lights_nothing_outside_round() {
        use lumap_core::project::{
            BlendMode, ColorAdjust, Crop, Fit, Output, Project, Source, SourceKind,
        };
        use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
        use lumap_render::software;
        use lumap_sources::SourceSet;
        use lumap_vision::side::crossings_quad::inside_rounded_quad;
        use std::path::Path;

        let (w, h) = (160u32, 120u32);
        let corners_px = [
            Vec2::new(20.0, 20.0),
            Vec2::new(140.0, 20.0),
            Vec2::new(140.0, 100.0),
            Vec2::new(20.0, 100.0),
        ];
        let radii = [12.0; 4];
        let mask = rounded_window_mask(&corners_px, &radii).unwrap();
        assert!(!mask.subtract);
        assert!(mask.feather.abs() < 1e-6);

        let mut project = Project::default();
        project.outputs.push(Output {
            id: "wall".into(),
            width: w,
            height: h,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: ColorAdjust {
                gamma: 1.0,
                ..ColorAdjust::default()
            },
            placement: None,
            overlay: None,
            scan: None,
            display: None,
        });
        project.sources.push(Source {
            id: "white".into(),
            kind: SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
        });
        let norm = |p: Vec2| Vec2::new(p.x / f64::from(w), p.y / f64::from(h));
        project.surfaces.push(Surface {
            id: "tray".into(),
            output: "wall".into(),
            source: "white".into(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(Quad {
                corners: corners_px.map(norm),
            }),
            masks: vec![mask.clone()],
            locked: false,
            pins: Vec::new(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        });

        // A show saved with a rounded mask opens identically (no schema bump required).
        let saved = toml::to_string(&project).unwrap();
        let loaded: Project = toml::from_str(&saved).unwrap();
        assert_eq!(loaded.surfaces[0].masks, vec![mask]);

        // Rendering with the software oracle lights no pixel outside the rounded boundary.
        let (mut sources, errs) = SourceSet::open(&loaded, Path::new("."));
        assert!(errs.is_empty(), "{errs:?}");
        sources.poll();
        let scene = Scene::build(&loaded, "wall", &sources, DEFAULT_MESH_DENSITY).unwrap();
        let img = software::render_at(&scene, w, h);
        for y in 0..h {
            for x in 0..w {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let px = img.get_pixel(x, y).0;
                // Exclude the 1-texel bilinear anti-aliasing skirt of MaskRaster around the arc.
                let near_inside = [-1.5, 0.0, 1.5].into_iter().any(|dx| {
                    [-1.5, 0.0, 1.5].into_iter().any(|dy| {
                        inside_rounded_quad(Vec2::new(p.x + dx, p.y + dy), &corners_px, &radii)
                    })
                });
                if !near_inside {
                    assert_eq!(
                        [px[0], px[1], px[2]],
                        [0, 0, 0],
                        "lit outside rounded corner at ({x}, {y}): {px:?}"
                    );
                }
            }
        }
        assert!(img.get_pixel(80, 60).0[0] > 200);
        for (x, y) in [(21, 21), (138, 21), (138, 98), (21, 98)] {
            assert_eq!(&img.get_pixel(x, y).0[..3], &[0, 0, 0], "({x}, {y})");
        }
    }
}
