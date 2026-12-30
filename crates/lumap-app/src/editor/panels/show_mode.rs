//! LIVE LOCK: what going live makes of the Perform console. The console stays (the safety bus,
//! the cue list, the projector monitors) and locks: nothing on it edits the show. This module
//! lays it out and draws what only a live show has: the bar that says the show is locked and
//! how to unlock it, the right-hand console (the ambient scene, the playlist, the phone
//! remote), the status line, and the monitors, large, in the middle.

use super::super::canvas::CanvasState;
use super::super::record::Ask;
use super::super::Editor;
use super::steps::bus::{self, BusCtx};
use super::{param_slider, steps, Actions, PanelState};
use eframe::egui::{self, RichText};
use std::time::{Duration, Instant};

#[path = "hands_pill.rs"]
mod hands_pill;
#[path = "osc_refused_ui.rs"]
pub mod osc_refused_ui;

const ESCAPE_WINDOW: Duration = Duration::from_secs(2);

/// What the live console reads besides the show itself.
pub struct LiveCtx<'a> {
    /// The canvas, for the cue list's panel.
    pub canvas: &'a CanvasState,
    /// The cameras, for the health strip.
    pub hub: &'a lumap_sources::camera_hub::CameraHub,
    /// The texture format the monitors paint in.
    pub format: wgpu::TextureFormat,
    /// The displays that are plugged in.
    pub monitors: &'a [super::super::MonitorInfo],
    /// The frame pace, for the status line.
    pub pace: &'a crate::editor::pace::Pace,
    /// The frame's time.
    pub now: Instant,
    /// The show's clock.
    pub clock: f64,
}

/// The whole screen of a live show: the lock bar, the safety bus, the status line, the cue
/// list on the left, the console on the right and the monitors between them.
pub fn live_lock_screen(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    ctx: &LiveCtx<'_>,
    actions: &mut Actions,
) {
    lock_bar(ui, editor, state, actions, ctx.now);
    bus::safety_bus(
        ui,
        editor,
        state,
        &BusCtx {
            hub: ctx.hub,
            format: ctx.format,
            monitors: ctx.monitors,
        },
        actions,
        ctx.clock,
    );
    unplug_notice_panel(ui, editor);
    status(ui, editor, state, ctx.monitors, ctx.pace);
    steps::show::cue_list(ui, editor, ctx.canvas, state, actions, ctx.clock);
    console(ui, editor, state, actions, ctx.clock);
    stage(ui, editor, ctx.format, ctx.monitors);
}

