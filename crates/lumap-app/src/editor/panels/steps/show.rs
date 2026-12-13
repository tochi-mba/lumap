//! Step 4, Show: the cue list. A big GO on top with the running show's clock under it, the live
//! look stored as a new cue, and one card per cue that you click to select, drag by its dots to
//! reorder and right-click for more.

use super::super::super::canvas::CanvasState;
use super::super::super::state::Transport;
use super::super::super::Editor;
use super::super::{draft_field, Actions, PanelState, PerformTab};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::cues::start_times;
use lumap_core::soundtrack::clock;

/// What a dragged cue card carries: its index.
#[derive(Debug, Clone, Copy)]
struct CueDrag(usize);

/// A cue's title: its name, or its id when it has none.
fn title(cue: &lumap_core::cues::Cue) -> &str {
    if cue.name.is_empty() {
        &cue.id
    } else {
        &cue.name
    }
}

/// True for a hit of a made show, and the fall after it: there is one on every loud bar, so the
/// running order leaves them out unless asked.
fn is_hit(cue: &lumap_core::cues::Cue) -> bool {
    lumap_core::autoshow::is_made(&cue.id) && matches!(cue.name.as_str(), "Hit" | "Fall")
}

/// Where a running show is: `1:23 / 10:31`, or the time alone for a list that never ends.
pub fn run_line(t: &Transport) -> String {
    match t.total {
        Some(total) => format!("{} / {}", clock(t.elapsed), clock(total)),
        None => clock(t.elapsed),
    }
}

/// The left panel on Show (Perform): switchable between Cues and the Scene Outliner.
pub fn cue_list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    now: f64,
) {
    let vp = ui.ctx().content_rect();
    egui::Panel::left("lumap-cues")
        .default_size((vp.width() * 0.22).clamp(165.0, 300.0))
        .size_range(155.0..=(vp.width() * 0.38).max(190.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
            ui.horizontal(|ui| {
                let cues_active = state.perform_tab == PerformTab::Cues;
                if ui.selectable_label(cues_active, "Cues").clicked() {
                    state.perform_tab = PerformTab::Cues;
                }
                let layers_active = state.perform_tab == PerformTab::Layers;
                if ui.selectable_label(layers_active, "Layers").clicked() {
                    state.perform_tab = PerformTab::Layers;
                }
            });
            ui.separator();
            if state.perform_tab == PerformTab::Layers {
                super::outliner::scene_outliner(ui, editor, canvas, state, 28.0);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.heading("Cues");
                let n = editor.project.cues.len();
                if n > 0 {
                    ui.label(RichText::new(format!("{n}")).weak());
                }
            });
            go_button(ui, editor, now);
            store_row(ui, editor, state);
            super::record::card(ui, editor, state, actions);
            crate::theme::section_header(ui, "Running order");
            let (times, hits, live, shown) = {
                let cues = &editor.project.cues;
                if cues.is_empty() {
                    crate::theme::empty_state(
                        ui,
                        "No cues yet",
                        "Set up a look, then Store this look. Change something, store again. GO \
                         (or Space) fades from one to the next.",
                    );
                    return;
                }
                let times = start_times(cues);
                let hits = cues.iter().filter(|c| is_hit(c)).count();
                let listed = |i: usize| state.show_hits || !is_hit(&cues[i]);
                // With the hits hidden, the scene they belong to is the one that is live.
                let live = editor
                    .cues
                    .current
                    .and_then(|c| (0..=c.min(cues.len() - 1)).rev().find(|i| listed(*i)));
                let shown: Vec<usize> = (0..cues.len()).filter(|i| listed(*i)).collect();
                (times, hits, live, shown)
            };
            if hits > 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut state.show_hits, "List hits too")
                        .on_hover_text("A made show hits every loud bar with light: one cue each");
                    ui.label(RichText::new(format!("{hits} hidden")).weak().small())
                        .on_hover_text("They still run");
                });
            }
            egui::ScrollArea::vertical()
                .id_salt("lumap-cues-scroll")
                .max_height((ui.available_height() - 8.0).max(120.0))
                .show(ui, |ui| {
                    for i in shown {
                        let at = times.get(i).copied();
                        card(ui, editor, state, i, now, live == Some(i), at);
                        ui.add_space(4.0);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Drag the dots to reorder. Right-click a cue for more.")
                            .weak()
                            .small(),
                    );
                });
        });
}

