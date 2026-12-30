//! The Ambient workspace's own edits: the room's one switch, picking a piece on the room canvas
//! (a piece, never the show's surface under it), what is dropped there (a widget makes a zone
//! where the projector is sharp, a look or a sound goes onto the piece it lands on), and a
//! piece's place in the stack and on its surface.

use super::ambient::{Content, Put};
use super::Editor;
use lumap_core::ambient::zones::{place, Sharpness, Want, Zone};
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::SourceKind;
use lumap_sources::soundscape::Soundscape;

/// The room's one switch for the ambient scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomMode {
    /// On the wall now, until switched or a show's GO.
    OnNow,
    /// Comes by itself whenever the room is quiet between shows.
    Auto,
    /// Never comes by itself.
    Off,
}

impl RoomMode {
    /// Every mode, in the order the switch shows them.
    pub const ALL: [Self; 3] = [Self::OnNow, Self::Auto, Self::Off];

    /// What the switch says.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OnNow => "On Now",
            Self::Auto => "Auto Between Shows",
            Self::Off => "Off",
        }
    }

    /// What it does, in a line.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::OnNow => "Show the ambient scene on the wall now (also the A key).",
            Self::Auto => {
                "While live, the ambient scene comes by itself whenever the room is quiet. With \
                 nothing to show at this hour the wall is dark."
            }
            Self::Off => {
                "The ambient scene stays away until it is asked for, and the wall shows the show's \
                 picture."
            }
        }
    }
}

/// Something dropped on the room canvas.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Dropped {
    /// A widget (a clock, what is playing, the devices), and how many times as wide as tall
    /// it is drawn.
    Widget(SourceKind, f64),
    /// A look, by name.
    Look(String),
    /// A built-in soundscape.
    Sound(Soundscape),
}

/// How tall a dropped widget is on its surface, before it is fitted.
const DROP_HEIGHT: f64 = 0.25;

impl Editor {
    /// Where the room's switch stands: shown by hand, coming by itself, or neither.
    #[must_use]
    pub fn room_mode(&self) -> RoomMode {
        if self.ambient.asked_for() {
            RoomMode::OnNow
        } else if self.project.ambient.enabled {
            RoomMode::Auto
        } else {
            RoomMode::Off
        }
    }

    /// Sets the room's switch. On Now needs something to show; it says so and does nothing
    /// otherwise. Auto and Off send a scene shown by hand away. On Now and Off are the room
    /// taken over by hand (the manual override); Auto hands it back to the automation.
    /// Returns whether it changed.
    pub fn set_room_mode(&mut self, mode: RoomMode) -> bool {
        if mode == RoomMode::Auto {
            self.release_takeover();
        }
        if mode == self.room_mode() {
            return false;
        }
        if !self.switch_room(mode) {
            return false;
        }
        if mode != RoomMode::Auto {
            self.take_over(&format!("{} on the room switch", mode.label()));
        }
        true
    }

    fn switch_room(&mut self, mode: RoomMode) -> bool {
        match mode {
            RoomMode::OnNow => {
                if !self.current_ambient_drawable() {
                    self.status =
                        "Add a piece first: the ambient scene has nothing to show.".into();
                    return false;
                }
                self.ambient_show(true);
            }
            RoomMode::Auto | RoomMode::Off => {
                if self.ambient.asked_for() || self.ambient.showing() {
                    self.ambient_show(false);
                }
                let enabled = mode == RoomMode::Auto;
                self.ambient_settings(|a| a.enabled = enabled);
            }
        }
        true
    }

    /// Picks the piece drawn at point `at` of output `output` (0 to 1): the piece, not the
    /// show's surface under it. Nothing there picks nothing. Returns the picked piece's id.
    pub fn ambient_pick(&mut self, output: &str, at: Vec2) -> Option<String> {
        self.ambient_selected = self
            .project
            .ambient_piece_at(output, at)
            .map(|p| p.id.clone());
        self.ambient_selected.clone()
    }

    /// The picked piece, while it is still in the scene.
    #[must_use]
    pub fn ambient_picked(&self) -> Option<&lumap_core::project::Piece> {
        self.project
            .ambient
            .piece(self.ambient_selected.as_deref()?)
    }

