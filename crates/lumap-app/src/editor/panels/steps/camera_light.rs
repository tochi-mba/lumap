//! One light for each camera: its pill, the one sentence under it and the one button that
//! helps, drawn the same wherever a camera is mentioned. What they say comes from the hub's
//! [`Health`], so nothing here reads an error's letters.

use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_sources::camera_hub::{CameraHub, Health, Reason};

/// The pill's tone for `reason`.
pub const fn tone(reason: Reason) -> PillTone {
    match reason {
        Reason::Good => PillTone::Signal,
        Reason::Starting | Reason::OutOfReach => PillTone::Warning,
        Reason::Idle | Reason::Lent | Reason::CardInUse => PillTone::Neutral,
        _ => PillTone::Live,
    }
}

/// What hovering a light tells: the sentence, and every word it was found in.
pub fn more(health: &Health) -> String {
    let said = health.say();
    if health.detail.is_empty() || health.detail == said {
        said
    } else {
        format!("{said}\n{}", health.detail)
    }
}

/// The camera's pill.
pub fn pill(ui: &mut egui::Ui, health: &Health) {
    crate::theme::pill_tone(ui, health.reason.pill(), tone(health.reason))
        .on_hover_text(more(health));
}

/// Under a camera in trouble: what it means, and the button that opens it again where that
/// helps. Nothing for one that is well.
pub fn trouble(ui: &mut egui::Ui, hub: &mut CameraHub, key: &str, id: &str) {
    let health = hub.health(key);
    if !health.reason.is_trouble() {
        return;
    }
    ui.add(egui::Label::new(RichText::new(health.say()).small()).wrap());
    if health.reason.retry_helps()
        && ui
            .small_button(format!("Retry {id}"))
            .on_hover_text("Closes this camera and opens it again")
            .clicked()
    {
        again(hub, key);
    }
}

/// Closes the camera opened by `key` and opens it afresh at the next look. It is stopped first,
/// so a stream shared with camera content is not handed back as it was.
pub fn again(hub: &mut CameraHub, key: &str) {
    hub.restart(key);
    hub.close_device(key);
}
