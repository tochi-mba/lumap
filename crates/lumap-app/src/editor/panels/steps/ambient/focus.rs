//! Focus / Do Not Disturb card on the Ambient workspace.
//!
//! Compact one-tap toggle and live status pill (`"Focus active"` / `"Room normal"`) with
//! progressive disclosure for freezing followers, muting companion voice and piece chimes,
//! and softening non-safety wall alerts into a calm corner indicator dot.

use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::focus_duration::{format_morning_hour, FocusChoice};

/// Live Focus / Do Not Disturb status pill text and whether it is lit.
#[must_use]
pub fn pill(editor: &Editor) -> (&'static str, bool) {
    if editor.is_focus_active() {
        ("Focus active", true)
    } else {
        ("Room normal", false)
    }
}

/// Compact Focus / Do Not Disturb card with progressive disclosure for sub-toggles.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.focus_config();
    let soft_dot = editor.focus_toast_indicator();

    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let mut enabled = cfg.enabled;
            if theme::toggle(ui, &mut enabled, "Focus / Do Not Disturb")
                .on_hover_text(
                    "Hold follower screens in place, silence automatic companion speech and piece \
                     chimes, and soften casual wall alerts while keeping safety warnings visible.",
                )
                .changed()
            {
                let _ = editor.set_focus_enabled(enabled);
            }

            let (status_text, active) = pill(editor);
            let tone = if active {
                PillTone::Info
            } else {
                PillTone::Neutral
            };
            theme::pill_tone(ui, status_text, tone).on_hover_text(
                "Shows whether Focus / Do Not Disturb is holding the room calm right now.",
            );

            if let Some(quiet) = editor.companion_quiet_status() {
                theme::pill_tone(ui, &quiet, PillTone::Neutral).on_hover_text(
                    "The companion was hushed and stays silent until this time or until called.",
                );
            } else if let Some(quiet) = editor.voice_quiet_words() {
                theme::pill_tone(ui, &quiet, PillTone::Neutral).on_hover_text(
                    "The companion answers in writing for now. Lift it for tonight, under Room, \
                     gives it its voice back.",
                );
            }
        });

        safety_sources_row(ui, editor, &cfg);

        if !cfg.enabled {
            ui.label(
                RichText::new(
                    "Freeze follower screens, silence companion speech and chimes, and soften wall alerts.",
                )
                .weak()
                .small(),
            );
            return;
        }

        ui.add_space(4.0);
        focus_duration_row(ui, editor, &cfg);
        ui.add_space(4.0);
        focus_options_row(ui, editor, &cfg);

        if let Some(dot) = soft_dot {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    4.0,
                    egui::Color32::from_rgba_unmultiplied(
                        dot.accent[0],
                        dot.accent[1],
                        dot.accent[2],
                        160,
                    ),
                );
                ui.label(
                    RichText::new(format!(
                        "Quiet corner dot ({}): {}",
                        dot.count, dot.summary
                    ))
                    .weak()
                    .small(),
                );
                let clear_btn = theme::named(
                    ui.add(
                        egui::Button::new("Clear")
                            .small()
                            .min_size(egui::vec2(18.0, 20.0)),
                    )
                    .on_hover_text("Dismiss the quiet corner alert dot."),
                    "Clear quiet alert",
                );
                if clear_btn.clicked() {
                    editor.clear_focus_toast_indicator();
                }
            });
        }
    });
}

/// Adds or removes `name` (case-insensitively) from the safety alert source list.
fn toggle_safety_source(list: &[String], name: &str, on: bool) -> Vec<String> {
    let mut next: Vec<String> = list
        .iter()
        .filter(|have| !have.eq_ignore_ascii_case(name))
        .cloned()
        .collect();
    if on {
        next.push(name.to_string());
    }
    next
}

