//! What the mark "Camera on" says: which cameras send pictures now, what each is used for, and
//! whether anything of it is kept or leaves this computer. All of it is read from what runs in
//! this frame, so the mark cannot promise something that is not so.

use super::panels::shell::Workspace;
use super::scan::{home, Kind, ScanSession};
use super::LumapApp;
use crate::settings::RecordPolicy;
use lumap_core::companion::{CompanionViewMode, FollowCameraMode};
use lumap_core::project::{CameraRole, SourceKind};
use lumap_session::vision::Vision;
use lumap_sources::camera_hub::User;
use lumap_sources::live_input::camera::actioncam::{self, Life};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

/// What the mark and its list show.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CameraUse {
    /// The cameras that send pictures, by name, with what each is used for.
    pub on: Vec<(String, Vec<User>)>,
    /// True while a film is being made.
    pub filming: bool,
    /// What else keeps pictures from the camera on the disk now, and where.
    pub keeps: Vec<String>,
    /// Where the photos of scans made before are. Known while the list is open.
    pub kept: Vec<String>,
    /// What can be sent on from this computer, or to another program on it.
    pub leaves: Vec<&'static str>,
    /// True while an action camera goes on sending a picture nobody looks at.
    pub unwatched: bool,
    /// Whether a dot on the wall says the camera is on, and a change of it.
    pub dot: bool,
    /// Set when the dot is turned on or off in the list.
    pub dot_set: Option<bool>,
    /// True while the list is open.
    pub open: bool,
    /// True once the first feature that turned the camera on by itself has been told of.
    told: bool,
}

impl LumapApp {
    /// Says who uses each camera in this frame. Runs after everything that asks for one.
    pub(crate) fn name_camera_users(&mut self, now: Instant) {
        if let Some(dot) = self.panels.camera_use.dot_set.take() {
            self.settings.camera_dot = dot;
            self.settings.save();
        }
        let mut sending = self.camera.sending();
        // A camera that is started again after it froze or dropped out is still on: without it
        // the mark would go for a moment, and its open list with it.
        for key in self.camera.restarting() {
            if !sending.contains(&key) {
                sending.push(key);
            }
        }
        sending.sort();
        let users = if sending.is_empty() {
            Vec::new()
        } else {
            self.camera_users(now)
        };
        self.camera.set_users(users);
        let setup = &self.editor.project.camera;
        let named = |key: &String| {
            let slot = setup.views.iter().find(|s| s.hub_key() == *key);
            slot.map_or_else(|| key.clone(), |s| s.name.clone())
        };
        let on: Vec<(String, Vec<User>)> = sending
            .iter()
            .map(|key| (named(key), self.camera.users_of(key).collect()))
            .collect();
        let unwatched = setup.views.iter().any(|s| {
            let key = s.hub_key();
            s.is_actioncam() && !sending.contains(&key) && actioncam::life(&key) == Life::Running
        });
        self.editor.camera_dot = self.settings.camera_dot && !on.is_empty();
        let filming = self.record.wants_camera();
        let leaves = self.camera_leaves();
        let keeps = self.camera_keeps();
        let kept = if self.panels.camera_use.open {
            self.scan_photos_kept()
        } else {
            Vec::new()
        };
        let told = self.panels.camera_use.told;
        let first = on
            .iter()
            .flat_map(|(_, users)| users)
            .find(|u| !told && u.by_itself());
        if let Some(user) = first {
            self.editor.status = format!(
                "This turns the camera on. {} \"Camera on\" at the top turns it off.",
                user.words()
            );
        }
        let told = told || first.is_some();
        let view = &mut self.panels.camera_use;
        view.told = told;
        view.on = on;
        view.filming = filming;
        view.leaves = leaves;
        view.keeps = keeps;
        view.kept = kept;
        view.unwatched = unwatched;
        view.dot = self.settings.camera_dot;
    }

