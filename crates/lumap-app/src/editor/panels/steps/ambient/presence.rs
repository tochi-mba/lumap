//! Room presence on the Ambient card: wake on camera motion, rest, go dark, greet whoever
//! walks in; and the manual override's line under the room switch, with Resume Auto.

use crate::editor::state::ambient_presence::{PresenceSensitivity, TakeoverEnd};
use crate::editor::Editor;
use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_core::camera_gap_night::{presence_card_copy, CameraFeedState};
use lumap_core::presence::{PresenceConfig, PresenceState};
use std::ops::RangeInclusive;

/// The override's line under the room switch while the room is taken over by hand, with its
/// duration choices and Resume Auto.
pub(super) fn override_line(ui: &mut egui::Ui, editor: &mut Editor) {
    editor.hydrate_takeover();
    let Some(view) = editor.takeover_view() else {
        return;
    };
    let mut resume = false;
    let mut chosen_end = None;
    ui.horizontal_wrapped(|ui| {
        crate::theme::pill_tone(ui, "Manual override active", PillTone::Warning);
        ui.label(RichText::new(&view.yours).strong());
        resume = ui
            .button("Resume Auto")
            .on_hover_text(
                "Hand the room back to presence, the clock and the rules: the switch goes \
                 back to Auto Between Shows.",
            )
            .clicked();
    });
    ui.horizontal_wrapped(|ui| {
        let until_label = format!("Until {}", view.until_part);
        let until_hint = format!(
            "End this manual override when {} begins (skipping changes under 30 min away).",
            view.until_part
        );
        if crate::theme::choice(ui, view.end == TakeoverEnd::UntilNextPart, &until_label)
            .on_hover_text(until_hint)
            .clicked()
        {
            chosen_end = Some(TakeoverEnd::UntilNextPart);
        }
        if crate::theme::choice(ui, view.end == TakeoverEnd::ForTwoHours, "For 2 hours")
            .on_hover_text("Hold this manual change for 2 hours, then return to Auto.")
            .clicked()
        {
            chosen_end = Some(TakeoverEnd::ForTwoHours);
        }
        if crate::theme::choice(ui, view.end == TakeoverEnd::UntilISay, "Until I say")
            .on_hover_text(
                "Keep this manual override until you press Resume Auto (or the room stays empty \
                 while camera presence is watching).",
            )
            .clicked()
        {
            chosen_end = Some(TakeoverEnd::UntilISay);
        }
    });
    ui.add(egui::Label::new(RichText::new(&view.detail).weak().small()).wrap());
    if let Some(end) = chosen_end {
        editor.set_takeover_end(end);
    }
    if resume {
        editor.resume_auto();
    }
}

/// The badge: what presence says about the room now.
fn badge(ui: &mut egui::Ui, editor: &Editor) {
    let feed = editor.presence_feed_state(editor.sources.time());
    let copy = presence_card_copy(feed);
    let (text, tone, tip) = if editor.presence.cannot_see {
        (
            "Presence: Cannot see".to_string(),
            PillTone::Warning,
            Some(
                "Camera view is too dark or unavailable to judge presence; holding the last state."
                    .to_string(),
            ),
        )
    } else if editor.presence.seeing && !matches!(feed, CameraFeedState::Settling { .. }) {
        let state = editor.presence_state();
        let tone = match state {
            PresenceState::Active | PresenceState::Greeting => PillTone::Signal,
            PresenceState::Resting | PresenceState::Dark => PillTone::Neutral,
        };
        (format!("Presence: {}", state.label()), tone, None)
    } else if editor.presence_held_through_gap() || feed.is_held() {
        (
            format!("Presence: {} (held)", editor.presence_state().label()),
            PillTone::Warning,
            copy.hover_tooltip.clone().or_else(|| {
                Some("The camera's picture has stopped, so the room stays as it was.".to_string())
            }),
        )
    } else {
        (copy.primary.to_string(), PillTone::Neutral, None)
    };
    let resp = crate::theme::pill_tone(ui, &text, tone);
    if let Some(tip) = tip {
        resp.on_hover_text(tip);
    }
}