/// Where safety alerts come from: the only notifications that break through Focus and *Keep
/// personal on phone*. What a notification says never counts.
fn safety_sources_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &lumap_core::focus::FocusConfig,
) {
    let id = ui.make_persistent_id("focus-safety-sources");
    let mut draft = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| cfg.safety_sources.join(", "));
    let before = draft.clone();
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Safety alert sources");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut draft)
                    .hint_text("Smoke alarm, Doorbell")
                    .desired_width(220.0),
            )
            .labelled_by(label.id)
            .on_hover_text(
                "The apps or topics your smoke alarm, carbon monoxide sensor or doorbell send \
                 under, separated by commas. Only these reach the wall during Focus or with Keep \
                 personal on phone on; the words in a notification never count. The list is kept \
                 on this computer, for every show, and is never in a show you send.",
            );
        // The lab, or a phone that has the pointer, may not say what counts as a safety alert, as
        // it may not answer about one.
        if field.changed() {
            if crate::editor::web_page_ui::refuse_all_but_a_person(ui.ctx()) {
                // Nor leave words there for a person's next key to keep.
                draft.clone_from(&before);
            } else {
                let sources = lumap_core::focus::FocusConfig::parse_safety_sources(&draft);
                editor.type_safety_sources(sources);
            }
        }
        if field.lost_focus() {
            editor.keep_typed_safety_sources();
        }
        if field.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, draft));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
    let known = editor.known_safety_source_names();
    if !known.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for name in known {
                let mut ticked = cfg.is_safety_source(&name);
                let box_resp = ui.checkbox(&mut ticked, &name).on_hover_text(
                    "Allow notifications from this source through Focus and Keep personal on phone. \
                     Saved on this computer only.",
                );
                if box_resp.changed()
                    && !crate::editor::web_page_ui::refuse_all_but_a_person(ui.ctx())
                {
                    let next = toggle_safety_source(&cfg.safety_sources, &name, ticked);
                    let _ = editor.set_safety_sources(&next);
                    ui.data_mut(|d| d.remove::<String>(id));
                }
            }
        });
        ui.label(
            RichText::new(
                "Tick a name lumap has already heard, or type one above. Nothing is ticked by itself.",
            )
            .weak()
            .small(),
        );
    }
}

fn focus_duration_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &lumap_core::focus::FocusConfig,
) {
    let quiet = editor.quiet_hours();
    let morning = format_morning_hour(&quiet);
    let current = cfg
        .effective_choice()
        .unwrap_or(FocusChoice::UntilTurnedOff);
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("How long");
        for choice in FocusChoice::ALL {
            let hint = match choice {
                FocusChoice::ForAnHour => "Turn Focus off by itself after one hour.".to_string(),
                FocusChoice::UntilMorning => {
                    format!("Turn Focus off by itself at {morning} (end of quiet hours).")
                }
                FocusChoice::UntilTurnedOff => {
                    "Keep Focus active until you switch it off yourself.".to_string()
                }
            };
            if theme::choice(ui, current == choice, choice.label())
                .on_hover_text(hint)
                .clicked()
            {
                picked = Some(choice);
            }
        }
    });
    let status = editor.focus_status_line();
    let line = if current == FocusChoice::UntilMorning {
        status
    } else {
        format!("{status}. Until morning ends at {morning}.")
    };
    ui.label(RichText::new(line).weak().small());
    if let Some(choice) = picked {
        let _ = editor.turn_on_focus_for(choice);
    }
}

