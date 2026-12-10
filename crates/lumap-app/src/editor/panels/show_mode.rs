//! Locked Show Mode screen rendered when going live.

use super::super::Editor;
use super::steps;
use eframe::egui::{self, RichText};

pub fn show_mode_screen(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    pace: &crate::editor::pace::Pace,
    record: &crate::editor::record::View,
) {
    let fps = pace.fps();
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(crate::theme::INK))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui.label(
                    RichText::new("REX TECHNOLOGIES")
                        .size(11.0)
                        .family(crate::theme::strong_family())
                        .color(crate::theme::SIGNAL),
                );
                ui.label(
                    RichText::new("SHOW MODE")
                        .size(32.0)
                        .family(crate::theme::strong_family())
                        .color(crate::theme::TEXT),
                );
                ui.label(
                    RichText::new(&editor.project.name)
                        .size(18.0)
                        .color(crate::theme::MUTED),
                );
                ui.add_space(12.0);
                let mut fps_line = format!(
                    "{} projector window(s) · {fps:.0} fps",
                    editor.open_outputs.len()
                );
                if let Some(c) = pace.costs() {
                    if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
                        let (part, ms) = c.bottleneck();
                        fps_line.push_str(&format!(" ({part} {ms:.0} ms)"));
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
                ui.label(RichText::new(fps_line).color(fps_color));
                if let Some(msg) = pace.busy_message() {
                    ui.add_space(6.0);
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
                ui.label(
                    RichText::new(match &editor.osc {
                        Some(s) => format!("OSC on {}", s.local_addr()),
                        None => "OSC off".into(),
                    })
                    .color(crate::theme::MUTED),
                );
                if editor.project.blackout {
                    crate::theme::pill(ui, "BLACKOUT", true);
                }
                steps::ambient::sound_toggle(ui, editor);
                if let Some(t) = editor.transport(editor.sources.time()) {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(steps::show::run_line(&t))
                            .size(18.0)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::SIGNAL),
                    );
                    if let Some(song) = &t.song {
                        ui.label(RichText::new(song).color(crate::theme::MUTED));
                    }
                }
                if let Some(pill) = record.pill() {
                    crate::theme::pill(ui, &pill, true);
                    ui.label(
                        RichText::new("Recording · press R twice to stop")
                            .small()
                            .color(crate::theme::MUTED),
                    );
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Locked · press Escape twice to leave")
                        .small()
                        .color(crate::theme::MUTED),
                );
                ui.add_space(12.0);
                ui.label(RichText::new(&editor.status).color(crate::theme::MUTED));
            });
        });
}
