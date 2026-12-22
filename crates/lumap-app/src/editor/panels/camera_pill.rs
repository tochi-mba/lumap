//! The mark "Camera on" in the top bar and over a live show: that lumap uses a camera, what
//! for, whether anything of it is kept or sent on, and one button that turns it off.

use super::shell::Workspace;
use super::{Actions, PanelState};
use crate::theme::{interactive_pill, PillTone};
use eframe::egui::{self, RichText};
use lumap_sources::camera_hub::User;

/// Turns every camera off, until it is turned on again.
pub const TURN_OFF: &str = "Turn the camera off";
/// Lets lumap use the cameras again.
pub const TURN_ON: &str = "Turn the camera on again";
/// Shows a small dot on every projector while a camera is on.
pub const DOT: &str = "Show a small dot on the wall while it is on";
/// Said while no film is being made and nothing else keeps what the camera sees.
pub const NOT_RECORDED: &str = "Nothing is recorded.";
/// Said while nothing of it can leave the computer.
pub const STAYS: &str = "Nothing leaves this computer.";

/// The one name of the switch, wherever it stands: what a press on it does.
#[must_use]
pub const fn switch_label(off: bool) -> &'static str {
    if off {
        TURN_ON
    } else {
        TURN_OFF
    }
}

/// The switch itself. True when it was pressed.
pub fn switch(ui: &mut egui::Ui, off: bool, actions: &mut Actions) -> bool {
    let hint = if off {
        "Whatever needs the camera starts it again"
    } else {
        "Everything lets go of every camera, so another app can use it, and a film ends. It stays \
         off until you turn it on again"
    };
    let pressed = ui.button(switch_label(off)).on_hover_text(hint).clicked();
    if pressed {
        actions.camera_busy_toggle = true;
    }
    pressed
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
    if view.on.is_empty() {
        ui.label("lumap uses no camera until you turn it on again.");
    } else {
        ui.add_space(4.0);
        if view.filming {
            ui.label(
                RichText::new("The film is kept on this computer.").color(crate::theme::WARNING),
            );
        }
        for words in &view.keeps {
            ui.label(RichText::new(words).color(crate::theme::WARNING));
        }
        if !view.filming && view.keeps.is_empty() {
            ui.label(NOT_RECORDED);
        }
        if let Some(words) = &view.kept {
            ui.label(words);
        }
        for words in &view.leaves {
            ui.label(RichText::new(*words).color(crate::theme::WARNING));
        }
        if view.leaves.is_empty() {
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
    switch(ui, state.camera_busy, actions);
}
