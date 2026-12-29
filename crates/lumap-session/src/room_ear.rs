//! The microphone for the looks that are sung to (*Sing to the door*): when it is open, and
//! where the controllers pluck.
//!
//! It is open only while the person at this computer has said yes for this show
//! (`room_ear`, kept as every such yes is: [`crate::consents`]) and a surface shows a look that
//! listens. The yes taken back, the look gone from the wall, a blackout or the app closing
//! closes it. What it hears never leaves [`lumap_sources::room_note`]: a note and how loud it
//! is, never the sound.

use crate::state::Editor;
use lumap_core::project::{GeneratorKind, Project, SourceKind};
use lumap_core::Vec2;
use lumap_sources::live_input::system_sound::microphone_works_here;
use lumap_sources::room_note::{self, Ear, Note, Pointer};

/// The tick box that lets the look hear the room.
pub const LISTEN: &str = "Listen for singing";

/// Said on a system whose microphone lumap cannot open yet.
const NOT_HERE: &str =
    "Hearing the room works on Windows only so far. The door plays to the music, or to a \
                        quiet melody of its own.";

/// Whether `kind` is a look that is sung to.
#[must_use]
pub fn listens(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Generator {
            pattern: GeneratorKind::SingToTheDoor,
            ..
        }
    )
}

/// What the look's settings say about the microphone now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hears {
    /// One plain sentence.
    pub says: String,
    /// It is a trouble to put right, not just how things are.
    pub trouble: bool,
    /// The microphone is open.
    pub open: bool,
}

/// What to say when the microphone is `ear` and hears `note`, `on` being the person's yes and
/// `shown` whether a surface shows the look.
fn says(on: bool, shown: bool, ear: Ear, note: Option<Note>) -> Hears {
    let (says, trouble) = match (on, shown, ear) {
        (false, _, _) => (
            "The microphone is off. The door plays to the music, or to a quiet melody of its own."
                .to_string(),
            false,
        ),
        (true, false, _) => (
            "The microphone opens when a surface shows this look.".to_string(),
            false,
        ),
        (true, true, Ear::Off | Ear::Opening) => ("Opening the microphone.".to_string(), false),
        (true, true, Ear::Open) => (
            note.map_or_else(
                || "The microphone is on. Sing, hum or whistle a note.".to_string(),
                |n| format!("The microphone is on. Hearing {}.", n.name()),
            ),
            false,
        ),
        (true, true, Ear::Missing) => (
            "No microphone was found. Plug one in, then untick and tick the box again.".to_string(),
            true,
        ),
        (true, true, Ear::Refused) => (
            "The microphone could not be opened. Let desktop apps use it in this computer's privacy \
             settings, or close the app that holds it."
                .to_string(),
            true,
        ),
    };
    Hears {
        says,
        trouble,
        open: on && shown && ear == Ear::Open,
    }
}

/// Where each controller points on the surfaces that show source `id`, on the source's own
/// picture, and which triggers are held elsewhere.
fn pointers_on(
    project: &Project,
    id: &str,
    spots: &[lumap_core::pad_pointer::PadSpot],
) -> (Vec<Pointer>, Vec<usize>) {
    let mut on = Vec::new();
    let mut elsewhere = Vec::new();
    for spot in spots {
        let at = Vec2::new(spot.pos[0], spot.pos[1]);
        let hit = project.outputs.iter().find_map(|o| {
            project
                .surface_at(&o.id, at)
                .filter(|(surface, _)| surface.source == id)
        });
        if let Some((surface, uv)) = hit {
            let crop = &surface.crop;
            on.push(Pointer {
                pad: spot.pad_index,
                at: [
                    (crop.x + uv.x * crop.w) as f32,
                    (crop.y + uv.y * crop.h) as f32,
                ],
                down: spot.trigger_down,
                ink: spot.rgb.map(|v| f32::from(v) / 255.0),
            });
        } else if spot.trigger_down {
            elsewhere.push(spot.pad_index);
        }
    }
    (on, elsewhere)
}

impl Editor {
    /// Whether the microphone may be open now: this computer said yes for this show, the wall
    /// is not blacked out, and something on it shows a look that listens.
    #[must_use]
    pub fn wants_room_ear(&self) -> bool {
        self.project.room_ear && !self.project.blackout && self.sings_on_a_wall()
    }

    /// Whether a surface shows a look that listens.
    fn sings_on_a_wall(&self) -> bool {
        self.project
            .sources
            .iter()
            .any(|s| listens(&s.kind) && self.shows_on_a_wall(&s.id))
    }

    /// Opens or closes the microphone as the show now wants it, and tells the looks that are
    /// sung to where the controllers point. Call it once a frame.
    pub(crate) fn tend_room_ear(&self) {
        if self.wants_room_ear() {
            room_note::listen();
        } else {
            room_note::stop();
        }
        if !self.project.sources.iter().any(|s| listens(&s.kind)) {
            return;
        }
        let spots = self.pad_paint_spots("");
        for s in self.project.sources.iter().filter(|s| listens(&s.kind)) {
            let (on, elsewhere) = pointers_on(&self.project, &s.id, &spots);
            room_note::tell(&s.id, &on, &elsewhere, self.moments.asked_at(&s.id));
        }
        room_note::forget_others(|id| self.project.source(id).is_some());
    }

