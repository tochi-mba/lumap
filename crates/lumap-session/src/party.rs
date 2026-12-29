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
/// End-of-party prompt heading when tonight's show has unsaved changes or a made show.
pub const KEEP_TONIGHTS_SHOW: &str = "Keep tonight's show?";
/// Affirmative label paired with [`KEEP_TONIGHTS_SHOW`].
pub const KEEP_ACTION: &str = "Keep";
/// Dismissive label paired with [`KEEP_TONIGHTS_SHOW`].
pub const LET_IT_GO: &str = "Let it go";
/// How long the guests' code stays on the wall, in seconds.
pub const CODE_SECONDS: f64 = 20.0;
/// How long it has to be quiet before the look on the wall waits for the music, in seconds.
pub const QUIET_SECONDS: f64 = 20.0;
/// What the party's own surfaces show until a look covers them.
const BLACK: &str = "party-black";

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// True when the party show has been made to its soundtrack (no longer the initial placeholder).
#[must_use]
pub fn party_show_is_made(project: &Project) -> bool {
    !project.soundtrack.is_empty() && project.beatmap.made_from.is_some()
}

/// True while a song-based party is still waiting for the show made to its songs.
#[must_use]
pub fn party_songs_pending(project: &Project) -> bool {
    !project.outside_music && !project.soundtrack.is_empty() && project.beatmap.made_from.is_none()
}

/// True on the transition from the placeholder show to the show made to the songs.
#[must_use]
pub fn placeholder_replaced(was_made: bool, current: &Project) -> bool {
    !was_made && party_show_is_made(current)
}

/// Status line shown once a party show has been saved under `name`.
#[must_use]
pub fn party_keep_status(name: &str) -> String {
    format!("Kept as {name}")
}

/// Default name for a kept party show on a calendar day, e.g. `"Party 22 December"`.
#[must_use]
pub fn kept_party_name_for_date(day: u32, month: u32) -> String {
    let idx = month.saturating_sub(1) as usize;
    let month_name = MONTHS.get(idx).copied().unwrap_or("January");
    format!("{PARTY_NAME} {day} {month_name}")
}

/// Default name for a kept party show using the current UTC date.
#[must_use]
pub fn kept_party_name_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let (day, month) = utc_day_month(secs);
    kept_party_name_for_date(day, month)
}

/// Converts Unix timestamp seconds to UTC `(day, month)` using civil-from-days arithmetic.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn utc_day_month(unix_secs: i64) -> (u32, u32) {
    let z = unix_secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (day, month)
}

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
    // Keep People walk here zones (40 % cap works with no camera at all).
    room.walk_areas.clone_from(&project.walk_areas);
    // Keep every scanned camera role that watches a beam so people at the party stay protected.
    let has_main_slot = project
        .camera
        .views
        .iter()
        .any(|v| v.role == lumap_core::project::CameraRole::Main && v.beam_dimming);
    if project.camera.beam_dimming && !has_main_slot && !project.camera.device.is_empty() {
        room.camera.device.clone_from(&project.camera.device);
        room.camera.beam_dimming = true;
        room.camera.looks_at = project.camera.looks_at;
    }
    room.camera.views = project
        .camera
        .views
        .iter()
        .filter(|v| {
            matches!(
                v.role,
                lumap_core::project::CameraRole::Main
                    | lumap_core::project::CameraRole::SecondView
                    | lumap_core::project::CameraRole::AudienceView
            ) && v.beam_dimming
        })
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
            night_vision: lumap_core::project::NightVisionMode::default(),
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
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
        let room = room_of(&show, Path::new(".")).unwrap();
        assert_eq!(room.camera.views.len(), 1);
        assert_eq!(room.camera.views[0].id, "side-dim");
        assert!(room.camera.views[0].beam_dimming);
    }

    #[test]
    fn a_room_keeps_main_audience_beam_dimming_and_walk_areas() {
        use lumap_core::camview::CameraView;
        use lumap_core::geom::Vec2;
        use lumap_core::mask::WalkArea;
        use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
        let mut show = demo_project();
        show.camera.device = "Main Cam".into();
        show.camera.beam_dimming = true;
        show.camera.views.push(CameraSlot {
            id: "audience-dim".into(),
            name: "Audience Dim".into(),
            kind: CameraKind::Device {
                device: "Audience Cam".into(),
            },
            role: CameraRole::AudienceView,
            view: CameraView::default(),
            beam_dimming: true,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
        show.camera.views.push(CameraSlot {
            id: "audience-off".into(),
            name: "Audience Off".into(),
            kind: CameraKind::Device {
                device: "Audience Off".into(),
            },
            role: CameraRole::AudienceView,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
        show.walk_areas.push(WalkArea::new(
            "path",
            "Path to the sofa",
            &show.outputs[0].id,
            vec![
                Vec2::new(0.1, 0.1),
                Vec2::new(0.3, 0.1),
                Vec2::new(0.3, 0.9),
            ],
        ));
        let room = room_of(&show, Path::new(".")).unwrap();
        assert!(room.camera.beam_dimming);
        assert_eq!(room.camera.device, "Main Cam");
        assert_eq!(room.camera.views.len(), 1);
        assert_eq!(room.camera.views[0].id, "audience-dim");
        assert_eq!(room.walk_areas.len(), 1);
        assert_eq!(room.walk_areas[0].name, "Path to the sofa");
    }

    #[test]
    fn placeholder_and_made_show_transitions_and_keep_naming() {
        let mut p = demo_project();
        p.outside_music = false;
        assert!(
            !party_songs_pending(&p),
            "a songless party must never latch keep-when-made"
        );
        assert!(!party_show_is_made(&p));
        assert!(!placeholder_replaced(false, &p));

        p.soundtrack.tracks.push(lumap_core::soundtrack::Track {
            path: "song.flac".into(),
            title: "Song".into(),
            seconds: 120.0,
        });
        assert!(party_songs_pending(&p));
        p.beatmap.made_from = Some("fp-1".into());
        assert!(!party_songs_pending(&p));
        assert!(party_show_is_made(&p));
        assert!(placeholder_replaced(false, &p));
        assert!(!placeholder_replaced(true, &p));

        assert_eq!(kept_party_name_for_date(22, 12), "Party 22 December");
        assert_eq!(
            party_keep_status("Party 22 December"),
            "Kept as Party 22 December"
        );
        // 2026-12-22 00:00:00 UTC = 1797897600
        assert_eq!(utc_day_month(1_797_897_600), (22, 12));
    }
}
