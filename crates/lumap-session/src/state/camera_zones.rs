//! A camera zone's own edits from its right-click menu: renaming it with everything that names
//! it, and firing what is learned for it without anyone walking through it.

use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::project::IdKind;

impl Editor {
    /// Renames camera zone `old` to `new` (spaces become dashes), and the camera-learn ties
    /// and rules that listen to it, as one undo step. Locked in show mode.
    pub fn rename_camera_zone(&mut self, old: &str, new: &str) -> Result<(), String> {
        if self.show_mode {
            return Err("locked in show mode".into());
        }
        let new = new.split_whitespace().collect::<Vec<_>>().join("-");
        if new == old {
            return Ok(());
        }
        // Tried on a copy first, so a bad or taken name changes nothing and leaves no step.
        let mut trial = self.project.clone();
        trial
            .rewrite_id(IdKind::Zone, old, &new)
            .map_err(|e| e.to_string())?;
        let (o, n) = (old.to_string(), new.clone());
        self.edit_named("Rename camera zone", move |p| {
            let _ = p.rewrite_id(IdKind::Zone, &o, &n);
        });
        self.status = format!("camera zone {old} is now {new}");
        Ok(())
    }

    /// Fires what is learned for camera zone `zone` as if motion crossed it: every tie to it
    /// at full and the rules that listen to it. Returns how many ties fired.
    pub fn test_fire_zone(&mut self, zone: &str, now: f64) -> usize {
        let event = CamEvent {
            key: CamKey::Zone {
                zone: zone.to_string(),
            },
            value: 1.0,
        };
        let patches = self.project.camera.map.translate(&event);
        let before_shown = self.legacy_movement_record_notice.was_shown();
        let fired = patches
            .iter()
            .filter(|patch| {
                self.handle_control_as(
                    patch,
                    lumap_core::recording_consent::RecordingAsker::CameraMovement,
                    now,
                )
            })
            .count();
        self.dispatch_camera_rules(std::slice::from_ref(&event), now);
        let warned_now = !before_shown && self.legacy_movement_record_notice.was_shown();
        if !warned_now {
            self.status = format!("fired camera zone {zone}: {fired} tied");
        }
        fired
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::midimap::MidiMode;
    use lumap_core::project::{demo_project, Zone};

    fn with_zone() -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.project.camera.zones.push(Zone {
            id: "door".into(),
            points: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
            ],
            sensitivity: 1.0,
        });
        let key = CamKey::Zone {
            zone: "door".into(),
        };
        e.project
            .camera
            .map
            .learn(key, "/show/master", MidiMode::Fader);
        e
    }

    #[test]
    fn renaming_a_zone_renames_its_ties_in_one_undo_step() {
        let mut e = with_zone();
        let steps = e.history.undo_len();
        e.rename_camera_zone("door", "front door").unwrap();
        assert_eq!(e.project.camera.zones.last().unwrap().id, "front-door");
        assert_eq!(
            e.project.camera.map.mappings[0].key,
            CamKey::Zone {
                zone: "front-door".into()
            }
        );
        assert_eq!(e.history.undo_len(), steps + 1);
        assert!(e.undo());
        assert_eq!(e.project.camera.zones.last().unwrap().id, "door");
        // The same name is no change; a bad one or a missing zone is refused and leaves no step.
        assert!(e.rename_camera_zone("door", "door").is_ok());
        assert!(e.rename_camera_zone("door", "a/b").is_err());
        assert!(e.rename_camera_zone("nobody", "x").is_err());
        assert_eq!(e.history.undo_len(), steps);
        e.show_mode = true;
        assert!(e.rename_camera_zone("door", "x").is_err());
    }

    #[test]
    fn test_firing_a_zone_sends_what_is_learned_for_it() {
        let mut e = with_zone();
        e.project.master = 0.2;
        assert_eq!(e.test_fire_zone("door", 1.0), 1);
        assert!((e.project.master - 1.0).abs() < 1e-9);
        assert_eq!(e.test_fire_zone("nothing-here", 2.0), 0);
    }

    #[test]
    fn a_camera_zone_tied_to_recording_does_nothing_and_explains_once() {
        let mut e = Editor::new(demo_project(), None);
        e.project.camera.zones.push(Zone {
            id: "door".into(),
            points: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
            ],
            sensitivity: 1.0,
        });
        let key = CamKey::Zone {
            zone: "door".into(),
        };
        e.project
            .camera
            .map
            .learn(key, "/record/toggle", MidiMode::Button);
        assert_eq!(e.test_fire_zone("door", 1.0), 0);
        assert_eq!(e.record_ask, None);
        assert_eq!(
            e.status,
            lumap_core::recording_consent::MOVEMENT_RECORD_NOTICE
        );
        e.status.clear();
        // Second report leaves the tie in the file and does not repeat the notice.
        assert_eq!(e.test_fire_zone("door", 2.0), 0);
        assert_eq!(e.record_ask, None);
        assert_ne!(
            e.status,
            lumap_core::recording_consent::MOVEMENT_RECORD_NOTICE
        );
        assert_eq!(e.project.camera.map.mappings.len(), 1);
    }
}