fn focus_options_row(ui: &mut egui::Ui, editor: &mut Editor, cfg: &lumap_core::focus::FocusConfig) {
    ui.horizontal_wrapped(|ui| {
        let mut freeze = cfg.freeze_followers;
        if theme::toggle(ui, &mut freeze, "Freeze follower screens")
            .on_hover_text(
                "Pause non-pinned follower wall switches while still keeping zone tracking ready \
                 for when Focus turns off.",
            )
            .changed()
        {
            editor.edit_focus("Toggle freeze followers in Focus", |c| {
                c.freeze_followers = freeze;
            });
        }

        let mut mute_voice = cfg.mute_companion_voice;
        if theme::toggle(ui, &mut mute_voice, "Mute companion voice")
            .on_hover_text("Silence automatic companion spoken replies while Focus is on.")
            .changed()
        {
            editor.edit_focus("Toggle mute companion voice in Focus", |c| {
                c.mute_companion_voice = mute_voice;
            });
        }

        let mut mute_chimes = cfg.mute_piece_chimes;
        if theme::toggle(ui, &mut mute_chimes, "Mute piece chimes")
            .on_hover_text("Silence ambient clock chimes and sound cues while Focus is on.")
            .changed()
        {
            editor.edit_focus("Toggle mute piece chimes in Focus", |c| {
                c.mute_piece_chimes = mute_chimes;
            });
        }

        let mut soften = cfg.soften_wall_toasts;
        if theme::toggle(ui, &mut soften, "Soften wall alerts")
            .on_hover_text(
                "Downgrade casual wall banners into a calm corner dot; critical safety alerts \
                 still show normally.",
            )
            .changed()
        {
            editor.edit_focus("Toggle soften wall alerts in Focus", |c| {
                c.soften_wall_toasts = soften;
            });
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::state::notify::WallToastOutcome;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;
    use std::time::Instant;

    #[test]
    fn focus_card_toggles_progressive_disclosure_and_sub_toggles_with_unique_names() {
        let computer = tempfile::tempdir().unwrap();
        let mut ed = Editor::new(demo_project(), None);
        ed.use_this_computer_in(computer.path());
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 280.0))
            .build_ui_state(
                |ui, editor: &mut Editor| {
                    card(ui, editor);
                },
                ed,
            );
        theme::apply(&h.ctx);
        h.run_steps(3);

        // Off by default: "Room normal" pill visible, sub-toggles hidden.
        assert!(h.query_by_label("Focus / Do Not Disturb").is_some());
        assert!(h.query_by_label("Room normal").is_some());
        assert!(h.query_by_label("Focus active").is_none());
        assert!(h.query_by_label("Freeze follower screens").is_none());

        // Turn Focus on: pill flips to "Focus active" and all 4 sub-toggles appear.
        h.get_by_label("Focus / Do Not Disturb").click();
        h.run_steps(3);
        assert!(h.state().is_focus_active());
        assert!(h.query_by_label("Focus active").is_some());
        for name in [
            "Freeze follower screens",
            "Mute companion voice",
            "Mute piece chimes",
            "Soften wall alerts",
        ] {
            assert!(h.query_by_label(name).is_some(), "missing {name}");
        }

        // Sub-toggle updates FocusConfig cleanly.
        h.get_by_label("Mute companion voice").click();
        h.run_steps(3);
        assert!(!h.state().focus_config().mute_companion_voice);
        assert!(h.state().focus_config().freeze_followers);

        // Softened toast dot shows and can be cleared via "Clear quiet alert".
        let now = Instant::now();
        assert_eq!(
            h.state_mut()
                .dispatch_wall_toast("mail", "Dinner ready", [120, 200, 140], 2000, now),
            WallToastOutcome::CornerDot
        );
        h.run_steps(3);
        assert!(h.query_by_label("Clear quiet alert").is_some());
        h.get_by_label("Clear quiet alert").click();
        h.run_steps(3);
        assert!(h.state().focus_toast_indicator().is_none());

        // The owner marks where safety alerts come from; that list alone decides.
        h.get_by_label("Safety alert sources").focus();
        h.get_by_label("Safety alert sources")
            .type_text("Smoke alarm, Doorbell");
        h.run_steps(3);
        assert_eq!(
            h.state().focus_config().safety_sources,
            vec!["Smoke alarm".to_string(), "Doorbell".to_string()]
        );
        assert!(h.state().focus_config().is_safety_source("doorbell"));
        // Leaving the field keeps it on this computer; the show never holds it.
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let kept = lumap_session::this_computer::ThisComputer::load(computer.path()).0;
        assert_eq!(kept.safety_sources, ["Smoke alarm", "Doorbell"]);
        let file = h.state().project.to_toml().unwrap();
        assert!(!file.contains("Smoke alarm"), "{file}");
    }

    #[test]
    fn the_lab_cannot_say_what_counts_as_a_safety_alert() {
        use crate::editor::lab::plugin;
        let computer = tempfile::tempdir().unwrap();
        let mut ed = Editor::new(demo_project(), None);
        ed.use_this_computer_in(computer.path());
        assert!(ed.edit_focus("On", |c| c.enabled = true));
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 700.0))
            .build_ui_state(|ui, editor: &mut Editor| card(ui, editor), ed);
        theme::apply(&h.ctx);
        let lab = std::sync::Arc::new(std::sync::Mutex::new(plugin::Shared::default()));
        h.ctx
            .add_plugin(plugin::LabPlugin::new(std::sync::Arc::clone(&lab)));
        h.run_steps(3);
        let field =
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Safety alert sources");
        let mut frames = plugin::click(field.rect().center());
        frames.push(vec![egui::Event::Text("Messages".into())]);
        lab.lock().unwrap().queue.extend(frames);
        h.run_steps(8);
        assert!(plugin::was_refused(&h.ctx));
        assert!(h.state().focus_config().safety_sources.is_empty());
        // Nor are its words left there for a person's next key to keep.
        h.key_press(egui::Key::End);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Safety alert sources")
            .type_text("Bell");
        h.run_steps(3);
        assert_eq!(h.state().focus_config().safety_sources, ["Bell"]);
    }

    #[test]
    fn focus_card_picks_all_three_duration_choices_by_label() {
        let mut ed = Editor::new(demo_project(), None);
        ed.fixed_clock_secs = Some(22.0 * 3600.0);
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 320.0))
            .build_ui_state(|ui, editor: &mut Editor| card(ui, editor), ed);
        theme::apply(&h.ctx);
        h.run_steps(3);

        h.get_by_label("Focus / Do Not Disturb").click();
        h.run_steps(3);
        assert!(h.state().is_focus_active());

        // Verify all three exact labels exist and picking each updates FocusConfig properly.
        h.get_by_label("For an hour").click();
        h.run_steps(3);
        assert_eq!(h.state().focus_choice(), Some(FocusChoice::ForAnHour));
        assert!(h.state().focus_config().ends_at_epoch_secs.is_some());

        h.get_by_label("Until morning").click();
        h.run_steps(3);
        assert_eq!(h.state().focus_choice(), Some(FocusChoice::UntilMorning));
        assert!(h.state().focus_config().ends_at_epoch_secs.is_some());
        assert!(h.query_by_label("Focus active until 7:00").is_some());

        h.get_by_label("Until I turn it off").click();
        h.run_steps(3);
        assert_eq!(h.state().focus_choice(), Some(FocusChoice::UntilTurnedOff));
        assert_eq!(h.state().focus_config().ends_at_epoch_secs, None);
    }

    #[test]
    fn safety_sources_tick_box_lets_heard_app_break_through_and_refuses_lab() {
        use crate::editor::lab::plugin;
        use lumap_core::rules::Notification;
        use lumap_session::state::notify::NoticeOrigin;

        let computer = tempfile::tempdir().unwrap();
        let mut ed = Editor::new(demo_project(), None);
        ed.use_this_computer_in(computer.path());
        assert!(ed.edit_focus("On", |c| c.enabled = true));
        // An app speaks: it joins the list of names, unticked, and Focus softens it.
        let note = Notification::new("Smoke alarm", "Kitchen", "Check battery");
        let _ = ed.receive_notice(NoticeOrigin::System, note, None, 1.0);
        assert!(ed.focus_config().safety_sources.is_empty());
        assert_eq!(
            ed.dispatch_wall_toast(
                "Smoke alarm",
                "Kitchen",
                [255, 80, 80],
                2000,
                Instant::now()
            ),
            WallToastOutcome::CornerDot
        );

        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 420.0))
            .build_ui_state(|ui, editor: &mut Editor| card(ui, editor), ed);
        theme::apply(&h.ctx);
        let lab = std::sync::Arc::new(std::sync::Mutex::new(plugin::Shared::default()));
        h.ctx
            .add_plugin(plugin::LabPlugin::new(std::sync::Arc::clone(&lab)));
        h.run_steps(3);

        // The lab cannot tick a safety source.
        let box_node = h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Smoke alarm");
        lab.lock()
            .unwrap()
            .queue
            .extend(plugin::click(box_node.rect().center()));
        h.run_steps(6);
        assert!(plugin::was_refused(&h.ctx));
        assert!(h.state().focus_config().safety_sources.is_empty());

        // A person ticks it by its label; its next alert breaks through Focus.
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Smoke alarm")
            .click();
        h.run_steps(3);
        assert!(h.state().focus_config().is_safety_source("Smoke alarm"));
        assert_eq!(
            h.state_mut().dispatch_wall_toast(
                "Smoke alarm",
                "Kitchen",
                [255, 80, 80],
                2000,
                Instant::now(),
            ),
            WallToastOutcome::Banner
        );
        let kept = lumap_session::this_computer::ThisComputer::load(computer.path()).0;
        assert_eq!(kept.safety_sources, ["Smoke alarm"]);
        assert!(!h.state().project.to_toml().unwrap().contains("Smoke alarm"));

        // Unticking removes it again.
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Smoke alarm")
            .click();
        h.run_steps(3);
        assert!(h.state().focus_config().safety_sources.is_empty());
    }
}
