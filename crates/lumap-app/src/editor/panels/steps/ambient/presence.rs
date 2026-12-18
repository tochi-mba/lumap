//! Room presence on the Ambient card: wake on camera motion, rest, go dark, greet whoever
//! walks in; and the manual override's line under the room switch, with Resume Auto.

use crate::editor::state::ambient_presence::PresenceSensitivity;
use crate::editor::Editor;
use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_core::presence::{PresenceConfig, PresenceState};
use std::ops::RangeInclusive;

/// The override's line under the room switch while the room is taken over by hand, and the
/// button that hands it back.
pub(super) fn override_line(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(line) = editor.takeover_line() else {
        return;
    };
    let detail = line
        .strip_prefix("Manual override active -- ")
        .unwrap_or(&line)
        .to_string();
    let mut resume = false;
    ui.horizontal_wrapped(|ui| {
        crate::theme::pill_tone(ui, "Manual override active", PillTone::Warning);
        resume = ui
            .button("Resume Auto")
            .on_hover_text(
                "Hand the room back to presence, the clock and the rules: the switch goes \
                 back to Auto Between Shows.",
            )
            .clicked();
    });
    ui.add(egui::Label::new(RichText::new(detail).weak().small()).wrap());
    if resume {
        editor.resume_auto();
    }
}

/// The badge: what presence says about the room now.
fn badge(ui: &mut egui::Ui, editor: &Editor) {
    let (text, tone, tip) = if editor.presence.cannot_see {
        (
            "Presence: Cannot see".to_string(),
            PillTone::Warning,
            Some(
                "Camera view is too dark or unavailable to judge presence; holding the last state.",
            ),
        )
    } else if editor.presence.seeing {
        let state = editor.presence_state();
        let tone = match state {
            PresenceState::Active | PresenceState::Greeting => PillTone::Signal,
            PresenceState::Resting | PresenceState::Dark => PillTone::Neutral,
        };
        (format!("Presence: {}", state.label()), tone, None)
    } else {
        ("Presence: Manual only".to_string(), PillTone::Neutral, None)
    };
    let resp = crate::theme::pill_tone(ui, &text, tone);
    if let Some(tip) = tip {
        resp.on_hover_text(tip);
    }
    if editor.presence.seeing_someone {
        crate::theme::pill_tone(ui, "I see someone", PillTone::Signal).on_hover_text(
            "Movement, a hand, a controller, or the phone remote shows somebody is here.",
        );
    }
}

/// The Presence card: compact single-row toggle when off; badge and sensitivity when on.
pub(super) fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.ambient.presence.clone();
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let mut on = cfg.enabled;
            if crate::theme::toggle(ui, &mut on, "Wake on camera motion")
                .on_hover_text(
                    "Watch the camera for people: full while someone is there, a greeting when \
                     someone walks in, a dim clock-only rest when it is quiet, dark when it stays \
                     empty. A change by hand pauses it until Resume Auto.",
                )
                .changed()
            {
                editor.ambient_settings(|a| a.presence.enabled = on);
                editor.keep_room_ambient();
            }
            if cfg.enabled {
                badge(ui, editor);
            }
        });
        if !cfg.enabled {
            return;
        }
        if !editor.presence.seeing {
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "No camera picture: presence decides nothing and the room is run by hand. \
                         Pick a camera in Rig.",
                    )
                    .weak()
                    .small(),
                )
                .wrap(),
            );
        }
        let current_preset = editor.presence_sensitivity();
        ui.horizontal_wrapped(|ui| {
            ui.label("Sensitivity");
            for preset in [
                PresenceSensitivity::LessSensitive,
                PresenceSensitivity::Normal,
                PresenceSensitivity::MoreSensitive,
            ] {
                let hint = match preset {
                    PresenceSensitivity::LessSensitive => {
                        "Ignores small flickers and pets; wakes only on clear movement."
                    }
                    PresenceSensitivity::Normal => "Balanced setting for most rooms.",
                    PresenceSensitivity::MoreSensitive => {
                        "Wakes on smaller gestures and subtle movement."
                    }
                };
                if crate::theme::choice(ui, current_preset == preset, preset.label())
                    .on_hover_text(hint)
                    .clicked()
                {
                    editor.set_presence_sensitivity(preset);
                    editor.commit();
                    editor.keep_room_ambient();
                }
            }
        });
        egui::CollapsingHeader::new("Presence fine tuning")
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("lumap-presence-settings")
                    .num_columns(2)
                    .spacing(egui::vec2(12.0, 4.0))
                    .show(ui, |ui| rows(ui, editor, &cfg));
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "OSC: /ambient/presence/<setting>, /ambient/resume, /ambient/override; the \
                             state is sent on /ambient/presence/state.",
                        )
                        .weak()
                        .small(),
                    )
                    .wrap(),
                );
            });
    });
}