/// GO, as big as the panel is wide, with what it will fade to under it, and the running fade.
#[allow(clippy::too_many_lines)]
fn go_button(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    let cues = &editor.project.cues;
    let next = editor.cues.next_index(cues.len());
    let next_text = match next {
        Some(i) => format!("Next: {} · {}", i + 1, title(&cues[i])),
        None if cues.is_empty() => "Store a cue first".to_string(),
        None => "End of the list: GO a cue below to go back".to_string(),
    };
    ui.add_space(6.0);
    let go_h = if ui.ctx().content_rect().height() < 600.0 {
        44.0
    } else {
        54.0
    };
    let cd_rem = editor.countdown_remaining(now).map(|(rem, _, _)| rem);
    let go_label = match cd_rem {
        Some(rem) => format!("GO NOW ({:.0} s)", rem.ceil().max(1.0)),
        None => "GO".to_string(),
    };
    let go = egui::Button::new(
        RichText::new(go_label)
            .size(28.0)
            .family(crate::theme::strong_family())
            .color(crate::theme::INK),
    )
    .fill(crate::theme::SIGNAL)
    .stroke(Stroke::NONE)
    .corner_radius(egui::CornerRadius::same(10))
    .min_size(egui::vec2(ui.available_width(), go_h));
    if ui
        .add_enabled(next.is_some() || cd_rem.is_some(), go)
        .on_hover_text("Fade to the next cue (Space)")
        .clicked()
    {
        editor.cue_go_with_countdown(None, now);
    }
    if cd_rem.is_some() && ui.small_button("Cancel countdown").clicked() {
        editor.cancel_countdown();
    }
    let mut cd = editor.project.countdown.clone();
    let mut cd_changed = false;
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut cd.enabled, "Countdown")
            .on_hover_text("Show a countdown on projector outputs before the first GO fires")
            .changed()
        {
            cd_changed = true;
        }
        if cd.enabled {
            if ui
                .add(
                    egui::DragValue::new(&mut cd.seconds)
                        .range(1.0..=120.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .changed()
            {
                cd_changed = true;
            }
            if ui
                .add(
                    egui::TextEdit::singleline(&mut cd.message)
                        .desired_width(110.0)
                        .hint_text("Show starting"),
                )
                .changed()
            {
                cd_changed = true;
            }
        }
    });
    if cd_changed {
        editor.edit_named("Edit countdown", move |p| p.countdown = cd);
    }
    let running = editor.transport(now);
    if let Some(t) = &running {
        transport(ui, editor, t);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(next_text).weak().small());
        let runs_itself = !start_times(&editor.project.cues).is_empty();
        if running.is_none() && runs_itself && editor.cues.current.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("From the top")
                    .on_hover_text("GO the first cue: the show and its music start again")
                    .clicked()
                {
                    editor.cue_go(0, now);
                }
            });
        } else if let (None, Some(f)) = (&running, &editor.cues.fade) {
            let progress = f.progress(now) as f32;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Stop fade").clicked() {
                    editor.cue_stop();
                }
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(70.0)
                        .desired_height(8.0)
                        .fill(crate::theme::SIGNAL)
                        .text("fading"),
                );
            });
        }
    });
}

/// The running show: its clock, the song, when the next cue goes, and the button that stops it.
fn transport(ui: &mut egui::Ui, editor: &mut Editor, t: &Transport) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(run_line(t))
                        .family(crate::theme::strong_family())
                        .color(crate::theme::SIGNAL),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Stop show")
                        .on_hover_text(
                            "Stops the cues following on, and the music. The look stays; GO \
                             carries on with the next cue.",
                        )
                        .clicked()
                    {
                        editor.cue_stop();
                    }
                });
            });
            if let Some(total) = t.total.filter(|total| *total > 0.0) {
                ui.add(
                    egui::ProgressBar::new((t.elapsed / total) as f32)
                        .desired_height(4.0)
                        .fill(crate::theme::SIGNAL),
                );
            }
            let mut line = Vec::new();
            if let Some(song) = &t.song {
                line.push(song.clone());
            }
            if let Some(next) = t.next_in {
                line.push(format!("next cue in {next:.0} s"));
            }
            if !line.is_empty() {
                ui.add(egui::Label::new(RichText::new(line.join(" · ")).weak().small()).truncate());
            }
        });
    ui.add_space(2.0);
}

/// Name and fade for the next cue, and the button that stores the live look.
fn store_row(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    crate::theme::section_header(ui, "New cue");
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Cue name");
        let w = (ui.available_width() - 120.0).clamp(72.0, 120.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.cue_name)
                .desired_width(w)
                .hint_text("optional"),
        )
        .labelled_by(label.id);
        let label = ui.label("Fade");
        ui.add(
            egui::DragValue::new(&mut state.cue_fade)
                .range(0.0..=600.0)
                .speed(0.1)
                .suffix(" s"),
        )
        .labelled_by(label.id)
        .on_hover_text("How long GO takes to fade into this cue");
    });
    if ui
        .button("Store this look")
        .on_hover_text("Keep every live setting as a new cue after the selected one")
        .clicked()
    {
        editor.store_cue(&state.cue_name.clone(), state.cue_fade);
        state.cue_name.clear();
    }
}

