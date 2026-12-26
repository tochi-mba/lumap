//! The mark "Camera on" in the top bar and over a live show: that lumap uses a camera, what
//! for, whether anything of it is kept or sent on, and one button that turns it off.

use super::shell::Workspace;
use super::{Actions, PanelState};
use crate::theme::{interactive_pill, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::words::count;
use lumap_sources::camera_hub::User;
use std::path::PathBuf;

/// Turns every camera off, until it is turned on again.
pub const TURN_OFF: &str = "Turn the camera off";
/// Lets lumap use the cameras again.
pub const TURN_ON: &str = "Turn the camera on again";
/// Shows a small dot on every projector while a camera is on.
pub const DOT: &str = "Show a small dot on the wall while it is on";
/// Said while no film is being made and no scan photo is kept.
pub const NOT_RECORDED: &str = "Nothing is recorded.";
/// Said while a scan runs or has kept a room photo on disk.
pub const SCAN_KEEPS_PHOTO: &str =
    "The scan keeps one photo of your room, in this show's folder. Nothing leaves this computer.";
/// Opens the folder containing the kept room photo.
pub const SHOW_PHOTO: &str = "Show the photo";
/// Stops future scans from writing `camera.png` to the show's folder.
pub const DO_NOT_KEEP_PHOTOS: &str = "Do not keep photos";
/// Shown under [`DO_NOT_KEEP_PHOTOS`].
pub const DO_NOT_KEEP_COST: &str =
    "Without the photo, lumap cannot show your room in Wall Sim or find edges again later.";
/// Opens the one-step confirmation to delete kept room photos.
pub const DELETE_PHOTOS: &str = "Delete kept photos";
/// Said while nothing of it can leave the computer.
pub const STAYS: &str = "Nothing leaves this computer.";

#[derive(Debug, Clone)]
struct ScanPhotoState {
    paths: Vec<PathBuf>,
    keep_photos: bool,
}

impl Default for ScanPhotoState {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            keep_photos: true,
        }
    }
}

fn scan_photos_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-scan-photos")
}

fn keep_photos_req_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-keep-photos-req")
}

fn delete_photos_req_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-delete-photos-req")
}

fn show_photo_req_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-show-photo-req")
}

fn delete_confirm_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-delete-confirm")
}

/// Publishes the show's kept scan photo paths and the `keep_scan_photos` preference for the pill.
pub(crate) fn set_scan_photos(ctx: &egui::Context, paths: Vec<PathBuf>, keep_photos: bool) {
    ctx.data_mut(|d| {
        d.insert_temp(scan_photos_key(), ScanPhotoState { paths, keep_photos });
    });
}

/// Takes a pending change to the "Do not keep photos" preference (`true` = keep photos).
pub(crate) fn take_keep_photos(ctx: &egui::Context) -> Option<bool> {
    ctx.data_mut(|d| {
        let val = d.get_temp::<bool>(keep_photos_req_key());
        if val.is_some() {
            d.remove::<bool>(keep_photos_req_key());
        }
        val
    })
}

/// Takes a confirmed request to delete all kept `camera.png` scan photos for this show.
pub(crate) fn take_delete_photos(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let asked = d.get_temp::<bool>(delete_photos_req_key()).unwrap_or(false);
        if asked {
            d.remove::<bool>(delete_photos_req_key());
        }
        asked
    })
}

/// Takes a pending request to reveal a kept room photo in the file manager.
pub(crate) fn take_show_photo(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.data_mut(|d| {
        let path = d.get_temp::<PathBuf>(show_photo_req_key());
        if path.is_some() {
            d.remove::<PathBuf>(show_photo_req_key());
        }
        path
    })
}

/// What the mark says, or `None` while there is nothing to say.
pub fn label(state: &PanelState) -> Option<String> {
    match state.camera_use.on.len() {
        0 if state.camera_busy => Some("Camera off".into()),
        0 => None,
        1 => Some("Camera on".into()),
        n => Some(format!("{n} cameras on")),
    }
}

/// Where a use of the camera is changed.
const fn place(user: User) -> Option<Workspace> {
    match user {
        User::Scan | User::Studio | User::Preview | User::Kept | User::Beam => Some(Workspace::Rig),
        User::Content
        | User::PaintLight
        | User::PaintHand
        | User::Shadows
        | User::Corners
        | User::Borrow => Some(Workspace::Design),
        User::Presence => Some(Workspace::Ambient),
        User::Zones | User::Game | User::Companion | User::CompanionView => {
            Some(Workspace::Interactive)
        }
        User::Recording | User::RecordingSoon => Some(Workspace::Perform),
        User::Program | User::Ready => None,
    }
}

