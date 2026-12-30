//! The mark "Camera on" in the top bar and over a live show: that lumap uses a camera, what
//! for, whether anything of it is kept or sent on, and one button that turns it off.

use super::shell::Workspace;
use super::{Actions, PanelState};
use crate::theme::{interactive_pill, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::camera_off_restart as off_state;
use lumap_core::camera_recording_truth::{self as truth, CameraTruthTracker, KeptPhotosState};
use lumap_session::eyes::HandoverPillInfo;
use lumap_sources::camera_hub::User;
use std::path::PathBuf;

/// Turns every camera off, until it is turned on again.
pub const TURN_OFF: &str = off_state::TURN_OFF_LABEL;
/// Lets lumap use the cameras again.
pub const TURN_ON: &str = off_state::TURN_ON_LABEL;
/// Shows a small dot on every projector while a camera is on.
pub const DOT: &str = "Show a small dot on the wall while it is on";
/// Said while no film is being made and no scan photo is kept.
pub const NOT_RECORDED: &str = truth::NOTHING_RECORDED_MSG;
/// Said while a scan runs or has kept a room photo on disk.
pub const SCAN_KEEPS_PHOTO: &str = truth::SCAN_KEEPS_PHOTO_MSG;
/// Said while a scan runs with **Do not keep photos** turned on.
pub const SCAN_NO_PHOTO: &str = truth::SCAN_NO_PHOTO_MSG;
/// Opens the folder containing the kept room photo.
pub const SHOW_PHOTO: &str = truth::SHOW_PHOTO_LABEL;
/// Stops future scans from writing `camera.png` to the show's folder.
pub const DO_NOT_KEEP_PHOTOS: &str = truth::DO_NOT_KEEP_PHOTOS_LABEL;
/// Shown under [`DO_NOT_KEEP_PHOTOS`].
pub const DO_NOT_KEEP_COST: &str = truth::DO_NOT_KEEP_PHOTOS_COST;
/// Opens the one-step confirmation to delete kept room photos.
pub const DELETE_PHOTOS: &str = "Delete kept photos";
/// Said while nothing of it can leave the computer.
pub const STAYS: &str = truth::NOTHING_LEAVES_MSG;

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

/// Button label to return hands to the primary camera after soft handover.
pub const PUT_IT_BACK: &str = "Put it back";
/// Button label to offer a fresh room scan outside live shows after camera handover.
pub const SCAN_AGAIN: &str = "Scan again";

fn handover_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-handover-pill")
}

fn handover_put_back_req_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-handover-put-back-req")
}

fn handover_rescan_req_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-handover-rescan-req")
}

/// Publishes the active soft-handover banner info (or clears it when `None`).
pub(crate) fn set_handover(ctx: &egui::Context, info: Option<HandoverPillInfo>) {
    ctx.data_mut(|d| match info {
        Some(i) => {
            d.insert_temp(handover_key(), i);
        }
        None => {
            d.remove::<HandoverPillInfo>(handover_key());
        }
    });
}

/// Takes a pending "Put it back" request from the handover banner.
pub(crate) fn take_handover_put_back(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let asked = d
            .get_temp::<bool>(handover_put_back_req_key())
            .unwrap_or(false);
        if asked {
            d.remove::<bool>(handover_put_back_req_key());
        }
        asked
    })
}

/// Takes a pending "Scan again" request from the handover banner.
pub(crate) fn take_handover_rescan(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let asked = d
            .get_temp::<bool>(handover_rescan_req_key())
            .unwrap_or(false);
        if asked {
            d.remove::<bool>(handover_rescan_req_key());
        }
        asked
    })
}

/// Renders a [`HandoverPillInfo`] banner and returns `(put_back_clicked, rescan_clicked)`.
///
/// Never offers `"Scan again"` while `live` is true.
pub fn handover_banner(ui: &mut egui::Ui, info: &HandoverPillInfo, live: bool) -> (bool, bool) {
    let color = if info.stay_dim {
        crate::theme::WARNING
    } else {
        crate::theme::TEXT
    };
    let line = ui.label(RichText::new(&info.text).color(color).small());
    let spoken = info.text.clone();
    ui.ctx().accesskit_node_builder(line.id, |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(spoken);
    });
    let mut put_back = false;
    let mut rescan = false;
    if info.offer_put_back || (info.offer_rescan && !live) {
        ui.horizontal_wrapped(|ui| {
            if info.offer_put_back && ui.small_button(PUT_IT_BACK).clicked() {
                put_back = true;
            }
            if info.offer_rescan && !live && ui.small_button(SCAN_AGAIN).clicked() {
                rescan = true;
            }
        });
    }
    (put_back, rescan)
}

