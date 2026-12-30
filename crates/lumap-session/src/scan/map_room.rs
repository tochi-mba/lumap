//! Map the room: the things a scan found become named surfaces, all in one edit and one undo
//! step. The finish sheet of a scan, the strip on the canvas, the `map_room` command and the lab
//! all go through [`map_room`], and read the same list of places from [`places`].
//!
//! Nothing here changes a surface the show already has. A place that one of them is on already
//! is left alone and said, and so is a place that is not worth a surface, with the reason.

use super::rematch::{fit_on, remember_suggestion};
use super::ScanData;
use crate::outline_surface::{bounding_quad, make_true, slug, Guard, Ruler, GUARD};
use crate::state::{starting_content, surface_shaped, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
#[cfg(test)]
use lumap_core::project::CutWhenHidden;
use lumap_core::project::{is_valid_id, Project, Source, Surface};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::words::count;
use lumap_vision::features::polygon_area;
use lumap_vision::find::{Suggestion, SuggestionKind};
use lumap_vision::room_model::{RoomFace, RoomModel};
use std::borrow::Cow;
use std::sync::Arc;

#[path = "map_room_cutouts.rs"]
pub mod cutouts;

pub use cutouts::{
    delete_child_filling_wall, is_cut_child, remove_linked_cut, set_child_visible,
    set_cut_when_hidden,
};

/// The undo step's name.
pub const STEP: &str = "Map the room";

/// Said while the show is live.
pub const LIVE: &str = "Leave show mode to change the surfaces.";

/// Said when there is nothing left to add, because the show has it all.
pub const ALL_IN_SHOW: &str = "Everything the scan found is in your show already.";

/// Said when the places that could be added are all switched off.
pub const ALL_OFF: &str = "Every place is switched off. Switch on the ones you want.";

/// A place thinner than this many projector pixels is not mapped by itself. [`GUARD`] can take
/// its width off both long sides, so under four of them less than half of the place would be
/// left to light.
const THIN: f64 = 4.0 * GUARD;

/// Why the scan would not map a place by itself. A person can still switch it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// The projector's light only grazes it ([`lumap_vision::square::SHALLOW`]).
    Shallow,
    /// It is a sliver, with little room for a picture.
    Thin,
}

impl Doubt {
    /// The reason in a few words, to stand after a name or a number.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Shallow => "too shallow to map",
            Self::Thin => "too thin to map",
        }
    }

    /// The reason in full.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::Shallow => {
                "The projector's light only grazes this one, so a picture on it comes out \
                 stretched and dim. Switch it on to use it anyway."
            }
            Self::Thin => {
                "This one is so thin that little of a picture would fit on it. Switch it on to \
                 use it anyway."
            }
        }
    }
}

/// Where a place stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It becomes a surface when the room is mapped.
    On,
    /// It is left out: somebody switched it off, or the scan has a doubt about it.
    Off,
    /// This surface of the show is on it already.
    InShow(String),
}

/// A place the scan found.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its place in the scan's list ([`ScanData::found`]).
    pub index: usize,
    /// What it is called: the person's name for it, else the scan's.
    pub name: String,
    /// Its outline in shares of the projector's picture.
    pub outline: Vec<Vec2>,
    /// Whether it is on, off or in the show.
    pub standing: Standing,
    /// Why the scan would leave it out.
    pub doubt: Option<Doubt>,
}

impl Place {
    /// Whether it becomes a surface when the room is mapped.
    #[must_use]
    pub fn on(&self) -> bool {
        self.standing == Standing::On
    }

    /// Whether the show has a surface on it.
    #[must_use]
    pub fn in_show(&self) -> bool {
        matches!(self.standing, Standing::InShow(_))
    }

    /// Its name and how it stands, as a screen reader says it: `Door, on`.
    #[must_use]
    pub fn spoken(&self) -> String {
        let name = &self.name;
        match (&self.standing, self.doubt) {
            (Standing::InShow(_), _) => format!("{name}, in your show"),
            (Standing::On, _) => format!("{name}, on"),
            (Standing::Off, Some(doubt)) => format!("{name}, off, {}", doubt.words()),
            (Standing::Off, None) => format!("{name}, off"),
        }
    }
}

