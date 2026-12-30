//! Light along an edge of the room: the surface lumap makes for one, the looks it can have,
//! and taking it away again without losing anything a person did to it.
//!
//! A surface made this way carries a [`RoomEdge`], so a list of the room's edges can tell from
//! the show itself which are lit. Lighting an edge and taking the light off again leaves the
//! project exactly as it was.

use super::{
    BlendMode, Crop, Fit, GeneratorKind, GuessedShape, LookTuning, MadeFrom, Project, Source,
    SourceKind, Surface,
};
use crate::geom::Vec2;
use crate::mask::Mask;
use crate::warp::{Quad, WarpKind};
use serde::{Deserialize, Serialize};

/// What light on an edge looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeLook {
    /// A warm line that fades out across its thickness, like a lamp hidden behind the edge.
    #[default]
    Warm,
    /// The same in white.
    White,
    /// Full white with a hard border.
    Line,
    /// Slow curtains of colour drifting along it.
    Colours,
}

impl EdgeLook {
    /// Every look, the first choice first.
    pub const ALL: [Self; 4] = [Self::Warm, Self::White, Self::Line, Self::Colours];

    /// What people call it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Warm => "Soft warm light",
            Self::White => "Soft white light",
            Self::Line => "Bright white line",
            Self::Colours => "Drifting colours",
        }
    }

    /// Its name in files and for the lab.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::White => "white",
            Self::Line => "line",
            Self::Colours => "colours",
        }
    }

    /// The look called `name` (see [`Self::name`]).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }

    /// What the surface shows.
    #[must_use]
    pub fn content(self) -> SourceKind {
        match self {
            Self::Warm => SourceKind::Solid {
                color: [1.0, 0.72, 0.42, 1.0],
            },
            Self::White | Self::Line => SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
            Self::Colours => SourceKind::Generator {
                pattern: GeneratorKind::Aurora,
                speed: 0.6,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: LookTuning::default(),
            },
        }
    }

    /// The masks that soften it across its thickness; none for a hard line. The window runs
    /// past both ends, so the light is as strong where the edge ends as in its middle.
    fn masks(self) -> Vec<Mask> {
        if self == Self::Line {
            return Vec::new();
        }
        let mut soft = Mask::window(vec![
            Vec2::new(-1.0, 0.25),
            Vec2::new(2.0, 0.25),
            Vec2::new(2.0, 0.75),
            Vec2::new(-1.0, 0.75),
        ]);
        soft.feather = 0.5;
        vec![soft]
    }

    /// The part of the picture that shows: a thin band of a moving one, since a whole picture
    /// squeezed into a line is only noise.
    fn crop(self) -> Crop {
        match self {
            Self::Colours => Crop {
                x: 0.0,
                y: 0.42,
                w: 1.0,
                h: 0.06,
            },
            _ => Crop::default(),
        }
    }
}

/// The edge of the room a surface was made to light.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomEdge {
    /// What the edge was called when it was lit.
    pub name: String,
    /// Where the light was put `[top_left, top_right, bottom_right, bottom_left]`, in shares of
    /// the projector's picture.
    pub quad: [Vec2; 4],
    /// The look it was given.
    #[serde(default)]
    pub look: EdgeLook,
    /// Whether what it shows was added to the show for it, and goes with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added_source: bool,
}

/// What taking the light off an edge did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakenOff {
    /// The surface is gone, and the show is as it was before.
    Removed,
    /// It is hidden, because a person changed it.
    HiddenChanged,
    /// It is hidden, because something else in the show uses it (a cue, a group, a game).
    HiddenUsed,
}

impl Surface {
    /// Moves the surface to `warp` so it stays on its thing after the projector or the thing
    /// moved. Light on an edge that nobody had moved by hand still counts as unmoved.
    pub fn follow(&mut self, warp: WarpKind) {
        if let (Some(edge), WarpKind::Quad(was), WarpKind::Quad(now)) =
            (&mut self.room_edge, &self.warp, &warp)
        {
            if edge.quad == was.corners {
                edge.quad = now.corners;
            }
        }
        let left = self.is_left_behind();
        let guess = self.shape_guess();
        self.warp = warp;
        if let Some(why) = guess {
            let corners = self.warp.outer_corners();
            self.guessed = Some(GuessedShape { why, corners });
        }
        if left {
            self.leave_behind();
        }
    }

