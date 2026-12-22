//! The show [First light](super) makes: one projector that glows over its whole picture, and
//! then one of six pieces on the whole wall or on one thing the camera found. It is an ordinary
//! show, which the editor goes on with.

use crate::displays::MonitorInfo;
use crate::scan::map_room::{self, Place, Standing};
use crate::state::{Editor, Selection};
use lumap_core::looks;
use lumap_core::project::{
    BlendMode, Project, RoomEffect, RoomTuning, Source, SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::features::polygon_area;

/// The light the wall glows in: warm, even to the edge of the picture, and far from white, so
/// it is kind to a dark room.
pub const GLOW: [f32; 4] = [0.86, 0.52, 0.26, 1.0];
/// The id of that light in the show.
const GLOW_ID: &str = "warm-light";
/// The most things offered beside the whole wall.
const MOST_THINGS: usize = 4;
/// How much of a projector's picture a place covers to be as good as the whole wall: what a new
/// scan takes for the wall itself too (`WHOLE_PICTURE` in `scan/rematch.rs`).
const WHOLE_PICTURE: f64 = 0.9;
/// The size of a projector that is not there: what most of them show.
const PRACTICE: (u32, u32) = (1920, 1080);

/// Something to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// A look, by its name.
    Look(&'static str),
    /// An effect that plays with the room, which needs the camera to have seen it.
    Room(RoomEffect),
}

impl Piece {
    /// What it is called.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Look(name) => name,
            Self::Room(effect) => effect.label(),
        }
    }
}

/// The six to pick from: with the room `known`, two of them play with what is really on the
/// wall. Those need the whole wall, so on one `thing` there are other looks in their place.
#[must_use]
pub const fn pieces(known: bool, thing: bool) -> [Piece; 6] {
    let (second, third) = if known && !thing {
        (
            Piece::Room(RoomEffect::Trace),
            Piece::Room(RoomEffect::Snow),
        )
    } else {
        (
            Piece::Look("Water caustics"),
            Piece::Look("Cherry blossoms"),
        )
    };
    [
        Piece::Look("Northern lights"),
        second,
        third,
        Piece::Look("Sky lanterns"),
        Piece::Look("Kyoto rain window"),
        Piece::Look("Campfire"),
    ]
}

/// A thing the camera found, to play something on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    /// The projector that lights it.
    pub projector: String,
    /// Its place in the scan's list.
    pub index: usize,
    /// What it is called.
    pub name: String,
}

/// A show called `name` with one projector on each of `displays`, all in the warm light.
#[must_use]
pub fn lit_show(name: &str, displays: &[MonitorInfo]) -> Project {
    let mut show = glowing(name);
    for d in displays {
        add_projector(&mut show, (d.width, d.height), Some(d));
    }
    show
}

/// The same with one projector that is on no display.
#[must_use]
pub fn practice_show(name: &str) -> Project {
    let mut show = glowing(name);
    add_projector(&mut show, PRACTICE, None);
    show
}

fn glowing(name: &str) -> Project {
    Project {
        name: name.to_string(),
        sources: vec![Source {
            id: GLOW_ID.into(),
            kind: SourceKind::Solid { color: GLOW },
        }],
        ..Project::default()
    }
}

fn add_projector(show: &mut Project, (width, height): (u32, u32), on: Option<&MonitorInfo>) {
    let id = show.fresh_id(&format!("projector-{}", show.outputs.len() + 1));
    show.outputs.push(lumap_core::project::Output {
        id: id.clone(),
        width: width.max(1),
        height: height.max(1),
        enabled: true,
        blend: lumap_core::blend::EdgeBlend::none(),
        color: lumap_core::project::ColorAdjust::default(),
        placement: on.map(|d| lumap_core::project::Placement {
            monitor: d.name.clone(),
            x: d.x,
            y: d.y,
        }),
        display: None,
        overlay: None,
        scan: None,
    });
    let wall = wall_of(&id);
    show.surfaces.push(whole_wall(&wall, &id));
}