/// How many places stand how.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// On: they become surfaces.
    pub on: usize,
    /// Switched off by a person.
    pub off: usize,
    /// Left out because the light only grazes them.
    pub shallow: usize,
    /// Left out because they are slivers.
    pub thin: usize,
    /// In the show already.
    pub in_show: usize,
}

impl Tally {
    /// Counts `places`.
    #[must_use]
    pub fn of(places: &[Place]) -> Self {
        let mut t = Self::default();
        for p in places {
            *match (&p.standing, p.doubt) {
                (Standing::On, _) => &mut t.on,
                (Standing::InShow(_), _) => &mut t.in_show,
                (Standing::Off, None) => &mut t.off,
                (Standing::Off, Some(Doubt::Shallow)) => &mut t.shallow,
                (Standing::Off, Some(Doubt::Thin)) => &mut t.thin,
            } += 1;
        }
        t
    }

    /// What is left out and why, `1 too shallow to map, 2 switched off`; empty when nothing is.
    #[must_use]
    pub fn left_out(&self) -> String {
        [
            (self.shallow, Doubt::Shallow.words()),
            (self.thin, Doubt::Thin.words()),
            (self.off, "switched off"),
        ]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, why)| format!("{n} {why}"))
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// The four corners and the cut-out a place gets as a surface, from its outline in shares of the
/// picture: a quad is pinned to its corners, anything else is a box round it that shows only
/// inside the outline. `None` when it has no area.
fn shape(kind: SuggestionKind, outline: &[Vec2]) -> Option<(Quad, Vec<Mask>)> {
    if outline.iter().any(|p| !p.is_finite()) || polygon_area(outline) < 1e-9 {
        return None;
    }
    if let (SuggestionKind::Quad, &[a, b, c, d]) = (kind, outline) {
        let corners = crate::outline_surface::normalize_top_edge([a, b, c, d]);
        return Some((Quad { corners }, Vec::new()));
    }
    let (quad, local) = bounding_quad(outline)?;
    Some((quad, vec![Mask::window(local)]))
}

/// The surface `found` becomes, still without a name of its own. With `guard` its sides that run
/// along a step back in the room are pulled in, unless too little would be left of it for
/// [`fit_on`] to know it again.
fn surface_of(scan: &ScanData, found: &Suggestion, guard: bool) -> Option<(Quad, Vec<Mask>)> {
    let whole = Guard { scan, on: false }.apply(&found.points);
    let kept = Guard { scan, on: guard }.apply(&found.points);
    let left = polygon_area(&kept) / polygon_area(&whole).max(1e-12);
    let outline = if (0.6..=1.0 + 1e-9).contains(&left) {
        kept
    } else {
        whole
    };
    shape(found.kind, &outline)
}

/// True when pixel decode collapsed so no surfaces should be offered or mapped.
fn is_collapsed(scan: &ScanData) -> bool {
    (!scan.corr.proj.is_empty() || scan.stats.valid_fraction.abs() > 0.0)
        && !super::store::room_model_io::effective_valid_fraction(scan)
            .partial_cmp(&lumap_vision::doubt::MIN_VALID_DECODE)
            .is_some_and(std::cmp::Ordering::is_ge)
}

/// Converts one [`RoomFace`] from a validated [`RoomModel`] into a projector-pixel [`Suggestion`].
fn suggestion_from_face(model: &RoomModel, face: &RoomFace) -> Option<Suggestion> {
    let points = model
        .face_polygon(face)
        .unwrap_or_else(|| face.frame.map(|[x, y]| Vec2::new(x, y)).to_vec());
    if points.len() < 3 || points.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let kind = if face.curve.is_some() {
        SuggestionKind::Circle
    } else if points.len() == 4 {
        SuggestionKind::Quad
    } else {
        SuggestionKind::Polygon
    };
    let label = if !face.name.trim().is_empty() {
        face.name.clone()
    } else if !face.kind.trim().is_empty() {
        face.kind.clone()
    } else {
        face.id.clone()
    };
    Some(Suggestion {
        kind,
        points,
        score: face.sure.clamp(0.0, 1.0),
        label,
    })
}