    /// Something dropped at point `at` of output `output`. A widget becomes a new piece in a
    /// zone of the surface there, clear of the zones already on it and where the projector is
    /// sharp; a look replaces what the piece there shows (or makes a piece of the whole
    /// surface); a sound is given to the piece there. The new or changed piece is picked.
    pub fn ambient_drop(
        &mut self,
        output: &str,
        at: Vec2,
        dropped: Dropped,
    ) -> Result<String, String> {
        let on_piece = self
            .project
            .ambient_piece_at(output, at)
            .map(|p| (p.id.clone(), p.surface.clone(), p.sound.clone()));
        let id = match dropped {
            Dropped::Widget(kind, aspect) => self.drop_widget(output, at, kind, aspect)?,
            Dropped::Look(name) => {
                let (id, surface) = match on_piece {
                    Some((id, surface, _)) => (id, surface),
                    None => (String::new(), self.surface_under(output, at)?),
                };
                self.ambient_put(put(id, surface, Content::Look(name)))?
            }
            Dropped::Sound(scape) => {
                let Some((id, _, old)) = on_piece else {
                    return Err("Drop a sound on a piece: it is heard from where it is.".into());
                };
                let sound = PieceSound {
                    path: scape.path(),
                    ..old.unwrap_or_else(|| PieceSound::new(scape.path()))
                };
                let target = id.clone();
                self.edit_ambient(|p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == target) {
                        piece.sound = Some(sound);
                    }
                });
                self.status = format!("ambient: {id} plays {}", scape.label());
                id
            }
        };
        self.ambient_selected = Some(id.clone());
        Ok(id)
    }

    fn surface_under(&self, output: &str, at: Vec2) -> Result<String, String> {
        self.project
            .surface_at(output, at)
            .map(|(s, _)| s.id.clone())
            .ok_or_else(|| "Drop it on a surface.".to_string())
    }

    fn drop_widget(
        &mut self,
        output: &str,
        at: Vec2,
        kind: SourceKind,
        aspect: f64,
    ) -> Result<String, String> {
        let (surface, uv) = self
            .project
            .surface_at(output, at)
            .map(|(s, uv)| (s.id.clone(), uv))
            .ok_or_else(|| "Drop it on a surface.".to_string())?;
        let zone = self.widget_zone(&surface, uv, aspect)?;
        self.ambient_put_at(put(String::new(), surface, Content::Kind(kind)), Some(zone))
    }

    /// Where on `surface` a widget `aspect` times as wide as tall goes near `uv`: clear of
    /// the zones already there and where the projector is sharp.
    pub(super) fn widget_zone(&self, surface: &str, uv: Vec2, aspect: f64) -> Result<Zone, String> {
        let shape = super::ambient::shape_of(&self.project, surface).unwrap_or(16.0 / 9.0);
        // Pieces of the whole surface are behind (a look); zoned pieces are what it must miss.
        let taken: Vec<Zone> = self
            .project
            .ambient
            .pieces
            .iter()
            .filter(|p| p.surface == surface)
            .filter_map(|p| p.zone)
            .collect();
        let sharp = self
            .surface_sharpness()
            .remove(surface)
            .unwrap_or_else(Sharpness::flat);
        let want = Want::sized(DROP_HEIGHT, aspect, shape, uv);
        place(want, &taken, &sharp)
            .ok_or_else(|| format!("{surface} has no room left for another piece."))
    }

    /// Moves a piece `by` places in the stack (up is drawn over more). Returns whether it moved.
    pub fn ambient_restack(&mut self, id: &str, by: isize) -> bool {
        let pieces = &self.project.ambient.pieces;
        let Some(from) = pieces.iter().position(|p| p.id == id) else {
            return false;
        };
        let to = from.saturating_add_signed(by).min(pieces.len() - 1);
        if to == from {
            return false;
        }
        self.edit_ambient(|p| {
            let piece = p.ambient.pieces.remove(from);
            p.ambient.pieces.insert(to, piece);
        })
    }

    /// Moves a piece's layer `by` places. Returns whether it moved.
    pub fn ambient_restack_layer(&mut self, id: &str, layer: &str, by: isize) -> bool {
        let Some(layers) = self.project.ambient.piece(id).map(|p| &p.layers) else {
            return false;
        };
        let Some(from) = layers.iter().position(|l| l.id == layer) else {
            return false;
        };
        let to = from.saturating_add_signed(by).min(layers.len() - 1);
        if to == from {
            return false;
        }
        self.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                let l = piece.layers.remove(from);
                piece.layers.insert(to, l);
            }
        })
    }

    /// Gives a piece another layer showing a look, over its own picture. Returns the layer's id.
    pub fn ambient_add_layer(&mut self, id: &str, look: &str) -> Result<String, String> {
        let piece = self
            .project
            .ambient
            .piece(id)
            .ok_or_else(|| format!("no piece {id:?}"))?;
        let found =
            lumap_core::looks::find(look).ok_or_else(|| format!("no look called {look:?}"))?;
        let mut n = piece.layers.len() + 1;
        let layer = loop {
            let candidate = format!("layer-{n}");
            if piece.layers.iter().all(|l| l.id != candidate) {
                break candidate;
            }
            n += 1;
        };
        let source = format!("{}{id}-{layer}", lumap_core::project::OWN_SOURCE);
        let kind = found.source_kind();
        let blend = found.blend;
        let (target, new_layer) = (id.to_string(), layer.clone());
        self.edit_ambient(|p| {
            p.sources.retain(|s| s.id != source);
            p.sources.push(lumap_core::project::Source {
                id: source.clone(),
                kind,
            });
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == target) {
                piece.layers.push(lumap_core::project::PieceLayer {
                    blend_mode: blend,
                    ..lumap_core::project::PieceLayer::new(&new_layer, &source)
                });
            }
        });
        Ok(layer)
    }

    /// Takes a layer off a piece (its source goes with it). Returns whether there was one.
    pub fn ambient_remove_layer(&mut self, id: &str, layer: &str) -> bool {
        self.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.layers.retain(|l| l.id != layer);
            }
        })
    }

    /// Sets the part of its surface a piece keeps to (`None`: all of it). `commit` false keeps
    /// a drag going as one undo step until it is let go.
    pub fn ambient_set_zone(&mut self, id: &str, zone: Option<Zone>, commit: bool) -> bool {
        self.edit_ambient_live(commit, |p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.zone = zone;
            }
        })
    }
}

/// A piece to put, keeping whatever the replaced piece had.
fn put(id: String, surface: String, content: Content) -> Put {
    Put {
        id,
        surface,
        content,
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    }
}

#[cfg(test)]
#[path = "ambient_studio_tests.rs"]
mod tests;
