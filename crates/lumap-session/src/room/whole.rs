//! One room effect over the whole room.
//!
//! A room or paint source draws through one projector's scan, so an effect over the whole
//! room is the same source once for every scanned projector, each on a surface that fills
//! its projector's frame. Such sources are a family: alike in everything but the projector.
//! The library lays a family over the room in one step ([`lay`]), the inspector edits it as
//! one (see `Editor::edit_sources_live`), and it can be gathered onto a single projector or
//! spread over the room again ([`show_on`]).

use crate::Editor;
use lumap_core::project::{BlendMode, Crop, Fit, Project, Source, SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};
use serde::{Deserialize, Serialize};

/// Where a room or paint source is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowOn {
    /// On every scanned projector, and the one it was put on.
    WholeRoom,
    /// On this projector alone.
    Projector(String),
}

/// The projector a room or paint source draws for; `None` for any other kind of source.
pub fn projector_of(kind: &SourceKind) -> Option<&str> {
    match kind {
        SourceKind::Room { projector, .. } | SourceKind::Paint { projector, .. } => {
            Some(projector.as_str())
        }
        _ => None,
    }
}

/// `kind` drawn for `projector` instead of its own. Other kinds of source come back as they are.
#[must_use]
pub fn on_projector(kind: &SourceKind, projector: &str) -> SourceKind {
    let mut kind = kind.clone();
    if let SourceKind::Room { projector: p, .. } | SourceKind::Paint { projector: p, .. } =
        &mut kind
    {
        *p = projector.to_string();
    }
    kind
}

/// Source `id` and the sources that are the same effect on other projectors, `id` first.
/// Empty when `id` is not a room or paint source.
pub fn family(project: &Project, id: &str) -> Vec<String> {
    let Some(kind) = project
        .source(id)
        .map(|s| &s.kind)
        .filter(|k| projector_of(k).is_some())
    else {
        return Vec::new();
    };
    let mut out = vec![id.to_string()];
    for s in &project.sources {
        if s.id != id && projector_of(&s.kind).is_some_and(|p| on_projector(kind, p) == s.kind) {
            out.push(s.id.clone());
        }
    }
    out
}

/// The projectors an effect put on `projector` covers when it covers the whole room: that
/// one, then every other projector with a scan ready, in the show's order.
pub fn room_projectors(editor: &Editor, projector: &str) -> Vec<String> {
    let mut out = vec![projector.to_string()];
    for o in &editor.project.outputs {
        if o.id != projector && editor.scans.get(&o.id).is_some() {
            out.push(o.id.clone());
        }
    }
    out
}

/// The projectors the family of `id` draws for.
fn covered(project: &Project, kin: &[String]) -> Vec<String> {
    kin.iter()
        .filter_map(|id| project.source(id))
        .filter_map(|s| projector_of(&s.kind).map(str::to_string))
        .collect()
}