/// Live "Somebody at the controls" / "I see someone" pill on its own fixed-height row so
/// pointer or camera activity never wraps the header row above.
fn someone_pill(ui: &mut egui::Ui, editor: &Editor) {
    let slot_h = ui.text_style_height(&egui::TextStyle::Small) + 6.0;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), slot_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            if editor.presence.at_controls {
                let label = editor
                    .at_controls_line()
                    .unwrap_or(lumap_core::wake_dimmed::AT_CONTROLS_LINE);
                crate::theme::pill_tone(ui, label, PillTone::Signal).on_hover_text(
                    "A pointer or key event in lumap's window shows somebody is here.",
                );
            } else if editor.presence.seeing_someone {
                crate::theme::pill_tone(ui, "I see someone", PillTone::Signal).on_hover_text(
                    "Movement, a hand, a controller, or the phone remote shows somebody is here.",
                );
            }
        },
    );
}

/// The Presence card: compact single-row toggle when off; badge and sensitivity when on.
#[allow(
    clippy::too_many_lines,
    reason = "presence card toggle, badge, and sensitivity layout"
)]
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
                     empty. A change by hand pauses it until the next part of the day (or Resume Auto).",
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
        someone_pill(ui, editor);
        let now = editor.sources.time();
        let feed = editor.presence_feed_state(now);
        let gap_copy = presence_card_copy(feed);
        let held = editor.presence_held_line(now);
        let none = "No camera picture: presence decides nothing and the room is run by hand. \
                    Pick a camera in Rig.";
        if feed.is_held() {
            ui.add(egui::Label::new(RichText::new(gap_copy.primary).weak().small()).wrap());
            if let Some(follow_up) = gap_copy.follow_up {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Label::new(RichText::new(follow_up).weak().small()).wrap());
                    if gap_copy.show_camera_button
                        && ui
                            .small_button("Camera")
                            .on_hover_text("Open the Camera card in Rig")
                            .clicked()
                    {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(egui::Id::unique("lumap-open-camera-card"), true);
                        });
                        editor.status = "Open Rig: Camera card to check the camera.".into();
                    }
                });
            }
            if let Some(line) = held {
                ui.add(egui::Label::new(RichText::new(line).weak().small()).wrap());
            }
        } else if let Some(line) =
            held.or_else(|| (!editor.presence.seeing).then(|| none.to_string()))
        {
            ui.add(egui::Label::new(RichText::new(line).weak().small()).wrap());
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
                        "Ignores small flickers; wakes only on clear movement. A pet or a television \
                         can still count."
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
            hint: "Minutes empty before a manual room change returns to Auto early (0 skips empty-room early end).",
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::state::ambient::{Content, Put};
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::{day_part, demo_project};

    #[test]
    fn override_line_shows_yours_until_evening_and_three_choices() {
        let mut e = Editor::new(demo_project(), None);
        let surf = e.project.surfaces[0].id.clone();
        let src = e.project.sources[0].id.clone();
        e.ambient_put(Put {
            id: "evening".into(),
            hours: Some(Some(day_part("evening").unwrap().hours)),
            ..Put {
                id: String::new(),
                surface: surf,
                content: Content::Source(src),
                opacity: None,
                blend: None,
                hours: None,
                sound: None,
            }
        })
        .unwrap();
        e.ambient_settings(|a| a.enabled = true);
        e.fixed_clock_secs = Some(12.0 * 3600.0);
        e.tick_show(0.0);
        assert!(e.ambient_settings(|a| a.level = 0.5));

        let mut h = egui_kittest::Harness::new_ui(|ui| {
            override_line(ui, &mut e);
        });
        h.run();
        assert!(h.query_by_label("Manual override active").is_some());
        assert!(h.query_by_label("Yours until Evening").is_some());
        assert!(h.query_by_label("Until Evening").is_some());
        assert!(h.query_by_label("For 2 hours").is_some());
        assert!(h.query_by_label("Until I say").is_some());
        assert!(h.query_by_label("Resume Auto").is_some());

        h.get_by_label("For 2 hours").click();
        h.run();
        assert!(h.query_by_label("Yours for 2 hours").is_some());

        h.get_by_label("Until I say").click();
        h.run();
        assert!(h.query_by_label("Yours until I say").is_some());

        h.get_by_label("Until Evening").click();
        h.run();
        assert!(h.query_by_label("Yours until Evening").is_some());
    }

    /// The card as it is drawn for `e` now.
    fn shows(e: &mut Editor, label: &str) -> bool {
        let mut h = egui_kittest::Harness::new_ui(|ui| card(ui, e));
        h.run();
        let found = h.query_by_label(label).is_some();
        drop(h);
        found
    }

    #[test]
    fn a_camera_whose_picture_stopped_says_when_somebody_was_last_seen_not_manual_only() {
        use crate::editor::state::ambient_presence::PresenceReading;
        use lumap_core::project::Piece;
        let mut p = demo_project();
        p.ambient.pieces = vec![Piece::new("art", &p.surfaces[0].id, &p.sources[0].id)];
        p.ambient.enabled = true;
        p.ambient.presence.enabled = true;
        let mut e = Editor::new(p, None);
        e.feed_presence(e.sources.time() - 250.0, None);
        assert!(shows(&mut e, "Presence: Manual only"));

        let somebody = Some(PresenceReading {
            motion: 0.5,
            at: Some([0.5, 0.5]),
        });
        e.feed_presence(e.sources.time() - 245.0, somebody);
        assert!(shows(&mut e, "Presence: Active"));
        e.feed_presence(e.sources.time() - 240.0, None);
        assert!(shows(&mut e, "Presence: Active (held)"));
        assert!(!shows(&mut e, "Presence: Manual only"));
        assert!(shows(
            &mut e,
            "Last seen 4 min ago. The camera's picture has stopped. Holding the room as it was."
        ));
    }

    #[test]
    fn presence_card_shows_somebody_at_the_controls_when_window_input_woke_it() {
        use crate::editor::state::ambient_presence::PresenceReading;
        use lumap_core::project::Piece;
        let mut p = demo_project();
        p.ambient.pieces = vec![Piece::new("art", &p.surfaces[0].id, &p.sources[0].id)];
        p.ambient.enabled = true;
        p.ambient.presence.enabled = true;
        p.ambient.presence.rest_after_secs = 10.0;
        let mut e = Editor::new(p, None);
        let nobody = Some(PresenceReading::default());
        e.feed_presence(0.0, nobody);
        e.feed_presence(15.0, nobody);
        assert_eq!(e.presence_state(), PresenceState::Resting);
        assert!(!shows(&mut e, "Somebody at the controls"));

        e.window_touched();
        e.feed_presence(15.5, nobody);
        assert!(shows(&mut e, "Somebody at the controls"));
        assert!(!shows(&mut e, "I see someone"));

        // Camera motion taking over switches back to "I see someone".
        e.feed_presence(
            16.0,
            Some(PresenceReading {
                motion: 0.5,
                at: Some([0.5, 0.5]),
            }),
        );
        assert!(!shows(&mut e, "Somebody at the controls"));
        assert!(shows(&mut e, "I see someone"));
    }

    #[test]
    fn presence_card_shows_waiting_words_during_gap_and_cable_hint_after_a_minute() {
        use crate::editor::state::ambient_presence::PresenceReading;
        use lumap_core::project::Piece;
        let mut p = demo_project();
        p.ambient.pieces = vec![Piece::new("art", &p.surfaces[0].id, &p.sources[0].id)];
        p.ambient.enabled = true;
        p.ambient.presence.enabled = true;
        let mut e = Editor::new(p, None);
        let now = e.sources.time();
        // Establish a live camera, then drop pictures for 10 s.
        e.feed_presence(
            now - 15.0,
            Some(PresenceReading {
                motion: 0.4,
                at: Some([0.5, 0.5]),
            }),
        );
        e.feed_presence(now - 10.0, None);
        assert!(shows(
            &mut e,
            "Waiting for the camera to come back. The room stays as it is."
        ));
        assert!(!shows(
            &mut e,
            "Still no picture. Check the camera's cable or Wi-Fi."
        ));
        assert!(!shows(&mut e, "Presence: Manual only"));

        // Extend the same gap past 60 s: cable/Wi-Fi guidance and Camera button appear.
        let mut p2 = demo_project();
        p2.ambient.pieces = vec![Piece::new("art", &p2.surfaces[0].id, &p2.sources[0].id)];
        p2.ambient.enabled = true;
        p2.ambient.presence.enabled = true;
        let mut e2 = Editor::new(p2, None);
        let now2 = e2.sources.time();
        e2.feed_presence(
            now2 - 80.0,
            Some(PresenceReading {
                motion: 0.4,
                at: Some([0.5, 0.5]),
            }),
        );
        e2.feed_presence(now2 - 75.0, None);
        assert!(shows(
            &mut e2,
            "Waiting for the camera to come back. The room stays as it is."
        ));
        assert!(shows(
            &mut e2,
            "Still no picture. Check the camera's cable or Wi-Fi."
        ));
        assert!(shows(&mut e2, "Camera"));
    }
}
