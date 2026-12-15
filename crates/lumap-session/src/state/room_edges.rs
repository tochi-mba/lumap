//! The edges of the room the scans found, and the light on them: the one list the editor, the
//! lab, the phone remote and the companion all read, and the switch they all use.
//!
//! Whether an edge is lit is never kept anywhere: it is read from the show each time, by what
//! lies along the edge, so undo, deleting the surface in Layers, opening another show and a
//! new scan all leave the list telling the truth.

use super::{Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::{EdgeLook, Project, Surface, TakenOff};
use lumap_core::warp::WarpKind;
use lumap_vision::room_features::{FeatureKind, RoomFeature};

/// Two lines this far from parallel, in degrees, are two edges.
const TURN: f64 = 6.0;
/// Light this far from an edge, as a share of the picture's height, lies on another one.
const BESIDE: f64 = 0.04;
/// A surface no thicker than this share of the picture's height is light along an edge, not a
/// picture that happens to cross it.
const THIN: f64 = 0.07;

/// The light on an edge, read from the show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdgeLight {
    /// None.
    Off,
    /// Lit by the switch.
    On {
        /// The surface that lights it.
        surface: String,
        /// Its look, while it shows what one of the looks shows.
        look: Option<EdgeLook>,
        /// Whether a person changed it since.
        changed: bool,
    },
    /// Switched off, and the surface kept in Layers.
    Kept {
        /// The hidden surface.
        surface: String,
    },
    /// Lit by a surface the person made.
    Covered {
        /// That surface.
        surface: String,
    },
}

impl EdgeLight {
    /// Whether light lies on the edge now.
    #[must_use]
    pub const fn is_on(&self) -> bool {
        matches!(self, Self::On { .. } | Self::Covered { .. })
    }

    /// The surface that lights it, or would.
    #[must_use]
    pub fn surface(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::On { surface, .. } | Self::Kept { surface } | Self::Covered { surface } => {
                Some(surface)
            }
        }
    }

    /// One word for JSON: `off`, `on`, `kept` or `covered`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On { .. } => "on",
            Self::Kept { .. } => "kept",
            Self::Covered { .. } => "covered",
        }
    }
}

/// An edge of the room as a list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeRow {
    /// The projector whose scan found it.
    pub projector: String,
    /// What to switch it by: its id in the scan (`"ledge-2"`), or the surface's when the last
    /// scan did not find the edge again.
    pub id: String,
    /// What it is called, no two alike in the list.
    pub name: String,
    /// What it is; `None` when the last scan did not find it again.
    pub kind: Option<FeatureKind>,
    /// Why it is where it is in the list, in a sentence.
    pub why: &'static str,
    /// Whether the scan vouches for it.
    pub sure: bool,
    /// Whether light looks bad there.
    pub keep_dark: bool,
    /// How good it is to light, 0 to 1.
    pub score: f64,
    /// Where light goes, in shares of the projector's picture.
    pub quad: [Vec2; 4],
    /// Away from the thing the edge belongs to, across the edge.
    pub normal: [f64; 2],
    /// Its shape in the camera's photo, in shares of it; empty when not known.
    pub seen: Vec<Vec2>,
    /// The light on it now.
    pub light: EdgeLight,
}

impl EdgeRow {
    /// The row as the lab, the phone remote and the companion read it.
    #[must_use]
    pub fn json(&self) -> serde_json::Value {
        let round = |v: f64| (v * 10_000.0).round() / 10_000.0;
        let look = match &self.light {
            EdgeLight::On { look, .. } => look.map(EdgeLook::name),
            _ => None,
        };
        serde_json::json!({
            "projector": self.projector,
            "id": self.id,
            "name": self.name,
            "kind": self.kind.map(FeatureKind::name),
            "label": self.kind.map(FeatureKind::label),
            "why": self.why,
            "sure": self.sure,
            "keep_dark": self.keep_dark,
            "score": round(self.score),
            "outline": self.quad.map(|p| [round(p.x), round(p.y)]),
            "normal": self.normal.map(round),
            "light": self.light.name(),
            "surface": self.light.surface(),
            "look": look,
        })
    }
}

/// Something the list of edges has to say about one projector's scan, or about having none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeNote {
    /// The projector it is about; `None` when no projector has a scan.
    pub projector: Option<String>,
    /// What it says, in a sentence or two.
    pub said: String,
    /// Whether a scan puts it right.
    pub scan: bool,
}

/// A strip as the line along its middle and its thickness, in projector pixels.
#[derive(Clone, Copy)]
struct Line {
    ends: [Vec2; 2],
    thick: f64,
}

