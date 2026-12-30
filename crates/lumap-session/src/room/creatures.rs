//! Shared single-mind runtime for room creatures across multiple projectors, edge-road graphs
//! built from scans (or surface outlines), mapped-surface cover masks with soft light pools,
//! and lamp pin / located controller targeting.
//!
//! Each creature's state lives in [`Runtime::creatures`](super::Runtime), is stepped once per
//! sync, and projects only the slice that falls inside each projector's rectangle so a creature
//! crossing a seam is never drawn twice or lost in a gap.

use super::fields::fields_for;
use super::signals::controller_on;
use super::source_size;
use super::whole::surface_outline;
use super::LiveSignals;
use crate::scan::ScanData;
use crate::Editor;
use lumap_core::creature_roads::{
    creature_state_at, plan_trip, CreatureSpot, CreatureTrip, RoadGraph,
};
use lumap_core::game::ControllerLocation;
use lumap_core::pet::{
    NightWindow, PetConfig, PetContext, PetInteraction, PetLife, PetPeer, PetPose, PetState,
    PetStep,
};
use lumap_core::project::{Project, SourceKind, Surface};
use lumap_sources::Frame;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::creature_cover::{
    apply_cover_and_pool, build_cover_mask, CoverMask, CoverPolygon, LightPool, DEFAULT_FEATHER_PX,
    DEFAULT_POOL_RADIUS_PX, MAX_POOL_PEAK,
};
use lumap_vision::room_fx::Lamp;
use lumap_vision::Rgba;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

#[path = "creatures_roads.rs"]
mod roads;
pub use roads::{build_multi_projector_roads, build_roads_from_fields};
use roads::{build_project_roads, project_spans, roads_cache_key};

/// Key under [`Project::extra`] storing per-creature cover and lamp settings.
pub const CREATURES_EXTRA_KEY: &str = "creatures";
/// Shown when no cover surfaces are ticked in *Hides behind*.
pub const EMPTY_COVER_HINT: &str =
    "Tick any mapped surface below to let the creature hide behind its outline.";
/// Shown on the creature's card when its projector has no room scan yet.
pub const NO_SCAN_ROADS_HINT: &str =
    "Walking surface outlines for now; a room scan gives it the real shelves.";
/// Surface pin name used to place a lamp target before falling back to the located controller.
pub const LAMP_PIN_NAME: &str = "lamp";
/// Default distance (pixels) within which nearby road junctions connect by walking or climbing.
pub const DEFAULT_JOIN_PX: f64 = 18.0;
/// Default maximum leap distance (pixels) between disconnected ledges.
pub const DEFAULT_MAX_LEAP_PX: f64 = 180.0;
/// Default walking speed along scanned edges (pixels per second).
pub const DEFAULT_WALK_SPEED_PX: f64 = 42.0;

/// User choice when a creature is already placed on another surface of the same projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementChoice {
    /// Move the creature from its current surface on that projector to the new surface.
    MoveItHere,
    /// Leave the creature where it already lives.
    LeaveIt,
}

/// Refusal raised when putting the same creature on a second surface of one projector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatureConflict {
    /// Human-readable name of the creature (for example `"The Long One"`).
    pub creature_name: String,
    /// Projector id that already shows the creature.
    pub projector: String,
    /// Surface id where the creature already sits on that projector.
    pub existing_surface: String,
}

impl CreatureConflict {
    /// Exact user-facing refusal message explaining why a creature lives in one place.
    #[must_use]
    pub fn message(&self) -> String {
        format!(
            "{} is already on this projector (on {}). A creature lives in one place.",
            self.creature_name, self.existing_surface
        )
    }
}

/// Extra per-creature settings kept in `Project::extra["creatures"]` so older show files load
/// cleanly without changing `SourceKind` or `SCHEMA_VERSION`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CreatureSettings {
    /// Mapped surface ids ticked under *Hides behind*.
    pub hides_behind: Vec<String>,
    /// Optional explicit lamp surface pin name (defaults to [`LAMP_PIN_NAME`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lamp_pin: Option<String>,
    /// Deterministic schedule seed used for clock-driven position after restarts.
    pub seed: u64,
    /// Whether this creature carries a soft radial light pool for shadows or dents.
    pub casts_pool: bool,
    /// Radius of the soft light pool in projector pixels (clamped to `>= 120.0`).
    pub pool_radius_px: f32,
}

