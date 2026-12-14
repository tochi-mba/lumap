//! Room presence on the Ambient card: wake on camera motion, rest, go dark, greet whoever
//! walks in; and the manual override's line under the room switch, with Resume Auto.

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
    let (text, tone) = if editor.presence.seeing {
        let state = editor.presence_state();
        let tone = match state {
            PresenceState::Active | PresenceState::Greeting => PillTone::Signal,
            PresenceState::Resting | PresenceState::Dark => PillTone::Neutral,
        };
        (format!("Presence: {}", state.label()), tone)
    } else {
        ("Presence: Manual only".to_string(), PillTone::Neutral)
    };
    crate::theme::pill_tone(ui, &text, tone);
}

/// The Presence section: its switch and badge, and once on, its timings and thresholds.
pub(super) fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, "Presence");
    let cfg = editor.project.ambient.presence.clone();
    ui.horizontal_wrapped(|ui| {
        let mut on = cfg.enabled;
        if ui
            .checkbox(&mut on, "Wake on camera motion")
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
                     Pick a camera in Setup.",
                )
                .weak()
                .small(),
            )
            .wrap(),
        );
    }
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
}

/// One setting: what it is called, its value shown times `scale`, and how it is stored.
struct Setting {
    label: &'static str,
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
            value: cfg.rest_after_secs,
            range: 5.0..=3600.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.rest_after_secs = v,
        },
        Setting {
            label: "Dark after quiet",
            value: cfg.dark_after_secs / 60.0,
            range: 1.0..=1440.0,
            scale: 1.0,
            suffix: " min",
            set: |c, v| c.dark_after_secs = v * 60.0,
        },
        Setting {
            label: "Resting brightness",
            value: cfg.rest_level,
            range: 5.0..=90.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.rest_level = v,
        },
        Setting {
            label: "Greeting pulse",
            value: cfg.greet_secs,
            range: 0.5..=15.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.greet_secs = v,
        },
        Setting {
            label: "Presence fade",
            value: cfg.fade_secs,
            range: 0.1..=60.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.fade_secs = v,
        },
        Setting {
            label: "Wake threshold",
            value: cfg.motion_threshold,
            range: 0.5..=50.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.motion_threshold = v,
        },
        Setting {
            label: "Stay threshold",
            value: cfg.stay_threshold,
            range: 0.0..=50.0,
            scale: 100.0,
            suffix: " %",
            set: |c, v| c.stay_threshold = v,
        },
        Setting {
            label: "Wake after motion for",
            value: cfg.wake_secs,
            range: 0.0..=10.0,
            scale: 1.0,
            suffix: " s",
            set: |c, v| c.wake_secs = v,
        },
        Setting {
            label: "Override ends after empty",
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
    let label = ui.label(s.label);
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
        .labelled_by(label.id);
    if r.changed() {
        let (set, value) = (s.set, shown / s.scale);
        editor.ambient_settings_live(false, |a| set(&mut a.presence, value));
    }
    if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
        editor.commit();
        editor.keep_room_ambient();
    }
}
