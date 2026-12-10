//! Bottom status strip, FPS/bottleneck telemetry, moved-camera notice, and update banner.

use super::super::canvas::CanvasState;
use super::super::Editor;
use super::{settings, Actions};
use eframe::egui::{self, RichText};
use std::time::Instant;

/// Bottom status strip.
#[allow(clippy::too_many_arguments)]
pub fn status_bar(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &CanvasState,
    pace: &crate::editor::pace::Pace,
    now: Instant,
    banner: &crate::update::flow::Banner,
    check: &crate::update::CheckUi,
    moved: &crate::editor::moved::Watch,
    keeping_room: bool,
    actions: &mut Actions,
) {
    egui::Panel::bottom("lumap-status").show(ui, |ui| {
        ui.horizontal(|ui| {
            update_banner(ui, banner, actions);
            camera_moved(ui, moved, actions);
            if keeping_room {
                crate::theme::pill_tone(ui, "Keeping room", crate::theme::PillTone::Signal)
                    .on_hover_text(
                        "Starts with the computer and relaunches automatically if it stalls.",
                    );
                ui.separator();
            }
            if let Some(msg) = pace.busy_message() {
                ui.label(
                    RichText::new(msg)
                        .color(crate::theme::LIVE)
                        .family(crate::theme::strong_family()),
                );
                ui.separator();
            }
            let lagging = editor.sources.lagging_videos();
            if let Some((worst_id, worst_s)) = lagging.first() {
                let tip: String = lagging
                    .iter()
                    .map(|(id, s)| format!("{id}: {s:.1} s behind"))
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.label(
                    RichText::new(format!("Video behind: {worst_id} ({worst_s:.1} s)"))
                        .color(crate::theme::LIVE),
                )
                .on_hover_text(tip);
                ui.separator();
            }
            settings::check_button(ui, check, actions, "Check updates");
            let selected = editor.selected_surfaces();
            if selected.len() > 1 {
                ui.label(RichText::new(format!("{} surfaces selected", selected.len())).weak());
            }
            ui.separator();
            crate::theme::pill_tone(
                ui,
                &match &editor.osc {
                    Some(s) => format!("OSC {}", s.local_addr().port()),
                    None => "OSC off".into(),
                },
                if editor.osc.is_some() {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Neutral
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                fps_readout(ui, editor, pace);
                ui.separator();
                ui.label(RichText::new(format!("{:.0}%", canvas.zoom * 100.0)).weak())
                    .on_hover_text("Scroll to zoom, middle-drag to pan, 0 to fit");
                ui.separator();
                crate::theme::pill_tone(
                    ui,
                    if canvas.handles.snap {
                        "snap on"
                    } else {
                        "snap off"
                    },
                    if canvas.handles.snap {
                        crate::theme::PillTone::Signal
                    } else {
                        crate::theme::PillTone::Neutral
                    },
                );
                ui.separator();
                if editor.dirty {
                    let secs = editor.autosave_due_in(now).as_secs();
                    ui.label(
                        RichText::new(if editor.path.is_some() {
                            format!("unsaved · autosave in {secs}s")
                        } else {
                            "unsaved".into()
                        })
                        .color(crate::theme::SIGNAL),
                    );
                } else {
                    ui.label(RichText::new("saved").weak());
                }
            });
        });
    });
}

/// Frame-rate status readout: warns under 30 fps and shows slowest part + heavy sources on hover.
fn fps_readout(ui: &mut egui::Ui, editor: &Editor, pace: &crate::editor::pace::Pace) {
    let fps = pace.fps();
    let label = if let Some(costs) = pace.costs() {
        let (part, ms) = costs.bottleneck();
        format!("{fps:.0} fps · {part} {ms:.0} ms")
    } else {
        format!("{fps:.0} fps")
    };
    let text = if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
        RichText::new(label).color(crate::theme::LIVE)
    } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
        RichText::new(label).color(crate::theme::SIGNAL)
    } else {
        RichText::new(label).weak()
    };
    let resp = ui.label(text);
    let mut tip = if let Some(c) = pace.costs() {
        use crate::editor::pace::Part;
        format!(
            "Frame {:.1} ms (worst {:.1} ms)\nShow {:.1} · Camera {:.1} · Upkeep {:.1} · Panels {:.1} · Windows {:.1} · Waiting {:.1} ms",
            c.frame_ms,
            c.worst_ms,
            c.part_ms(Part::Show),
            c.part_ms(Part::Camera),
            c.part_ms(Part::Upkeep),
            c.part_ms(Part::Panels),
            c.part_ms(Part::Windows),
            c.waiting_ms(),
        )
    } else {
        "Measuring frame timing...".to_string()
    };
    let heavy = editor.sources.heaviest_sources(3);
    if !heavy.is_empty() {
        let list: Vec<String> = heavy
            .into_iter()
            .map(|(id, ms)| format!("{id} {ms:.1} ms"))
            .collect();
        tip.push_str("\nHeaviest sources: ");
        tip.push_str(&list.join(", "));
    }
    resp.on_hover_text(tip);
}

/// "Camera moved N px since the scan", with the two ways out. Quiet when it has not.
fn camera_moved(ui: &mut egui::Ui, moved: &crate::editor::moved::Watch, actions: &mut Actions) {
    let (Some(text), Some(m)) = (moved.notice(), moved.moved.as_ref()) else {
        return;
    };
    crate::theme::pill(ui, &text, false);
    if moved.shifting {
        return;
    }
    if ui
        .button("Re-align")
        .on_hover_text("Move the scans to where the camera stands now: nothing is projected")
        .clicked()
    {
        actions.follow_camera = Some((m.dx, m.dy));
    }
    if ui
        .button("Rescan")
        .on_hover_text("Scan the room again with the camera where it is")
        .clicked()
    {
        actions.scan = Some((crate::editor::scan::Kind::Full, None));
    }
    ui.separator();
}

/// The update offer in the status bar: a line and the choices it allows. Quiet when there is
/// nothing to say.
pub fn update_banner(
    ui: &mut egui::Ui,
    banner: &crate::update::flow::Banner,
    actions: &mut Actions,
) {
    use crate::update::flow::Banner;
    use crate::update::Request;
    let (text, choices): (&str, &[(&str, Request)]) = match banner {
        Banner::None => return,
        Banner::Available(t) => (
            t,
            &[
                ("Download", Request::Download),
                ("Later", Request::Later),
                ("Skip", Request::Skip),
            ],
        ),
        Banner::Downloading(t) => (t, &[]),
        Banner::Ready(t) => (
            t,
            &[
                ("Install and restart", Request::Install),
                ("Later", Request::Later),
                ("Skip", Request::Skip),
            ],
        ),
    };
    ui.label(RichText::new(text).color(crate::theme::ACCENT));
    for (label, request) in choices {
        if ui.small_button(*label).clicked() {
            actions.update = Some(*request);
        }
    }
    ui.separator();
}