/// The surface over the whole picture of projector `id`.
fn whole_wall(id: &str, projector: &str) -> Surface {
    let warp = WarpKind::Quad(Quad::full_frame());
    crate::state::surface_shaped(id, projector, GLOW_ID, 0, warp, Vec::new())
}

/// What the surface over the whole picture of projector `id` is called.
fn wall_of(id: &str) -> String {
    format!("{id}-wall")
}

/// The surfaces over the whole picture of each projector, by projector.
fn walls(p: &Project) -> Vec<(String, String)> {
    p.outputs
        .iter()
        .map(|o| (o.id.clone(), wall_of(&o.id)))
        .filter(|(_, wall)| p.surface(wall).is_some())
        .collect()
}

/// The surface whose corners are dragged to fit the wall: the one projector's whole picture.
#[must_use]
pub fn to_fit(p: &Project) -> Option<String> {
    walls(p).into_iter().next().map(|(_, wall)| wall)
}

/// The things worth offering beside the whole wall, the largest first, each with a name of its
/// own. A place that is as good as the whole wall is not one of them, and neither is one the
/// scan would not map by itself.
#[must_use]
pub fn things(editor: &Editor) -> Vec<Thing> {
    let walls = walls(&editor.project);
    // The wall's own surface is on it, or it is most of the picture of a projector that has
    // one: a surface over the whole picture counts as on no one place, so the scan does not say.
    let whole = |p: &Place, has_wall: bool| {
        matches!(&p.standing, Standing::InShow(id) if walls.iter().any(|(_, w)| w == id))
            || (has_wall && polygon_area(&p.outline) > WHOLE_PICTURE)
    };
    let mut found: Vec<(f64, Thing)> = Vec::new();
    for o in &editor.project.outputs {
        let has_wall = walls.iter().any(|(projector, _)| *projector == o.id);
        for p in map_room::places(editor, &o.id) {
            if p.doubt.is_none() && p.standing != Standing::Off && !whole(&p, has_wall) {
                let thing = Thing {
                    projector: o.id.clone(),
                    index: p.index,
                    name: p.name.clone(),
                };
                found.push((polygon_area(&p.outline), thing));
            }
        }
    }
    found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    found.truncate(MOST_THINGS);
    let mut things: Vec<Thing> = Vec::with_capacity(found.len());
    for (_, mut thing) in found {
        let same = things.iter().filter(|t| t.name == thing.name).count();
        if same > 0 {
            thing.name = format!("{} {}", thing.name, same + 1);
        }
        things.push(thing);
    }
    things
}

/// The surfaces a run that was closed in the middle had made for things.
#[must_use]
pub fn made_before(editor: &Editor) -> Vec<String> {
    let walls = walls(&editor.project);
    let outputs = editor.project.outputs.iter();
    outputs
        .flat_map(|o| map_room::places(editor, &o.id))
        .filter_map(|p| match p.standing {
            Standing::InShow(id) if walls.iter().all(|(_, w)| *w != id) => Some(id),
            _ => None,
        })
        .collect()
}

/// What plays in a show that was closed in the middle, and on which thing (`None` for the whole
/// wall). `None` when nothing of what can be picked is on.
#[must_use]
pub fn worn(editor: &Editor) -> Option<(Piece, Option<Thing>)> {
    let p = &editor.project;
    let piece_on = |id: &str| {
        let shown = p.surface(id).filter(|s| s.visible)?;
        piece_of(p, &shown.source)
    };
    if let Some(piece) = walls(p).iter().find_map(|(_, wall)| piece_on(wall)) {
        return Some((piece, None));
    }
    things(editor).into_iter().find_map(|thing| {
        let places = map_room::places(editor, &thing.projector);
        let place = places.into_iter().find(|p| p.index == thing.index)?;
        let Standing::InShow(id) = place.standing else {
            return None;
        };
        piece_on(&id).map(|piece| (piece, Some(thing)))
    })
}

/// The piece that made the content `source`.
fn piece_of(p: &Project, source: &str) -> Option<Piece> {
    let mut every = pieces(true, false).into_iter().chain(pieces(false, false));
    every.find(|piece| match piece {
        Piece::Look(name) => looks::find(name).is_some_and(|l| l.source_id() == source),
        Piece::Room(effect) => p.outputs.iter().any(|o| room_id(*effect, &o.id) == source),
    })
}