impl Default for CreatureSettings {
    fn default() -> Self {
        Self {
            hides_behind: Vec::new(),
            lamp_pin: None,
            seed: 1,
            casts_pool: true,
            pool_radius_px: DEFAULT_POOL_RADIUS_PX,
        }
    }
}

impl CreatureSettings {
    /// Sanitises numeric bounds before use or persistence.
    #[must_use]
    pub fn sanitised(mut self) -> Self {
        self.pool_radius_px = if self.pool_radius_px.is_finite() {
            self.pool_radius_px.max(DEFAULT_POOL_RADIUS_PX)
        } else {
            DEFAULT_POOL_RADIUS_PX
        };
        self.hides_behind.sort();
        self.hides_behind.dedup();
        self
    }
}

/// Reads [`CreatureSettings`] for `source_id` from `project.extra`, if saved.
#[must_use]
pub fn read_creature_settings(project: &Project, source_id: &str) -> Option<CreatureSettings> {
    let table = project.extra.get(CREATURES_EXTRA_KEY)?.as_table()?;
    let entry = table.get(source_id)?;
    let json = serde_json::to_value(entry).ok()?;
    serde_json::from_value::<CreatureSettings>(json)
        .ok()
        .map(CreatureSettings::sanitised)
}

/// Writes [`CreatureSettings`] for `source_id` into `project.extra`.
pub fn write_creature_settings(project: &mut Project, source_id: &str, settings: CreatureSettings) {
    let clean = settings.sanitised();
    let mut map = project
        .extra
        .get(CREATURES_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if let Ok(entry) = serde_json::to_value(clean) {
        map.insert(source_id.to_string(), entry);
    }
    if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project.extra.insert(CREATURES_EXTRA_KEY.to_string(), val);
    }
}

/// Removes saved settings for `source_id` from `project.extra["creatures"]`.
pub fn remove_creature_settings(project: &mut Project, source_id: &str) {
    let Some(mut map) = project
        .extra
        .get(CREATURES_EXTRA_KEY)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| v.as_object().cloned())
    else {
        return;
    };
    map.remove(source_id);
    if map.is_empty() {
        project.extra.remove(CREATURES_EXTRA_KEY);
    } else if let Ok(val) = serde_json::from_value(serde_json::Value::Object(map)) {
        project.extra.insert(CREATURES_EXTRA_KEY.to_string(), val);
    }
}

/// Display name used in conflict messages and status text for a creature source.
#[must_use]
pub fn creature_display_name(project: &Project, source_id: &str) -> String {
    match project.source(source_id).map(|s| &s.kind) {
        Some(SourceKind::Pet(cfg)) => cfg.called().to_string(),
        _ => source_id.to_string(),
    }
}

/// Checks whether `source_id` is already placed on another surface of `projector`.
#[must_use]
pub fn conflict_on_projector(
    project: &Project,
    source_id: &str,
    projector: &str,
    ignore_surface: Option<&str>,
) -> Option<CreatureConflict> {
    let existing = project.surfaces.iter().find(|s| {
        s.source == source_id
            && s.output == projector
            && ignore_surface.is_none_or(|skip| s.id != skip)
    })?;
    Some(CreatureConflict {
        creature_name: creature_display_name(project, source_id),
        projector: projector.to_string(),
        existing_surface: existing.id.clone(),
    })
}

