//! The ambient scene changed by name, with no camera: the companion's AI (`/api/companion/
//! ambient`, the MCP `companion` profile, `/lab/act`), the Co-Pilot and any bus client say
//! "remove the clock" or "put a globe on surface 2"; [`lumap_core::companion::ambient`] makes
//! the names exact against the listing, and this makes the change through the ambient studio's
//! edit path: one undo step, kept in the room file, refused while a show has the room.

use super::ambient::{Content, Put};
use super::Editor;
use lumap_core::ambient::zones::Zone;
use lumap_core::companion::ambient::{
    put_choices, AmbientListing, AmbientOp, AmbientRequest, ChoiceKind, PutChoice, PutContent,
};
use lumap_core::companion::places::{
    attach_features, resolve_pin, resolve_place, room_surfaces, surface_name, ScannedPlace, Unclear,
};
use lumap_core::companion::{CompanionEventKind, DeadZone};
use lumap_core::geom::Vec2;
use lumap_core::memory_pins::{
    snap_pin_on_safe_map, MemoryPinsConfig, PinObstacle, SpatialMemoryPin, DEFAULT_PIN_SIZE,
};
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{day_part, Project};
use lumap_core::undo::Command as UndoCommand;
use lumap_sources::soundscape::Soundscape;
use lumap_sources::widget::{MemoryPinRender, MemoryPinSource, DEFAULT_PIN_ACCENT};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Live source id prefix for a spatial memory pin.
#[must_use]
pub fn memory_pin_source_id(id: &str) -> String {
    format!("__pin__:{id}")
}

/// Outcome of placing a spatial memory pin with `SafeMap` obstacle nudging.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryPinPlacement {
    /// Stored pin.
    pub pin: SpatialMemoryPin,
    /// True when `SafeMap` nudged the pin clear of an obstacle, shadow, blur, or clutter.
    pub nudged: bool,
    /// Why `SafeMap` nudged the pin, if `nudged` is true.
    pub reason: Option<String>,
    /// Legibility score (`0..=1`) at the placed spot.
    pub legibility: f32,
}

/// Read-only runtime view of a spatial memory pin for UI, Phone Remote (`/api/pins`), and tests.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryPinView {
    /// Persisted pin record.
    pub pin: SpatialMemoryPin,
    /// True when the pin's wake zone is occupied (or when no zone gate is set).
    pub zone_active: bool,
    /// True when the pin should render on the wall (`!dismissed && !(hide_during_show && show_running)`).
    pub visible: bool,
    /// Current brightness multiplier (`0.0` hidden, `0.28` dimmed, `1.0` awake).
    pub brightness: f32,
    /// Signed seconds remaining until `timer_due_unix`, if set.
    pub remaining_secs: Option<i64>,
    /// True when a timer is set and has reached/passed its deadline.
    pub due: bool,
}

#[derive(Debug, Clone)]
struct SetMemoryPins {
    before: MemoryPinsConfig,
    after: MemoryPinsConfig,
}

