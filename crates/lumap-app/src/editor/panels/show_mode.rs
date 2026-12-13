//! Locked Show Mode screen rendered when going live: a scrollable, touch-friendly booth
//! operator deck with large GO / Blackout / Master / Record / Ambient / Phone Remote controls
//! and an Escape countdown banner + touch unlock control.

use super::super::record::Ask;
use super::super::Editor;
use super::{param_slider, steps, Actions, PanelState};
use eframe::egui::{self, RichText};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

const ESCAPE_WINDOW: Duration = Duration::from_secs(2);

#[allow(clippy::too_many_lines)]
pub fn show_mode_screen(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    pace: &crate::editor::pace::Pace,
    actions: &mut Actions,
    now: Instant,
) {
    let fps = pace.fps();
    let escape_left = editor
        .escape_armed
        .and_then(|armed| ESCAPE_WINDOW.checked_sub(now.saturating_duration_since(armed)))
        .filter(|rem| !rem.is_zero());
    if escape_left.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(crate::theme::INK))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(640.0);
                    ui.label(
                        RichText::new("REX TECHNOLOGIES")
                            .size(11.0)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::SIGNAL),
                    );
                    ui.label(
                        RichText::new("SHOW MODE")
                            .size(30.0)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::TEXT),
                    );
                    ui.label(
                        RichText::new(&editor.project.name)
                            .size(16.0)
                            .color(crate::theme::MUTED),
                    );
                    if editor.power.eco_active || editor.power.pad_low {
                        let pill_label = if editor.power.pad_low && !editor.power.eco_active {
                            "Pad low"
                        } else {
                            "Eco"
                        };
                        ui.add_space(4.0);
                        crate::theme::pill(ui, pill_label, false);
                    }

                    if let Some(rem) = escape_left {
                        let secs = rem.as_secs_f32().ceil() as u64;
                        ui.add_space(8.0);
                        crate::theme::toast_frame(true).show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Press Escape again within {secs}s to unlock the editor"
                                ))
                                .strong()
                                .color(crate::theme::LIVE),
                            );
                        });
                    }

                    ui.add_space(12.0);
                    crate::theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let clock = editor.sources.time();
                        let next_text = editor
                            .cues
                            .next_index(editor.project.cues.len())
                            .and_then(|i| editor.project.cues.get(i).map(|c| (i, c)))
                            .map_or_else(
                                || {
                                    if editor.project.cues.is_empty() {
                                        "No cues stored".to_string()
                                    } else {
                                        "End of cue list".to_string()
                                    }
                                },
                                |(i, c)| {
                                    let title = if c.name.is_empty() { &c.id } else { &c.name };
                                    format!("Next: {} · {title} ({:.1} s)", i + 1, c.fade_seconds)
                                },
                            );
                        let cd_rem = editor
                            .countdown_remaining(clock)
                            .map(|(rem, tot, msg)| (rem, tot, msg.to_string()));
                        ui.horizontal(|ui| {
                            let go_label = match &cd_rem {
                                Some((rem, _, _)) => format!("GO NOW ({rem:.0}s)"),
                                None => "GO".to_string(),
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(go_label)
                                            .size(22.0)
                                            .family(crate::theme::strong_family())
                                            .color(crate::theme::INK),
                                    )
                                    .fill(crate::theme::SIGNAL)
                                    .min_size(egui::vec2(120.0, 48.0)),
                                )
                                .clicked()
                            {
                                editor.cue_go_with_countdown(None, clock);
                            }
                            ui.vertical(|ui| {
                                if let Some((rem, _, ref msg)) = cd_rem {
                                    ui.label(
                                        RichText::new(format!(
                                            "{msg} · {:.0}s remaining",
                                            rem.ceil()
                                        ))
                                        .color(crate::theme::SIGNAL)
                                        .strong(),
                                    );
                                }
                                ui.add(
                                    egui::Label::new(RichText::new(next_text).strong()).truncate(),
                                );
                                if let Some(t) = editor.transport(clock) {
                                    ui.label(
                                        RichText::new(steps::show::run_line(&t))
                                            .color(crate::theme::SIGNAL),
                                    );
                                    if let Some(song) = &t.song {
                                        ui.add(
                                            egui::Label::new(RichText::new(song).weak().small())
                                                .truncate(),
                                        );
                                    }
                                }
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if cd_rem.is_some()
                                        && ui
                                            .add(
                                                egui::Button::new("Cancel countdown")
                                                    .min_size(egui::vec2(0.0, 40.0)),
                                            )
                                            .clicked()
                                    {
                                        editor.countdown = None;
                                    }
                                    if (editor.show_running() || editor.cues.is_fading())
                                        && ui
                                            .add(
                                                egui::Button::new("Stop show")
                                                    .min_size(egui::vec2(0.0, 40.0)),
                                            )
                                            .clicked()
                                    {
                                        editor.cue_stop();
                                        editor.countdown = None;
                                    }
                                },
                            );
                        });
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            let blackout = editor.project.blackout;
                            let bo = ui.add(
                                egui::Button::new(if blackout {
                                    RichText::new("BLACKOUT ON")
                                        .color(crate::theme::LIVE)
                                        .strong()
                                } else {
                                    RichText::new("Blackout").strong()
                                })
                                .fill(if blackout {
                                    crate::theme::LIVE.linear_multiply(0.22)
                                } else {
                                    crate::theme::RAISED
                                })
                                .min_size(egui::vec2(110.0, 34.0)),
                            );
                            if bo.clicked() {
                                editor.toggle_blackout(clock);
                            }
                            param_slider(ui, editor, "Master", "/show/master", 0.0..=1.0);
                            if state.record.active() {
                                if crate::theme::danger_button(ui, "Stop recording").clicked() {
                                    editor.record_ask = Some(Ask::Stop);
                                }
                                if let Some(pill) = state.record.pill() {
                                    crate::theme::pill(ui, &pill, true);
                                }
                                ui.label(
                                    RichText::new("press R twice to stop")
                                        .small()
                                        .color(crate::theme::MUTED),
                                );
                            } else if ui.button("Record show").clicked() {
                                editor.record_ask = Some(Ask::Start);
                            }
                            if ui
                                .selectable_label(state.wall_sim_open, "Wall Sim")
                                .on_hover_text("Toggle Simulated Wall Mini-Window (Ctrl+Shift+M)")
                                .clicked()
                            {
                                actions.toggle_wall_sim = true;
                            }
                        });
                    });

                    ui.add_space(10.0);
                    crate::theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        crate::theme::section_header(ui, "Ambient & sound");
                        ui.horizontal_wrapped(|ui| {
                            let drawable = editor.current_ambient_drawable();
                            let showing = editor.ambient.showing();
                            if ui
                                .add_enabled(
                                    drawable,
                                    egui::Button::new(if showing {
                                        "Send ambient away"
                                    } else {
                                        "Show ambient"
                                    }),
                                )
                                .clicked()
                            {
                                editor.ambient_toggle();
                            }
                            steps::ambient::sound_toggle(ui, editor);
                            param_slider(ui, editor, "Ambient level", "/ambient/level", 0.0..=1.0);
                        });
                    });

                    ui.add_space(10.0);
                    crate::theme::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let url = editor.remote_url();
                        egui::CollapsingHeader::new(if let Some(u) = &url {
                            format!("Phone remote · {u}")
                        } else {
                            "Phone remote · Off".to_string()
                        })
                        .id_salt("lumap-show-mode-remote")
                        .default_open(false)
                        .show(ui, |ui| {
                            if let Some(u) = &url {
                                if let Some(pin) = editor.remote_pin() {
                                    ui.label(
                                        RichText::new(format!("Pairing PIN: {pin}"))
                                            .monospace()
                                            .strong(),
                                    );
                                }
                                steps::controllers::qr_code(ui, u);
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Remote server is off.").weak().small());
                                    if ui.button("Start remote").clicked() {
                                        actions.remote_port = Some(if state.remote_port == 0 {
                                            8080
                                        } else {
                                            state.remote_port
                                        });
                                    }
                                });
                            }
                        });
                    });

                    ui.add_space(10.0);
                    let mut fps_line = format!(
                        "{} projector window(s) · {fps:.0} fps · {}",
                        editor.open_outputs.len(),
                        match &editor.osc {
                            Some(s) => format!("OSC {}", s.local_addr()),
                            None => "OSC off".into(),
                        }
                    );
                    if let Some(c) = pace.costs() {
                        if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
                            let (part, ms) = c.bottleneck();
                            let _ = write!(fps_line, " ({part} {ms:.0} ms)");
                        }
                    }
                    let fps_color =
                        if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
                            crate::theme::LIVE
                        } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
                            crate::theme::SIGNAL
                        } else {
                            crate::theme::MUTED
                        };
                    ui.label(RichText::new(fps_line).color(fps_color).small());
                    if let Some(msg) = pace.busy_message() {
                        ui.add_space(4.0);
                        crate::theme::pill(ui, &msg, true);
                        let heavy = editor.sources.heaviest_sources(3);
                        if !heavy.is_empty() {
                            let list: Vec<String> = heavy
                                .into_iter()
                                .map(|(id, ms)| format!("{id} {ms:.1} ms"))
                                .collect();
                            ui.label(
                                RichText::new(format!("Heaviest sources: {}", list.join(", ")))
                                    .small()
                                    .color(crate::theme::LIVE),
                            );
                        }
                    }

                    ui.add_space(10.0);
                    let armed = state
                        .show_unlock_armed
                        .is_some_and(|t| now.saturating_duration_since(t) < ESCAPE_WINDOW);
                    if !armed && state.show_unlock_armed.is_some() {
                        state.show_unlock_armed = None;
                    }
                    ui.horizontal(|ui| {
                        let unlock_lbl = if armed {
                            "Tap again to unlock editor"
                        } else {
                            "Unlock editor"
                        };
                        let btn = if armed {
                            crate::theme::danger_button(ui, unlock_lbl)
                        } else {
                            ui.button(unlock_lbl)
                        };
                        if btn
                            .on_hover_text("Press Escape twice, or tap twice for touchscreens")
                            .clicked()
                        {
                            if armed {
                                state.show_unlock_armed = None;
                                editor.exit_show_mode();
                            } else {
                                state.show_unlock_armed = Some(now);
                            }
                        }
                        ui.label(
                            RichText::new("or press Escape twice")
                                .small()
                                .color(crate::theme::MUTED),
                        );
                    });
                    if !editor.status.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&editor.status)
                                .small()
                                .color(crate::theme::MUTED),
                        );
                    }
                    if state.lab.active {
                        if let Some(line) = &state.lab.last_line {
                            ui.add_space(4.0);
                            ui.label(RichText::new(line).small().color(crate::theme::SIGNAL));
                        }
                    }
                });
                ui.add_space(20.0);
            });
        });
}
