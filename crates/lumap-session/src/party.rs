//! The room of a party: what is mapped, taken out of a show (or a saved room) without anything
//! that show does. A party's show is made in it, so the person's own show is never written to,
//! and nothing of theirs (rules, calls to other programs, songs, the ambient scene) runs with it.

use crate::mappings::{load_for_apply, resolve_scan_dir};
use lumap_core::autoshow;
use lumap_core::mapping::Mapping;
use lumap_core::project::{Project, Source, SourceKind};
use std::path::{Path, PathBuf};

/// What the show of a party is called.
pub const PARTY_NAME: &str = "Party";
/// How long the guests' code stays on the wall, in seconds.
pub const CODE_SECONDS: f64 = 20.0;
/// How long it has to be quiet before the look on the wall waits for the music, in seconds.
pub const QUIET_SECONDS: f64 = 20.0;
/// What the party's own surfaces show until a look covers them.
const BLACK: &str = "party-black";

/// The room `project` maps, its show left out; `base` is the folder its scans are named from.
/// `None` when it has no surface to put a show on.
#[must_use]
pub fn room_of(project: &Project, base: &Path) -> Option<Project> {
    let mut bare = project.clone();
    autoshow::clear(&mut bare);
    let mapped = bare
        .surfaces
        .iter()
        .any(|s| s.visible && bare.output(&s.output).is_some());
    if !mapped {
        return None;
    }
    let scans = bare
        .outputs
        .iter()
        .filter_map(|o| Some((o.id.clone(), resolve_scan_dir(base, o.scan.as_deref()?))))
        .collect::<Vec<_>>();
    let mut room = dress(&Mapping::from_project(&bare, PARTY_NAME, "", 0), &scans);
    // The scans were taken with the camera's picture turned this way.
    room.camera.view = project.camera.view;
    // Keep every side camera that watches a beam so people at the party stay protected.
    room.camera.views = project
        .camera
        .views
        .iter()
        .filter(|v| v.role == lumap_core::project::CameraRole::SecondView && v.beam_dimming)
        .cloned()
        .collect();
    Some(room)
}

/// The room kept in the file at `path` (see [`crate::mappings`]).
pub fn room_in(path: &Path) -> Result<Project, String> {
    let (mapping, scans) = load_for_apply(path)?;
    let room = dress(&mapping, &scans);
    if room.surfaces.iter().any(|s| s.visible) {
        Ok(room)
    } else {
        Err("That saved room has no surface to put a show on.".into())
    }
}

/// A show with nothing but the room: every surface black, and each scan by its whole path, as
/// the party's show has no file they could be named from.
fn dress(mapping: &Mapping, scans: &[(String, PathBuf)]) -> Project {
    let mut room = Project {
        name: PARTY_NAME.into(),
        ..Project::default()
    };
    room.sources.push(Source {
        id: BLACK.into(),
        kind: SourceKind::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        },
    });
    mapping.apply_to(&mut room);
    for output in &mut room.outputs {
        output.scan = scans
            .iter()
            .find(|(id, _)| *id == output.id)
            .map(|(_, dir)| {
                std::path::absolute(dir)
                    .unwrap_or_else(|_| dir.clone())
                    .to_string_lossy()
                    .into_owned()
            });
    }
    for surface in &mut room.surfaces {
        surface.opacity = 0.0;
    }
    room
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn a_room_keeps_where_things_are_and_nothing_the_show_does() {
        let mut show = demo_project();
        show.outputs[0].scan = Some("home.scan/left".into());
        show.outside_music = true;
        show.ambient.enabled = true;
        autoshow::build(&mut show, 60.0, None).unwrap();
        let before = show.clone();
        let room = room_of(&show, Path::new("shows")).unwrap();
        assert_eq!(show, before);
        assert_eq!(room.outputs.len(), show.outputs.len());
        let own = show
            .surfaces
            .iter()
            .filter(|s| !autoshow::is_made(&s.id))
            .count();
        assert_eq!(room.surfaces.len(), own, "the made layers stay behind");
        assert!(room.cues.is_empty() && room.rules.is_empty());
        assert!(!room.outside_music && !room.ambient.enabled);
        assert_eq!(room.sources.len(), 1, "no content of theirs");
        assert!(room.surfaces.iter().all(|s| s.opacity.abs() < 1e-9));
        let scan = PathBuf::from(room.outputs[0].scan.clone().unwrap());
        assert!(scan.is_absolute() && scan.ends_with("left"));
        assert!(room.validate().iter().all(|i| !i.error));
    }

    #[test]
    fn a_show_without_a_surface_is_no_room() {
        assert!(room_of(&Project::default(), Path::new(".")).is_none());
        let mut hidden = demo_project();
        for s in &mut hidden.surfaces {
            s.visible = false;
        }
        assert!(room_of(&hidden, Path::new(".")).is_none());
    }

    #[test]
    fn a_saved_room_can_hold_a_party() {
        let dir = tempfile::tempdir().unwrap();
        let saved =
            crate::mappings::save_in(dir.path(), &demo_project(), None, "Hall", "", false).unwrap();
        let room = room_in(&saved.path).unwrap();
        assert_eq!(room.surfaces.len(), saved.surfaces);
        assert!(room_in(&dir.path().join("gone.lumap-map.toml")).is_err());
    }

    #[test]
    fn a_room_keeps_only_beam_dimming_second_view_cameras() {
        use lumap_core::camview::CameraView;
        use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
        let mut show = demo_project();
        show.camera.views.push(CameraSlot {
            id: "side-dim".into(),
            name: "Side Dim".into(),
            kind: CameraKind::Device {
                device: "Side Cam".into(),
            },
            role: CameraRole::SecondView,
            view: CameraView::default(),
            beam_dimming: true,
            looks_at: None,
        });
        show.camera.views.push(CameraSlot {
            id: "side-plain".into(),
            name: "Side Plain".into(),
            kind: CameraKind::Device {
                device: "Other Cam".into(),
            },
            role: CameraRole::SecondView,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        });
        let room = room_of(&show, Path::new(".")).unwrap();
        assert_eq!(room.camera.views.len(), 1);
        assert_eq!(room.camera.views[0].id, "side-dim");
        assert!(room.camera.views[0].beam_dimming);
    }
}