/// Places creature `source_id` on `target_surface`, refusing a second surface on the same
/// projector unless `choice` is [`PlacementChoice::MoveItHere`]. Placing the same creature on a
/// different projector is allowed so it can cross between them as one mind.
pub fn place_creature_on_surface(
    editor: &mut Editor,
    source_id: &str,
    target_surface: &str,
    choice: PlacementChoice,
) -> Result<(), CreatureConflict> {
    let Some(output) = editor
        .project
        .surface(target_surface)
        .map(|s| s.output.clone())
    else {
        return Ok(());
    };
    let conflict = conflict_on_projector(&editor.project, source_id, &output, Some(target_surface));
    if let Some(c) = conflict {
        if choice == PlacementChoice::LeaveIt {
            return Err(c);
        }
        let existing_id = c.existing_surface;
        let label = format!("Move {} to {target_surface}", c.creature_name);
        editor.edit_named(label, |p| {
            let previous_source = p.surface(target_surface).map(|s| s.source.clone());
            if let Some(old_sf) = p.surface_mut(&existing_id) {
                if let Some(prev) = previous_source {
                    if prev != source_id {
                        old_sf.source = prev;
                    }
                }
            }
            if let Some(new_sf) = p.surface_mut(target_surface) {
                new_sf.source = source_id.to_string();
            }
        });
        return Ok(());
    }
    let name = creature_display_name(&editor.project, source_id);
    editor.edit_named(format!("Place {name} on {target_surface}"), |p| {
        if let Some(sf) = p.surface_mut(target_surface) {
            sf.source = source_id.to_string();
        }
    });
    Ok(())
}

/// Returns surface ids on `projector` ticked by default under *Hides behind* (those standing
/// off the wall according to `scan`, or any surface carrying a `face_anchor` / `made_from`
/// marker when no scan relief is available).
#[must_use]
pub fn default_cover_surfaces(
    project: &Project,
    scan: Option<&ScanData>,
    projector: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    for surface in project.surfaces_for_output(projector) {
        let off_wall = scan.is_some_and(|s| surface_stands_off_wall(s, surface))
            || surface.face_anchor.is_some()
            || surface.made_from.is_some();
        if off_wall {
            out.push(surface.id.clone());
        }
    }
    out
}

fn surface_stands_off_wall(scan: &ScanData, surface: &Surface) -> bool {
    let outline = surface_outline(&surface.warp);
    if outline.is_empty() {
        return false;
    }
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    for p in &outline {
        sx += p[0];
        sy += p[1];
    }
    let count = outline.len() as f32;
    let cx = ((sx / count) * scan.map.proj_w as f32)
        .clamp(0.0, scan.map.proj_w.saturating_sub(1) as f32) as u32;
    let cy = ((sy / count) * scan.map.proj_h as f32)
        .clamp(0.0, scan.map.proj_h.saturating_sub(1) as f32) as u32;
    matches!(scan.off_wall(cx, cy), Some((dist, true)) if dist.is_finite() && dist.abs() > 2.0)
}

/// Resolves a cover checklist to [`CoverPolygon`] outlines in `size` pixel space.
#[must_use]
pub fn cover_polygons_for(
    project: &Project,
    projector: &str,
    hides_behind: &[String],
    size: (u32, u32),
) -> Vec<CoverPolygon> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    hides_behind
        .iter()
        .filter_map(|id| project.surface(id))
        .filter(|s| s.output == projector)
        .filter_map(|s| {
            let pts: Vec<[f32; 2]> = surface_outline(&s.warp)
                .into_iter()
                .map(|[u, v]| [u * w, v * h])
                .collect();
            (pts.len() >= 3).then_some(CoverPolygon { points: pts })
        })
        .collect()
}

/// Builds a [`CoverMask`] from ticked mapped surface outlines, falling back to the scan's
/// `clutter_keep` field when no cover polygons are ticked.
#[must_use]
pub fn build_creature_cover(
    fields: &RoomFields,
    project: &Project,
    projector: &str,
    hides_behind: &[String],
    feather_px: f32,
) -> CoverMask {
    let polys = cover_polygons_for(
        project,
        projector,
        hides_behind,
        (fields.width, fields.height),
    );
    let feather = if feather_px.is_finite() {
        feather_px.max(0.0)
    } else {
        DEFAULT_FEATHER_PX
    };
    build_cover_mask(fields, &polys, feather)
}

/// Where a creature's lamp target sits right now, and whether it came from a pin or a located
/// controller.
#[derive(Debug, Clone, PartialEq)]
pub struct LampTarget {
    /// Normalised `[x, y]` position on `projector` (`0.0..=1.0`).
    pub pos: [f32; 2],
    /// `true` when resolved from a surface pin named `"lamp"`, `false` when from a controller.
    pub from_pin: bool,
    /// Optional human-readable clock time when the controller was located (e.g. `"21:10"`).
    pub located_at: Option<String>,
}