impl Line {
    fn of(quad: &[Vec2; 4], (w, h): (f64, f64)) -> Self {
        let [a, b, c, d] = quad.map(|p| Vec2::new(p.x * w, p.y * h));
        let across = a.distance(b) + d.distance(c);
        let down = a.distance(d) + b.distance(c);
        if across >= down {
            Self {
                ends: [a.lerp(d, 0.5), b.lerp(c, 0.5)],
                thick: down / 2.0,
            }
        } else {
            Self {
                ends: [a.lerp(b, 0.5), d.lerp(c, 0.5)],
                thick: across / 2.0,
            }
        }
    }

    /// How well `light` lies along this edge: smaller is closer, `None` when it lies on
    /// something else.
    fn lit_by(&self, light: &Self, height: f64) -> Option<f64> {
        let ([a, b], [c, d]) = (self.ends, light.ends);
        let (l, m) = (a.distance(b), c.distance(d));
        // A spot has no direction: the light has to be on it.
        if l < 2.5 * self.thick {
            let off = a.lerp(b, 0.5).distance(c.lerp(d, 0.5));
            return (off <= 0.6 * self.thick.max(0.02 * height) && m <= 2.0 * l)
                .then_some(off / height);
        }
        let u = (b - a).scale(1.0 / l.max(1e-9));
        if u.cross(d - c).abs() > m * TURN.to_radians().sin() {
            return None;
        }
        let (s, t) = ((c - a).dot(u), (d - a).dot(u));
        let shared = (s.max(t).min(l) - s.min(t).max(0.0)).max(0.0);
        let off = u.cross(c.lerp(d, 0.5) - a).abs();
        let fits = shared >= 0.5 * l.min(m) && l.min(m) >= 0.35 * l.max(m);
        (fits && off <= BESIDE * height + 0.25 * light.thick)
            .then(|| off / height + 0.1 * (1.0 - shared / l.max(m)))
    }
}

/// The four corners light has on `f`; `None` for a shape that has not four.
fn corners(f: &RoomFeature) -> Option<[Vec2; 4]> {
    <[Vec2; 4]>::try_from(f.outline.as_slice()).ok()
}

/// A surface's corners when it is a plain quad.
fn quad_of(s: &Surface) -> Option<[Vec2; 4]> {
    match &s.warp {
        WarpKind::Quad(q) => Some(q.corners),
        WarpKind::Bezier(_) => None,
    }
}

/// An id for the surface that lights the edge called `name`: "Long ledge, upper left" gives
/// `long-ledge-upper-left`, which is what Layers shows.
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    if words.is_empty() {
        "edge".into()
    } else {
        words.join("-")
    }
}

impl Editor {
    /// Every edge the scans found with the light on it now: projector by projector in the
    /// show's order, each in the order a person reads the room, the ones the scan vouches for
    /// first. Switching one never moves it.
    #[must_use]
    pub fn room_edges(&self) -> Vec<EdgeRow> {
        let with_edges = self
            .project
            .outputs
            .iter()
            .filter(|o| {
                self.scans
                    .get(&o.id)
                    .is_some_and(|s| !s.features.is_empty())
            })
            .count();
        let mut out: Vec<EdgeRow> = Vec::new();
        for o in &self.project.outputs {
            let size = (f64::from(o.width.max(1)), f64::from(o.height.max(1)));
            let scan = self.scans.get(&o.id);
            let features = scan.as_ref().map_or(&[][..], |s| s.features.as_slice());
            let first = out.len();
            for f in features {
                let Some(quad) = corners(f) else { continue };
                let name = if with_edges > 1 {
                    format!("{}, projector {}", f.name, o.id)
                } else {
                    f.name.clone()
                };
                out.push(EdgeRow {
                    projector: o.id.clone(),
                    id: f.id.clone(),
                    name,
                    kind: Some(f.kind),
                    why: f.why.say(),
                    sure: f.sure,
                    keep_dark: f.keep_dark,
                    score: f.score,
                    quad,
                    normal: f.normal,
                    seen: f.seen.clone(),
                    light: EdgeLight::Off,
                });
            }
            let lost = read_lights(&self.project, &o.id, &mut out[first..], size);
            out.extend(lost);
        }
        tell_apart(&mut out);
        out
    }