impl UndoCommand<Project> for SetMemoryPins {
    fn apply(&self, p: &mut Project) {
        p.memory_pins.clone_from(&self.after);
    }
    fn revert(&self, p: &mut Project) {
        p.memory_pins.clone_from(&self.before);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Why the companion's AI may not change the scene when the person has not let it.
pub const NOT_ALLOWED: &str =
    "The companion may not change the ambient scene: turn on \"Let the AI change the ambient scene\" in the companion card.";

/// Everything that can be put up in the ambient scene.
#[must_use]
pub fn ambient_choices() -> Vec<PutChoice> {
    let scapes: Vec<(&str, &str)> = Soundscape::ALL
        .iter()
        .map(|s| (s.name(), s.label()))
        .collect();
    put_choices(&scapes)
}

fn zone_of(z: [f64; 4]) -> Zone {
    Zone {
        x: z[0],
        y: z[1],
        w: z[2],
        h: z[3],
    }
}

/// A piece id from what it shows: "globe", "clock", "weather-local".
fn id_from(name: &str) -> String {
    let id: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let id = id.trim_matches('-').to_string();
    if id.is_empty() {
        "piece".into()
    } else {
        id
    }
}

impl Editor {
    /// Why the ambient scene may not be changed by name now: a show has the room.
    #[must_use]
    pub fn ambient_change_blocked(&self) -> Option<String> {
        (!self.wall_can_be_borrowed() || self.show_running() || self.cues.is_fading()).then(|| {
            "A show has the room: the ambient scene can be changed once it is over.".to_string()
        })
    }

    /// The ambient scene, the room and what can be put up. `for_companion` adds the person's
    /// permission for the companion's AI to the reasons it may not change it.
    #[must_use]
    pub fn ambient_listing(&self, for_companion: bool) -> AmbientListing {
        let why_not = self.ambient_change_blocked().or_else(|| {
            (for_companion && !self.project.companion.allow_ambient_edits)
                .then(|| NOT_ALLOWED.to_string())
        });
        let drawn: Vec<&str> = self
            .current_ambient_pieces()
            .into_iter()
            .map(|(p, _)| p.id.as_str())
            .collect();
        let mut listing = AmbientListing::build(
            &self.project,
            &drawn,
            self.ambient.showing(),
            why_not,
            ambient_choices(),
        );
        attach_features(&mut listing.surfaces, &self.scanned_places());
        listing
    }

    /// The edges the projectors' scans found, as places, by the names the library shows
    /// ("Long ledge, upper left"); keep-dark clutter is no place to put anything. Empty with
    /// no scan.
    #[must_use]
    pub fn scanned_places(&self) -> Vec<ScannedPlace> {
        self.room_edges()
            .into_iter()
            .filter(|r| !r.keep_dark && r.kind.is_some())
            .map(|r| {
                let sum = r
                    .quad
                    .iter()
                    .fold([0.0; 2], |a, p| [a[0] + p.x, a[1] + p.y]);
                ScannedPlace {
                    name: surface_name(&r.name),
                    projector: r.projector,
                    center: sum.map(|v| v / 4.0),
                }
            })
            .collect()
    }

    /// [`Self::ambient_listing`] as JSON (`GET /api/companion/ambient`, the `ambient` query).
    #[must_use]
    pub fn ambient_listing_json(&self, for_companion: bool) -> Value {
        serde_json::to_value(self.ambient_listing(for_companion)).unwrap_or_default()
    }

    /// Makes the names in `req` exact without changing anything (the dry run).
    pub fn ambient_resolve(
        &self,
        req: &AmbientRequest,
        for_companion: bool,
    ) -> Result<AmbientOp, Unclear> {
        self.ambient_listing(for_companion).resolve(req)
    }

    /// Resolves and makes one change by name; `by` names who asked in the undo list. Returns
    /// what was done, in a line.
    pub fn ambient_request(
        &mut self,
        req: &AmbientRequest,
        by: &str,
        for_companion: bool,
    ) -> Result<String, Unclear> {
        let op = self.ambient_resolve(req, for_companion)?;
        self.ambient_apply(&op, by).map_err(Unclear::plain)
    }

    /// Makes a resolved change: one undo step called `<by>: <what it did>`. Refused while a
    /// show has the room.
    pub fn ambient_apply(&mut self, op: &AmbientOp, by: &str) -> Result<String, String> {
        if let Some(why) = self.ambient_change_blocked() {
            return Err(why);
        }
        let says = op.says();
        let undo_len = self.history.undo_len();
        let label = format!("{by}: {says}");
        match op {
            AmbientOp::Put {
                choice,
                surface,
                zone,
            } => self.ambient_put_choice(choice, surface, *zone)?,
            AmbientOp::Remove { pieces } => {
                let gone = pieces.clone();
                if !self.edit_ambient_named(&label, |p| {
                    p.ambient.pieces.retain(|piece| !gone.contains(&piece.id));
                }) {
                    return Err("Those pieces are not in the ambient scene.".into());
                }
            }
            AmbientOp::Replace { piece, choice } => self.ambient_replace_with(piece, choice)?,
            AmbientOp::Move {
                piece,
                surface,
                zone,
            } => {
                let (id, to, zone) = (piece.clone(), surface.clone(), zone.map(zone_of));
                self.edit_ambient_named(&label, |p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == id) {
                        piece.surface = to;
                        if zone.is_some() {
                            piece.zone = zone;
                        }
                    }
                });
            }
            AmbientOp::Set {
                piece,
                visible,
                day_parts,
            } => {
                let id = piece.clone();
                let spans: Option<Vec<_>> = day_parts.as_ref().map(|names| {
                    names
                        .iter()
                        .filter_map(|n| day_part(n).map(|d| d.hours))
                        .collect()
                });
                self.edit_ambient_named(&label, |p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == id) {
                        if let Some(v) = visible {
                            piece.visible = *v;
                        }
                        if let Some(spans) = &spans {
                            piece.set_spans(spans);
                        }
                    }
                });
            }
            AmbientOp::Show => {
                if !self.current_ambient_drawable() {
                    return Err(
                        "The ambient scene has nothing to show: put a piece up first.".into(),
                    );
                }
                self.ambient_show(true);
            }
            AmbientOp::Hide => self.ambient_show(false),
        }
        if self.history.undo_len() > undo_len {
            self.history.name_top(label);
        }
        self.remote_dirty = true;
        self.status = format!("ambient: {says} ({by})");
        Ok(says)
    }

    fn ambient_put_choice(
        &mut self,
        choice: &PutChoice,
        surface: &str,
        zone: Option<[f64; 4]>,
    ) -> Result<(), String> {
        let content = choice
            .content()
            .ok_or_else(|| format!("{} cannot be put up.", choice.name))?;
        let (content, aspect) = match content {
            PutContent::Sound(path) => {
                let on = self
                    .project
                    .ambient
                    .pieces
                    .iter()
                    .rev()
                    .find(|p| p.surface == surface)
                    .map(|p| p.id.clone())
                    .ok_or_else(|| {
                        format!("Put something on {surface} first: a sound is heard from a piece.")
                    })?;
                self.ambient_give_sound(&on, &path);
                return Ok(());
            }
            PutContent::Look(name) => (Content::Look(name), None),
            PutContent::Kind(kind, aspect) => (Content::Kind(kind), Some(aspect)),
        };
        let id = self.project.ambient.fresh_id(&id_from(&choice.name));
        let zone = match (zone, aspect) {
            (Some(z), _) => Some(zone_of(z)),
            // A widget finds a free, sharp spot of its own near the middle.
            (None, Some(a)) if choice.kind == ChoiceKind::Widget => {
                Some(self.widget_zone(surface, Vec2::new(0.5, 0.5), a)?)
            }
            _ => None,
        };
        self.ambient_put_at(put(id, surface, content), zone)
            .map(|_| ())
    }

    /// Places `choice` on `surface` beside a named surface `pin_name` (keeping clear of the pin).
    pub fn ambient_put_near_pin(
        &mut self,
        choice: &PutChoice,
        surface: &str,
        pin_name: &str,
    ) -> Result<(), String> {
        let pin_uv = self
            .project
            .surface(surface)
            .and_then(|s| {
                s.pins
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(pin_name))
            })
            .map(|p| p.at);
        let Some(at) = pin_uv else {
            return self.ambient_put_choice(choice, surface, None);
        };
        let beside = Vec2::new(
            if at.x < 0.5 {
                (at.x + 0.18).min(0.88)
            } else {
                (at.x - 0.18).max(0.12)
            },
            at.y.clamp(0.15, 0.85),
        );
        if let Some(PutContent::Kind(kind, aspect)) = choice.content() {
            if choice.kind == ChoiceKind::Widget {
                let zone = self.widget_zone(surface, beside, aspect)?;
                let id = self.project.ambient.fresh_id(&id_from(&choice.name));
                return self
                    .ambient_put_at(put(id, surface, Content::Kind(kind)), Some(zone))
                    .map(|_| ());
            }
        }
        self.ambient_put_choice(choice, surface, None)
    }

    fn ambient_replace_with(&mut self, piece: &str, choice: &PutChoice) -> Result<(), String> {
        let surface = self
            .project
            .ambient
            .piece(piece)
            .map(|p| p.surface.clone())
            .ok_or_else(|| format!("The ambient scene has no piece {piece}."))?;
        let content = match choice
            .content()
            .ok_or_else(|| format!("{} cannot be put up.", choice.name))?
        {
            PutContent::Sound(path) => {
                self.ambient_give_sound(piece, &path);
                return Ok(());
            }
            PutContent::Look(name) => Content::Look(name),
            PutContent::Kind(kind, _) => Content::Kind(kind),
        };
        self.ambient_put(put(piece.to_string(), &surface, content))
            .map(|_| ())
    }

    fn ambient_give_sound(&mut self, piece: &str, path: &str) {
        let id = piece.to_string();
        let path = std::path::PathBuf::from(path);
        self.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == id) {
                let old = piece.sound.take();
                piece.sound = Some(PieceSound {
                    path,
                    ..old.unwrap_or_else(|| PieceSound::new(""))
                });
            }
        });
    }

    /// Sets what the people in the room call a surface, as one undo step (allowed live while
    /// no show runs: it changes no picture).
    pub fn set_surface_nicknames(
        &mut self,
        surface: &str,
        nicknames: &[String],
    ) -> Result<(), String> {
        if self.project.surface(surface).is_none() {
            return Err(format!("No surface {surface:?}."));
        }
        let mut clean: Vec<String> = Vec::new();
        for n in nicknames {
            let n = n.trim().to_string();
            if !n.is_empty() && !clean.iter().any(|c| c.eq_ignore_ascii_case(&n)) {
                clean.push(n);
            }
        }
        let id = surface.to_string();
        let done = self.edit_even_live_named(true, Some(format!("Nicknames of {surface}")), |p| {
            if let Some(s) = p.surface_mut(&id) {
                s.nicknames = clean;
            }
        });
        if !done {
            return Err("A show is running: wait for it to end to rename the surfaces.".into());
        }
        self.remote_dirty = true;
        Ok(())
    }

    /// A change the companion's AI asked for over the phone-remote server or MCP: checked
    /// again here (the companion on, the person's permission, no show), made as one undo step
    /// called `Companion: ...`, and told back on `/api/companion/events` as `ambient_changed`.
    pub fn apply_companion_ambient(&mut self, op: &AmbientOp) -> bool {
        let refused = if !self.project.companion.enabled {
            Err("the companion is off".to_string())
        } else if !self.project.companion.allow_ambient_edits {
            Err(NOT_ALLOWED.to_string())
        } else {
            Ok(())
        };
        let done = refused.and_then(|()| self.ambient_apply(op, "Companion"));
        let (message, ok) = match &done {
            Ok(says) => (format!("Ambient scene: {says}."), true),
            Err(why) => (format!("Ambient change refused: {why}"), false),
        };
        self.push_companion_event(
            CompanionEventKind::AmbientChanged,
            message,
            None,
            Some(serde_json::json!({ "ok": ok, "did": op.says() })),
        );
        self.remote_dirty = true;
        ok
    }

    /// Refuses a bus command before it runs or is shown for approval: an ambient change whose
    /// names are unclear (the answer carries the candidates) or that may not happen now.
    #[must_use]
    pub fn command_precheck(&self, command: &lumap_core::command::Command) -> Option<String> {
        if let lumap_core::command::Command::ApplyAtmosphere { preset } = command {
            // Known by name, and only while no show has the room: the companion's own rule.
            if super::rules::find_atmosphere(preset).is_none() {
                return Some(format!("there is no atmosphere called \"{preset}\""));
            }
            return self.ambient_change_blocked();
        }
        if let lumap_core::command::Command::SetSurfaceNicknames { surface, .. } = command {
            return self
                .project
                .surface(surface)
                .is_none()
                .then(|| format!("No surface {surface:?}."));
        }
        let req = command.ambient_request()?;
        self.ambient_resolve(&req, false).err().map(|u| u.message)
    }

    /// Resolves a named surface pin (e.g. `"keep away from the light switch"`) and adds a
    /// visible, undoable dead zone around it.
    pub fn companion_avoid_pin(
        &mut self,
        phrase: &str,
        radius: Option<f32>,
    ) -> Result<DeadZone, Unclear> {
        let surfaces = room_surfaces(&self.project);
        let pin = resolve_pin(&surfaces, phrase)?;
        let mut added: Option<DeadZone> = None;
        self.companion_settings(|c| {
            added = Some(c.add_pin_dead_zone(&pin, radius.unwrap_or(0.06)));
        });
        let zone =
            added.ok_or_else(|| Unclear::plain("Could not add dead zone while show runs."))?;
        self.push_companion_event(
            CompanionEventKind::PlacementClamped,
            format!("Added keep-away zone around {}", pin.name),
            Some(pin.output_at),
            Some(json!({ "pin": pin.name, "surface": pin.surface_id, "zone_id": zone.id })),
        );
        self.point_companion_to(&pin.projector, pin.output_at, pin.name.clone());
        self.status = format!("Keeping away from {} on {}.", pin.name, pin.surface_id);
        Ok(zone)
    }

    fn edit_memory_pins(&mut self, label: &str, f: impl FnOnce(&mut MemoryPinsConfig)) -> bool {
        let before = self.project.memory_pins.clone();
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            return false;
        }
        self.history.push_named(
            &mut self.project,
            label,
            Box::new(SetMemoryPins { before, after }),
        );
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        self.sync_memory_pin_sources();
        true
    }

    fn snap_pin_for_surface(
        &mut self,
        surface: &lumap_core::project::Surface,
        req_u: f32,
        req_v: f32,
    ) -> ([f32; 2], bool, Option<String>, f32, [f32; 2]) {
        let desired_proj_v = surface
            .warp
            .uv_to_output(Vec2::new(f64::from(req_u), f64::from(req_v)));
        let desired_proj = [
            (desired_proj_v.x as f32).clamp(0.02, 0.98),
            (desired_proj_v.y as f32).clamp(0.02, 0.98),
        ];
        if self.companion.safe_map.is_none() {
            self.rebuild_companion_safe_map();
        }
        let obstacles: Vec<PinObstacle> = self
            .project
            .surfaces_for_output(&surface.output)
            .into_iter()
            .flat_map(|s| {
                s.pins.iter().map(move |p| {
                    let out = s.warp.uv_to_output(p.at);
                    PinObstacle {
                        label: p.name.clone(),
                        position: [out.x as f32, out.y as f32],
                        radius: 0.06,
                    }
                })
            })
            .collect();
        let snap = self.companion.safe_map.as_ref().map(|map| {
            snap_pin_on_safe_map(
                map,
                desired_proj,
                DEFAULT_PIN_SIZE,
                Some(&surface.id),
                &obstacles,
            )
        });
        let (anchor, nudged, reason, legibility) = match snap {
            Some(res) => {
                let mapped = surface
                    .warp
                    .output_to_uv(Vec2::new(
                        f64::from(res.position[0]),
                        f64::from(res.position[1]),
                    ))
                    .map_or(res.position, |uv| [uv.x as f32, uv.y as f32]);
                (
                    [mapped[0].clamp(0.04, 0.96), mapped[1].clamp(0.04, 0.96)],
                    res.nudged,
                    res.reason,
                    res.legibility,
                )
            }
            None => ([req_u, req_v], false, None, 1.0),
        };
        (anchor, nudged, reason, legibility, desired_proj)
    }

    /// Adds a wall-anchored spatial memory pin on `surface_or_place` (exact id or room noun),
    /// snapping via [`SafeMap`] clear of light switches, doorknobs, shadows, and clutter.
    pub fn add_memory_pin(
        &mut self,
        surface_or_place: &str,
        anchor: [f32; 2],
        text: &str,
        zone: Option<String>,
        timer_due_unix: Option<u64>,
        recurrence: Option<String>,
    ) -> Result<MemoryPinPlacement, String> {
        let clean_text = text.trim();
        if clean_text.is_empty() {
            return Err("Pin text cannot be empty.".into());
        }
        let surface_id = if self.project.surface(surface_or_place).is_some() {
            surface_or_place.to_string()
        } else {
            let mut list = room_surfaces(&self.project);
            attach_features(&mut list, &self.scanned_places());
            resolve_place(&list, surface_or_place).map_err(|u| u.message)?
        };
        let surface = self
            .project
            .surface(&surface_id)
            .ok_or_else(|| format!("Unknown surface {surface_id:?}."))?
            .clone();
        let req_u = if anchor[0].is_finite() {
            anchor[0]
        } else {
            0.5
        }
        .clamp(0.02, 0.98);
        let req_v = if anchor[1].is_finite() {
            anchor[1]
        } else {
            0.5
        }
        .clamp(0.02, 0.98);
        let (final_anchor, nudged, reason, legibility, desired_proj) =
            self.snap_pin_for_surface(&surface, req_u, req_v);
        let pin = SpatialMemoryPin {
            id: self.project.memory_pins.fresh_id(clean_text),
            surface_id: surface_id.clone(),
            anchor: final_anchor,
            zone: zone.map(|z| z.trim().to_string()).filter(|z| !z.is_empty()),
            text: clean_text.to_string(),
            timer_due_unix,
            recurrence: recurrence
                .map(|r| r.trim().to_string())
                .filter(|r| !r.is_empty()),
            created_unix: current_unix_secs(),
            dismissed: false,
            nudged_reason: nudged.then(|| reason.clone().unwrap_or_else(|| "obstacle".into())),
            nudged_from: nudged.then_some([req_u, req_v]),
        };
        let pin_out = pin.clone();
        self.edit_memory_pins(&format!("Add memory pin \"{}\"", pin.text), |cfg| {
            cfg.pins.push(pin);
        });
        self.push_companion_event(
            CompanionEventKind::Notification,
            format!("Pinned \"{clean_text}\" on {surface_id}"),
            Some(desired_proj),
            Some(json!({ "pin_id": pin_out.id, "nudged": nudged, "reason": reason })),
        );
        self.status = if let Some(why) = &reason {
            format!("Pinned \"{clean_text}\" on {surface_id} (nudged clear of {why}).")
        } else {
            format!("Pinned \"{clean_text}\" on {surface_id}.")
        };
        Ok(MemoryPinPlacement {
            pin: pin_out,
            nudged,
            reason,
            legibility,
        })
    }

    /// Places a spatial memory pin at normalised projector coordinates `[x, y]` on `projector`
    /// (for controller pointing or Phone Remote wall tap).
    pub fn add_memory_pin_at_projector_point(
        &mut self,
        projector: &str,
        point: [f32; 2],
        text: &str,
        zone: Option<String>,
        timer_due_unix: Option<u64>,
    ) -> Result<MemoryPinPlacement, String> {
        let pt = Vec2::new(f64::from(point[0]), f64::from(point[1]));
        let hit = self
            .project
            .surfaces_for_output(projector)
            .into_iter()
            .rev()
            .find_map(|s| {
                let uv = s.warp.output_to_uv(pt)?;
                ((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y))
                    .then(|| (s.id.clone(), [uv.x as f32, uv.y as f32]))
            });
        let (sid, anchor) = if let Some(pair) = hit {
            pair
        } else {
            let s = self
                .project
                .surfaces_for_output(projector)
                .into_iter()
                .next()
                .ok_or_else(|| format!("No surface on projector {projector:?}."))?;
            (
                s.id.clone(),
                [point[0].clamp(0.05, 0.95), point[1].clamp(0.05, 0.95)],
            )
        };
        self.add_memory_pin(&sid, anchor, text, zone, timer_due_unix, None)
    }

    /// Parses a natural-language pin request using room nouns (e.g. `"pin grab keys on the door"`).
    pub fn add_memory_pin_from_ask(&mut self, phrase: &str) -> Result<MemoryPinPlacement, Unclear> {
        let raw = phrase.trim();
        let stripped = raw
            .strip_prefix("pin ")
            .or_else(|| raw.strip_prefix("Pin "))
            .or_else(|| raw.strip_prefix("remember "))
            .or_else(|| raw.strip_prefix("Remember "))
            .unwrap_or(raw)
            .trim();
        let (note, place) = [" on ", " at ", " by ", " near "]
            .iter()
            .filter_map(|sep| {
                stripped
                    .to_ascii_lowercase()
                    .rfind(sep)
                    .map(|i| (i, sep.len()))
            })
            .max_by_key(|(i, _)| *i)
            .map_or((stripped, ""), |(i, len)| {
                (stripped[..i].trim(), stripped[i + len..].trim())
            });
        let mut surfaces = room_surfaces(&self.project);
        attach_features(&mut surfaces, &self.scanned_places());
        let sid = if place.is_empty() {
            surfaces
                .first()
                .map(|s| s.id.clone())
                .ok_or_else(|| Unclear::plain("No mapped surface to pin onto yet."))?
        } else {
            resolve_place(&surfaces, place)?
        };
        self.add_memory_pin(&sid, [0.5, 0.5], note, None, None, None)
            .map_err(Unclear::plain)
    }

    /// Archives/dismisses a spatial memory pin by `id` (undoable).
    pub fn dismiss_memory_pin(&mut self, id: &str) -> bool {
        let changed = self.edit_memory_pins(&format!("Dismiss pin {id}"), |cfg| {
            if let Some(p) = cfg.get_mut(id) {
                p.dismissed = true;
            }
        });
        if changed {
            self.status = format!("Dismissed memory pin {id}.");
        }
        changed
    }

    /// Restores a dismissed spatial memory pin by `id` (undoable).
    pub fn restore_memory_pin(&mut self, id: &str) -> bool {
        let changed = self.edit_memory_pins(&format!("Restore pin {id}"), |cfg| {
            if let Some(p) = cfg.get_mut(id) {
                p.dismissed = false;
            }
        });
        if changed {
            self.status = format!("Restored memory pin {id}.");
        }
        changed
    }

    /// Permanently removes a spatial memory pin by `id` (undoable).
    pub fn remove_memory_pin(&mut self, id: &str) -> bool {
        let changed = self.edit_memory_pins(&format!("Remove pin {id}"), |cfg| {
            cfg.pins.retain(|p| p.id != id);
        });
        if changed {
            self.companion.notified_pin_timers.remove(id);
        }
        changed
    }

    /// Toggles `hide_during_show` on spatial memory pins (undoable).
    pub fn set_memory_pins_hide_during_show(&mut self, hide: bool) -> bool {
        self.edit_memory_pins("Toggle hide pins during show", |cfg| {
            cfg.hide_during_show = hide;
        })
    }

    /// Lists spatial memory pins with computed zone wake state, brightness, and timer countdown.
    #[must_use]
    pub fn list_memory_pins(&self, include_dismissed: bool) -> Vec<MemoryPinView> {
        let now_unix = current_unix_secs();
        let show_running = self.show_running();
        let hide_during_show = self.project.memory_pins.hide_during_show;
        let active_zones = &self.companion.active_pin_zones;
        self.project
            .memory_pins
            .pins
            .iter()
            .filter(|p| include_dismissed || !p.dismissed)
            .map(|p| {
                let zone_active = p.is_zone_active(active_zones);
                let brightness = p.brightness(active_zones, hide_during_show, show_running);
                let remaining_secs = p.remaining_secs(now_unix);
                MemoryPinView {
                    pin: p.clone(),
                    zone_active,
                    visible: brightness > 0.0,
                    brightness,
                    remaining_secs,
                    due: remaining_secs.is_some_and(|r| r <= 0),
                }
            })
            .collect()
    }

    /// JSON snapshot of spatial memory pins for Phone Remote (`GET /api/pins`) and Companion APIs.
    #[must_use]
    pub fn memory_pins_json(&self) -> Value {
        let surfaces: Vec<&str> = self
            .project
            .surfaces
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        json!({
            "hide_during_show": self.project.memory_pins.hide_during_show,
            "active_zones": self.companion.active_pin_zones,
            "surfaces": surfaces,
            "pins": self.list_memory_pins(true),
        })
    }

    /// Updates active pin wake zones and ticks pin brightness & timers immediately.
    pub fn set_active_pin_zones(&mut self, zones: Vec<String>) {
        self.companion.active_pin_zones = zones;
        let now_unix = current_unix_secs();
        let active = self.companion.active_pin_zones.clone();
        self.tick_memory_pins(now_unix, &active);
    }

    /// Syncs live [`MemoryPinSource`] entries into `Editor::sources` for active pins.
    pub fn sync_memory_pin_sources(&mut self) {
        let active_ids: std::collections::HashSet<String> = self
            .project
            .memory_pins
            .pins
            .iter()
            .filter(|p| !p.dismissed)
            .map(|p| p.id.clone())
            .collect();
        let stale: Vec<String> = self
            .companion
            .pin_shared
            .keys()
            .filter(|id| !active_ids.contains(*id))
            .cloned()
            .collect();
        for id in stale {
            self.companion.pin_shared.remove(&id);
            self.sources.remove(&memory_pin_source_id(&id));
        }
        for pin in self
            .project
            .memory_pins
            .pins
            .iter()
            .filter(|p| !p.dismissed)
        {
            let sid = memory_pin_source_id(&pin.id);
            let shared = self
                .companion
                .pin_shared
                .entry(pin.id.clone())
                .or_insert_with(|| {
                    Arc::new(Mutex::new(MemoryPinRender {
                        pin: pin.clone(),
                        ..Default::default()
                    }))
                });
            if !self.sources.contains(&sid) {
                self.sources
                    .insert(sid, Box::new(MemoryPinSource::new(Arc::clone(shared))));
            }
        }
    }

    /// Advances spatial memory pin zone brightness and emits notifications when timers expire.
    pub fn tick_memory_pins(&mut self, now_unix: u64, active_zones: &[String]) {
        self.sync_memory_pin_sources();
        let show_running = self.show_running();
        let hide_during_show = self.project.memory_pins.hide_during_show;
        let mut due_alerts: Vec<(String, String, String)> = Vec::new();
        for pin in &self.project.memory_pins.pins {
            if pin.dismissed {
                continue;
            }
            let zone_active = pin.is_zone_active(active_zones);
            let brightness = pin.brightness(active_zones, hide_during_show, show_running);
            if let Some(shared) = self.companion.pin_shared.get(&pin.id) {
                let mut g = shared.lock().unwrap_or_else(PoisonError::into_inner);
                g.pin.clone_from(pin);
                g.brightness = brightness;
                g.zone_active = zone_active;
                g.now_unix = now_unix;
                g.accent = DEFAULT_PIN_ACCENT;
            }
            if pin.remaining_secs(now_unix).is_some_and(|r| r <= 0)
                && self.companion.notified_pin_timers.insert(pin.id.clone())
            {
                due_alerts.push((pin.id.clone(), pin.surface_id.clone(), pin.text.clone()));
            }
        }
        for (id, surface_id, text) in due_alerts {
            self.push_companion_event(
                CompanionEventKind::Notification,
                format!("Pin timer due: {text}"),
                None,
                Some(json!({ "pin_id": id, "surface": surface_id, "text": text })),
            );
        }
    }

    pub(super) fn tick_memory_pins_from_seen(&mut self, seen: Option<&crate::vision::Seen>) {
        if let Some(seen) = seen {
            let mut zones: Vec<String> = seen
                .zones
                .iter()
                .filter(|(_, v)| *v >= lumap_core::cammap::PRESS_AT)
                .map(|(id, _)| id.clone())
                .collect();
            for z in &seen.staying {
                if !zones.contains(z) {
                    zones.push(z.clone());
                }
            }
            self.companion.active_pin_zones = zones;
        }
        let now_unix = current_unix_secs();
        let zones = self.companion.active_pin_zones.clone();
        self.tick_memory_pins(now_unix, &zones);
    }

    /// Unified room-ask entry point for natural phrases (`"keep away from the light switch"`,
    /// `"point at the shelf"`, `"pin grab keys on the door"`).
    pub fn companion_ask_room(&mut self, phrase: &str) -> Result<String, Unclear> {
        let lower = phrase.trim().to_ascii_lowercase();
        if lower.contains("keep away")
            || lower.contains("stay away")
            || lower.contains("keep clear")
            || lower.contains("don't cover")
            || lower.contains("dont cover")
            || lower.contains("do not cover")
            || lower.contains("keep off")
            || lower.contains("stay off")
            || lower.starts_with("avoid ")
        {
            let dz = self.companion_avoid_pin(phrase, None)?;
            return Ok(format!("Added dead zone: {}", dz.label));
        }
        if lower.starts_with("point ") || lower.starts_with("which one") {
            let ray = self.point_companion_at(phrase)?;
            return Ok(format!("Pointing at {}", ray.target_label));
        }
        if lower.starts_with("pin ") || lower.starts_with("remember ") {
            let placed = self.add_memory_pin_from_ask(phrase)?;
            return Ok(format!("Pinned \"{}\"", placed.pin.text));
        }
        Err(Unclear::plain(
            "Ask me to keep away from a pin, point at a place, or pin a note onto a surface.",
        ))
    }
}

/// A piece to put, keeping whatever the replaced piece had.
fn put(id: String, surface: &str, content: Content) -> Put {
    Put {
        id,
        surface: surface.to_string(),
        content,
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "ambient_ask_tests.rs"]
mod tests;