impl LampTarget {
    /// Plain-English status line shown on the card when the lamp is a located controller.
    #[must_use]
    pub fn card_note(&self) -> Option<String> {
        if self.from_pin {
            return None;
        }
        let when = self.located_at.as_deref().unwrap_or("earlier");
        Some(format!(
            "The controller was found at {when}. If you moved it, press Locate again."
        ))
    }
}

/// Resolves the lamp target on `projector`: a surface pin named `pin_name` (or `"lamp"`,
/// case-insensitive) wins over the located controller.
#[must_use]
pub fn resolve_lamp(
    project: &Project,
    lamps: &[(Lamp, ControllerLocation)],
    projector: &str,
    pin_name: Option<&str>,
    located_at: Option<&str>,
) -> Option<LampTarget> {
    let wanted = pin_name.unwrap_or(LAMP_PIN_NAME);
    for surface in project.surfaces_for_output(projector) {
        if let Some(pin) = surface
            .pins
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(wanted))
        {
            let pos = pin_to_projector(surface, pin.at);
            return Some(LampTarget {
                pos,
                from_pin: true,
                located_at: None,
            });
        }
    }
    for (_, loc) in lamps {
        if let Some(pos) = controller_on(loc.projector.as_deref(), loc.projector_pos, projector) {
            return Some(LampTarget {
                pos,
                from_pin: false,
                located_at: located_at.map(str::to_string),
            });
        }
    }
    None
}

fn pin_to_projector(surface: &Surface, at: lumap_core::geom::Vec2) -> [f32; 2] {
    let p = surface.warp.uv_to_output(at);
    let x = if p.x.is_finite() {
        p.x.clamp(0.0, 1.0) as f32
    } else {
        0.5
    };
    let y = if p.y.is_finite() {
        p.y.clamp(0.0, 1.0) as f32
    } else {
        0.5
    };
    [x, y]
}

/// A projector's rectangle inside shared room coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectorSpan {
    /// Projector id.
    pub projector: String,
    /// Left origin in room units (pixels).
    pub origin_x: f64,
    /// Top origin in room units (pixels).
    pub origin_y: f64,
    /// Width in room units (pixels).
    pub width: f64,
    /// Height in room units (pixels).
    pub height: f64,
}

impl ProjectorSpan {
    /// Right edge in room units.
    #[must_use]
    pub fn right(&self) -> f64 {
        self.origin_x + self.width
    }

    /// Bottom edge in room units.
    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.origin_y + self.height
    }
}

/// The share of one creature that falls inside a single projector's rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectorSlice {
    /// Projector id.
    pub projector: String,
    /// Creature center translated into this projector's local pixel coordinates.
    pub local_center: [f64; 2],
    /// Left, top, right, bottom of the creature box clamped to this projector (local pixels).
    pub local_rect: [f64; 4],
}

/// Computes the exact slice of a creature centered at `room_xy` with radius `radius_px` that
/// falls on `span`. Returns `None` when the creature does not overlap `span` at all, so a
/// creature on projector A is never drawn on projector B.
#[must_use]
pub fn slice_for_projector(
    span: &ProjectorSpan,
    room_xy: [f64; 2],
    radius_px: f64,
) -> Option<ProjectorSlice> {
    let r = radius_px.max(0.0);
    let left = (room_xy[0] - r).max(span.origin_x);
    let right = (room_xy[0] + r).min(span.right());
    let top = (room_xy[1] - r).max(span.origin_y);
    let bottom = (room_xy[1] + r).min(span.bottom());
    if right <= left || bottom <= top {
        return None;
    }
    Some(ProjectorSlice {
        projector: span.projector.clone(),
        local_center: [room_xy[0] - span.origin_x, room_xy[1] - span.origin_y],
        local_rect: [
            left - span.origin_x,
            top - span.origin_y,
            right - span.origin_x,
            bottom - span.origin_y,
        ],
    })
}