    /// What stands between the show and a true list of its room's edges: no scan, one still
    /// loading or that cannot be used, one for a picture of another size, one that found
    /// nothing.
    #[must_use]
    pub fn room_edge_notes(&self) -> Vec<EdgeNote> {
        let scans = &self.scans;
        let outputs = &self.project.outputs;
        let blank =
            |id: &str| scans.get(id).is_none() && !scans.loading(id) && scans.error(id).is_none();
        if outputs.iter().all(|o| blank(&o.id)) {
            return vec![EdgeNote {
                projector: None,
                said: "Scan the room and lumap finds the shelves, frames and edges that look \
                       good lit."
                    .into(),
                scan: true,
            }];
        }
        outputs
            .iter()
            .filter_map(|o| {
                let id = &o.id;
                let (said, scan) = if scans.loading(id) {
                    (format!("Loading the scan of {id}."), false)
                } else if let Some(why) = scans.error(id) {
                    (format!("The scan of {id} cannot be used. {why}"), true)
                } else if let Some(s) = scans.get(id) {
                    let (w, h) = s.stats.projector_size;
                    if (w, h) != (o.width, o.height) {
                        let said = format!(
                            "{id} was scanned at {w} x {h} and is {} x {} now: light may miss \
                             the edges.",
                            o.width, o.height
                        );
                        (said, true)
                    } else if s.features.is_empty() {
                        let said = format!(
                            "The scan of {id} found no edge that looks good lit. A darker room \
                             shows more of them."
                        );
                        (said, true)
                    } else {
                        return None;
                    }
                } else {
                    (format!("{id} has no scan yet."), true)
                };
                Some(EdgeNote {
                    projector: Some(id.clone()),
                    said,
                    scan,
                })
            })
            .collect()
    }

    /// Switches the light on the edge `id` of `projector`'s scan, in one undo step, and says
    /// what that did. Switching on selects the surface. Switching off takes the surface away
    /// when it is as lumap made it, and hides it when a person changed it or a cue uses it.
    pub fn switch_room_edge(
        &mut self,
        projector: &str,
        id: &str,
        on: bool,
    ) -> Result<String, String> {
        let row = self
            .room_edges()
            .into_iter()
            .find(|r| r.projector == projector && r.id == id)
            .ok_or_else(|| format!("{projector} has no edge called {id}."))?;
        self.free_to_light()?;
        let name = row.name.clone();
        let said = match (&row.light, on) {
            (EdgeLight::Off | EdgeLight::Kept { .. }, true) => {
                self.make_room_for(&name);
                let mut lit = None;
                self.edit_even_live_named(true, Some(format!("Light on {name}")), |p| {
                    lit = Some(light(p, &row));
                });
                self.open_new_sources();
                if let Some(surface) = lit {
                    self.selection = Selection::Surface {
                        id: surface,
                        mask: None,
                    };
                    self.extra_selected.clear();
                }
                if self.game_has_the_wall() {
                    format!("Light on {name}. A game has the wall: it shows when the game ends.")
                } else {
                    format!("Light on {name}.")
                }
            }
            (EdgeLight::On { surface, .. }, false) => {
                let mut did = None;
                self.edit_even_live_named(true, Some(format!("Light off {name}")), |p| {
                    did = p.unlight_edge(surface);
                });
                self.drop_lost_selection();
                match did {
                    Some(TakenOff::HiddenChanged) => format!(
                        "Light off {name}. You changed {surface}, so it is hidden in Layers, not deleted."
                    ),
                    Some(TakenOff::HiddenUsed) => format!(
                        "Light off {name}. The show still uses {surface}, so it is hidden in Layers, not deleted."
                    ),
                    _ => format!("Light off {name}."),
                }
            }
            (EdgeLight::Covered { surface }, _) => {
                return Err(format!(
                    "{name} is already lit by {surface}, which you made: change it in Layers."
                ))
            }
            (EdgeLight::On { .. }, true) => format!("Light is already on {name}."),
            (EdgeLight::Off | EdgeLight::Kept { .. }, false) => {
                format!("No light is on {name}.")
            }
        };
        self.status.clone_from(&said);
        Ok(said)
    }