/// One setting: what it is called, its value shown times `scale`, and how it is stored.
struct Setting {
    label: &'static str,
    hint: &'static str,
    value: f64,
    range: RangeInclusive<f64>,
    scale: f64,
    suffix: &'static str,
    set: fn(&mut PresenceConfig, f64),
}

fn rows(ui: &mut egui::Ui, editor: &mut Editor, cfg: &PresenceConfig) {
    let settings = [
        Setting {
            label: "Rest after quiet",
            hint: "Seconds without movement before dimming to Resting.",
            value: cfg.rest_after_secs,
            range: 5.0..=3600.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.rest_after_secs = v,
        },
        Setting {
            label: "Dark after quiet",
            hint: "Minutes without movement before fading the room dark.",
            value: cfg.dark_after_secs / 60.0,
            range: 1.0..=1440.0,
            scale: 1.0,
            suffix: " min",
            set: |c, v| c.dark_after_secs = v * 60.0,
        },
        Setting {
            label: "Resting brightness",
            hint: "How bright the clock and ambient scene stay while Resting.",
            value: cfg.rest_level,
            range: 5.0..=90.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.rest_level = v,
        },
        Setting {
            label: "Greeting pulse",
            hint: "Seconds the scene brightens to greet someone entering the room.",
            value: cfg.greet_secs,
            range: 0.5..=15.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.greet_secs = v,
        },
        Setting {
            label: "Presence fade",
            hint: "Fade time in seconds when changing between presence states.",
            value: cfg.fade_secs,
            range: 0.1..=60.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.fade_secs = v,
        },
        Setting {
            label: "Wake threshold",
            hint: "Share of the camera picture that must change to wake the room.",
            value: cfg.motion_threshold,
            range: 0.5..=50.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.motion_threshold = v,
        },
        Setting {
            label: "Stay threshold",
            hint: "Smaller movement share that keeps an already-awake room active.",
            value: cfg.stay_threshold,
            range: 0.0..=50.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.stay_threshold = v,
        },
        Setting {
            label: "Wake after motion for",
            hint: "Seconds of steady movement needed before waking a dark or resting room.",
            value: cfg.wake_secs,
            range: 0.0..=10.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.wake_secs = v,
        },
        Setting {
            label: "Override ends after empty",
            hint: "Minutes empty before a manual room change returns to Auto (0 keeps forever).",
            value: cfg.override_expiry_secs / 60.0,
            range: 0.0..=1440.0,
            scale: 1.0,
            suffix: " min",
            set: |c, v| c.override_expiry_secs = v * 60.0,
        },
    ];
    for s in settings {
        row(ui, editor, &s);
        ui.end_row();
    }
}

fn row(ui: &mut egui::Ui, editor: &mut Editor, s: &Setting) {
    let label = ui.label(s.label).on_hover_text(s.hint);
    let mut shown = s.value * s.scale;
    let span = s.range.end() - s.range.start();
    let r = ui
        .add(
            egui::DragValue::new(&mut shown)
                .range(s.range.clone())
                .speed((span / 300.0).max(0.01))
                .max_decimals(1)
                .suffix(s.suffix),
        )
        .labelled_by(label.id)
        .on_hover_text(s.hint);
    if r.changed() {
        let (set, value) = (s.set, shown / s.scale);
        editor.ambient_settings_live(false, |a| set(&mut a.presence, value));
    }
    if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
        editor.commit();
        editor.keep_room_ambient();
    }
}