/// The bar across the top of a live show: LIVE LOCK, the show's name, and on the right the
/// way out (Escape twice, or two taps on Unlock editor), the simulated wall and the recorder.
#[allow(clippy::too_many_lines)]
fn lock_bar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
    now: Instant,
) {
    let escape_left = editor
        .escape_armed
        .and_then(|armed| ESCAPE_WINDOW.checked_sub(now.saturating_duration_since(armed)))
        .filter(|rem| !rem.is_zero());
    if escape_left.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    let armed = state
        .show_unlock_armed
        .is_some_and(|t| now.saturating_duration_since(t) < ESCAPE_WINDOW);
    if !armed {
        state.show_unlock_armed = None;
    }
    egui::Panel::top("lumap-live-lock")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                crate::theme::pill_tone(ui, "LIVE LOCK", crate::theme::PillTone::Live)
                    .on_hover_text("The show is live: editing is locked until you unlock it");
                if editor.project.blackout {
                    crate::theme::pill_tone(ui, "BLACKOUT", crate::theme::PillTone::Live)
                        .on_hover_text("The wall is dark. Press B to bring the light back.");
                    ui.label(
                        RichText::new("Press B to bring the light back")
                            .small()
                            .color(crate::theme::TEXT),
                    );
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(&editor.project.name)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::TEXT),
                    )
                    .truncate(),
                );
                if editor.power.eco_active || editor.power.pad_low {
                    let text = if editor.power.pad_low && !editor.power.eco_active {
                        "Pad low"
                    } else {
                        "Eco"
                    };
                    crate::theme::pill_tone(ui, text, crate::theme::PillTone::Warning)
                        .on_hover_text(format!("Power saving: {}", editor.power.reason));
                }
                crate::editor::batch7_sync::top_bar_privacy_and_pointer(ui, editor);
                bring_paint_back(ui, editor);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let unlock_min_w = egui::WidgetText::from(
                        RichText::new("Tap again to unlock editor")
                            .family(crate::theme::strong_family()),
                    )
                    .into_galley(
                        ui,
                        Some(egui::TextWrapMode::Extend),
                        f32::INFINITY,
                        egui::TextStyle::Button,
                    )
                    .size()
                    .x + 2.0 * ui.spacing().button_padding.x;
                    let unlock = if armed {
                        ui.add(
                            egui::Button::new(
                                RichText::new("Tap again to unlock editor")
                                    .color(crate::theme::DANGER_FG)
                                    .family(crate::theme::strong_family()),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::new(1.0, crate::theme::DANGER))
                            .min_size(egui::vec2(unlock_min_w, 0.0)),
                        )
                    } else {
                        ui.add(
                            egui::Button::new("Unlock editor")
                                .min_size(egui::vec2(unlock_min_w, 0.0)),
                        )
                    };
                    if unlock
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
                    if ui
                        .add(crate::theme::Switch::toggle(
                            state.wall_sim_open,
                            "Practice wall",
                        ))
                        .on_hover_text("Toggle Practice wall (Ctrl+Shift+M)")
                        .clicked()
                    {
                        actions.toggle_wall_sim = true;
                    }
                    recorder(ui, editor, state);
                    put_back(ui, editor, actions);
                    let hands_slow = state
                        .try_hand
                        .news
                        .as_ref()
                        .is_some_and(|n| n.sight == lumap_session::hand_sight::HandSight::Slow);
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(hands_pill::slow_key(), hands_slow));
                    hands_pill::pill(ui, editor, editor.sources.time());
                    let lab_action = crate::editor::lab::pill::pill_and_popover(
                        ui,
                        &mut state.lab,
                        editor.remote.as_ref(),
                        now,
                    );
                    crate::editor::lab::pill::apply_action(
                        &lab_action,
                        &mut state.lab,
                        editor.remote.as_ref(),
                    );
                    super::camera_pill::pill_and_popover(ui, state, actions, true);
                });
            });
            hands_pill::slow_banner(ui, editor);
            ui.horizontal_wrapped(|ui| super::shell::wall_line(ui, editor));
            if state.scan_waits {
                ui.label(RichText::new(super::scan::places::SHOW_ON).color(crate::theme::WARNING));
            }
            if let Some(rem) = escape_left {
                let secs = rem.as_secs_f32().ceil().max(1.0);
                ui.label(
                    RichText::new(format!(
                        "Press Escape again within {secs:.0}s to unlock the editor"
                    ))
                    .strong()
                    .color(crate::theme::LIVE),
                );
            }
        });
}

/// A fist can wipe the paint in the middle of a show: the way back is here as long as there is
/// one. Ctrl+Z does the same.
fn bring_paint_back(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.can_bring_paint_back()
        && ui
            .button(steps::try_hand::BRING_BACK)
            .on_hover_text("Undo the last wipe (Ctrl+Z)")
            .clicked()
    {
        editor.bring_paint_back();
    }
}

/// *Put it back*, for a projector knocked during the evening: between cues, never while the
/// show runs or under Blackout (it says why on its hover then). Shown once a projector has a
/// scan.
fn put_back(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    use crate::editor::put_back::{PUT_BACK, PUT_BACK_HOW};
    if !editor.project.outputs.iter().any(|o| o.scan.is_some()) {
        return;
    }
    let why = if editor.project.blackout {
        Some("Lift the blackout first: the dots are light.")
    } else if !editor.wall_can_be_borrowed() {
        Some("Stop the show first: the surfaces cannot move while it runs.")
    } else {
        None
    };
    // The first text shows only while it is greyed out, the second only while it can be pressed.
    let button = ui
        .add_enabled(why.is_none(), egui::Button::new(PUT_BACK))
        .on_disabled_hover_text(why.unwrap_or_default())
        .on_hover_text(format!("The projector was bumped? {PUT_BACK_HOW}"));
    if crate::theme::named(button, "Put it back: every projector").clicked() {
        actions.put_back = true;
    }
}