/// Draws the mark, and its list under it while that is open.
pub fn pill_and_popover(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    actions: &mut Actions,
    live: bool,
) {
    let Some(label) = label(state) else {
        state.camera_use.open = false;
        return;
    };
    let tone = if state.camera_use.on.is_empty() {
        PillTone::Neutral
    } else {
        PillTone::Signal
    };
    let pill = interactive_pill(ui, &label, tone)
        .on_hover_text("What lumap uses the camera for, and how to turn it off");
    if pill.clicked() {
        state.camera_use.open = !state.camera_use.open;
    }
    if !state.camera_use.open {
        return;
    }
    let ctx = ui.ctx().clone();
    let width = (ctx.content_rect().width() - 32.0).clamp(220.0, 340.0);
    let at = egui::pos2(
        (pill.rect.right() - width).max(16.0),
        pill.rect.bottom() + 6.0,
    );
    egui::Area::new(egui::Id::unique("lumap-camera-popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(&ctx, |ui| {
            crate::theme::modal_frame().show(ui, |ui| {
                ui.set_width(width);
                list(ui, state, actions, live);
            });
        });
}

fn list(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions, live: bool) {
    let view = state.camera_use.clone();
    for (name, users) in &view.on {
        if view.on.len() > 1 {
            ui.strong(name);
        }
        if users.is_empty() {
            ui.label("Nothing uses it: it closes in a moment.");
        }
        for user in users {
            match place(*user).filter(|_| !live) {
                Some(there) => {
                    if ui
                        .link(user.words())
                        .on_hover_text(format!("Open {}", there.label()))
                        .clicked()
                    {
                        state.workspace = there;
                        state.camera_use.open = false;
                    }
                }
                None => {
                    ui.label(user.words());
                }
            }
        }
    }
    let scanning = view.on.iter().any(|(_, users)| users.contains(&User::Scan));
    let photo_state = ui
        .ctx()
        .data(|d| d.get_temp::<ScanPhotoState>(scan_photos_key()))
        .unwrap_or_default();
    let has_scan_photo_line = !view.filming && (scanning || !photo_state.paths.is_empty());
    if view.on.is_empty() {
        ui.label("lumap uses no camera until you turn it on again.");
        if !photo_state.paths.is_empty() {
            ui.add_space(4.0);
            scan_photo_controls(ui, &photo_state);
        }
    } else {
        ui.add_space(4.0);
        if view.filming {
            ui.label(
                RichText::new("The film is kept on this computer.").color(crate::theme::WARNING),
            );
        } else if has_scan_photo_line {
            scan_photo_controls(ui, &photo_state);
        } else {
            ui.label(NOT_RECORDED);
        }
        for words in &view.leaves {
            ui.label(RichText::new(*words).color(crate::theme::WARNING));
        }
        if view.leaves.is_empty() && !has_scan_photo_line {
            ui.label(STAYS);
        }
    }
    if view.unwatched {
        ui.label(
            RichText::new(
                "The action camera goes on sending, so that its one picture is not lost. Nothing \
                 looks at it. Switch the camera itself off to end it.",
            )
            .weak()
            .small(),
        );
    }
    ui.add_space(4.0);
    let mut dot = view.dot;
    if ui.checkbox(&mut dot, DOT).changed() {
        state.camera_use.dot_set = Some(dot);
    }
    let (words, hint) = if state.camera_busy {
        (TURN_ON, "Whatever needs the camera starts it again")
    } else {
        (
            TURN_OFF,
            "Everything lets go of every camera, and a film ends. It stays off until you turn it \
             on again",
        )
    };
    if ui.button(words).on_hover_text(hint).clicked() {
        actions.camera_busy_toggle = true;
    }
}

fn scan_photo_controls(ui: &mut egui::Ui, photo_state: &ScanPhotoState) {
    ui.label(SCAN_KEEPS_PHOTO);
    let mut dont_keep = !photo_state.keep_photos;
    if ui.checkbox(&mut dont_keep, DO_NOT_KEEP_PHOTOS).changed() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(keep_photos_req_key(), !dont_keep));
    }
    ui.label(RichText::new(DO_NOT_KEEP_COST).weak().small());
    if !photo_state.paths.is_empty() {
        let confirming = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(delete_confirm_key()))
            .unwrap_or(false);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(SHOW_PHOTO).clicked() {
                let first = photo_state.paths[0].clone();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(show_photo_req_key(), first));
            }
            if !confirming && ui.small_button(DELETE_PHOTOS).clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(delete_confirm_key(), true));
            }
        });
        if confirming {
            let photos = count(photo_state.paths.len(), "photo");
            ui.label(
                RichText::new(format!(
                    "Delete the {photos} of your room kept with this show? This cannot be undone."
                ))
                .color(crate::theme::WARNING)
                .small(),
            );
            ui.horizontal(|ui| {
                if crate::theme::danger_button(ui, "Delete").clicked() {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(delete_photos_req_key(), true);
                        d.insert_temp(delete_confirm_key(), false);
                    });
                }
                if ui.button("Keep").clicked() {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(delete_confirm_key(), false));
                }
            });
        }
    }
}