    /// Marks the surface as standing where the scan before last had it: the last scan was taken
    /// in without it, so where it lies in that scan's picture says nothing about what it is on.
    /// Nothing that is drawn changes.
    pub fn leave_behind(&mut self) {
        let face_id = self.made_from.take().map(|m| m.face_id);
        self.made_from = Some(MadeFrom {
            face_id: face_id.unwrap_or_default(),
            corners: self.warp.outer_corners(),
            not_seen: true,
        });
    }

    /// Whether a scan left it behind ([`Surface::leave_behind`]) and nobody has moved it by
    /// hand since. Moved by hand it is where somebody wants it, and counts as placed again.
    #[must_use]
    pub fn is_left_behind(&self) -> bool {
        let now = self.warp.outer_corners();
        self.made_from.as_ref().is_some_and(|m| {
            m.not_seen
                && m.corners
                    .iter()
                    .zip(&now)
                    .all(|(a, b)| a.distance(*b) < 1e-9)
        })
    }
}

impl Project {
    /// Puts light with `look` along an edge of the room: a surface called `id` on `output`,
    /// covering `quad`, over everything else there. Nothing else in the show changes.
    pub fn light_edge(
        &mut self,
        id: &str,
        output: &str,
        name: &str,
        quad: [Vec2; 4],
        look: EdgeLook,
    ) {
        let (source, added_source) = self.edge_content(look);
        let z = self.next_z_for_output(output);
        self.surfaces.push(edge_surface(
            id,
            output,
            &source,
            z,
            RoomEdge {
                name: name.to_string(),
                quad,
                look,
                added_source,
            },
        ));
    }

    /// The source for `look`, one the show already has when it has one, and whether it was
    /// added now.
    fn edge_content(&mut self, look: EdgeLook) -> (String, bool) {
        let kind = look.content();
        if let Some(s) = self.sources.iter().find(|s| s.kind == kind) {
            return (s.id.clone(), false);
        }
        let id = self.fresh_id(kind.label());
        self.sources.push(Source {
            id: id.clone(),
            kind,
        });
        (id, true)
    }

    /// Whether the surface `id` is still what lumap made of its edge: same place, look and
    /// settings. Its name, its place in the order and whether it shows do not count.
    #[must_use]
    pub fn edge_light_is_untouched(&self, id: &str) -> bool {
        let Some(s) = self.surface(id) else {
            return false;
        };
        let Some(edge) = &s.room_edge else {
            return false;
        };
        let made = edge_surface(&s.id, &s.output, &s.source, s.z, edge.clone());
        self.source(&s.source)
            .is_some_and(|k| k.kind == edge.look.content())
            && Surface {
                visible: true,
                // Kept for an anchor that follows the projector by itself.
                face_anchor: None,
                ..s.clone()
            } == made
    }

    /// Whether anything in the show but itself and ambient's own housekeeping names the surface
    /// `id`.
    #[must_use]
    pub fn surface_is_named_elsewhere(&self, id: &str) -> bool {
        let other = self.fresh_id(id);
        let mut renamed = self.clone();
        if renamed.rename_surface(id, &other).is_err() {
            return false;
        }
        for s in &mut renamed.surfaces {
            if s.id == other {
                s.id = id.to_string();
            }
        }
        renamed != *self
    }

    /// Takes the light `id` off its edge. One that is as lumap made it goes, with the source
    /// that came with it; one a person changed, or something else uses, is hidden instead.
    pub fn unlight_edge(&mut self, id: &str) -> Option<TakenOff> {
        let untouched = self.edge_light_is_untouched(id);
        let used = self.surface_is_named_elsewhere(id);
        let at = self.surfaces.iter().position(|s| s.id == id)?;
        if !untouched || used {
            self.surfaces[at].visible = false;
            return Some(if untouched {
                TakenOff::HiddenUsed
            } else {
                TakenOff::HiddenChanged
            });
        }
        let gone = self.surfaces.remove(at);
        if gone.room_edge.is_some_and(|e| e.added_source) {
            self.drop_edge_content(&gone.source);
        }
        Some(TakenOff::Removed)
    }