/// Record show, or the running recording and how to stop it.
fn recorder(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    if state.record.waits() {
        steps::record::pill(ui, &state.record);
        steps::record::stop_waiting(ui, editor);
    } else if state.record.active() {
        ui.label(
            RichText::new("press R twice to stop")
                .small()
                .color(crate::theme::MUTED),
        );
        steps::record::pill(ui, &state.record);
        let view = state.record.clone();
        steps::test_shot::fix(ui, state, &view);
        if crate::theme::danger_button(ui, "Stop recording").clicked() {
            editor.record_ask = Some(Ask::Stop);
        }
    } else if ui
        .button("Record show")
        .on_hover_text("Films the wall through the camera (R)")
        .clicked()
    {
        editor.record_ask = Some(Ask::Start);
    }
}

/// The right-hand console of a live show: the ambient scene and its sound, the room effects'
/// big moments, the playlist, and the phone remote. Nothing here edits the show, and nothing
/// clicked elsewhere replaces it.
fn console(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
    clock: f64,
) {
    let vp = ui.ctx().content_rect();
    egui::Panel::right("lumap-live-console")
        .default_size((vp.width() * 0.24).clamp(190.0, 340.0))
        .size_range(170.0..=(vp.width() * 0.4).max(220.0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("lumap-live-console-scroll")
                .show(ui, |ui| {
                    ui.spacing_mut().slider_width =
                        (ui.available_width() * 0.42).clamp(76.0, 140.0);
                    crate::theme::section_header(ui, "Ambient & sound");
                    steps::ambient::live_room(ui, editor, actions, false);
                    param_slider(ui, editor, "Ambient level", "/ambient/level", 0.0..=1.0);
                    steps::room::moment::live(ui, editor);
                    steps::sing_ui::live(ui, editor);
                    playlist(ui, editor, clock);
                    steps::live_setlist::section(ui, state, actions);
                    remote(ui, editor, state, actions);
                });
        });
}

/// The show's songs in playing order, the one that sounds marked. Read only.
fn playlist(ui: &mut egui::Ui, editor: &Editor, clock: f64) {
    let music = &editor.project.soundtrack;
    if music.is_empty() {
        return;
    }
    crate::theme::section_header(ui, "Playlist");
    let sounding = editor
        .jukebox
        .position(clock)
        .and_then(|t| music.track_at(t));
    for (i, track) in music.tracks.iter().enumerate() {
        let line = format!(
            "{}. {} ({})",
            i + 1,
            track.label(),
            lumap_core::soundtrack::clock(track.seconds)
        );
        let text = if sounding == Some(i) {
            RichText::new(line).small().color(crate::theme::SIGNAL)
        } else {
            RichText::new(line).small().weak()
        };
        ui.add(egui::Label::new(text).truncate());
    }
}

/// The phone remote: its address, PIN and QR code, or the button that starts it.
fn remote(ui: &mut egui::Ui, editor: &Editor, state: &PanelState, actions: &mut Actions) {
    ui.add_space(6.0);
    let running = editor.remote.is_some();
    egui::CollapsingHeader::new(if running {
        "Phone remote - On"
    } else {
        "Phone remote - Off"
    })
    .id_salt("lumap-show-mode-remote")
    .default_open(false)
    .show(ui, |ui| {
        if running {
            let role = steps::controllers::remote_role_picker(ui, editor);
            steps::controllers::pairing_code(ui, editor, role, Some(actions));
        } else {
            ui.horizontal_wrapped(|ui| {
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
}

/// Non-modal persistent banner shown on the laptop console when a projector is unplugged mid-show.
/// Stays across status line updates until dismissed or the projector returns. Never takes focus
/// and is never rendered on any projector output window.
pub fn unplug_notice_panel(ui: &mut egui::Ui, editor: &Editor) {
    let notices = crate::editor::displays::unplug_notices(editor.session_id);
    if notices.is_empty() {
        return;
    }
    egui::Panel::top("lumap-projector-unplug-notice")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(10, 4)),
        )
        .show(ui, |ui| {
            for name in notices {
                let message = crate::editor::displays::unplug_message(&name);
                let frame = egui::Frame::new()
                    .fill(crate::theme::RAISED)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .corner_radius(crate::theme::TOKENS.radius_sm)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (badge, _) = ui
                                .allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            let c = badge.center();
                            let top = egui::pos2(c.x, badge.top() + 1.0);
                            let bl = egui::pos2(badge.left() + 1.0, badge.bottom() - 1.0);
                            let br = egui::pos2(badge.right() - 1.0, badge.bottom() - 1.0);
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![top, br, bl],
                                crate::theme::DANGER,
                                egui::Stroke::NONE,
                            ));
                            ui.painter().text(
                                egui::pos2(c.x, c.y + 2.0),
                                egui::Align2::CENTER_CENTER,
                                "!",
                                egui::FontId::proportional(12.0),
                                crate::theme::INK,
                            );
                            ui.label(
                                RichText::new(&message)
                                    .family(crate::theme::strong_family())
                                    .color(crate::theme::TEXT),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let btn = ui.button("Dismiss");
                                    if crate::theme::named(
                                        btn,
                                        &format!("Dismiss notice for projector {name}"),
                                    )
                                    .clicked()
                                    {
                                        crate::editor::displays::dismiss_unplugged(
                                            editor.session_id,
                                            &name,
                                        );
                                    }
                                },
                            );
                        });
                    })
                    .response;
                ui.painter().vline(
                    frame.rect.left() + 2.0,
                    frame.rect.shrink(2.0).y_range(),
                    egui::Stroke::new(4.0, crate::theme::DANGER),
                );
            }
        });
}