/// One cue: grip, number, title, when it goes (or its fade), its own GO; the selected one
/// opens to edit. `at` is its time on the show's timeline when the list runs itself up to it.
#[allow(clippy::too_many_lines)]
fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    i: usize,
    now: f64,
    current: bool,
    at: Option<f64>,
) {
    let Some((cue_id, name, fade_seconds, follow_seconds, lamp_rgb)) =
        editor.project.cues.get(i).map(|cue| {
            (
                cue.id.clone(),
                title(cue).to_string(),
                cue.fade_seconds,
                cue.follow_seconds,
                cue_lamp_rgb(cue),
            )
        })
    else {
        return;
    };
    let selected = editor.selected_cue == Some(i);
    let frame = egui::Frame::new()
        .fill(if selected {
            crate::theme::RAISED
        } else {
            crate::theme::PANEL
        })
        .stroke(Stroke::new(
            1.0,
            if current {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                grip(ui, i);
                ui.label(
                    RichText::new(format!("{}", i + 1))
                        .family(crate::theme::strong_family())
                        .color(if current {
                            crate::theme::SIGNAL
                        } else {
                            crate::theme::MUTED
                        }),
                );
                let text = if current {
                    RichText::new(&name).color(crate::theme::SIGNAL)
                } else {
                    RichText::new(&name)
                };
                let r = ui.selectable_label(selected, text).on_hover_text(format!(
                    "Cue {}, id {} (OSC /cue/{}/go)",
                    i + 1,
                    cue_id,
                    cue_id
                ));
                if r.clicked() {
                    editor.selected_cue = Some(i);
                }
                r.context_menu(|ui| menu(ui, editor, i, now));
                if let Some(mut rgb) = lamp_rgb {
                    let color_label = format!("Lamp colour for {name}");
                    let sw_r = ui.color_edit_button_srgb(&mut rgb).on_hover_text(format!(
                        "Lamp colour #{:02X}{:02X}{:02X} · click to edit",
                        rgb[0], rgb[1], rgb[2]
                    ));
                    sw_r.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::ColorWell, true, color_label.clone())
                    });
                    if sw_r.changed() {
                        editor.edit_named("Edit cue lamp colour", move |p| {
                            if let Some(c) = p.cues.get_mut(i) {
                                c.values.insert(
                                    "/lightbar/r".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[0]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/g".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[1]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/b".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[2]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/brightness".into(),
                                    lumap_core::params::ParamValue::Number(1.0),
                                );
                            }
                        });
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.push_id(("cue-go", i, &cue_id), |ui| {
                        let go_btn = ui
                            .small_button("GO")
                            .on_hover_text(format!("Fade to {name} now"));
                        let accessible = format!("GO {name}");
                        go_btn.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone())
                        });
                        if go_btn.clicked() {
                            editor.cue_go(i, now);
                        }
                    });
                    if current {
                        crate::theme::pill_tone(ui, "live", crate::theme::PillTone::Signal);
                    }
                    let fade = format!("Fades in over {fade_seconds:.1} s");
                    let (text, hover) = match (at, follow_seconds) {
                        (Some(at), Some(wait)) => (
                            clock(at),
                            format!("{fade}; the next cue goes {wait:.1} s after this one"),
                        ),
                        (Some(at), None) => (clock(at), format!("{fade}; then waits for GO")),
                        (None, _) => (format!("{fade_seconds:.1} s"), fade),
                    };
                    ui.label(RichText::new(text).weak().small())
                        .on_hover_text(hover);
                });
            });
            if selected {
                edit_row(ui, editor, state, i);
            }
        });
    // The list follows a show that runs itself, once per cue: scrolling away stays possible.
    if current && state.cue_scrolled != Some(i) {
        if editor.cues.is_running(&editor.project.cues) {
            frame.response.scroll_to_me(Some(egui::Align::Center));
        }
        state.cue_scrolled = Some(i);
    }
    // Dropping a card here moves it to this card's place.
    let rect = frame.response.rect;
    let target = ui.interact(rect, ui.scope_id().with(("cue", i)), Sense::hover());
    if let Some(dragged) = target.dnd_hover_payload::<CueDrag>() {
        if dragged.0 != i {
            let y = if dragged.0 < i {
                rect.bottom()
            } else {
                rect.top()
            };
            ui.painter()
                .hline(rect.x_range(), y, Stroke::new(2.0, crate::theme::SIGNAL));
        }
    }
    if let Some(dragged) = target.dnd_release_payload::<CueDrag>() {
        editor.move_cue_to(dragged.0, i);
    }
}

