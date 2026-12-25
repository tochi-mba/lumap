//! Trying an effect on the real wall before it is part of the show.
//!
//! A try-out lies over the room in memory only: no undo step, nothing to save, and the next
//! press takes it off again. Whatever changes, saves, undoes or runs the show takes it off
//! first, so it can never end up in one by accident. Keeping it is an edit of its own.

use super::Editor;
use crate::room::whole;
use lumap_core::project::{BlendMode, Crop, Fit, Source, SourceKind, Surface};
use lumap_core::warp::{Quad, WarpKind};

/// Why nothing can be tried while the show runs.
pub const STOP_FIRST: &str = "The show is running. Stop it first, then try things on the wall.";

/// An effect that is on the wall to be looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct TryOut {
    /// What was asked for, drawn for the projector it was tried on.
    pub kind: SourceKind,
    surfaces: Vec<String>,
    sources: Vec<String>,
    opened: Vec<String>,
}

impl Editor {
    /// What is being tried on the wall, if anything.
    pub fn trying(&self) -> Option<&TryOut> {
        self.try_out.as_ref()
    }

    /// Shows room or paint effect `kind` on the wall without putting it in the show: over
    /// `projector` and every other scanned one, with their windows open. The same effect again
    /// takes it off; another one takes its place. Says whether something is tried now.
    ///
    /// # Errors
    /// While the show runs, and when there is no such projector.
    pub fn try_on_wall(&mut self, projector: &str, kind: &SourceKind) -> Result<bool, String> {
        if self.show_mode {
            return Err(STOP_FIRST.into());
        }
        let again = self.trying().is_some_and(|t| t.kind == *kind);
        self.stop_trying();
        if again {
            return Ok(false);
        }
        if self.project.output(projector).is_none() {
            return Err(format!("There is no projector called {projector}."));
        }
        let targets = whole::room_projectors(self, projector);
        let before = self.project.clone();
        let mut on = TryOut {
            kind: kind.clone(),
            surfaces: Vec::new(),
            sources: Vec::new(),
            opened: Vec::new(),
        };
        let p = &mut self.project;
        let z = p.surfaces.iter().map(|s| s.z).max().unwrap_or(-1);
        for output in &targets {
            let source = p.fresh_id("try");
            p.sources.push(Source {
                id: source.clone(),
                kind: whole::on_projector(kind, output),
            });
            let surface = p.fresh_id("try-out");
            p.surfaces.push(Surface {
                id: surface.clone(),
                output: output.clone(),
                source: source.clone(),
                z: z.saturating_add(1),
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Add,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: WarpKind::Quad(Quad::full_frame()),
                masks: Vec::new(),
                locked: true,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
            on.sources.push(source);
            on.surfaces.push(surface);
            if !self.open_outputs.contains(output) {
                self.open_outputs.push(output.clone());
                on.opened.push(output.clone());
            }
        }
        self.try_out = Some(on);
        self.reconcile_after_project_change(&before);
        Ok(true)
    }

    /// Takes off the wall what was being tried, and closes the windows that were opened for it.
    /// Says whether there was anything.
    pub fn stop_trying(&mut self) -> bool {
        let Some(on) = self.try_out.take() else {
            return false;
        };
        let before = self.project.clone();
        self.project
            .surfaces
            .retain(|s| !on.surfaces.contains(&s.id));
        self.project.sources.retain(|s| !on.sources.contains(&s.id));
        self.open_outputs.retain(|o| !on.opened.contains(o));
        self.reconcile_after_project_change(&before);
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, RoomEffect, RoomTuning};

    fn effect(effect: RoomEffect) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect,
            color: [1.0, 1.0, 1.0, 1.0],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        }
    }

    fn editor() -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.open_outputs.clear();
        e
    }

    #[test]
    fn the_second_press_leaves_the_show_as_it_was() {
        let mut e = editor();
        let (show, steps) = (e.project.clone(), e.history.undo_len());
        assert_eq!(e.try_on_wall("left", &effect(RoomEffect::Snow)), Ok(true));
        assert!(e.trying().is_some() && e.project != show);
        assert_eq!(e.open_outputs, ["left"]);
        assert_eq!(e.try_on_wall("left", &effect(RoomEffect::Snow)), Ok(false));
        assert_eq!(e.project, show);
        assert!(e.trying().is_none() && e.open_outputs.is_empty());
        assert_eq!(e.history.undo_len(), steps, "nothing to undo");
        assert!(!e.dirty, "nothing to save");
    }

    #[test]
    fn another_effect_takes_the_place_of_the_first() {
        let mut e = editor();
        let surfaces = e.project.surfaces.len();
        e.try_on_wall("left", &effect(RoomEffect::Snow)).unwrap();
        e.try_on_wall("left", &effect(RoomEffect::Trace)).unwrap();
        assert_eq!(e.project.surfaces.len(), surfaces + 1);
        assert_eq!(e.trying().unwrap().kind, effect(RoomEffect::Trace));
    }

    #[test]
    fn a_window_that_was_open_before_stays_open() {
        let mut e = editor();
        e.open_outputs.push("left".into());
        e.try_on_wall("left", &effect(RoomEffect::Snow)).unwrap();
        e.stop_trying();
        assert_eq!(e.open_outputs, ["left"]);
    }

    #[test]
    fn an_edit_an_undo_and_the_show_take_it_off_first() {
        let mut e = editor();
        let show = e.project.clone();
        let snow = effect(RoomEffect::Snow);
        e.try_on_wall("left", &snow).unwrap();
        assert!(e.edit(|p| p.surfaces[0].visible = false));
        assert!(e.trying().is_none());
        assert_eq!(e.project.surfaces.len(), show.surfaces.len());
        e.try_on_wall("left", &snow).unwrap();
        assert!(e.undo());
        assert_eq!(e.project, show, "undo is not undoing a try-out");
        e.try_on_wall("left", &snow).unwrap();
        e.enter_show_mode();
        assert_eq!(e.project, show);
        assert_eq!(e.try_on_wall("left", &snow), Err(STOP_FIRST.into()));
    }

    #[test]
    fn a_saved_show_never_holds_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.lumap.toml");
        let mut e = editor();
        e.try_on_wall("left", &effect(RoomEffect::Snow)).unwrap();
        e.save_as(&path).unwrap();
        let kept = Editor::open(&path).unwrap();
        assert_eq!(kept.project.surfaces.len(), e.project.surfaces.len());
        assert!(!kept.project.surfaces.iter().any(|s| s.id.contains("try")));
    }
}