/// Puts `kind` on a surface that fills `projector`'s frame, inside an edit: the room or paint
/// surface that fills it already is pointed at it, or a new one goes on top of the rest. The
/// source is the one the show already has for exactly this, or a new one. Returns the
/// surface's id.
fn cover(p: &mut Project, projector: &str, kind: &SourceKind) -> String {
    let source = if let Some(existing) = p.sources.iter().find(|s| s.kind == *kind) {
        existing.id.clone()
    } else {
        let id = p.fresh_id(kind.label());
        p.sources.push(Source {
            id: id.clone(),
            kind: kind.clone(),
        });
        id
    };
    let full = WarpKind::Quad(Quad::full_frame());
    let filling = p.surfaces.iter().position(|s| {
        s.output == projector
            && s.warp == full
            && p.source(&s.source)
                .is_some_and(|src| projector_of(&src.kind).is_some())
    });
    if let Some(i) = filling {
        let surface = &mut p.surfaces[i];
        surface.source = source;
        surface.fit = Fit::default();
        surface.visible = true;
        surface.opacity = 1.0;
        return surface.id.clone();
    }
    let over_others = p
        .surfaces_for_output(projector)
        .iter()
        .any(|s| s.visible && s.opacity > 0.0);
    let z = p
        .surfaces
        .iter()
        .map(|s| s.z)
        .max()
        .unwrap_or(-1)
        .saturating_add(1);
    let id = p.fresh_id("room");
    p.surfaces.push(Surface {
        id: id.clone(),
        output: projector.to_string(),
        source,
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: if over_others {
            BlendMode::Add
        } else {
            BlendMode::Normal
        },
        crop: Crop::default(),
        fit: Fit::default(),
        warp: full,
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
    id
}

/// Lays the room or paint source `kind` over the whole room as one undo step called `label`:
/// on `projector` and on every other scanned projector, each on a surface filling its frame
/// (so scanned ledges and shadows line up with the real wall). With no other scan it covers
/// `projector` alone. Returns the surface on `projector`, or `None` when there is no such
/// projector, `kind` is not room content, or the show is live.
pub fn lay(editor: &mut Editor, projector: &str, label: &str, kind: &SourceKind) -> Option<String> {
    if editor.project.output(projector).is_none() || projector_of(kind).is_none() {
        return None;
    }
    let targets = room_projectors(editor, projector);
    let mut first = String::new();
    let done = editor.edit_named(label, |p| {
        for (i, target) in targets.iter().enumerate() {
            let surface = cover(p, target, &on_projector(kind, target));
            if i == 0 {
                first = surface;
            }
        }
    });
    (done && !first.is_empty()).then_some(first)
}

/// Where source `id` is shown now: over the whole room when its family draws for more than
/// one projector and for every scanned one, else on its own projector. `None` when `id` is
/// not a room or paint source.
pub fn shown_on(editor: &Editor, id: &str) -> Option<ShowOn> {
    let own = projector_of(&editor.project.source(id)?.kind)?.to_string();
    let on = covered(&editor.project, &family(&editor.project, id));
    let whole = on.len() > 1 && room_projectors(editor, &own).iter().all(|p| on.contains(p));
    Some(if whole {
        ShowOn::WholeRoom
    } else {
        ShowOn::Projector(own)
    })
}

/// Shows source `id` over the whole room or on one projector alone, as one undo step. Over
/// the whole room, every scanned projector its family does not draw for yet gets a copy and a
/// surface filling its frame. On one projector, the rest of the family goes (each with the
/// frame-filling surfaces that showed it), and `id` moves there with its own. False when
/// there is no such source or projector, or the show is live.
pub fn show_on(editor: &mut Editor, id: &str, target: &ShowOn) -> bool {
    let Some(kind) = editor.project.source(id).map(|s| s.kind.clone()) else {
        return false;
    };
    let Some(own) = projector_of(&kind).map(str::to_string) else {
        return false;
    };
    let kin = family(&editor.project, id);
    let full = WarpKind::Quad(Quad::full_frame());
    match target {
        ShowOn::WholeRoom => {
            let on = covered(&editor.project, &kin);
            let missing: Vec<String> = room_projectors(editor, &own)
                .into_iter()
                .filter(|p| !on.contains(p))
                .collect();
            editor.edit_named(format!("Show {id} over the whole room"), |p| {
                for projector in &missing {
                    cover(p, projector, &on_projector(&kind, projector));
                }
            })
        }
        ShowOn::Projector(to) => {
            if editor.project.output(to).is_none() {
                return false;
            }
            editor.edit_named(format!("Show {id} on {to}"), |p| {
                for other in kin.iter().skip(1) {
                    p.surfaces
                        .retain(|s| !(s.source == *other && s.warp == full));
                    if !p.source_in_use(other) {
                        p.sources.retain(|s| s.id != *other);
                    }
                }
                if own == *to {
                    return;
                }
                for s in &mut p.sources {
                    if s.id == id {
                        s.kind = on_projector(&kind, to);
                    }
                }
                for s in &mut p.surfaces {
                    if s.source == id && s.output == own && s.warp == full {
                        s.output.clone_from(to);
                    }
                }
            })
        }
    }
}

/// Key under [`Project::extra`] storing per-source Hidden Strip Lights settings.
pub const HIDDEN_STRIP_EXTRA_KEY: &str = "hidden_strip_lights";
/// Minimum reach of Hidden Strip Lights in projector pixels.
pub const MIN_STRIP_REACH_PX: f32 = 20.0;
/// Maximum reach of Hidden Strip Lights in projector pixels.
pub const MAX_STRIP_REACH_PX: f32 = 300.0;
/// Default reach of Hidden Strip Lights in projector pixels.
pub const DEFAULT_STRIP_REACH_PX: f32 = 110.0;
/// Minimum dark gap next to the object outline in projector pixels.
pub const MIN_STRIP_GAP_PX: f32 = 0.0;
/// Maximum dark gap next to the object outline in projector pixels.
pub const MAX_STRIP_GAP_PX: f32 = 20.0;
/// Default dark gap next to the object outline in projector pixels.
pub const DEFAULT_STRIP_GAP_PX: f32 = 6.0;

/// Which sides of the mapped surface receive Hidden Strip Lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripWhere {
    /// Glow spills out on all four sides.
    #[default]
    AllRound,
    /// Glow spills only underneath the surface.
    Under,
    /// Glow spills only above the surface.
    Above,
    /// Glow spills only on the left and right sides.
    Sides,
}

impl StripWhere {
    /// All placement choices in UI order.
    pub const ALL: [Self; 4] = [Self::AllRound, Self::Under, Self::Above, Self::Sides];

    /// Plain-English UI label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AllRound => "All round",
            Self::Under => "Under",
            Self::Above => "Above",
            Self::Sides => "Sides",
        }
    }
}