/// Draws a simple circular test dot for a creature onto one projector's frame, strictly clipped
/// to that projector's rectangle so a dot crossing a seam has zero gap and zero duplication.
#[must_use]
pub fn render_dot_for_projector(
    span: &ProjectorSpan,
    room_xy: [f64; 2],
    radius_px: f64,
    color: [u8; 4],
) -> Frame {
    let w = span.width.round().max(1.0) as u32;
    let h = span.height.round().max(1.0) as u32;
    let Some(slice) = slice_for_projector(span, room_xy, radius_px) else {
        return Frame::solid(w, h, [0, 0, 0, 0]);
    };
    let mut rgba = vec![0u8; w as usize * h as usize * 4];
    let x0 = slice.local_rect[0].floor().max(0.0) as u32;
    let x1 = (slice.local_rect[2].ceil() as u32).min(w);
    let y0 = slice.local_rect[1].floor().max(0.0) as u32;
    let y1 = (slice.local_rect[3].ceil() as u32).min(h);
    let [cx, cy] = slice.local_center;
    let r = radius_px.max(0.5);
    for y in y0..y1 {
        let py = f64::from(y) + 0.5;
        for x in x0..x1 {
            let px = f64::from(x) + 0.5;
            if (px - cx).hypot(py - cy) <= r {
                let off = (y as usize * w as usize + x as usize) * 4;
                rgba[off..off + 4].copy_from_slice(&color);
            }
        }
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

/// Composites a creature image and its soft light pool through `cover`, enforcing a minimum
/// pool radius of [`DEFAULT_POOL_RADIUS_PX`] (120 projector px) and depth-step clipping.
pub fn composite_with_cover_and_pool(
    fields: &RoomFields,
    cover: &CoverMask,
    center_px: [f32; 2],
    pool_radius_px: f32,
    pool_peak: f32,
    pool_tint: [f32; 3],
    creature: &Rgba,
    out: &mut Rgba,
) {
    let pool = LightPool::new(
        center_px,
        pool_radius_px.max(DEFAULT_POOL_RADIUS_PX),
        pool_peak.min(MAX_POOL_PEAK),
        pool_tint,
    );
    apply_cover_and_pool(cover, fields, &pool, creature, out);
}

/// Snapshot of one creature's single stepped mind state for the current frame.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatureMindSnapshot {
    /// Source id.
    pub source_id: String,
    /// Stepped character decision from [`PetLife::step`].
    pub step: PetStep,
    /// Deterministic road-graph position for `(date_day, hour_secs, seed)`, when roads exist.
    pub road_spot: Option<CreatureSpot>,
    /// Resolved room-space coordinates for rendering across projectors.
    pub room_xy: [f64; 2],
    /// Resolved lamp target on the primary projector, if any.
    pub lamp: Option<LampTarget>,
    /// True when the creature is currently travelling along a hidden leg.
    pub hidden: bool,
    /// True when no scan was available and roads came from surface outlines.
    pub using_outline_roads: bool,
}

struct MindEntry {
    life: PetLife,
    roads: RoadGraph,
    roads_key: u64,
    using_outline_roads: bool,
    last_snapshot: Option<CreatureMindSnapshot>,
}

/// One shared mind per creature, owned by [`Runtime`](super::Runtime) and stepped once per sync.
#[derive(Default)]
pub struct CreatureMinds {
    entries: BTreeMap<String, MindEntry>,
    last_tick: Option<Instant>,
    /// Latest cover masks cached per projector id.
    covers: HashMap<String, CoverMask>,
}

/// Pending pet interactions queued from UI buttons (drained on the next creature sync, matching
/// [`super::light_fx::take_strikes`] so no shared `state/mod.rs` hook is required).
#[cfg(not(test))]
static PET_INTERACTIONS: std::sync::Mutex<Vec<(String, PetInteraction)>> =
    std::sync::Mutex::new(Vec::new());
#[cfg(test)]
thread_local! {
    static TEST_PET_INTERACTIONS: std::cell::RefCell<Vec<(String, PetInteraction)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Queues a kind interaction for `source_id` to be dispatched to its [`CreatureMinds`] entry.
pub fn queue_pet_interaction(source_id: &str, action: PetInteraction) {
    #[cfg(not(test))]
    {
        PET_INTERACTIONS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((source_id.to_string(), action));
    }
    #[cfg(test)]
    {
        TEST_PET_INTERACTIONS.with(|q| q.borrow_mut().push((source_id.to_string(), action)));
    }
}

fn take_pet_interactions() -> Vec<(String, PetInteraction)> {
    #[cfg(not(test))]
    {
        let mut q = PET_INTERACTIONS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *q)
    }
    #[cfg(test)]
    {
        TEST_PET_INTERACTIONS.with(|q| q.borrow_mut().drain(..).collect())
    }
}

/// What a creature's mind needs besides its settings and clock.
struct SyncEnv<'a> {
    lamps: &'a [(Lamp, ControllerLocation)],
    signals: &'a LiveSignals,
    spans: &'a [ProjectorSpan],
    peers: &'a [PetPeer],
    date_day: i64,
    hour_secs: f64,
    in_show: bool,
    blackout: bool,
    has_widget: bool,
    dt: f64,
}