/// The status line under a live show: windows, frame rate, a busy computer, the last thing
/// that happened, and what the lab last did.
fn status(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &PanelState,
    monitors: &[super::super::MonitorInfo],
    pace: &crate::editor::pace::Pace,
) {
    egui::Panel::bottom("lumap-live-status").show(ui, |ui| {
        let fps = pace.fps();
        // A window whose display is unplugged is not there.
        let windows = editor
            .open_outputs
            .iter()
            .filter_map(|id| editor.project.output(id))
            .filter(|o| !super::super::outputs::waiting_for_monitor(o, monitors))
            .count();
        // "Smooth", or how many pictures the projectors missed and what is heavy; the numbers
        // are on hover.
        let now = Instant::now();
        let missed = pace.missed.last_minute(now);
        let has_late = !editor.sources.late_sources().is_empty();
        let osc_line = match &editor.osc {
            Some(s) => format!("OSC {}", s.local_addr()),
            None => "OSC off".into(),
        };
        // Avoid duplicating the raw-id late text when `slow_look_pill` renders the named notice
        // and Lighter button right beside it.
        let fps_line = if missed == 0 && has_late {
            format!(
                "{} · {osc_line}",
                lumap_core::words::count(windows, "projector window"),
            )
        } else {
            format!(
                "{} · {} · {osc_line}",
                lumap_core::words::count(windows, "projector window"),
                pace.said(now, &editor.sources),
            )
        };
        let fps_color = if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
            crate::theme::LIVE
        } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
            crate::theme::SIGNAL
        } else {
            crate::theme::MUTED
        };
        ui.horizontal(|ui| {
            let mut hover = crate::editor::flight::numbers(pace, now);
            let heavy = editor.sources.heaviest_sources(3);
            if !heavy.is_empty() {
                let list: Vec<String> = heavy
                    .into_iter()
                    .map(|(id, ms)| format!("{id} {ms:.1} ms"))
                    .collect();
                hover.push_str("\nHeaviest sources: ");
                hover.push_str(&list.join(", "));
            }
            ui.label(RichText::new(fps_line).color(fps_color).small())
                .on_hover_text(hover);
            if let Some(msg) = pace.busy_message() {
                crate::theme::pill(ui, &msg, true);
            }
            super::status_bar::slow_look_pill(ui, editor);
            crate::editor::trouble_marks::status(ui, editor);
            osc_refused_ui::status(ui, editor);
            if let Some(mark) = editor.autosave_status_mark() {
                ui.label(RichText::new(mark).color(crate::theme::WARNING).small());
            }
            ui.label(
                RichText::new("Escape twice unlocks the editor")
                    .small()
                    .color(crate::theme::MUTED),
            );
            if !editor.status.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(&editor.status)
                            .small()
                            .color(crate::theme::MUTED),
                    )
                    .truncate(),
                );
            }
            if state.lab.active {
                if let Some(line) = &state.lab.last_line {
                    ui.add(
                        egui::Label::new(RichText::new(line).small().color(crate::theme::SIGNAL))
                            .truncate(),
                    );
                }
            }
        });
    });
}