/// Colour source for Hidden Strip Lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripColour {
    /// Warm white LED glow.
    #[default]
    WarmWhite,
    /// Drifts smoothly along the edge between two colours.
    TwoColours,
    /// Samples the average colour of what the target surface is showing.
    FromWhatItShows,
}

impl StripColour {
    /// All colour choices in UI order.
    pub const ALL: [Self; 3] = [Self::WarmWhite, Self::TwoColours, Self::FromWhatItShows];

    /// Plain-English UI label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmWhite => "Warm white",
            Self::TwoColours => "Two colours",
            Self::FromWhatItShows => "From what it shows",
        }
    }
}

/// Settings for a Hidden Strip Lights scenery source, stored in `Project::extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HiddenStripSettings {
    /// Mapped surface id whose outline the strip glows behind.
    pub target_surface: String,
    /// Which sides of the outline emit light.
    #[serde(default)]
    pub where_mode: StripWhere,
    /// Maximum reach from the surface outline in projector pixels (`20..=300`, default `110`).
    #[serde(default = "default_strip_reach")]
    pub reach_px: f32,
    /// Colour mode (`Warm white` / `Two colours` / `From what it shows`).
    #[serde(default)]
    pub colour_mode: StripColour,
    /// Dark margin next to the surface outline in projector pixels (`0..=20`, default `6`).
    #[serde(default = "default_strip_gap")]
    pub gap_px: f32,
    /// First colour used when `colour_mode == StripColour::TwoColours`.
    #[serde(default = "default_color_a")]
    pub color_a: [f32; 4],
    /// Second colour used when `colour_mode == StripColour::TwoColours`.
    #[serde(default = "default_color_b")]
    pub color_b: [f32; 4],
    /// Whether the glow swells gently with live music (`AudioPulse`).
    #[serde(default = "default_audio_reactive")]
    pub audio_reactive: bool,
}

const fn default_strip_reach() -> f32 {
    DEFAULT_STRIP_REACH_PX
}
const fn default_strip_gap() -> f32 {
    DEFAULT_STRIP_GAP_PX
}
const fn default_color_a() -> [f32; 4] {
    [1.0, 0.65, 0.28, 1.0]
}
const fn default_color_b() -> [f32; 4] {
    [0.38, 0.75, 1.0, 1.0]
}
const fn default_audio_reactive() -> bool {
    true
}

impl Default for HiddenStripSettings {
    fn default() -> Self {
        Self {
            target_surface: String::new(),
            where_mode: StripWhere::AllRound,
            reach_px: DEFAULT_STRIP_REACH_PX,
            colour_mode: StripColour::WarmWhite,
            gap_px: DEFAULT_STRIP_GAP_PX,
            color_a: default_color_a(),
            color_b: default_color_b(),
            audio_reactive: true,
        }
    }
}