    /// Who uses which camera, by the key it is opened by.
    fn camera_users(&mut self, now: Instant) -> Vec<(String, User)> {
        let mut users = self.tracking_users();
        let main = self.camera_device();
        let rig =
            self.panels.workspace == Workspace::Rig && !self.panels.home && !self.editor.show_mode;
        let scanning = if self.optical_scan_active() {
            Some(User::Scan)
        } else {
            self.panels.scan_sheet.then_some(User::Studio)
        };
        let setup = &self.editor.project.camera;
        for slot in &setup.views {
            let key = slot.hub_key();
            let scans = matches!(slot.role, CameraRole::SecondView | CameraRole::AudienceView);
            if self.live.beams.watches(&slot.id) {
                users.push((key.clone(), User::Beam));
            }
            users.extend(scanning.filter(|_| scans).map(|u| (key.clone(), u)));
            if rig && self.panels.cameras_ui.looking.contains(&slot.id) {
                users.push((key, User::Preview));
            }
        }
        for source in &self.editor.project.sources {
            if let SourceKind::Camera { device } = &source.kind {
                let shown = if device.is_empty() {
                    &setup.device
                } else {
                    device
                };
                users.push((shown.clone(), User::Content));
            }
        }
        let Some(main) = main else {
            return users;
        };
        let filming = self.record.wants_camera();
        if filming {
            let angles = self.record_angles(Some(&main));
            users.extend(angles.into_iter().map(|(_, key)| (key, User::Recording)));
        }
        let companion = &self.editor.project.companion;
        let shown_the_room = companion.enabled
            && companion.allow_camera_view
            && companion.vision.mode == CompanionViewMode::LiveCamera;
        let soon = self.panels.golive && self.settings.record_policy == RecordPolicy::EveryLiveShow;
        let looked_at = (rig && self.panels.camera_preview) || self.panels.camera_frame.is_some();
        for (is, user) in [
            (scanning.is_some(), scanning.unwrap_or(User::Scan)),
            (filming, User::Recording),
            (soon && !filming, User::RecordingSoon),
            (looked_at || self.live.film.uses_camera(), User::Preview),
            (shown_the_room, User::CompanionView),
            (self.editor.borrow.up(), User::Borrow),
            (
                self.panels.lab.active && self.panels.lab.is_working(now),
                User::Program,
            ),
            (self.live.camera_hold.is_some(), User::Kept),
        ] {
            if is {
                users.push((main.clone(), user));
            }
        }
        // Nothing asks for pictures, and it is open all the same.
        if !users.iter().any(|(key, _)| *key == main) {
            users.push((main, User::Ready));
        }
        users
    }

    /// What the one who watches people, hands and lights is watching for.
    fn tracking_users(&self) -> Vec<(String, User)> {
        let name = |v: &Option<Vision>| v.as_ref().map(|v| v.camera().to_string());
        let wall = name(&self.vision);
        let desk = name(&self.live.desk).or_else(|| wall.clone());
        let people = name(&self.live.people).or_else(|| wall.clone());
        let editor = &self.editor;
        let (light, hand, shadows) = self.room.needs_camera();
        let game = &editor.project.game;
        let companion = &editor.project.companion;
        let map = &editor.project.camera.map;
        [
            (editor.presence_wants_camera(), User::Presence),
            (light, User::PaintLight),
            (hand, User::PaintHand),
            (shadows, User::Shadows),
            (
                !map.mappings.is_empty() || editor.cam_learn.is_some(),
                User::Zones,
            ),
            (self.canvas.hands_map, User::Corners),
            (
                editor.camera_plays_game() || (game.enabled && game.stream_vision),
                User::Game,
            ),
            (
                companion.enabled && companion.follow_camera != FollowCameraMode::Off,
                User::Companion,
            ),
        ]
        .into_iter()
        .filter(|(is, _)| *is)
        .filter_map(|(_, user)| {
            let camera = match user {
                User::Presence => &people,
                User::PaintHand => &desk,
                _ => &wall,
            };
            Some((camera.clone()?, user))
        })
        .collect()
    }