    /// Takes out the source `id` that came with an edge's light, unless something still shows
    /// it: another edge's light then stands for it.
    fn drop_edge_content(&mut self, id: &str) {
        if !self.source_in_use(id) {
            self.sources.retain(|s| s.id != id);
            return;
        }
        let heir = self
            .surfaces
            .iter_mut()
            .filter(|s| s.source == id)
            .find_map(|s| s.room_edge.as_mut());
        if let Some(edge) = heir {
            edge.added_source = true;
        }
    }

    /// Gives the edge light `id` another look, keeping its place. `false` when it is none.
    pub fn set_edge_look(&mut self, id: &str, look: EdgeLook) -> bool {
        let Some(old) = self
            .surface(id)
            .filter(|s| s.room_edge.is_some())
            .map(|s| s.source.clone())
        else {
            return false;
        };
        let (source, added) = self.edge_content(look);
        let mut had_added = false;
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.id == id) {
            if let Some(edge) = &mut s.room_edge {
                had_added = edge.added_source;
                edge.added_source = added || (had_added && source == old);
                edge.look = look;
            }
            s.source.clone_from(&source);
            s.masks = look.masks();
            s.crop = look.crop();
            s.fit = Fit::default();
            s.source_quad = None;
        }
        if had_added && source != old {
            self.drop_edge_content(&old);
        }
        true
    }
}