/// Puts `piece` on the whole wall, or on the one thing `on`, in place of whatever this put there
/// before, and selects where it plays. `made` remembers the surfaces made for things, so that
/// only those are ever taken away again.
///
/// # Errors
///
/// Why it could not: the show is live, or there is nowhere to put it.
pub fn wear(
    editor: &mut Editor,
    piece: Piece,
    on: Option<&Thing>,
    made: &mut Vec<String>,
) -> Result<(), String> {
    if editor.show_mode {
        return Err(map_room::LIVE.into());
    }
    let thing = match on {
        Some(t) => {
            let had = editor.project.surfaces.len();
            let id = map_room::map_one(editor, &t.projector, t.index)?;
            if editor.project.surfaces.len() > had {
                made.push(id.clone());
            }
            Some(id)
        }
        None => None,
    };
    let walls = walls(&editor.project);
    let first = thing
        .clone()
        .or_else(|| walls.first().map(|(_, wall)| wall.clone()))
        .ok_or("There is no picture on the wall to put it on.")?;
    let gone: Vec<String> = made
        .iter()
        .filter(|id| Some(*id) != thing.as_ref())
        .cloned()
        .collect();
    let done = editor.edit_named(format!("Put {} on the wall", piece.name()), |p| {
        p.surfaces.retain(|s| !gone.contains(&s.id));
        for (_, wall) in &walls {
            if let Some(s) = p.surface_mut(wall) {
                s.visible = thing.is_none();
            }
        }
        if let Some(id) = &thing {
            if let Some(s) = p.surface_mut(id) {
                s.visible = true;
            }
            dress(p, id, "", piece);
        } else {
            for (projector, wall) in &walls {
                dress(p, wall, projector, piece);
            }
        }
        forget_what_is_not_shown(p);
    });
    if !done {
        return Err(map_room::LIVE.into());
    }
    made.retain(|id| !gone.contains(id));
    editor.selection = Selection::Surface {
        id: first,
        mask: None,
    };
    editor.extra_selected.clear();
    editor.reload_sources();
    Ok(())
}

/// Points `surface` at `piece`, drawn for `projector` when it is one that plays with the room.
fn dress(p: &mut Project, surface: &str, projector: &str, piece: Piece) {
    match piece {
        Piece::Look(name) => {
            if let Some(look) = looks::find(name) {
                look.apply(p, surface);
            }
        }
        Piece::Room(effect) => {
            let id = room_id(effect, projector);
            if p.source(&id).is_none() {
                p.sources.push(Source {
                    id: id.clone(),
                    kind: SourceKind::Room {
                        projector: projector.to_string(),
                        effect,
                        color: effect.default_color(),
                        speed: 1.0,
                        text: String::new(),
                        tuning: RoomTuning::default(),
                    },
                });
            }
            p.put_on(surface, &id);
            if let Some(s) = p.surface_mut(surface) {
                s.blend_mode = BlendMode::Normal;
            }
        }
    }
}

fn room_id(effect: RoomEffect, projector: &str) -> String {
    let name: String = effect
        .label()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{name}-{projector}")
}

/// Takes the pieces tried before, and the warm light, out of the show once nothing shows them.
/// Content somebody brought themselves stays.
fn forget_what_is_not_shown(p: &mut Project) {
    let projectors: Vec<String> = p.outputs.iter().map(|o| o.id.clone()).collect();
    let mut ours = vec![GLOW_ID.to_string()];
    for piece in pieces(true, false).into_iter().chain(pieces(false, false)) {
        match piece {
            Piece::Look(name) => ours.extend(looks::find(name).map(looks::Look::source_id)),
            Piece::Room(effect) => ours.extend(projectors.iter().map(|id| room_id(effect, id))),
        }
    }
    ours.retain(|id| !p.source_in_use(id));
    p.sources.retain(|s| !ours.contains(&s.id));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "wear_tests.rs"]
mod tests;