    /// Lights the edge `edge` (its name as the list has it, or its id), or takes its light
    /// off, and gives a lit one `look`: for whoever asks in words, the lab and the phone. No
    /// edge means every one. `projector` may be left out while one edge is meant.
    pub fn light_room_edge(
        &mut self,
        projector: Option<&str>,
        edge: Option<&str>,
        on: bool,
        look: Option<&str>,
    ) -> Result<String, String> {
        let look = match look {
            None => None,
            Some(name) => Some(EdgeLook::from_name(name).ok_or_else(|| {
                let all: Vec<&str> = EdgeLook::ALL.into_iter().map(EdgeLook::name).collect();
                format!("No look called {name}. The looks are {}.", all.join(", "))
            })?),
        };
        let Some(edge) = edge else {
            return self.switch_all_room_edges(on);
        };
        let rows: Vec<EdgeRow> = self
            .room_edges()
            .into_iter()
            .filter(|r| projector.is_none_or(|p| r.projector == p))
            .collect();
        let found: Vec<&EdgeRow> = rows
            .iter()
            .filter(|r| r.id == edge || r.name.eq_ignore_ascii_case(edge))
            .collect();
        let row = match found.as_slice() {
            [one] => *one,
            [] if rows.is_empty() => {
                return Err("No scan has found an edge there: scan the room first.".into())
            }
            [] => {
                let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
                return Err(format!(
                    "No edge called {edge}. There are: {}.",
                    names.join("; ")
                ));
            }
            many => {
                let names: Vec<&str> = many.iter().map(|r| r.name.as_str()).collect();
                return Err(format!("Which one: {}?", names.join("; ")));
            }
        };
        let said = self.switch_room_edge(&row.projector, &row.id, on)?;
        match look {
            Some(look) if on => self.set_room_edge_look(&row.projector, &row.id, look),
            _ => Ok(said),
        }
    }

    /// The list as the phone remote shows it: what each is called and whether it is lit.
    #[must_use]
    pub fn remote_room_edges(&self) -> Vec<lumap_control::web::RemoteEdge> {
        self.room_edges()
            .into_iter()
            .filter(|r| r.light.is_on() || (r.sure && !r.keep_dark))
            .map(|r| lumap_control::web::RemoteEdge {
                on: r.light.is_on(),
                yours: matches!(r.light, EdgeLight::Covered { .. }),
                projector: r.projector,
                id: r.id,
                name: r.name,
            })
            .collect()
    }

    /// Switches every edge the scan vouches for on, or every lit edge off, in one undo step.
    pub fn switch_all_room_edges(&mut self, on: bool) -> Result<String, String> {
        self.free_to_light()?;
        let rows: Vec<EdgeRow> = self
            .room_edges()
            .into_iter()
            .filter(|r| match &r.light {
                EdgeLight::Off | EdgeLight::Kept { .. } => on && r.sure && !r.keep_dark,
                EdgeLight::On { .. } => !on,
                EdgeLight::Covered { .. } => false,
            })
            .collect();
        if rows.is_empty() {
            return Ok(if on {
                "Every edge is lit already.".into()
            } else {
                "No edge is lit.".into()
            });
        }
        let edges = match rows.len() {
            1 => "1 edge".to_string(),
            n => format!("{n} edges"),
        };
        let mut kept = 0;
        if on {
            self.make_room_for("the room's edges");
            self.edit_even_live_named(true, Some(format!("Light on {edges}")), |p| {
                for r in &rows {
                    light(p, r);
                }
            });
            self.open_new_sources();
        } else {
            self.edit_even_live_named(true, Some(format!("Light off {edges}")), |p| {
                for surface in rows.iter().filter_map(|r| r.light.surface()) {
                    let did = p.unlight_edge(surface);
                    kept += usize::from(did.is_some_and(|d| d != TakenOff::Removed));
                }
            });
            self.drop_lost_selection();
        }
        let said = match (on, kept) {
            (true, _) => format!("Light on {edges}."),
            (false, 0) => format!("Light off {edges}."),
            (false, n) => format!(
                "Light off {edges}. {n} you changed or the show uses: hidden in Layers, not deleted."
            ),
        };
        self.status.clone_from(&said);
        Ok(said)
    }

    /// Gives the light on an edge another look, in one undo step.
    pub fn set_room_edge_look(
        &mut self,
        projector: &str,
        id: &str,
        look: EdgeLook,
    ) -> Result<String, String> {
        let row = self
            .room_edges()
            .into_iter()
            .find(|r| r.projector == projector && r.id == id)
            .ok_or_else(|| format!("{projector} has no edge called {id}."))?;
        let EdgeLight::On { surface, .. } = &row.light else {
            return Err(format!("Switch the light on {} on first.", row.name));
        };
        self.free_to_light()?;
        self.edit_even_live_named(
            true,
            Some(format!("{} on {}", look.label(), row.name)),
            |p| {
                p.set_edge_look(surface, look);
            },
        );
        self.open_new_sources();
        let said = format!("{} on {}.", look.label(), row.name);
        self.status.clone_from(&said);
        Ok(said)
    }

    /// Whether a game is being played on the wall.
    fn game_has_the_wall(&self) -> bool {
        self.project.game.enabled || self.builtin_game_active()
    }

    /// Lets the show be seen before something is put on it, unless a game is being played: a
    /// switch never ends one.
    fn make_room_for(&mut self, what: &str) {
        if !self.game_has_the_wall() {
            self.yield_stage_for_content(what);
        }
    }