impl CreatureMinds {
    /// Steps every creature source once, updates cached road graphs only when the scan or
    /// surface layout changes, and refreshes cover masks for projectors with scans.
    pub fn sync(
        &mut self,
        editor: &mut Editor,
        lamps: &[(Lamp, ControllerLocation)],
        signals: &LiveSignals,
        now: Instant,
    ) {
        let dt = self
            .last_tick
            .map_or(0.0, |prev| {
                now.saturating_duration_since(prev).as_secs_f64()
            })
            .clamp(0.0, 0.25);
        self.last_tick = Some(now);

        let pets: Vec<(String, PetConfig)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::Pet(cfg) => Some((s.id.clone(), cfg.clone())),
                _ => None,
            })
            .collect();
        self.entries
            .retain(|id, _| pets.iter().any(|(pid, _)| pid == id));
        if pets.is_empty() {
            self.covers.clear();
            return;
        }

        let show_hour = editor.show_hour();
        let (y, m, d) = show_hour.date;
        let spans = project_spans(&editor.project);
        let peers: Vec<PetPeer> = pets
            .iter()
            .enumerate()
            .map(|(idx, (id, cfg))| {
                let entry = self.entries.get(id);
                PetPeer {
                    id: idx as u64 + 1,
                    position: entry.map_or(cfg.position, |e| e.life.position()),
                    resting: entry.is_some_and(|e| e.life.state().is_resting()),
                }
            })
            .collect();
        let has_widget = editor
            .project
            .sources
            .iter()
            .any(|s| matches!(s.kind, SourceKind::Widget(_)));
        let env = SyncEnv {
            lamps,
            signals,
            spans: &spans,
            peers: &peers,
            date_day: i64::from(y) * 10_000 + i64::from(m) * 100 + i64::from(d),
            hour_secs: show_hour.seconds,
            in_show: editor.show_running(),
            blackout: editor.project.blackout,
            has_widget,
            dt,
        };
        for (idx, (id, cfg)) in pets.iter().enumerate() {
            self.sync_one(editor, idx as u64 + 1, id, cfg, &env);
        }
        let queued = take_pet_interactions();
        if !queued.is_empty() {
            let ctx = PetContext {
                hour_of_day: env.hour_secs / 3600.0,
                night: NightWindow::default(),
                music_energy: f64::from(env.signals.bar_energy),
                lamp_near: None,
                has_widget: env.has_widget,
                hands_near: None,
                person_present: false,
                peers: &env.peers,
                in_show: env.in_show,
                cue_pose: None,
                blackout: env.blackout,
            };
            for (source_id, action) in queued {
                let _ = self.interact(&source_id, action, None, &ctx);
            }
        }
    }

    fn sync_one(
        &mut self,
        editor: &Editor,
        peer_id: u64,
        id: &str,
        cfg: &PetConfig,
        env: &SyncEnv<'_>,
    ) {
        let settings = read_creature_settings(&editor.project, id).unwrap_or_default();
        let (roads_key, outline_only) = roads_cache_key(editor, id, &settings.hides_behind);
        let entry = self
            .entries
            .entry(id.to_string())
            .or_insert_with(|| MindEntry {
                life: PetLife::new(settings.seed, cfg.position),
                roads: RoadGraph::new(),
                roads_key: u64::MAX,
                using_outline_roads: outline_only,
                last_snapshot: None,
            });
        if entry.roads_key != roads_key {
            let (built, used_outlines) =
                build_project_roads(editor, env.spans, &settings.hides_behind);
            entry.roads = built;
            entry.roads_key = roads_key;
            entry.using_outline_roads = used_outlines;
        }
        let primary_proj = editor
            .project
            .surfaces
            .iter()
            .find(|s| s.source == id)
            .map(|s| s.output.clone())
            .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
            .unwrap_or_default();
        let lamp = resolve_lamp(
            &editor.project,
            env.lamps,
            &primary_proj,
            settings.lamp_pin.as_deref(),
            None,
        );
        let other_peers: Vec<PetPeer> = env
            .peers
            .iter()
            .filter(|p| p.id != peer_id)
            .copied()
            .collect();
        let ctx = PetContext {
            hour_of_day: env.hour_secs / 3600.0,
            night: NightWindow::default(),
            music_energy: f64::from(env.signals.bar_energy),
            lamp_near: lamp.as_ref().map(|l| f64::from(l.pos[0])),
            has_widget: env.has_widget,
            hands_near: None,
            person_present: false,
            peers: &other_peers,
            in_show: env.in_show,
            cue_pose: env.in_show.then_some(cfg.pose),
            blackout: env.blackout,
        };
        let step = entry
            .life
            .step(&cfg.character.unwrap_or_default(), env.dt, &ctx);
        let road_spot = if env.in_show || env.blackout {
            None
        } else {
            creature_state_at(&entry.roads, env.date_day, env.hour_secs, settings.seed)
        };
        let total_w: f64 = env.spans.iter().map(|s| s.width).sum::<f64>().max(1.0);
        let total_h: f64 = env.spans.iter().map(|s| s.height).fold(1.0, f64::max);
        let (room_xy, hidden) = match &road_spot {
            Some(spot) => ([spot.x, spot.y], spot.hidden),
            None => ([step.position * total_w, 0.5 * total_h], false),
        };
        entry.last_snapshot = Some(CreatureMindSnapshot {
            source_id: id.to_string(),
            step,
            road_spot,
            room_xy,
            lamp,
            hidden,
            using_outline_roads: entry.using_outline_roads,
        });
        if let Some(scan) = editor.scans.get(&primary_proj) {
            let rf = fields_for(&scan, source_size(Some(&scan)));
            let mask = build_creature_cover(
                &rf,
                &editor.project,
                &primary_proj,
                &settings.hides_behind,
                DEFAULT_FEATHER_PX,
            );
            self.covers.insert(primary_proj, mask);
        }
    }

    /// Returns the latest stepped snapshot for `source_id`, if present.
    #[must_use]
    pub fn snapshot(&self, source_id: &str) -> Option<&CreatureMindSnapshot> {
        self.entries.get(source_id)?.last_snapshot.as_ref()
    }

    /// Returns the cached cover mask for `projector`, if built from a scan.
    #[must_use]
    pub fn cover_mask(&self, projector: &str) -> Option<&CoverMask> {
        self.covers.get(projector)
    }

    /// Returns the active [`CreatureTrip`] planned on `source_id`'s cached road graph.
    #[must_use]
    pub fn plan_trip_for(&self, source_id: &str, start: u32, goal: u32) -> Option<CreatureTrip> {
        let entry = self.entries.get(source_id)?;
        plan_trip(&entry.roads, start, goal)
    }

    /// Routes a kind interaction (desktop or phone remote, no camera required) to one creature.
    pub fn interact(
        &mut self,
        source_id: &str,
        action: PetInteraction,
        target_x: Option<f64>,
        ctx: &PetContext<'_>,
    ) -> bool {
        let Some(entry) = self.entries.get_mut(source_id) else {
            return false;
        };
        entry.life.interact(action, target_x, ctx);
        true
    }

    /// Current state of `source_id`'s mind, if tracked.
    #[must_use]
    pub fn state_of(&self, source_id: &str) -> Option<PetState> {
        Some(self.entries.get(source_id)?.life.state())
    }

    /// Current pose of `source_id`'s last stepped frame, if tracked.
    #[must_use]
    pub fn pose_of(&self, source_id: &str) -> Option<PetPose> {
        Some(
            self.entries
                .get(source_id)?
                .last_snapshot
                .as_ref()?
                .step
                .pose,
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "creatures_tests.rs"]
mod tests;