/// Suggestions mapped for `scan`: empty on collapsed decodes, deduplicated [`RoomModel`] faces
/// on real decoded scans, and `scan.found` otherwise.
fn suggestions_for_scan(scan: &ScanData) -> Cow<'_, [Suggestion]> {
    if is_collapsed(scan) {
        return Cow::Owned(Vec::new());
    }
    if scan.stats.valid_fraction > 0.0 {
        let model = scan.room_model();
        let faces: Vec<Suggestion> = model
            .face
            .iter()
            .filter_map(|face| suggestion_from_face(&model, face))
            .collect();
        if !faces.is_empty() {
            return Cow::Owned(faces);
        }
    }
    Cow::Borrowed(&scan.found)
}

/// What the scan itself says against mapping the place at `index`.
fn doubt(scan: &ScanData, items: &[Suggestion], from_found: bool, index: usize) -> Option<Doubt> {
    if from_found {
        let stretch = scan.stretch.get(index).copied().flatten();
        if stretch.is_some_and(|v| v > lumap_vision::square::SHALLOW) {
            return Some(Doubt::Shallow);
        }
    }
    let points = &items.get(index)?.points;
    // The area over the longest way across: the width of a strip, near enough for any shape.
    let across = points
        .iter()
        .flat_map(|a| points.iter().map(|b| a.distance(*b)))
        .fold(0.0, f64::max);
    (polygon_area(points) < THIN * across.max(1.0)).then_some(Doubt::Thin)
}

/// The surface of the show that is on each place of `scan`, if one is. Every surface counts for
/// the one place it fits best, so a surface on a door says nothing about the panel in the door.
fn taken(project: &Project, scan: &ScanData, items: &[Suggestion]) -> Vec<Option<String>> {
    let quads: Vec<Option<[Vec2; 4]>> = items
        .iter()
        .map(|f| surface_of(scan, f, false).map(|(quad, _)| quad.corners))
        .collect();
    let mut out = vec![None; quads.len()];
    for s in project.surfaces_for_output(&scan.projector) {
        let best = quads
            .iter()
            .enumerate()
            .filter_map(|(i, q)| Some((i, fit_on(s, q.as_ref()?)?)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((i, _)) = best {
            out[i].get_or_insert_with(|| s.id.clone());
        }
    }
    out
}

/// Everything the scan of `projector` found, in the scan's own order, and how each place stands
/// against the show as it is now. Empty without a scan.
#[must_use]
pub fn places(editor: &Editor, projector: &str) -> Vec<Place> {
    let Some(scan) = editor.scans.get(projector) else {
        return Vec::new();
    };
    let items = suggestions_for_scan(&scan);
    let from_found = matches!(items, Cow::Borrowed(_));
    let whole = Guard {
        scan: &scan,
        on: false,
    };
    taken(&editor.project, &scan, &items)
        .into_iter()
        .zip(items.iter())
        .enumerate()
        .map(|(index, (surface, found))| {
            let doubt = doubt(&scan, &items, from_found, index);
            let switched = editor.scans.found_switch(projector, index);
            let standing = match surface {
                Some(id) => Standing::InShow(id),
                None if switched.unwrap_or(doubt.is_none()) => Standing::On,
                None => Standing::Off,
            };
            Place {
                index,
                name: editor
                    .scans
                    .found_name(projector, index)
                    .unwrap_or(&found.label)
                    .to_string(),
                outline: whole.apply(&found.points),
                standing,
                doubt,
            }
        })
        .collect()
}

/// The place under a point of the picture (0 to 1 each way): the smallest one there, so a panel
/// in a door can be reached.
#[must_use]
pub fn place_at(places: &[Place], at: Vec2) -> Option<&Place> {
    places
        .iter()
        .filter(|p| p.outline.len() > 2 && Mask::window(p.outline.clone()).contains(at))
        .min_by(|a, b| polygon_area(&a.outline).total_cmp(&polygon_area(&b.outline)))
}

/// The surfaces of `projector` that the last scan left where they were, because it could not
/// place them: they stand where their things used to be.
#[must_use]
pub fn left_behind(project: &Project, projector: &str) -> Vec<String> {
    project
        .surfaces_for_output(projector)
        .iter()
        .filter(|s| s.is_left_behind())
        .map(|s| s.id.clone())
        .collect()
}

/// What to map.
#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    /// One projector, or every projector with a scan.
    pub projector: Option<&'a str>,
    /// Places to leave out besides those that are off, by name.
    pub leave_out: &'a [String],
    /// Keep the light off steps back in the room ([`Guard`]).
    pub guard: bool,
}

/// What mapping the room did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mapped {
    /// The surfaces it made, the largest first.
    pub added: Vec<String>,
    /// How the places stood when it was asked.
    pub tally: Tally,
    /// Surfaces that stand where their things used to be ([`left_behind`]).
    pub left_behind: Vec<String>,
    /// Surfaces trimmed because two unrelated surfaces overlapped.
    pub trimmed: Vec<String>,
}