    /// Why the light cannot be changed now, if it cannot.
    fn free_to_light(&self) -> Result<(), String> {
        if self.show_mode && !self.wall_can_be_borrowed() {
            return Err("A show is running: wait for it to end, or leave show mode.".into());
        }
        Ok(())
    }

    /// Selects nothing when the selected surface is gone.
    fn drop_lost_selection(&mut self) {
        if let Selection::Surface { id, .. } = &self.selection {
            if self.project.surface(id).is_none() {
                self.selection = Selection::None;
            }
        }
        let project = &self.project;
        self.extra_selected
            .retain(|id| project.surface(id).is_some());
    }
}

/// Puts the light of `row` on: the hidden one again, or a new one. Returns its surface.
fn light(p: &mut Project, row: &EdgeRow) -> String {
    if let EdgeLight::Kept { surface } = &row.light {
        if let Some(s) = p.surface_mut(surface) {
            s.visible = true;
        }
        return surface.clone();
    }
    let id = p.fresh_id(&slug(&row.name));
    p.light_edge(
        &id,
        &row.projector,
        &row.name,
        row.quad,
        EdgeLook::default(),
    );
    id
}

/// Reads the light on `rows` from the surfaces of `output`. Returns a row for every light put
/// on an edge the scan no longer has, so it can still be switched off here.
fn read_lights(
    project: &Project,
    output: &str,
    rows: &mut [EdgeRow],
    size: (f64, f64),
) -> Vec<EdgeRow> {
    let edges: Vec<Line> = rows.iter().map(|r| Line::of(&r.quad, size)).collect();
    let mut pairs: Vec<(f64, usize, &Surface)> = Vec::new();
    let mut lost: Vec<&Surface> = Vec::new();
    for s in project.surfaces.iter().filter(|s| s.output == output) {
        let Some(quad) = quad_of(s) else { continue };
        let line = Line::of(&quad, size);
        if s.room_edge.is_none() && (!s.visible || line.thick > THIN * size.1) {
            continue;
        }
        let before = pairs.len();
        for (i, e) in edges.iter().enumerate() {
            if let Some(off) = e.lit_by(&line, size.1) {
                // The switch's own light before one a person made.
                let off = off + if s.room_edge.is_some() { 0.0 } else { 1.0 };
                pairs.push((off, i, s));
            }
        }
        // Light moved off its edge by hand is the person's own surface now.
        if pairs.len() == before && s.visible && project.edge_light_is_untouched(&s.id) {
            lost.push(s);
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used: Vec<&str> = Vec::new();
    for (_, i, s) in pairs {
        if rows[i].light != EdgeLight::Off || used.contains(&s.id.as_str()) {
            continue;
        }
        used.push(&s.id);
        rows[i].light = light_of(project, s);
    }
    lost.into_iter()
        .filter_map(|s| {
            let edge = s.room_edge.as_ref()?;
            Some(EdgeRow {
                projector: output.to_string(),
                id: s.id.clone(),
                name: edge.name.clone(),
                kind: None,
                why: "The last scan did not find this edge again.",
                sure: true,
                keep_dark: false,
                score: 0.0,
                quad: edge.quad,
                normal: [0.0, -1.0],
                seen: Vec::new(),
                light: light_of(project, s),
            })
        })
        .collect()
}

/// What `s`, which lies along an edge, says about the light on it.
fn light_of(project: &Project, s: &Surface) -> EdgeLight {
    let surface = s.id.clone();
    let Some(edge) = &s.room_edge else {
        return EdgeLight::Covered { surface };
    };
    if !s.visible {
        return EdgeLight::Kept { surface };
    }
    let shows = project.source(&s.source).map(|k| &k.kind);
    EdgeLight::On {
        look: (shows == Some(&edge.look.content())).then_some(edge.look),
        changed: !project.edge_light_is_untouched(&s.id),
        surface,
    }
}

/// Makes sure no two rows share a name: a light the last scan did not find its edge for can
/// have the name of one it did.
fn tell_apart(rows: &mut [EdgeRow]) {
    for i in 0..rows.len() {
        let taken = |name: &str, rows: &[EdgeRow]| rows[..i].iter().any(|r| r.name == name);
        if !taken(&rows[i].name, rows) {
            continue;
        }
        let base = format!("{}, from an earlier scan", rows[i].name);
        let mut name = base.clone();
        let mut n = 2;
        while taken(&name, rows) {
            name = format!("{base} ({n})");
            n += 1;
        }
        rows[i].name = name;
    }
}
