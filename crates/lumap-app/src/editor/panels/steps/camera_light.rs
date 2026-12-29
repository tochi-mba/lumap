//! One light for each camera: its pill, the one sentence under it and the one button that
//! helps, drawn the same wherever a camera is mentioned. What they say comes from the hub's
//! [`Health`], so nothing here reads an error's letters.

use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_sources::camera_hub::health::{
    NIGHT_VISION_BADGE, NIGHT_VISION_BORROW_COLOUR_NOTICE, NIGHT_VISION_DARK_JOB_HINT,
    NIGHT_VISION_HOVER, NIGHT_VISION_SCAN_HINT,
};
use lumap_sources::camera_hub::{CameraHub, CameraStatus, Health, Reason};
use lumap_sources::live_input::camera::actioncam::{self, Life, ACTIONCAM_COST};
use lumap_sources::live_input::camera::CameraStream;

/// The pill's tone for `reason`.
pub const fn tone(reason: Reason) -> PillTone {
    match reason {
        Reason::Good => PillTone::Signal,
        Reason::Starting
        | Reason::OutOfReach
        | Reason::WaitingForYou
        | Reason::WantsPassword
        | Reason::PasswordNotGiven => PillTone::Warning,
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

/// Crisp text badge shown when a camera sees in monochrome infrared Night Vision.
pub fn night_vision_pill(ui: &mut egui::Ui, active: bool) {
    if !active {
        return;
    }
    crate::theme::pill_tone(ui, NIGHT_VISION_BADGE, PillTone::Info)
        .on_hover_text(NIGHT_VISION_HOVER);
}

/// Gentle warning shown for colour-sampling jobs when only a Night vision camera is active.
pub fn night_vision_borrow_colour_notice(ui: &mut egui::Ui, ir_active: bool) {
    if !ir_active {
        return;
    }
    ui.add(
        egui::Label::new(
            RichText::new(NIGHT_VISION_BORROW_COLOUR_NOTICE)
                .color(crate::theme::WARNING)
                .small(),
        )
        .wrap(),
    );
}

/// One-line hint shown during visible scans when a camera's IR night light may wash out stripes.
pub fn night_vision_scan_hint(ui: &mut egui::Ui, ir_active: bool) {
    if !ir_active {
        return;
    }
    ui.add(
        egui::Label::new(
            RichText::new(NIGHT_VISION_SCAN_HINT)
                .color(crate::theme::WARNING)
                .small(),
        )
        .wrap(),
    );
}

/// Plain-English note shown for dark-room presence and beam-dimming camera jobs.
pub fn night_vision_dark_job_hint(ui: &mut egui::Ui, ir_active: bool) {
    if !ir_active {
        return;
    }
    ui.label(RichText::new(NIGHT_VISION_DARK_JOB_HINT).weak().small());
}

/// True when `slot` is effectively in IR Night Vision mode (`On`, `Off`, or `Auto` from health).
#[must_use]
pub fn slot_ir_active(slot: &lumap_core::project::CameraSlot) -> bool {
    use lumap_core::project::NightVisionMode;
    match slot.night_vision {
        NightVisionMode::On => true,
        NightVisionMode::Off => false,
        NightVisionMode::Auto => {
            lumap_sources::camera_hub::health::ir_night_vision(&slot.hub_key())
        }
    }
}

/// True when the camera opened by `key` is effectively in IR Night Vision mode, respecting any
/// configured slot override before falling back to live auto-detection.
#[must_use]
pub fn key_ir_active(camera: &lumap_core::project::CameraSetup, key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    camera
        .views
        .iter()
        .find(|s| s.hub_key() == key)
        .map_or_else(
            || lumap_sources::camera_hub::health::ir_night_vision(key),
            slot_ir_active,
        )
}

/// Selector for a camera slot's Night vision detection mode (`Find out by itself`, `On`, `Off`).
pub fn night_vision_selector(
    ui: &mut egui::Ui,
    editor: &mut crate::editor::Editor,
    slot: &lumap_core::project::CameraSlot,
) {
    use lumap_core::project::NightVisionMode;
    let mut mode = slot.night_vision;
    let key = slot.hub_key();
    let sid = slot.id.clone();
    ui.horizontal_wrapped(|ui| {
        let combo = egui::ComboBox::from_id_salt(("lumap-camera-night-vision", &slot.id))
            .selected_text(mode.label())
            .show_ui(ui, |ui| {
                for choice in NightVisionMode::ALL {
                    ui.selectable_value(&mut mode, choice, choice.label());
                }
            });
        let name = format!("Night vision for {}", slot.id);
        combo
            .response
            .widget_info(move || egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
        ui.label("Night vision").on_hover_text(NIGHT_VISION_HOVER);
    });
    if mode != slot.night_vision {
        match mode {
            NightVisionMode::On => {
                lumap_sources::camera_hub::health::set_ir_night_vision(&key, true);
            }
            NightVisionMode::Off => {
                lumap_sources::camera_hub::health::set_ir_night_vision(&key, false);
            }
            NightVisionMode::Auto => lumap_sources::camera_hub::health::clear_ir_night_vision(&key),
        }
        editor.edit(move |p| {
            if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                v.night_vision = mode;
            }
        });
    }
}

/// Under a camera in trouble: what it means, and the button that opens it again where that
/// helps. Nothing for one that is well.
pub fn trouble(ui: &mut egui::Ui, hub: &mut CameraHub, key: &str, id: &str) {
    let health = hub.health(key);
    if !health.reason.is_trouble() {
        return;
    }
    let msg = if lumap_sources::live_input::camera::is_netcam_key(key) {
        if health.reason == Reason::Other && !health.detail.is_empty() {
            format!(
                "{}. Check the camera is powered on and on the same network.",
                health.detail.trim_end_matches('.')
            )
        } else if matches!(
            health.reason,
            Reason::NoAnswer
                | Reason::Stopped
                | Reason::Quiet
                | Reason::WillNotStart
                | Reason::Other
        ) {
            "Check the camera is powered on and on the same network.".to_string()
        } else {
            health.say()
        }
    } else {
        health.say()
    };
    ui.add(egui::Label::new(RichText::new(msg).small()).wrap());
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
    hub.ask_for_its_password_again(key);
    hub.restart(key);
    hub.close_device(key);
}

/// A small button that shows `text` and is called `name` by a screen reader. A card's title
/// says whose button it is, so the text need not; the name does.
pub fn named_button(ui: &mut egui::Ui, text: &str, name: &str) -> egui::Response {
    let response = ui.small_button(text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

/// What the button that shows a camera's picture says, off and on.
pub const LOOK: [&str; 2] = ["Look through it", "Stop looking"];

/// The button that shows and hides a camera's picture. It has a frame in both states and says
/// what a press does; `names` is what it is called, off and on.
pub fn look_button(ui: &mut egui::Ui, on: bool, names: [&str; 2]) -> egui::Response {
    let response = ui.add(egui::Button::new(LOOK[usize::from(on)]).selected(on));
    let name = names[usize::from(on)];
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    response.on_hover_text(if on {
        "Puts this camera's picture away"
    } else {
        "Shows this camera's picture here, to aim it"
    })
}

/// What is asked before an action camera is made to give the one picture it has.
pub const USE_ITS_PICTURE: &str = "Use this camera's one picture now?";

/// Whether the action camera opened by `key` still has its one picture to give, and nothing is
/// asking for it.
pub fn unasked(hub: &CameraHub, key: &str) -> bool {
    key.starts_with("actioncam://")
        && hub.status_for(key) == CameraStatus::Off
        && actioncam::life(key) == Life::NotAsked
}

/// Asks once, where the button was `pressed`, before an action camera's one picture is used.
/// True when the press, or the yes after it, is to be carried out. It is not asked again until
/// the camera has been switched off and on. `place` keeps the question of one card out of
/// another.
pub fn may_start(
    ui: &mut egui::Ui,
    hub: &CameraHub,
    (place, key, name): (&str, &str, &str),
    pressed: bool,
) -> bool {
    let agreed = egui::Id::NULL.with(("lumap-one-picture-agreed", key));
    let asking = egui::Id::NULL.with(("lumap-one-picture-asking", place, key));
    // Something else in lumap (a scan, the camera finder) is asking it for its picture now, and
    // its card says so: a press waits for that rather than ask the camera a second time.
    if hub.status_for(key) == CameraStatus::Off && actioncam::life(key) == Life::Opening {
        ui.data_mut(|d| d.remove::<bool>(asking));
        return false;
    }
    // One that has given its picture may have had its battery out since: lumap only learns
    // that by asking, so that press is asked about like the first.
    let ended = matches!(actioncam::life(key), Life::Ended(_));
    if ended {
        ui.data_mut(|d| d.remove::<bool>(agreed));
    }
    let idle = hub.status_for(key) == CameraStatus::Off;
    let has = |ui: &egui::Ui, id| ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if !(unasked(hub, key) || (ended && idle)) || has(ui, agreed) {
        ui.data_mut(|d| d.remove::<bool>(asking));
        return pressed;
    }
    if pressed {
        ui.data_mut(|d| d.insert_temp(asking, true));
    } else if !has(ui, asking) {
        return false;
    }
    ui.label(RichText::new(USE_ITS_PICTURE).color(crate::theme::WARNING));
    let yes = named_button(ui, "Use it now", &format!("Use the picture of {name} now"))
        .on_hover_text(ACTIONCAM_COST)
        .clicked();
    let no = named_button(ui, "Not now", &format!("Keep the picture of {name}")).clicked();
    if yes {
        ui.data_mut(|d| d.insert_temp(agreed, true));
    }
    if yes || no {
        ui.data_mut(|d| d.remove::<bool>(asking));
    }
    yes
}

/// What stands over the picture of a camera that is not showing the room now, or `None` while
/// its picture is live. `id` is the picture's own; `now` is the interface's clock in seconds.
pub fn not_live(
    ui: &egui::Ui,
    id: egui::Id,
    stream: &dyn CameraStream,
    reason: Reason,
    now: f64,
) -> Option<String> {
    let id = id.with("last-picture");
    let seen = stream.frames_seen();
    let trouble = reason.is_trouble();
    let known = ui.data(|d| d.get_temp::<(u64, f64)>(id));
    if !trouble && seen > 0 && known.is_none_or(|(had, _)| had != seen) {
        ui.data_mut(|d| d.insert_temp(id, (seen, now)));
        return None;
    }
    (trouble || seen == 0).then(|| {
        if reason == Reason::Frozen {
            "Not live: the picture is frozen".into()
        } else {
            known.map_or_else(
                || "Last picture".into(),
                |(_, at)| format!("Last picture, {}", ago(now - at)),
            )
        }
    })
}

fn ago(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s {
        0..60 => format!("{s} s ago"),
        60..3600 => format!("{} min ago", s / 60),
        _ => format!("{} h ago", s / 3600),
    }
}

/// Paints a camera's picture into `rect`: as it is while it is live, else dimmed with
/// `not_live` written over it. `name` is what the picture is called.
pub fn paint(
    ui: &egui::Ui,
    (rect, response): (egui::Rect, &egui::Response),
    picture: egui::TextureId,
    not_live: Option<&str>,
    name: &str,
) {
    let tint = if not_live.is_some() {
        egui::Color32::from_gray(70)
    } else {
        egui::Color32::WHITE
    };
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(picture, rect, whole, tint);
    let mut called = name.to_string();
    if let Some(words) = not_live {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let width = (rect.width() - 12.0).max(1.0);
        let text = ui
            .painter()
            .layout(words.to_string(), font, crate::theme::TEXT, width);
        let at = rect.center() - text.size() / 2.0;
        ui.painter().galley(at, text, crate::theme::TEXT);
        called = format!("{name}, not live. {words}");
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &called));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_last_picture_says_how_old_it_is() {
        assert_eq!(ago(-1.0), "0 s ago");
        assert_eq!(ago(59.9), "59 s ago");
        assert_eq!(ago(125.0), "2 min ago");
        assert_eq!(ago(7300.0), "2 h ago");
    }

    #[test]
    fn slot_and_key_ir_active_respect_explicit_overrides() {
        use lumap_core::project::{
            CameraKind, CameraRole, CameraSetup, CameraSlot, NightVisionMode,
        };
        use lumap_sources::camera_hub::health::{clear_ir_night_vision, set_ir_night_vision};

        let key = "test-slot-ir-override-cam";
        clear_ir_night_vision(key);
        let slot = |night_vision| CameraSlot {
            id: "s".into(),
            name: "S".into(),
            kind: CameraKind::Device { device: key.into() },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision,
        };
        assert!(!slot_ir_active(&slot(NightVisionMode::Auto)));
        assert!(slot_ir_active(&slot(NightVisionMode::On)));
        assert!(!slot_ir_active(&slot(NightVisionMode::Off)));

        set_ir_night_vision(key, true);
        assert!(slot_ir_active(&slot(NightVisionMode::Auto)));
        assert!(!slot_ir_active(&slot(NightVisionMode::Off)));
        let mut setup = CameraSetup::default();
        assert!(!key_ir_active(&setup, ""));
        assert!(key_ir_active(&setup, key));
        setup.views.push(slot(NightVisionMode::Off));
        assert!(!key_ir_active(&setup, key));
        clear_ir_night_vision(key);
    }
}