impl Mapped {
    /// What happened, in sentences.
    #[must_use]
    pub fn said(&self) -> String {
        let mut said = vec![format!(
            "Mapped the room: {} added.",
            count(self.added.len(), "surface")
        )];
        let out = self.tally.left_out();
        if !out.is_empty() {
            said.push(format!("Left out: {out}."));
        }
        if self.tally.in_show > 0 {
            said.push(format!("{} in your show already.", self.tally.in_show));
        }
        if !self.left_behind.is_empty() {
            said.push(behind_words(&self.left_behind));
        }
        if !self.trimmed.is_empty() {
            said.push(cutouts::OVERLAP_NOTICE.into());
        }
        said.push("One Undo takes them all away.".into());
        said.join(" ")
    }
}

/// What to do about surfaces a scan left behind.
#[must_use]
pub fn behind_words(names: &[String]) -> String {
    let (stand, each) = if names.len() == 1 {
        ("stands", "it onto its thing")
    } else {
        ("stand", "each one onto its thing")
    };
    format!(
        "{} still {stand} where the scan before had it: drag {each}, or undo the last scan, scan \
         again and press Use new places.",
        names.join(", ")
    )
}

/// The scans to map, in the order of the show's projectors, or why there are none.
fn scans(editor: &Editor, projector: Option<&str>) -> Result<Vec<Arc<ScanData>>, String> {
    if let Some(id) = projector {
        if editor.project.output(id).is_none() {
            return Err(format!("No projector {id}."));
        }
    }
    let ids: Vec<&str> = editor
        .project
        .outputs
        .iter()
        .map(|o| o.id.as_str())
        .filter(|id| projector.is_none_or(|p| p == *id))
        .collect();
    let ready: Vec<_> = ids.iter().filter_map(|id| editor.scans.get(id)).collect();
    if !ready.is_empty() {
        return Ok(ready);
    }
    let who = projector.unwrap_or("The room");
    Err(if ids.iter().any(|id| editor.scans.loading(id)) {
        format!("{who}'s scan is still loading. Try again in a moment.")
    } else {
        format!("{who} has no scan yet. Scan the room first.")
    })
}

/// Turns off the places called one of `names`; an error names one that is not there.
fn leave_out(found: &mut [(Arc<ScanData>, Vec<Place>)], names: &[String]) -> Result<(), String> {
    for name in names {
        let wanted = name.trim();
        let mut any = false;
        for (scan, places) in &mut *found {
            let items = suggestions_for_scan(scan);
            for p in &mut *places {
                let label = items
                    .get(p.index)
                    .map_or(p.name.as_str(), |s| s.label.as_str());
                if p.name.eq_ignore_ascii_case(wanted) || label.eq_ignore_ascii_case(wanted) {
                    any = true;
                    if p.on() {
                        p.standing = Standing::Off;
                        p.doubt = None;
                    }
                }
            }
        }
        if !any {
            let all: Vec<&str> = found
                .iter()
                .flat_map(|(_, places)| places.iter().map(|p| p.name.as_str()))
                .collect();
            return Err(format!(
                "The scan found nothing called {wanted:?}. It found: {}.",
                all.join(", ")
            ));
        }
    }
    Ok(())
}