    /// What the settings of a look that is sung to say about the microphone.
    #[must_use]
    pub fn room_ear_says(&self) -> Hears {
        if self.project.room_ear && !microphone_works_here() {
            return Hears {
                says: NOT_HERE.into(),
                trouble: true,
                open: false,
            };
        }
        let (ear, note) = room_note::heard();
        says(self.project.room_ear, self.sings_on_a_wall(), ear, note)
    }

    /// The person's own tick of [`LISTEN`]: the only way the microphone's yes is given.
    pub fn tick_room_ear(&mut self, on: bool) {
        self.by_consent_control(|e| e.edit_named(LISTEN, move |p| p.room_ear = on));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::pad_pointer::PadSpot;
    use lumap_core::warp::{Quad, WarpKind};

    fn sung_to() -> Editor {
        let mut p = lumap_core::project::demo_project();
        p.surfaces.truncate(1);
        let wall = p.surfaces[0].id.clone();
        lumap_core::looks::find("Sing to the door")
            .unwrap()
            .apply(&mut p, &wall);
        p.surfaces[0].warp = WarpKind::Quad(Quad::full_frame());
        p.surfaces[0].crop = lumap_core::project::Crop::default();
        Editor::new(p, None)
    }

    #[test]
    fn the_microphone_is_wanted_only_with_a_yes_and_the_look_on_the_wall() {
        let mut e = sung_to();
        assert!(!e.wants_room_ear(), "nobody said yes");
        e.project.room_ear = true;
        assert!(e.wants_room_ear());
        e.project.blackout = true;
        assert!(!e.wants_room_ear());
        e.project.blackout = false;
        e.project.surfaces[0].visible = false;
        assert!(!e.wants_room_ear(), "a hidden surface shows nothing");
        e.project.surfaces[0].visible = true;
        e.project.surfaces[0].source = "bars".into();
        assert!(!e.wants_room_ear());
    }

    #[test]
    fn only_the_tick_box_turns_the_microphone_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("show.lumap.toml");
        let base = sung_to();
        base.project.save(&path).unwrap();
        let mut e = Editor::open_in(
            &path,
            lumap_sources::live_input::camera::backend(),
            Some(dir.path().to_path_buf()),
        )
        .unwrap();
        // Not on the wall, so no microphone is opened here.
        e.project.surfaces[0].visible = false;
        e.edit(|p| p.room_ear = true);
        e.sync_live_sources();
        assert!(
            !e.project.room_ear,
            "an edit from anywhere else is put back"
        );
        e.tick_room_ear(true);
        e.sync_live_sources();
        assert!(e.project.room_ear);
        e.tick_room_ear(false);
        assert!(!e.project.room_ear);
    }

    #[test]
    fn a_controller_plucks_where_it_points_on_the_picture() {
        let mut e = sung_to();
        let id = e.project.surfaces[0].source.clone();
        let spots = [
            PadSpot {
                pad_index: 0,
                pos: [0.25, 0.75],
                trigger_down: true,
                rgb: [255, 0, 0],
            },
            PadSpot {
                pad_index: 1,
                pos: [1.5, 0.5],
                trigger_down: true,
                rgb: [0, 0, 255],
            },
        ];
        let (on, elsewhere) = pointers_on(&e.project, &id, &spots);
        assert_eq!((on.len(), on[0].pad, elsewhere), (1, 0, vec![1]));
        assert!((on[0].at[0] - 0.25).abs() < 1e-3 && (on[0].at[1] - 0.75).abs() < 1e-3);
        assert!(on[0].ink[0] > 0.99 && on[0].ink[1] < 0.01);
        // A surface that shows only the left half is plucked in the left half.
        e.project.surfaces[0].crop.w = 0.5;
        let (on, _) = pointers_on(&e.project, &id, &spots);
        assert!((on[0].at[0] - 0.125).abs() < 1e-3);
    }

    #[test]
    fn it_says_what_the_microphone_does_and_what_to_do_when_it_cannot() {
        let a4 = Note {
            key: 69,
            hz: 440.0,
            loud: 0.5,
        };
        let hearing = says(true, true, Ear::Open, Some(a4));
        assert!(hearing.open && hearing.says.contains("A4"), "{hearing:?}");
        assert!(!says(false, true, Ear::Off, None).open);
        assert!(says(true, true, Ear::Missing, None).trouble);
        assert!(says(true, true, Ear::Refused, None).trouble);
        assert!(!says(true, false, Ear::Off, None).trouble);
    }

    #[test]
    fn a_door_that_is_sung_to_has_a_big_moment() {
        let e = sung_to();
        let now = std::time::Instant::now();
        let id = &e.project.surfaces[0].source;
        let moment = e.moment(id, now).unwrap();
        assert_eq!(
            (moment.name.as_str(), moment.cannot),
            ("Sing to the door", None)
        );
        assert!(e.moments_on_the_wall(now).iter().any(|m| m.id == *id));
    }
}