impl HiddenStripSettings {
    /// Clamps numeric fields to valid ranges.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.reach_px = if self.reach_px.is_finite() {
            self.reach_px.clamp(MIN_STRIP_REACH_PX, MAX_STRIP_REACH_PX)
        } else {
            DEFAULT_STRIP_REACH_PX
        };
        self.gap_px = if self.gap_px.is_finite() {
            self.gap_px.clamp(MIN_STRIP_GAP_PX, MAX_STRIP_GAP_PX)
        } else {
            DEFAULT_STRIP_GAP_PX
        };
        for ch in &mut self.color_a {
            *ch = if ch.is_finite() {
                ch.clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
        for ch in &mut self.color_b {
            *ch = if ch.is_finite() {
                ch.clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
        self
    }
}

/// Reads [`HiddenStripSettings`] for `source_id` from `project.extra`, if configured.
#[must_use]
pub fn read_hidden_strip(project: &Project, source_id: &str) -> Option<HiddenStripSettings> {
    let table = project.extra.get(HIDDEN_STRIP_EXTRA_KEY)?.as_table()?;
    let entry = table.get(source_id)?;
    let json = serde_json::to_value(entry).ok()?;
    serde_json::from_value::<HiddenStripSettings>(json)
        .ok()
        .map(HiddenStripSettings::sanitised)
}

/// Returns `true` when `source_id` is configured as a Hidden Strip Lights source.
#[must_use]
pub fn is_hidden_strip_source(project: &Project, source_id: &str) -> bool {
    read_hidden_strip(project, source_id).is_some()
}

/// Writes [`HiddenStripSettings`] for `source_id` into `project.extra`.
pub fn write_hidden_strip(project: &mut Project, source_id: &str, settings: HiddenStripSettings) {
    let clean = settings.sanitised();
    let mut map = project
        .extra
        .get(HIDDEN_STRIP_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if let Ok(entry) = serde_json::to_value(clean) {
        map.insert(source_id.to_string(), entry);
    }
    if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project
            .extra
            .insert(HIDDEN_STRIP_EXTRA_KEY.to_string(), val);
    }
}

/// Removes `source_id` from `project.extra["hidden_strip_lights"]`.
pub fn remove_hidden_strip(project: &mut Project, source_id: &str) {
    let Some(mut map) = project
        .extra
        .get(HIDDEN_STRIP_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
    else {
        return;
    };
    map.remove(source_id);
    if map.is_empty() {
        project.extra.remove(HIDDEN_STRIP_EXTRA_KEY);
    } else if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project
            .extra
            .insert(HIDDEN_STRIP_EXTRA_KEY.to_string(), val);
    }
}

/// Finds the Hidden Strip Lights source and settings attached to `surface_id` (whether
/// `surface_id` is the target surface or the strip's own full-frame surface).
#[must_use]
pub fn hidden_strip_for_surface(
    project: &Project,
    surface_id: &str,
) -> Option<(String, HiddenStripSettings)> {
    if let Some(surf) = project.surface(surface_id) {
        if let Some(cfg) = read_hidden_strip(project, &surf.source) {
            return Some((surf.source.clone(), cfg));
        }
    }
    for s in &project.sources {
        if let Some(cfg) = read_hidden_strip(project, &s.id) {
            if cfg.target_surface == surface_id
                && project.surfaces.iter().any(|sf| sf.source == s.id)
            {
                return Some((s.id.clone(), cfg));
            }
        }
    }
    None
}

/// Converts a surface's [`WarpKind`] into a closed normalized `[0, 1]^2` outline polygon.
#[must_use]
pub fn surface_outline(warp: &WarpKind) -> Vec<[f32; 2]> {
    match warp {
        WarpKind::Quad(q) => q.corners.iter().map(|c| [c.x as f32, c.y as f32]).collect(),
        WarpKind::Bezier(b) => {
            let n = 16u32;
            let mut pts = Vec::with_capacity(n as usize * 4);
            let push = |pts: &mut Vec<[f32; 2]>, p: lumap_core::geom::Vec2| {
                pts.push([p.x as f32, p.y as f32]);
            };
            for k in 0..n {
                push(&mut pts, b.evaluate(f64::from(k) / f64::from(n), 0.0));
            }
            for k in 0..n {
                push(&mut pts, b.evaluate(1.0, f64::from(k) / f64::from(n)));
            }
            for k in 0..n {
                push(&mut pts, b.evaluate(1.0 - f64::from(k) / f64::from(n), 1.0));
            }
            for k in 0..n {
                push(&mut pts, b.evaluate(0.0, 1.0 - f64::from(k) / f64::from(n)));
            }
            pts
        }
    }
}

/// Attaches a full-frame Hidden Strip Lights scenery source behind `target_surface` without
/// overwriting `target_surface`'s own content, as one undo step. Returns the strip source id.
pub fn apply_hidden_strip(editor: &mut Editor, target_surface: &str) -> Option<String> {
    let resolved_target = {
        let surf = editor.project.surface(target_surface)?;
        if let Some(cfg) = read_hidden_strip(&editor.project, &surf.source) {
            cfg.target_surface
        } else {
            target_surface.to_string()
        }
    };
    let output = editor.project.surface(&resolved_target)?.output.clone();
    editor.project.output(&output)?;
    let existing = hidden_strip_for_surface(&editor.project, &resolved_target);
    let mut created_id = String::new();
    let label = format!("Hidden Strip Lights behind {resolved_target}");
    let done = editor.edit_named(label, |p| {
        let source_id = if let Some((id, _)) = &existing {
            id.clone()
        } else {
            let id = p.fresh_id("hidden-strip-lights");
            p.sources.push(Source {
                id: id.clone(),
                kind: SourceKind::Solid {
                    color: lumap_core::stand_in::STAND_IN,
                },
            });
            write_hidden_strip(
                p,
                &id,
                HiddenStripSettings {
                    target_surface: resolved_target.clone(),
                    ..HiddenStripSettings::default()
                },
            );
            id
        };
        created_id.clone_from(&source_id);
        let full = WarpKind::Quad(Quad::full_frame());
        if let Some(sf) = p.surfaces.iter_mut().find(|s| s.source == source_id) {
            sf.output.clone_from(&output);
            sf.visible = true;
            sf.opacity = 1.0;
            sf.blend_mode = BlendMode::Add;
            sf.warp = full;
        } else {
            let z = p
                .surface(&resolved_target)
                .map_or(0, |s| s.z)
                .saturating_sub(1);
            let sf_id = p.fresh_id("strip-light");
            p.surfaces.push(Surface {
                id: sf_id,
                output,
                source: source_id,
                z,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Add,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: full,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
    });
    if !done || created_id.is_empty() {
        return None;
    }
    editor.reload_sources();
    editor.status = format!("Hidden Strip Lights added behind {resolved_target}.");
    Some(created_id)
}

/// Takes Hidden Strip Lights off `target_surface` as one undo step.
pub fn take_off_hidden_strip(editor: &mut Editor, target_surface: &str) -> bool {
    let Some((source_id, cfg)) = hidden_strip_for_surface(&editor.project, target_surface) else {
        return false;
    };
    let done = editor.edit_named(
        format!("Take Hidden Strip Lights off {}", cfg.target_surface),
        |p| {
            p.surfaces.retain(|s| s.source != source_id);
            if !p.source_in_use(&source_id) {
                p.sources.retain(|s| s.id != source_id);
                remove_hidden_strip(p, &source_id);
            }
            p.prune_groups();
        },
    );
    if done {
        editor.reload_sources();
        editor.status = format!("Hidden Strip Lights taken off {}.", cfg.target_surface);
    }
    done
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, RoomEffect};

    fn snow(projector: &str) -> SourceKind {
        SourceKind::Room {
            projector: projector.into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: lumap_core::project::RoomTuning::default(),
        }
    }

    /// The demo show with both of its projectors scanned.
    fn scanned() -> Editor {
        let mut editor = Editor::new(demo_project(), None);
        for projector in ["left", "right"] {
            editor.scans.put(crate::scan::leaning_scan(projector));
        }
        editor
    }

    /// The projectors whose whole frame shows a room source drawn for them.
    fn filled(editor: &Editor) -> Vec<String> {
        let full = WarpKind::Quad(Quad::full_frame());
        let mut out: Vec<String> = editor
            .project
            .surfaces
            .iter()
            .filter(|s| s.warp == full && s.visible)
            .filter(|s| {
                editor
                    .project
                    .source(&s.source)
                    .and_then(|src| projector_of(&src.kind))
                    == Some(s.output.as_str())
            })
            .map(|s| s.output.clone())
            .collect();
        out.sort();
        out
    }

    fn room_sources(editor: &Editor) -> Vec<String> {
        editor
            .project
            .sources
            .iter()
            .filter(|s| projector_of(&s.kind).is_some())
            .map(|s| s.id.clone())
            .collect()
    }

    #[test]
    fn an_effect_laid_on_the_room_covers_every_scanned_projector_in_one_step() {
        let mut editor = scanned();
        let before = editor.project.clone();
        let surface = lay(&mut editor, "right", "Snow on right", &snow("right")).unwrap();
        // The surface that comes back is on the projector asked for, and the other scanned
        // projector is covered as well, each by a source that draws through its own scan.
        assert_eq!(editor.project.surface(&surface).unwrap().output, "right");
        assert_eq!(filled(&editor), ["left", "right"]);
        let rooms = room_sources(&editor);
        assert_eq!(rooms.len(), 2);
        assert_eq!(family(&editor.project, &rooms[0]).len(), 2);
        assert_eq!(shown_on(&editor, &rooms[0]), Some(ShowOn::WholeRoom));
        assert_eq!(shown_on(&editor, &rooms[1]), Some(ShowOn::WholeRoom));
        // Laid again it changes nothing: the same sources on the same surfaces.
        let once = editor.project.clone();
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        assert_eq!(editor.project, once);
        // The whole room was one step.
        assert!(editor.undo());
        assert_eq!(editor.project, before);
    }

    #[test]
    fn without_another_scan_an_effect_covers_the_projector_asked_for_alone() {
        let mut editor = Editor::new(demo_project(), None);
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        assert_eq!(filled(&editor), ["left"]);
        let rooms = room_sources(&editor);
        assert_eq!(
            shown_on(&editor, &rooms[0]),
            Some(ShowOn::Projector("left".into()))
        );
        // No such projector, and content that is not room content, are refused.
        assert!(lay(&mut editor, "nowhere", "Snow", &snow("nowhere")).is_none());
        let solid = SourceKind::Solid { color: [1.0; 4] };
        assert!(lay(&mut editor, "left", "Solid", &solid).is_none());
        assert_eq!(on_projector(&solid, "left"), solid);
        assert!(family(&editor.project, "nobody").is_empty());
    }

    #[test]
    fn an_effect_moves_onto_one_projector_and_back_over_the_room() {
        let mut editor = scanned();
        assert!(lay(&mut editor, "left", "Snow on left", &snow("left")).is_some());
        let id = editor
            .project
            .sources
            .iter()
            .find(|s| s.kind == snow("left"))
            .unwrap()
            .id
            .clone();
        // Onto the right projector alone: the copy there goes, this one and its surface move.
        assert!(show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("right".into())
        ));
        assert_eq!(filled(&editor), ["right"]);
        assert_eq!(editor.project.source(&id).unwrap().kind, snow("right"));
        assert_eq!(room_sources(&editor), std::slice::from_ref(&id));
        assert_eq!(
            shown_on(&editor, &id),
            Some(ShowOn::Projector("right".into()))
        );
        // One step back it is over the whole room again; forward, on the right.
        assert!(editor.undo());
        assert_eq!(filled(&editor), ["left", "right"]);
        assert!(editor.redo());
        assert_eq!(filled(&editor), ["right"]);
        // Spread over the room again, the left projector gets its copy back.
        assert!(show_on(&mut editor, &id, &ShowOn::WholeRoom));
        assert_eq!(filled(&editor), ["left", "right"]);
        assert_eq!(shown_on(&editor, &id), Some(ShowOn::WholeRoom));
        // Gathered onto the projector it is on already, only the copies go.
        assert!(show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("right".into())
        ));
        assert_eq!(filled(&editor), ["right"]);
        // What cannot be done is refused.
        assert!(!show_on(
            &mut editor,
            &id,
            &ShowOn::Projector("nowhere".into())
        ));
        assert!(!show_on(&mut editor, "nobody", &ShowOn::WholeRoom));
        assert_eq!(shown_on(&editor, "nobody"), None);
    }

    #[test]
    fn hidden_strip_lights_gap_reach_monotonic_falloff_and_audio_pulse() {
        use super::super::super::room_view::{render_hidden_strip_frame, StripFields, StripInputs};
        use lumap_sources::AudioPulse;

        let outline = vec![[0.35, 0.30], [0.65, 0.30], [0.65, 0.70], [0.35, 0.70]];
        let frame_size = (320, 180);
        let settings = HiddenStripSettings {
            target_surface: "shelf".into(),
            where_mode: StripWhere::AllRound,
            reach_px: 40.0,
            colour_mode: StripColour::WarmWhite,
            gap_px: 6.0,
            ..HiddenStripSettings::default()
        };
        let inputs = StripInputs {
            settings,
            outline: outline.clone(),
            output_size: frame_size,
            frame_size,
            unreached: None,
            sampled_rgb: [1.0, 0.82, 0.58],
        };
        let fields = StripFields::build(frame_size, &outline, None, 40.0);
        let f0 = render_hidden_strip_frame(&fields, &inputs, AudioPulse::QUIET, 0.0);
        let f5 = render_hidden_strip_frame(&fields, &inputs, AudioPulse::QUIET, 5.0);
        assert_eq!(f0.rgba, f5.rgba, "quiet mode must hold completely still");

        let luma = |f: &lumap_sources::Frame, x: i64, y: i64| -> u16 {
            let p = f.pixel(x, y);
            u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])
        };
        assert_eq!(luma(&f0, 160, 90), 0, "inside surface must be black");
        for dx in 0..=6 {
            assert_eq!(luma(&f0, 207 + dx, 90), 0, "gap dx={dx} must be black");
        }
        let mut prev = u16::MAX;
        for dx in 7..40 {
            let val = luma(&f0, 207 + dx, 90);
            if dx < 32 {
                assert!(val > 0, "expected glow at dx={dx}");
            }
            assert!(
                val <= prev && (dx == 7 || val == 0 || val < prev),
                "expected monotonic falloff at dx={dx}: {val} vs {prev}"
            );
            prev = val;
        }
        for dx in 40..60 {
            assert_eq!(
                luma(&f0, 207 + dx, 90),
                0,
                "beyond reach dx={dx} must be black"
            );
        }

        let between = AudioPulse {
            env: 0.8,
            bass: 0.7,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        let on_beat = AudioPulse {
            beat_hit: 1.0,
            ..between
        };
        let f_between = render_hidden_strip_frame(&fields, &inputs, between, 0.0);
        let f_beat = render_hidden_strip_frame(&fields, &inputs, on_beat, 0.0);
        assert!(luma(&f_beat, 220, 90) > luma(&f_between, 220, 90));
    }

    #[test]
    fn hidden_strip_lights_shadow_compensation_and_editor_sync() {
        use super::super::super::room_view::{
            render_hidden_strip_frame, RoomViews, StripFields, StripInputs,
        };
        use lumap_sources::AudioPulse;
        use lumap_vision::room_fields::Field;
        use std::sync::Arc;

        let outline = vec![[0.35, 0.30], [0.65, 0.30], [0.65, 0.70], [0.35, 0.70]];
        let frame_size = (320, 180);
        let unreached = Field::from_fn(320, 180, |x, y| {
            if (208..218).contains(&x) && (54..126).contains(&y) {
                1.0
            } else {
                0.0
            }
        });
        let fields = StripFields::build(frame_size, &outline, Some(&unreached), 40.0);
        let inputs = StripInputs {
            settings: HiddenStripSettings {
                target_surface: "shelf".into(),
                where_mode: StripWhere::AllRound,
                reach_px: 40.0,
                colour_mode: StripColour::WarmWhite,
                gap_px: 6.0,
                ..HiddenStripSettings::default()
            },
            outline,
            output_size: frame_size,
            frame_size,
            unreached: Some(Arc::new(unreached)),
            sampled_rgb: [1.0, 0.82, 0.58],
        };
        let fs = render_hidden_strip_frame(&fields, &inputs, AudioPulse::QUIET, 0.0);
        let luma = |x: i64, y: i64| -> u16 {
            let p = fs.pixel(x, y);
            u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])
        };
        for x in 208..224 {
            assert_eq!(luma(x, 90), 0, "right shadow+gap x={x} must be black");
        }
        assert!(luma(226, 90) > 0, "glow starts past shadow far edge + gap");
        for x in 97..112 {
            assert_eq!(luma(x, 90), 0, "opposite left side x={x} balanced");
        }
        assert!(luma(94, 90) > 0, "left glow resumes past balanced margin");

        let mut editor = Editor::new(demo_project(), None);
        let orig_logo_src = editor.project.surface("logo").unwrap().source.clone();
        let before = editor.project.clone();
        let strip_id = apply_hidden_strip(&mut editor, "logo").unwrap();
        assert_eq!(
            editor.project.surface("logo").unwrap().source,
            orig_logo_src
        );
        assert!(hidden_strip_for_surface(&editor.project, "logo").is_some());
        let mut views = RoomViews::default();
        views.sync(&mut editor);
        editor.sources.poll();
        assert!(editor.sources.frame(&strip_id).is_some());
        assert!(editor.undo());
        assert_eq!(editor.project, before);
        let _ = apply_hidden_strip(&mut editor, "logo").unwrap();
        assert!(take_off_hidden_strip(&mut editor, "logo"));
        assert!(hidden_strip_for_surface(&editor.project, "logo").is_none());
    }
}