/// The six dots a cue card is dragged by.
fn grip(ui: &mut egui::Ui, i: usize) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(12.0, 20.0), Sense::drag());
    for (dx, dy) in [
        (3.0, 5.0),
        (8.0, 5.0),
        (3.0, 10.0),
        (8.0, 10.0),
        (3.0, 15.0),
        (8.0, 15.0),
    ] {
        ui.painter()
            .circle_filled(rect.min + egui::vec2(dx, dy), 1.3, crate::theme::MUTED);
    }
    response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .dnd_set_drag_payload(CueDrag(i));
}

/// Compact lamp colour stored inside `cue.values`, if lit.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cue_lamp_rgb(cue: &lumap_core::cues::Cue) -> Option<[u8; 3]> {
    let ch = |addr: &str| {
        cue.values
            .get(addr)
            .and_then(lumap_core::params::ParamValue::as_f64)
            .map(|v| v.clamp(0.0, 1.0))
    };
    let k = ch("/lightbar/brightness").unwrap_or(1.0);
    if k <= 0.01 {
        return None;
    }
    let to_u8 = |v: f64| (v * k * 255.0).round().clamp(0.0, 255.0) as u8;
    let rgb = [
        to_u8(ch("/lightbar/r")?),
        to_u8(ch("/lightbar/g")?),
        to_u8(ch("/lightbar/b")?),
    ];
    (rgb != [0, 0, 0]).then_some(rgb)
}

/// Name, fade and the buttons of the selected cue.
fn edit_row(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, i: usize) {
    let Some((cue_id, cue_name, cue_fade, cue_follow)) = editor.project.cues.get(i).map(|c| {
        (
            c.id.clone(),
            c.name.clone(),
            c.fade_seconds,
            c.follow_seconds,
        )
    }) else {
        return;
    };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let label = ui.label("Rename");
        let key = format!("cue:{cue_id}");
        let (r, done) = draft_field(ui, &mut state.draft, &key, &cue_name, 120.0, &cue_id);
        r.labelled_by(label.id);
        if let Some(text) = done {
            editor.rename_cue(i, &text);
        }
        let mut fade = cue_fade;
        let label = ui.label("Cue fade");
        if ui
            .add(
                egui::DragValue::new(&mut fade)
                    .range(0.0..=600.0)
                    .speed(0.1)
                    .suffix(" s"),
            )
            .labelled_by(label.id)
            .changed()
        {
            editor.edit_named("Edit cue fade", move |p| {
                if let Some(c) = p.cues.get_mut(i) {
                    c.fade_seconds = fade;
                }
            });
        }
    });
    ui.horizontal(|ui| {
        let mut follows = cue_follow.is_some();
        let wait = cue_follow.unwrap_or(cue_fade.max(1.0));
        if ui
            .checkbox(&mut follows, "Then go on by itself")
            .on_hover_text("The next cue goes without GO, this long after this one")
            .changed()
        {
            editor.edit_named("Toggle cue follow", move |p| {
                if let Some(c) = p.cues.get_mut(i) {
                    c.follow_seconds = follows.then_some(wait);
                }
            });
        }
        if follows {
            let mut wait = wait;
            let label = ui.label("Follow after");
            if ui
                .add(
                    egui::DragValue::new(&mut wait)
                        .range(0.0..=3600.0)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .labelled_by(label.id)
                .changed()
            {
                editor.edit_named("Edit cue follow", move |p| {
                    if let Some(c) = p.cues.get_mut(i) {
                        c.follow_seconds = Some(wait);
                    }
                });
            }
        }
    });
    ui.horizontal(|ui| {
        if ui
            .button("Update cue")
            .on_hover_text("Overwrite this cue with the live look")
            .clicked()
        {
            editor.update_cue(i);
        }
        if crate::theme::danger_button(ui, "Delete cue").clicked() {
            editor.delete_cue(i);
        }
    });
}

/// Right-click on a cue.
fn menu(ui: &mut egui::Ui, editor: &mut Editor, i: usize, now: f64) {
    if ui.button("GO this cue").clicked() {
        editor.cue_go(i, now);
        ui.close();
    }
    if ui.button("Update with the live look").clicked() {
        editor.update_cue(i);
        ui.close();
    }
    if ui.button("Move up").clicked() {
        editor.move_cue(i, -1);
        ui.close();
    }
    if ui.button("Move down").clicked() {
        editor.move_cue(i, 1);
        ui.close();
    }
    if ui.button("Delete").clicked() {
        editor.delete_cue(i);
        ui.close();
    }
}