/// The name a place's surface starts from: the place's own as an id, else the scan's, else
/// `surface`.
fn base_name(place: &Place, label: &str) -> String {
    [slug(&place.name), slug(label)]
        .into_iter()
        .find(|id| is_valid_id(id))
        .unwrap_or_else(|| "surface".into())
}

/// A surface still to be named and given content: the name it starts from, and the surface.
type Draft = (String, Surface);

/// The surfaces for the places of `scan` that are on, the largest first, so that a small one
/// lies over the big one it stands on. One that is cut to an outline is a true rectangle on the
/// wall it is on; the scan goes on knowing its place by the box round it.
fn drafts(scan: &ScanData, places: &[Place], guard: bool) -> Vec<Draft> {
    let items = suggestions_for_scan(scan);
    let from_found = matches!(items, Cow::Borrowed(_));
    let ruler = std::cell::OnceCell::new();
    let mut drafts: Vec<(f64, Draft)> = places
        .iter()
        .filter(|p| p.on())
        .filter_map(|p| {
            let found = items.get(p.index)?;
            let (quad, masks) = surface_of(scan, found, guard)?;
            let warp = WarpKind::Quad(quad);
            let mut s = surface_shaped("", &scan.projector, "", 0, warp, masks);
            if from_found && p.index < scan.found.len() {
                remember_suggestion(&mut s, scan, p.index);
            }
            make_true(&mut s, ruler.get_or_init(|| Ruler::of(scan)));
            Some((polygon_area(&p.outline), (base_name(p, &found.label), s)))
        })
        .collect();
    drafts.sort_by(|(a, _), (b, _)| {
        if (b - a).abs() <= 1e-12 {
            std::cmp::Ordering::Equal
        } else {
            b.total_cmp(a)
        }
    });
    drafts.into_iter().map(|(_, draft)| draft).collect()
}

/// The show's first content, put there first when the show has none.
fn first_content(p: &mut Project) -> String {
    if let Some(s) = p.sources.first() {
        return s.id.clone();
    }
    let kind = starting_content();
    let id = p.fresh_id(kind.label());
    p.sources.push(Source {
        id: id.clone(),
        kind,
    });
    id
}

/// Makes a surface on every place that is on, all with the show's first content, in one undo
/// step called [`STEP`], and selects them all, so the next look picked goes on every one.
/// Surfaces the show has are not touched.
///
/// # Errors
///
/// Why nothing was added: the show is live, there is no scan, the scan found nothing, the show
/// has it all, or everything is switched off.
pub fn map_room(editor: &mut Editor, ask: Ask<'_>) -> Result<Mapped, String> {
    if editor.show_mode {
        return Err(LIVE.into());
    }
    let mut found: Vec<(Arc<ScanData>, Vec<Place>)> = scans(editor, ask.projector)?
        .into_iter()
        .map(|scan| {
            let places = places(editor, &scan.projector);
            (scan, places)
        })
        .collect();
    if found.iter().all(|(_, places)| places.is_empty()) {
        return Err(NOTHING.into());
    }
    leave_out(&mut found, ask.leave_out)?;
    let every: Vec<Place> = found.iter().flat_map(|(_, p)| p.iter().cloned()).collect();
    let tally = Tally::of(&every);
    let drafts: Vec<Draft> = found
        .iter()
        .flat_map(|(scan, places)| drafts(scan, places, ask.guard))
        .collect();
    if drafts.is_empty() {
        let out = tally.left_out();
        return Err(if out.is_empty() {
            ALL_IN_SHOW.into()
        } else if tally.off == every.len() {
            ALL_OFF.into()
        } else {
            format!("There is nothing new to add. Left out: {out}.")
        });
    }
    let left_behind = found
        .iter()
        .flat_map(|(scan, _)| left_behind(&editor.project, &scan.projector))
        .collect();
    let mut added = Vec::new();
    let mut trimmed = Vec::new();
    let done = editor.edit_named(STEP, |p| {
        let source = first_content(p);
        for (name, mut s) in drafts {
            s.id = p.fresh_id(&name);
            s.source.clone_from(&source);
            s.z = p.next_z_for_output(&s.output);
            added.push(s.id.clone());
            p.surfaces.push(s);
        }
        cutouts::apply_new_cutouts(p, &added);
        cutouts::apply_dark_obstacle_cutouts(p, &found, &added);
        trimmed = cutouts::apply_overlap_trims(p, &added);
        added.retain(|id| p.surface(id).is_some());
        for (scan, _) in &found {
            p.normalize_surface_order(&scan.projector);
        }
    });
    if !done {
        return Err(LIVE.into());
    }
    select(editor, &added);
    let mapped = Mapped {
        added,
        tally,
        left_behind,
        trimmed,
    };
    editor.status = mapped.said();
    Ok(mapped)
}