fn truth_tracker_key() -> egui::Id {
    egui::Id::NULL.with("lumap-camera-truth-tracker")
}

fn build_pill_tracker(
    ctx: &egui::Context,
    camera_off: bool,
    filming: bool,
    scanning: bool,
    photo_state: &ScanPhotoState,
) -> truth::CameraPillView {
    let mut tracker = ctx
        .data(|d| d.get_temp::<CameraTruthTracker>(truth_tracker_key()))
        .unwrap_or_else(|| CameraTruthTracker::new(photo_state.keep_photos));
    tracker.set_keep_photos(photo_state.keep_photos);
    let kept_now = photo_state.paths.len();
    if tracker.kept_photos().count != kept_now {
        let mut fresh = CameraTruthTracker::new(photo_state.keep_photos);
        for _ in 0..kept_now {
            fresh.start_scan();
            fresh.finish_scan();
        }
        tracker = fresh;
    }
    if camera_off {
        tracker.set_camera_off(true);
    } else if filming {
        tracker.set_recording_video(true);
    } else if scanning {
        tracker.start_scan();
    } else if matches!(
        tracker.activity(),
        truth::CameraActivity::Off
            | truth::CameraActivity::RecordingVideo
            | truth::CameraActivity::Scanning { .. }
    ) {
        tracker.finish_scan();
        tracker.set_recording_video(false);
        tracker.set_camera_off(false);
    }
    let view = tracker.pill_view();
    ctx.data_mut(|d| d.insert_temp(truth_tracker_key(), tracker));
    view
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
    let handover = ui
        .ctx()
        .data(|d| d.get_temp::<HandoverPillInfo>(handover_key()));
    let Some(label) = label(state).or_else(|| handover.as_ref().map(|_| "Camera moved".into()))
    else {
        state.camera_use.open = false;
        return;
    };
    let tone = if handover.as_ref().is_some_and(|h| h.stay_dim) {
        PillTone::Warning
    } else if state.camera_use.on.is_empty() {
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

#[allow(
    clippy::too_many_lines,
    reason = "renders the full camera popover list in one layout pass"
)]
fn list(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions, live: bool) {
    if let Some(info) = ui
        .ctx()
        .data(|d| d.get_temp::<HandoverPillInfo>(handover_key()))
    {
        let (put_back, rescan) = handover_banner(ui, &info, live);
        if put_back {
            ui.ctx()
                .data_mut(|d| d.insert_temp(handover_put_back_req_key(), true));
        }
        if rescan {
            ui.ctx()
                .data_mut(|d| d.insert_temp(handover_rescan_req_key(), true));
        }
        ui.add_space(4.0);
    }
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
    let pill_view = build_pill_tracker(
        ui.ctx(),
        view.on.is_empty(),
        view.filming,
        scanning,
        &photo_state,
    );
    let has_scan_photo_line = !view.filming && (scanning || !photo_state.paths.is_empty());
    if view.on.is_empty() {
        ui.label("lumap uses no camera until you turn it on again.");
        if !photo_state.paths.is_empty() {
            ui.add_space(4.0);
            scan_photo_controls(
                ui,
                scanning,
                &photo_state,
                pill_view.announce_for_screen_reader,
            );
        }
    } else {
        ui.add_space(4.0);
        if view.filming {
            ui.label(
                RichText::new("The film is kept on this computer.").color(crate::theme::WARNING),
            );
        } else if has_scan_photo_line {
            scan_photo_controls(
                ui,
                scanning,
                &photo_state,
                pill_view.announce_for_screen_reader,
            );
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

fn scan_photo_controls(
    ui: &mut egui::Ui,
    scanning: bool,
    photo_state: &ScanPhotoState,
    announce: bool,
) {
    let headline = if scanning && !photo_state.keep_photos {
        SCAN_NO_PHOTO
    } else {
        SCAN_KEEPS_PHOTO
    };
    let line = ui.label(headline);
    if announce {
        let spoken = headline.to_owned();
        ui.ctx().accesskit_node_builder(line.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_label(spoken);
        });
    }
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
            let mut kept = KeptPhotosState::new("this show's folder");
            for _ in 0..photo_state.paths.len() {
                kept.record_photo();
            }
            if let Some(prompt) = kept.delete_prompt() {
                ui.label(RichText::new(prompt).color(crate::theme::WARNING).small());
            }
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