    /// What keeps pictures from the camera on the disk now, beside a film of the show. A drift
    /// check writes nothing, and a scan read again from its photos uses no camera.
    fn camera_keeps(&self) -> Vec<String> {
        let running = |s: &&ScanSession| {
            (!s.finished() || s.reviewing()) && !s.rereading() && s.kind != Kind::Drift
        };
        let mut keeps = Vec::new();
        if let Some(scan) = self.scan.as_ref().filter(running) {
            let what = if scan.keeps_every_photo() {
                "every photo it takes"
            } else {
                "a few photos"
            };
            let place = match (scan.of_a_spot(), &self.editor.path) {
                (false, _) => self.folder_words(scan.root()),
                // Spots go to the disk with the show (`walkaround_ui::save_spots`).
                (true, None) => {
                    "in memory until you save the show, and then beside its file".into()
                }
                (true, Some(_)) => {
                    let spots = self.editor.walkaround_dir();
                    self.folder_words(spots.parent().unwrap_or(&spots))
                }
            };
            keeps.push(format!("The scan keeps {what} of your room, {place}."));
        }
        if self.lab.keeps_pictures() {
            keeps.push(format!(
                "The lab keeps pictures from the camera on this computer, for a program or a \
                 proof sheet, in {}.",
                self.lab.core.dir.display()
            ));
        }
        keeps
    }

    /// Where photos of the room are from scans made before, looked for on the disk: also those
    /// of a scan that was undone or does not load, and those a first save left behind.
    fn scan_photos_kept(&self) -> Vec<String> {
        let editor = &self.editor;
        let base = editor.base_dir();
        let mut roots = vec![editor.scan_root()];
        for scan in editor
            .project
            .outputs
            .iter()
            .filter_map(|o| o.scan.as_deref())
        {
            roots.extend(
                lumap_sources::resolve(scan, &base)
                    .parent()
                    .map(Path::to_path_buf),
            );
        }
        roots.retain(|root| {
            std::fs::read_dir(root)
                .is_ok_and(|mut dir| dir.any(|e| e.is_ok_and(|e| holds_a_photo(&e.path()))))
        });
        let spots = editor.walkaround_dir();
        if spots.is_dir() {
            roots.extend(spots.parent().map(Path::to_path_buf));
        }
        let places: BTreeSet<String> = roots.iter().map(|r| self.folder_words(r)).collect();
        let mut kept: Vec<String> = places
            .iter()
            .map(|place| format!("Photos of your room from scans are kept {place}."))
            .collect();
        let waiting =
            std::fs::read_dir(home::unsaved_dir()).is_ok_and(|mut dir| dir.next().is_some());
        if waiting && !roots.iter().any(|r| home::is_unsaved(r)) {
            kept.push(format!(
                "Photos from scans made before a show was saved can be in a temporary folder too, \
                 for at least {} days.",
                home::KEPT_DAYS
            ));
        }
        kept
    }

    /// Where the scan folder `root` is, to go on a sentence with. A first save copies what waits
    /// in the temporary folder and removes nothing there (`scan::home`).
    fn folder_words(&self, root: &Path) -> String {
        let show = self.editor.path.as_deref().and_then(Path::parent);
        match root.file_name() {
            _ if home::is_unsaved(root) => format!(
                "in a temporary folder for at least {} days, also after you save the show",
                home::KEPT_DAYS
            ),
            Some(name) if show == root.parent() => format!(
                "in the folder {}, beside the show's file",
                name.to_string_lossy()
            ),
            _ => format!("in {}", root.display()),
        }
    }

    /// What may be sent on from what the camera sees, because somebody allowed it.
    fn camera_leaves(&self) -> Vec<&'static str> {
        let project = &self.editor.project;
        [
            (
                self.settings.assistant.allow_photos,
                "The Co-Pilot may send a photo of the room to Claude: you allowed it.",
            ),
            (
                project.companion.enabled && project.companion.allow_camera_view,
                "The companion may look through the camera: you allowed it.",
            ),
            (
                project.game.enabled && project.game.stream_vision,
                "Where a hand or a light is goes to your game, as numbers and not as a picture.",
            ),
            (
                self.panels.lab.active,
                "A program on this computer may ask for a picture, through the lab.",
            ),
        ]
        .into_iter()
        .filter_map(|(is, words)| is.then_some(words))
        .collect()
    }
}

/// Whether the scan folder `scan` holds the camera's photo.
fn holds_a_photo(scan: &Path) -> bool {
    scan.join("camera.png").is_file()
}