/// The middle of a live show: every projector's picture, as large as fits.
fn stage(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    format: wgpu::TextureFormat,
    displays: &[super::super::MonitorInfo],
) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(crate::theme::CANVAS_BG)
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ui, |ui| {
            let shown = editor.project.outputs.iter().filter(|o| o.enabled).count();
            if shown == 0 {
                crate::theme::empty_state(
                    ui,
                    "No projector is on",
                    "Unlock the editor and switch a projector on in Rig.",
                );
                return;
            }
            crate::theme::section_header(ui, "Projectors");
            let avail = ui.available_size();
            let usable_x = (avail.x - ui.spacing().scroll.allocated_width()).max(0.0);
            let per_row = if usable_x > 620.0 { shown.min(2) } else { 1 };
            let rows = shown.div_ceil(per_row);
            let by_width = (usable_x / per_row as f32 - 16.0) * 9.0 / 16.0;
            let by_height = avail.y / rows as f32 - 16.0;
            let height = by_width.min(by_height).clamp(60.0, 420.0);
            egui::ScrollArea::vertical()
                .id_salt("lumap-live-stage-scroll")
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        bus::monitors(ui, editor, format, displays, height);
                    });
                });
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::demo_project;

    #[test]
    fn unplug_notice_stays_across_status_changes_never_takes_focus_and_dismisses() {
        let e = Editor::new(demo_project(), None);
        let session = e.session_id;
        crate::editor::displays::note_unplugged(session, &["Left"]);

        let mut h = egui_kittest::Harness::new_ui_state(
            |ui, editor: &mut Editor| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                unplug_notice_panel(ui, editor);
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.label(&editor.status);
                });
            },
            e,
        );
        h.run_steps(2);
        let expected =
            "Projector Left is gone. The show goes on at the others. Plug it in and it comes back.";
        assert!(h.query_by_label(expected).is_some());
        assert!(
            h.ctx.memory(|m| m.focused().is_none()),
            "notice must never steal focus"
        );

        // Two unrelated status changes later, the notice is still there.
        h.state_mut().status = "Cue 2 running.".into();
        h.run_steps(2);
        h.state_mut().status = "Master moved.".into();
        h.run_steps(2);
        assert!(h.query_by_label(expected).is_some());

        // Dismiss removes it.
        h.get_by_label("Dismiss notice for projector Left").click();
        h.run_steps(2);
        assert!(h.query_by_label(expected).is_none());
        assert!(crate::editor::displays::unplug_notices(session).is_empty());
    }

    #[test]
    fn live_status_names_slow_source_with_lighter_instead_of_smooth() {
        struct SlowOnce(bool);
        impl lumap_sources::FrameSource for SlowOnce {
            fn frame(&mut self, _t: f64) -> Option<std::sync::Arc<lumap_sources::Frame>> {
                if self.0 {
                    std::thread::sleep(Duration::from_millis(18));
                    self.0 = false;
                }
                Some(std::sync::Arc::new(lumap_sources::Frame::solid(
                    2,
                    2,
                    [0, 0, 0, 255],
                )))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        struct LiveRig {
            editor: Editor,
            state: PanelState,
            pace: crate::editor::pace::Pace,
        }

        let mut editor = Editor::new(demo_project(), None);
        editor.show_mode = true;
        editor.project.sources.push(lumap_core::project::Source {
            id: "winter".into(),
            kind: lumap_core::project::SourceKind::Screen(lumap_core::project::ScreenShare {
                called: "Winter window".into(),
                ..Default::default()
            }),
        });
        editor
            .sources
            .insert("winter".into(), Box::new(SlowOnce(true)));
        editor.sources.poll();
        assert!(editor.sources.is_late("winter"));

        let rig = LiveRig {
            editor,
            state: PanelState::default(),
            pace: crate::editor::pace::Pace::default(),
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 80.0))
            .build_ui_state(
                |ui, r: &mut LiveRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    status(ui, &r.editor, &r.state, &[], &r.pace);
                },
                rig,
            );
        h.run_steps(2);
        assert!(h.query_by_label("Winter window is slow here").is_some());
        assert!(h.query_by_label("Lighter").is_some());
        assert!(h.query_by_label("winter is slow here").is_none());
        assert!(h.query_by_label_contains("Smooth").is_none());
        h.get_by_label("Lighter").click();
        h.run_steps(1);
        let queued = h
            .ctx
            .data(|d| d.get_temp::<String>(egui::Id::unique("lumap.lighter_source")));
        assert_eq!(queued.as_deref(), Some("winter"));
    }
}
