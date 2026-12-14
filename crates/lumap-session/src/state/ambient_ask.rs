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
use lumap_core::companion::places::{attach_features, surface_name, ScannedPlace, Unclear};
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::day_part;
use lumap_sources::soundscape::Soundscape;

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

    /// The named features the projectors' scans found ("ledge 2", "corner 1"), as places;
    /// keep-dark clutter is no place to put anything. Empty with no scan.
    #[must_use]
    pub fn scanned_places(&self) -> Vec<ScannedPlace> {
        self.scans
            .ready()
            .iter()
            .flat_map(|scan| {
                scan.features
                    .iter()
                    .filter(|f| !f.keep_dark)
                    .filter(|f| !f.outline.is_empty())
                    .map(|f| {
                        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                        for p in &f.outline {
                            lo = [lo[0].min(p.x), lo[1].min(p.y)];
                            hi = [hi[0].max(p.x), hi[1].max(p.y)];
                        }
                        ScannedPlace {
                            name: surface_name(&f.id),
                            projector: scan.projector.clone(),
                            center: [f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[1], hi[1])],
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// [`Self::ambient_listing`] as JSON (`GET /api/companion/ambient`, the `ambient` query).
    #[must_use]
    pub fn ambient_listing_json(&self, for_companion: bool) -> serde_json::Value {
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
            lumap_core::companion::CompanionEventKind::AmbientChanged,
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