/// The surface that lights `edge`.
fn edge_surface(id: &str, output: &str, source: &str, z: i32, edge: RoomEdge) -> Surface {
    Surface {
        id: id.to_string(),
        output: output.to_string(),
        source: source.to_string(),
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::Normal,
        crop: edge.look.crop(),
        fit: Fit::default(),
        warp: WarpKind::Quad(Quad { corners: edge.quad }),
        masks: edge.look.masks(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: Some(edge),
        made_from: None,
        guessed: None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    const STRIP: [Vec2; 4] = [
        Vec2::new(0.1, 0.2),
        Vec2::new(0.6, 0.23),
        Vec2::new(0.6, 0.245),
        Vec2::new(0.1, 0.215),
    ];

    fn lit(p: &mut Project, id: &str, look: EdgeLook) {
        let output = p.outputs[0].id.clone();
        p.light_edge(id, &output, "Long ledge, upper left", STRIP, look);
    }

    #[test]
    fn on_then_off_leaves_the_show_exactly_as_it_was() {
        for look in EdgeLook::ALL {
            let mut p = demo_project();
            // Draw orders with gaps stay as they are too.
            p.surfaces[0].z = 7;
            let before = p.clone();
            lit(&mut p, "shelf", look);
            assert_eq!(p.surfaces.len(), before.surfaces.len() + 1);
            assert_eq!(p.validate().len(), before.validate().len());
            assert_eq!(
                p.surface("shelf").unwrap().room_edge.as_ref().unwrap().look,
                look
            );
            assert_eq!(p.unlight_edge("shelf"), Some(TakenOff::Removed));
            assert_eq!(p, before, "{look:?}");
        }
    }

    #[test]
    fn lights_share_their_source_and_the_last_one_takes_it_along() {
        let before = demo_project();
        for first_off in ["one", "two"] {
            let mut p = before.clone();
            lit(&mut p, "one", EdgeLook::Warm);
            lit(&mut p, "two", EdgeLook::Warm);
            assert_eq!(p.sources.len(), before.sources.len() + 1);
            p.unlight_edge(first_off);
            assert_eq!(p.sources.len(), before.sources.len() + 1);
            p.unlight_edge(if first_off == "one" { "two" } else { "one" });
            assert_eq!(p, before);
        }
        // Someone else's surface shows it now: it stays.
        let mut p = before.clone();
        lit(&mut p, "one", EdgeLook::Warm);
        let source = p.surface("one").unwrap().source.clone();
        p.surfaces[0].source.clone_from(&source);
        p.unlight_edge("one");
        assert!(p.source(&source).is_some());
    }

    #[test]
    fn what_a_person_changed_is_hidden_and_not_lost() {
        let changes: [fn(&mut Surface); 4] = [
            |s| s.opacity = 0.4,
            |s| s.nicknames.push("the shelf".into()),
            |s| s.masks.clear(),
            |s| s.warp = s.warp.map_points(|p| p + Vec2::new(0.05, 0.0)),
        ];
        for change in changes {
            let mut p = demo_project();
            lit(&mut p, "shelf", EdgeLook::Warm);
            change(p.surfaces.last_mut().unwrap());
            assert!(!p.edge_light_is_untouched("shelf"));
            assert_eq!(p.unlight_edge("shelf"), Some(TakenOff::HiddenChanged));
            assert!(!p.surface("shelf").unwrap().visible);
        }
        // Hiding it in Layers and moving it in the order are not changes to lose.
        let mut p = demo_project();
        lit(&mut p, "shelf", EdgeLook::Warm);
        p.surfaces.last_mut().unwrap().visible = false;
        p.surfaces.last_mut().unwrap().z = 0;
        assert!(p.edge_light_is_untouched("shelf"));
        assert!(!p.edge_light_is_untouched("no-such"));
        assert_eq!(p.unlight_edge("no-such"), None);
    }

    #[test]
    fn light_that_follows_its_edge_after_a_bump_is_still_as_lumap_made_it() {
        let mut p = demo_project();
        lit(&mut p, "shelf", EdgeLook::Warm);
        let s = p.surfaces.last_mut().unwrap();
        s.follow(s.warp.map_points(|p| p + Vec2::new(0.02, 0.01)));
        assert!(p.edge_light_is_untouched("shelf"));
        // Moved by hand first: following does not make it lumap's own again.
        let s = p.surfaces.last_mut().unwrap();
        s.warp = s.warp.map_points(|p| p + Vec2::new(0.02, 0.0));
        s.follow(s.warp.map_points(|p| p + Vec2::new(0.02, 0.0)));
        assert!(!p.edge_light_is_untouched("shelf"));
    }

    #[test]
    fn one_a_scan_left_behind_stays_so_until_it_is_moved_by_hand() {
        let mut p = demo_project();
        let s = &mut p.surfaces[0];
        assert!(!s.is_left_behind());
        let drawn = s.warp.clone();
        s.leave_behind();
        assert!(s.is_left_behind());
        assert_eq!(s.warp, drawn);
        // The whole picture put back after a bump carries it along, still left behind.
        s.follow(s.warp.map_points(|p| p + Vec2::new(0.02, 0.01)));
        assert!(s.is_left_behind());
        let mut back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert!(back.surfaces[0].is_left_behind(), "kept in the file");
        let s = &mut back.surfaces[0];
        s.warp = s.warp.map_points(|p| p + Vec2::new(0.02, 0.0));
        assert!(!s.is_left_behind());
    }

    #[test]
    fn one_a_cue_or_a_group_uses_is_hidden_and_not_lost() {
        let mut p = demo_project();
        lit(&mut p, "shelf", EdgeLook::Warm);
        assert!(!p.surface_is_named_elsewhere("shelf"));
        p.cues.push(crate::cues::Cue {
            id: "later".into(),
            name: "Later".into(),
            fade_seconds: 1.0,
            follow_seconds: None,
            role: None,
            wait_for_go: false,
            values: crate::cues::capture(&p),
        });
        assert!(p.surface_is_named_elsewhere("shelf"));
        assert_eq!(p.unlight_edge("shelf"), Some(TakenOff::HiddenUsed));
        assert!(!p.surface("shelf").unwrap().visible);
    }

    #[test]
    fn another_look_keeps_the_place_and_leaves_no_source_behind() {
        let before = demo_project();
        let mut p = before.clone();
        lit(&mut p, "shelf", EdgeLook::Warm);
        let sources = p.sources.len();
        for look in [
            EdgeLook::Colours,
            EdgeLook::Line,
            EdgeLook::White,
            EdgeLook::Warm,
            EdgeLook::Warm,
        ] {
            assert!(p.set_edge_look("shelf", look));
            assert!(p.edge_light_is_untouched("shelf"), "{look:?}");
            assert!(p.sources.len() <= sources, "{look:?}");
        }
        p.unlight_edge("shelf");
        assert_eq!(p, before);
        let wall = p.surfaces[0].id.clone();
        assert!(!p.set_edge_look(&wall, EdgeLook::Line));
    }

    #[test]
    fn looks_have_names_and_files_remember_the_edge() {
        for look in EdgeLook::ALL {
            assert_eq!(EdgeLook::from_name(look.name()), Some(look));
            assert!(!look.label().is_empty());
        }
        assert_eq!(EdgeLook::from_name("disco"), None);
        let mut p = demo_project();
        lit(&mut p, "shelf", EdgeLook::Colours);
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
