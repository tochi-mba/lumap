//! New, copied and pasted surfaces: each lands beside the one it would cover, so none hides
//! another, and is selected.

use super::{Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_core::words::count;

/// How far down and to the right of the surface it would cover a new one lands, in pixels of
/// the projector.
pub const STEP_PX: f64 = 24.0;

/// `warp` where it is, or as many steps down and right as it takes to lie on no other surface
/// of `output`.
pub(super) fn beside(project: &Project, output: &str, warp: WarpKind) -> WarpKind {
    let Some(o) = project.output(output) else {
        return warp;
    };
    let step = Vec2::new(
        STEP_PX / f64::from(o.width.max(1)),
        STEP_PX / f64::from(o.height.max(1)),
    );
    let taken: Vec<Vec<Vec2>> = project
        .surfaces_for_output(output)
        .iter()
        .map(|s| s.warp.points())
        .collect();
    let mut place = warp;
    // Each surface is in the way of one step at most.
    for _ in 0..taken.len() {
        let points = place.points();
        if !taken.iter().any(|t| same_place(t, &points, step)) {
            break;
        }
        place = place.map_points(|p| p + step);
    }
    place
}

/// Whether every point of `a` is less than half a step from its point of `b`.
fn same_place(a: &[Vec2], b: &[Vec2], step: Vec2) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| (p.x - q.x).abs() < step.x * 0.5 && (p.y - q.y).abs() < step.y * 0.5)
}

/// What the status line says of surfaces that were just made.
pub(super) fn added_words(ids: &[String]) -> String {
    match ids {
        [one] => format!("Added {one}. Ctrl+Z takes it back."),
        many => format!(
            "Added {}. Ctrl+Z takes them back.",
            count(many.len(), "surface")
        ),
    }
}

/// Moves the surface `id` of `p` off the one it covers. It is not in its own way.
pub(super) fn step_aside(p: &mut Project, id: &str) {
    let Some(at) = p.surfaces.iter().position(|s| s.id == id) else {
        return;
    };
    let mut own = p.surfaces.remove(at);
    own.warp = beside(p, &own.output, own.warp);
    p.surfaces.insert(at, own);
}

impl Editor {
    /// Pastes copies of `clips` onto projector `output`, on top, in one undo step, and selects
    /// them. Returns their ids; none in show mode.
    pub fn paste_surfaces(&mut self, clips: &[Surface], output: &str) -> Vec<String> {
        if self.show_mode || clips.is_empty() || self.project.output(output).is_none() {
            return Vec::new();
        }
        let label = match clips {
            [one] => format!("Paste {}", one.id),
            many => format!("Paste {}", count(many.len(), "surface")),
        };
        let mut ids = Vec::new();
        let ok = self.edit_named(label, |p| {
            for clip in clips {
                let id = p.fresh_id(&format!("{}-copy", clip.id));
                let mut s = clip.clone();
                s.warp = beside(p, output, s.warp);
                s.id.clone_from(&id);
                s.output = output.to_string();
                s.locked = false;
                s.z = p.next_z_for_output(output);
                // What it showed may have been deleted since.
                if p.source(&s.source).is_none() {
                    if let Some(first) = p.sources.first() {
                        s.source.clone_from(&first.id);
                    }
                }
                p.surfaces.push(s);
                p.normalize_surface_order(output);
                ids.push(id);
            }
        });
        if !ok || ids.is_empty() {
            return Vec::new();
        }
        self.selection = Selection::Surface {
            id: ids[0].clone(),
            mask: None,
        };
        self.extra_selected = ids[1..].to_vec();
        self.status = added_words(&ids);
        ids
    }
}

#[cfg(test)]
#[path = "beside_tests.rs"]
mod tests;