/// Makes a surface on the one place at `index` of the scan of `projector`, somebody having
/// picked it, whatever the scan has against it. A place the show has a surface on already gives
/// that surface. Returns the surface's id; what is on it is the show's first content.
///
/// # Errors
///
/// Why there is none: the show is live, there is no such place, or it has no area.
pub fn map_one(editor: &mut Editor, projector: &str, index: usize) -> Result<String, String> {
    if editor.show_mode {
        return Err(LIVE.into());
    }
    let scan = editor.scans.get(projector).ok_or(NOTHING)?;
    let mut place = places(editor, projector)
        .into_iter()
        .nth(index)
        .ok_or(NOTHING)?;
    if let Standing::InShow(id) = place.standing {
        return Ok(id);
    }
    place.standing = Standing::On;
    let (name, mut s) = drafts(&scan, &[place], true).pop().ok_or(NOTHING)?;
    let mut id = String::new();
    let done = editor.edit_named(format!("Map {name}"), |p| {
        s.source = first_content(p);
        s.id = p.fresh_id(&name);
        s.z = p.next_z_for_output(projector);
        id.clone_from(&s.id);
        p.surfaces.push(s);
        p.normalize_surface_order(projector);
    });
    if done {
        Ok(id)
    } else {
        Err(LIVE.into())
    }
}

/// [`map_room`] as the command does it, with the light kept off steps back in the room, and what
/// it did in sentences.
pub(crate) fn command(
    editor: &mut Editor,
    projector: Option<&str>,
    leave_out: &[String],
) -> Result<String, String> {
    let ask = Ask {
        projector,
        leave_out,
        guard: true,
    };
    map_room(editor, ask).map(|done| done.said())
}

/// Selects these surfaces together: what is picked in the Library then goes on all of them.
pub fn select(editor: &mut Editor, surfaces: &[String]) {
    let Some((first, rest)) = surfaces.split_first() else {
        return;
    };
    editor.selection = Selection::Surface {
        id: first.clone(),
        mask: None,
    };
    editor.extra_selected = rest.to_vec();
}

/// Said when a scan found nothing to map.
pub const NOTHING: &str = "The scan found no flat places. In Design, Tools, Pick Surface outlines \
     a thing you click on the wall photo; or scan again with the camera seeing more of the room.";

/// A scan of a 320 by 180 picture that found upright boxes, each a label with its left, top,
/// width and height in projector pixels: for tests here and in the app.
#[cfg(any(test, feature = "test-sandbox"))]
#[doc(hidden)]
#[must_use]
pub fn scan_of(projector: &str, things: &[(&str, [f64; 4])]) -> ScanData {
    let mut scan = super::leaning_scan(projector);
    scan.found = things
        .iter()
        .map(|(label, [x, y, w, h])| Suggestion {
            kind: SuggestionKind::Quad,
            points: vec![
                Vec2::new(*x, *y),
                Vec2::new(x + w, *y),
                Vec2::new(x + w, y + h),
                Vec2::new(*x, y + h),
            ],
            score: 0.9,
            label: (*label).into(),
        })
        .collect();
    scan.stretch = vec![Some(1.0); things.len()];
    scan
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "map_room_tests.rs"]
mod tests;
