//! Bottom status strip: Ableton-style Info View, FPS/bottleneck telemetry, Blender-style
//! Dynamic Keymap Hint Bar, moved-camera notice, and update banner.

use super::super::canvas::CanvasState;
use super::super::{Editor, Selection};
use super::shell::Workspace;
use super::Actions;
use eframe::egui::{self, RichText};
use std::time::Instant;

/// Inputs for rendering the bottom status strip.
pub struct StatusBarCtx<'a> {
    /// Active show editor state.
    pub editor: &'a Editor,
    /// Live canvas state and hover telemetry.
    pub canvas: &'a CanvasState,
    /// Frame pace / bottleneck tracker.
    pub pace: &'a crate::editor::pace::Pace,
    /// Current monotonic timestamp.
    pub now: Instant,
    /// Update banner state.
    pub banner: &'a crate::update::flow::Banner,
    /// Camera drift / moved-rig watch state.
    pub moved: &'a crate::editor::moved::Watch,
    /// Whether start-up is keeping the existing room calibration.
    pub keeping_room: bool,
    /// Active top-level studio workspace.
    pub workspace: Workspace,
    /// Current canvas selection.
    pub selection: &'a Selection,
    /// Hovered control description for the Info View (from previous/header hover).
    pub info_hint: Option<&'a str>,
    /// The warning while the app draws without a graphics card, from the flight recorder.
    pub cpu: Option<&'a str>,
}

/// Bottom status strip.
#[allow(clippy::too_many_lines)]
pub fn status_bar(ui: &mut egui::Ui, ctx: &StatusBarCtx<'_>, actions: &mut Actions) {
    let StatusBarCtx {
        editor,
        canvas,
        pace,
        now,
        banner,
        moved,
        keeping_room,
        workspace,
        selection,
        info_hint,
        cpu,
    } = *ctx;
    let vp_w = ui.ctx().content_rect().width();
    let show_mode = editor.show_mode;
    let outputs_open = !editor.open_outputs.is_empty();
    egui::Panel::bottom("lumap-status").show(ui, |ui| {
        ui.horizontal(|ui| {
            update_banner(ui, banner, actions);
            camera_moved(ui, moved, show_mode, outputs_open, actions);
            if editor.power.eco_active || editor.power.pad_low {
                let pill_label = if editor.power.pad_low && !editor.power.eco_active {
                    "Pad low"
                } else {
                    "Eco"
                };
                if crate::theme::interactive_pill_solid(
                    ui,
                    pill_label,
                    crate::theme::WARNING,
                    crate::theme::INK,
                )
                .on_hover_ui(|ui| {
                    ui.label(format!("Power saving active: {}", editor.power.reason));
                    if let Some(pct) = editor.power.laptop_percent {
                        ui.label(format!(
                            "Laptop battery: {pct}% ({})",
                            if editor.power.plugged {
                                "plugged in"
                            } else {
                                "on battery"
                            }
                        ));
                    }
                    if let Some(dim) = editor.power.controller_dim {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let pct = (dim.factor * 100.0).round() as u32;
                        ui.label(format!("Controller lightbar dimmed to {pct}%"));
                    }
                    ui.label("Click to open Settings → Power & battery.");
                })
                .clicked()
                {
                    actions.open_settings = true;
                }
                ui.separator();
            }
            if keeping_room {
                crate::theme::pill_tone(ui, "Keeping room", crate::theme::PillTone::Signal)
                    .on_hover_text(
                        "Starts with the computer and relaunches automatically if it stalls.",
                    );
                ui.separator();
            }
            if let Some(said) = cpu {
                ui.label(
                    RichText::new("No graphics card")
                        .color(crate::theme::WARNING)
                        .family(crate::theme::strong_family()),
                )
                .on_hover_text(said);
                super::dialogs::help_topics::why_link_button(
                    ui,
                    "No graphics card",
                    show_mode,
                    outputs_open,
                );
                ui.separator();
            }
            if let Some(msg) = pace.busy_message() {
                ui.label(
                    RichText::new(&msg)
                        .color(crate::theme::DANGER_FG)
                        .family(crate::theme::strong_family()),
                );
                super::dialogs::help_topics::why_link_button(ui, &msg, show_mode, outputs_open);
                ui.separator();
            }
            slow_look_notice(ui, editor);
            let lagging = editor.sources.lagging_videos();
            if let Some((worst_id, worst_s)) = lagging.first() {
                let tip: String = lagging
                    .iter()
                    .map(|(id, s)| format!("{id}: {s:.1} s behind"))
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.label(
                    RichText::new(format!("Video behind: {worst_id} ({worst_s:.1} s)"))
                        .color(crate::theme::WARNING),
                )
                .on_hover_text(tip);
                super::dialogs::help_topics::why_link_button(
                    ui,
                    "video behind",
                    show_mode,
                    outputs_open,
                );
                ui.separator();
            }
            if crate::editor::trouble_marks::status(ui, editor) {
                super::dialogs::help_topics::why_link_button(
                    ui,
                    "no picture",
                    show_mode,
                    outputs_open,
                );
                ui.separator();
            }
            if crate::editor::panels::show_mode::osc_refused_ui::status(ui, editor) {
                super::dialogs::help_topics::why_link_button(
                    ui,
                    "osc message refused",
                    show_mode,
                    outputs_open,
                );
                ui.separator();
            }
            if crate::editor::shortcuts::live_keys::is_live_sound_muted(ui.ctx()) {
                ui.label(
                    RichText::new(crate::editor::shortcuts::live_keys::LIVE_MUTED_TEXT)
                        .color(crate::theme::WARNING)
                        .small(),
                );
                ui.separator();
            }
            if let Some(mark) = editor.autosave_status_mark() {
                ui.label(RichText::new(mark).color(crate::theme::WARNING).small());
                super::dialogs::help_topics::why_link_button(ui, mark, show_mode, outputs_open);
                ui.separator();
            }
            let selected = editor.selected_surfaces();
            if selected.len() > 1 {
                ui.label(RichText::new(format!("{} surfaces selected", selected.len())).weak());
                ui.separator();
            }
            let osc_lbl = match &editor.osc {
                Some(s) => format!("OSC {}", s.local_addr().port()),
                None => "OSC off".into(),
            };
            let osc_color = if editor.osc.is_some() {
                crate::theme::SIGNAL
            } else {
                crate::theme::INFO
            };
            if ui
                .link(
                    crate::theme::mono_small(&osc_lbl)
                        .underline()
                        .color(osc_color),
                )
                .on_hover_text("Opens the OSC card in Perform, Control")
                .clicked()
            {
                actions.open_control_tab = true;
            }
            let info_text =
                info_hint.map_or_else(|| default_info_hint(workspace, selection), str::to_string);
            if vp_w >= 860.0 {
                ui.separator();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                fps_readout(ui, editor, pace);
                ui.separator();
                if ui
                    .add(
                        egui::Button::new(
                            crate::theme::mono_text(format!("{:.0}%", canvas.zoom * 100.0)).weak(),
                        )
                        .frame(false)
                        .min_size(egui::vec2(48.0, 0.0)),
                    )
                    .on_hover_text(
                        "Click or press 0 to reset zoom, scroll to zoom, middle-drag to pan",
                    )
                    .clicked()
                {
                    actions.reset_zoom = true;
                }
                ui.separator();
                if ui
                    .add(crate::theme::Switch::toggle(
                        canvas.handles.snap,
                        "Snap corners",
                    ))
                    .on_hover_text(crate::editor::handles::SNAP_HINT)
                    .clicked()
                {
                    actions.toggle_snap = true;
                }
                ui.separator();
                if editor.dirty {
                    // Kept means it survives a crash, the untitled show's draft too.
                    let label = if editor.autosaved.is_some() {
                        "kept, not saved yet".to_string()
                    } else {
                        let secs = editor.autosave_due_in(now).as_secs();
                        format!("not saved yet · kept in {secs:2}s")
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                crate::theme::mono_text(label).color(crate::theme::WARNING),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Click to save now (Ctrl+S)")
                        .clicked()
                    {
                        actions.save = true;
                    }
                } else {
                    ui.label(RichText::new("saved").weak());
                }
                if vp_w >= 1180.0 {
                    keymap_hints(ui, workspace, selection);
                }
                // Last, so it is cut to the room the rest leaves and never runs under it.
                if ui.available_width() >= 96.0 {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                        let hint = RichText::new(&info_text).small().color(crate::theme::MUTED);
                        ui.add(egui::Label::new(hint).truncate())
                            .on_hover_text(info_text);
                    });
                }
            });
        });
    });
}

fn default_info_hint(workspace: Workspace, selection: &Selection) -> String {
    match (workspace, selection) {
        (Workspace::Design, Selection::Surface { id, .. }) => {
            format!("Surface {id}: drag corners to warp, arrows nudge (Shift = 10 px)")
        }
        (Workspace::Rig, Selection::Output(id)) => {
            format!("Projector {id}: drag on stage to place, or inspect blend & calibration")
        }
        _ => workspace.hint().to_string(),
    }
}

fn keymap_hints(ui: &mut egui::Ui, workspace: Workspace, selection: &Selection) {
    let hints: &[(&str, &str)] = match (workspace, selection) {
        (Workspace::Rig, _) => &[("1-5", "Workspaces"), ("I", "Flash names"), ("F10", "Live")],
        (Workspace::Design, Selection::Surface { .. }) => &[
            ("G", "Grid overlay"),
            ("S", "Snap edges"),
            ("Arrows", "Nudge"),
            ("Ctrl+Z", "Undo edit"),
        ],
        (Workspace::Design, _) => &[("T", "Stage/Wall"), ("Ctrl+K", "Palette")],
        (Workspace::Ambient, _) => &[("B", "Blackout"), ("Ctrl+K", "Palette")],
        (Workspace::Interactive, _) => &[("Space", "Action"), ("B", "Blackout"), ("Esc", "Exit")],
        (Workspace::Perform, _) => &[
            ("Space", "Next cue"),
            ("C", "Keep look"),
            ("B", "Blackout"),
            ("F10", "Live"),
        ],
    };
    ui.separator();
    for (key, desc) in hints.iter().rev() {
        ui.label(RichText::new(*desc).small().weak());
        crate::theme::keycap(ui, key);
    }
}

/// Frame-rate status readout: warns under 30 fps and shows slowest part + heavy sources on hover.
fn fps_readout(ui: &mut egui::Ui, editor: &Editor, pace: &crate::editor::pace::Pace) {
    let fps = pace.fps();
    let label = if let Some(costs) = pace.costs() {
        let (part, ms) = costs.bottleneck();
        format!("{fps:3.0} fps · {part:<7} {ms:3.0} ms")
    } else {
        format!("{fps:3.0} fps")
    };
    let text = if pace.is_busy() || (fps > 0.0 && fps < crate::editor::pace::BUSY_FPS) {
        crate::theme::mono_text(label).color(crate::theme::DANGER_FG)
    } else if fps > 0.0 && fps < crate::editor::pace::WARN_FPS {
        crate::theme::mono_text(label).color(crate::theme::WARNING)
    } else {
        crate::theme::mono_text(label).weak()
    };
    let slot = egui::vec2(188.0, ui.spacing().interact_size.y);
    let resp = ui
        .allocate_ui_with_layout(
            slot,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| ui.label(text),
        )
        .inner;
    resp.on_hover_ui(|ui| {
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
        let late = editor.sources.late_sources();
        if !late.is_empty() {
            let list: Vec<String> = late.iter().map(|id| slow_source_name(editor, id)).collect();
            tip.push_str("\nSlow here: ");
            tip.push_str(&list.join(", "));
        }
        ui.label(tip);
    });
}

fn slow_source_name(editor: &Editor, id: &str) -> String {
    match editor.project.source(id).map(|s| &s.kind) {
        Some(lumap_core::project::SourceKind::Generator { pattern, .. }) => {
            pattern.label().to_string()
        }
        Some(lumap_core::project::SourceKind::Screen(share)) if !share.called.is_empty() => {
            share.called.clone()
        }
        _ => id.to_string(),
    }
}

fn ease_stage_for_divisor(divisor: u32) -> lumap_core::slow_looks::EaseStage {
    match divisor {
        0 | 1 => lumap_core::slow_looks::EaseStage::Full,
        2 => lumap_core::slow_looks::EaseStage::HalfResHalfRate,
        _ => lumap_core::slow_looks::EaseStage::QuarterRate,
    }
}

fn can_lower_screen_fps(editor: &Editor, id: &str) -> bool {
    matches!(
        editor.project.source(id).map(|s| &s.kind),
        Some(lumap_core::project::SourceKind::Screen(share)) if share.fps > 15
    )
}

/// Renders the slowest late source notice (``"<Name> is slow here"``) with a **Lighter** button,
/// backed by [`lumap_core::slow_looks::build_slow_report`]. Returns `true` when rendered.
pub(super) fn slow_look_pill(ui: &mut egui::Ui, editor: &Editor) -> bool {
    let late = editor.sources.late_sources();
    if late.is_empty() {
        return false;
    }
    let heavy = editor.sources.heaviest_sources(usize::MAX);
    let timings: Vec<lumap_core::slow_looks::SourceTiming> = late
        .iter()
        .map(|id| {
            let draw_ms = heavy
                .iter()
                .find_map(|(hid, ms)| (*hid == id.as_str()).then_some(f64::from(*ms)))
                .unwrap_or(0.0);
            lumap_core::slow_looks::SourceTiming {
                id: id.clone(),
                display_name: slow_source_name(editor, id),
                draw_ms,
                is_late: true,
                stage: ease_stage_for_divisor(editor.sources.rate_divisor(id)),
            }
        })
        .collect();
    let report = lumap_core::slow_looks::build_slow_report(&timings, f64::MAX);
    let Some(notice) = report.notice else {
        return false;
    };
    let tip = if report.slow_ids.len() == 1 {
        notice.detail.clone()
    } else {
        let all: Vec<String> = report
            .slow_ids
            .iter()
            .map(|s| slow_source_name(editor, s))
            .collect();
        format!("{}\nSlow here: {}", notice.detail, all.join(", "))
    };
    ui.label(
        RichText::new(&notice.headline)
            .color(crate::theme::WARNING)
            .family(crate::theme::strong_family()),
    )
    .on_hover_text(tip);
    let can_click = notice.can_step_lighter || can_lower_screen_fps(editor, &notice.primary_id);
    let hover = if !can_click {
        notice.detail.as_str()
    } else if editor.show_mode {
        "Reduce frame load safely while live (keeps the show running)."
    } else {
        "Step this source down to draw lighter here."
    };
    if ui
        .add_enabled(can_click, egui::Button::new(notice.action_label).small())
        .on_hover_text(hover)
        .on_disabled_hover_text(notice.detail.as_str())
        .clicked()
    {
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::unique("lumap.lighter_source"),
                notice.primary_id.clone(),
            );
        });
    }
    true
}

/// Shows the slowest late source (``"<Name> is slow here"``) with a safe "Lighter" step-down button.
fn slow_look_notice(ui: &mut egui::Ui, editor: &Editor) {
    if !slow_look_pill(ui, editor) {
        return;
    }
    super::dialogs::help_topics::why_link_button(
        ui,
        "is slow here",
        editor.show_mode,
        !editor.open_outputs.is_empty(),
    );
    ui.separator();
}

/// "Camera moved N px since the scan", with safe recovery choices. Quiet when it has not.
fn camera_moved(
    ui: &mut egui::Ui,
    moved: &crate::editor::moved::Watch,
    show_mode: bool,
    outputs_open: bool,
    actions: &mut Actions,
) {
    let Some(text) = moved.notice() else {
        return;
    };
    let tone = if moved.shifting {
        crate::theme::PillTone::Live
    } else {
        crate::theme::PillTone::Warning
    };
    crate::theme::pill_tone(ui, &text, tone);
    if moved.shifting {
        ui.separator();
        return;
    }
    if (moved.moved.is_some() || moved.can_realign().is_some())
        && crate::theme::primary_button(ui, "Scan the room again")
            .on_hover_text("Scan the room again with the camera where it is")
            .clicked()
    {
        actions.scan = Some((crate::editor::scan::Kind::Full, None));
    }
    if let Some((dx, dy)) = moved.can_realign() {
        if ui
            .button("Re-align")
            .on_hover_text("Only if the camera was nudged a little and nothing else moved.")
            .clicked()
        {
            actions.follow_camera = Some((dx, dy));
        }
    }
    super::dialogs::help_topics::why_link_button(ui, &text, show_mode, outputs_open);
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    struct StatusRig {
        editor: Editor,
        canvas: CanvasState,
        pace: crate::editor::pace::Pace,
        banner: crate::update::flow::Banner,
        moved: crate::editor::moved::Watch,
        actions: Actions,
        cpu: Option<String>,
    }

    #[test]
    fn osc_is_a_link_snap_is_a_toggle_and_rescan_is_plain_english() {
        let mut moved = crate::editor::moved::Watch::default();
        moved.moved = Some(crate::editor::moved::Seen {
            projector: "left".into(),
            dx: 12.0,
            dy: 0.0,
            moved: 12.0,
            score: 0.9,
            sure: true,
        });
        let rig = StatusRig {
            editor: Editor::new(demo_project(), None),
            canvas: CanvasState::default(),
            pace: crate::editor::pace::Pace::default(),
            banner: crate::update::flow::Banner::None,
            moved,
            actions: Actions::default(),
            cpu: crate::editor::flight::on_the_cpu(wgpu::DeviceType::Cpu, "llvmpipe"),
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 80.0))
            .build_ui_state(
                |ui, r: &mut StatusRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let sctx = StatusBarCtx {
                        editor: &r.editor,
                        canvas: &r.canvas,
                        pace: &r.pace,
                        now: Instant::now(),
                        banner: &r.banner,
                        moved: &r.moved,
                        keeping_room: false,
                        workspace: Workspace::Design,
                        selection: &Selection::None,
                        info_hint: None,
                        cpu: r.cpu.as_deref(),
                    };
                    status_bar(ui, &sctx, &mut r.actions);
                },
                rig,
            );
        h.run_steps(2);
        assert_eq!(
            h.get_by_label("OSC off").accesskit_node().role(),
            egui::accesskit::Role::Link
        );
        assert!(h
            .get_by_label("Snap corners")
            .accesskit_node()
            .toggled()
            .is_some());
        assert!(h.query_by_label("Scan the room again").is_some());
        assert!(
            h.query_by_label("No graphics card").is_some(),
            "drawing on the processor is said on the status bar"
        );
        h.get_by_label("OSC off").click();
        h.run_steps(1);
        assert!(h.state().actions.open_control_tab);
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn refused_osc_shows_in_status_bar_and_opens_list() {
        let mut editor = Editor::new(demo_project(), None);
        let server = lumap_control::OscServer::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr();
        editor.osc = Some(server);
        let client = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let pkt =
            lumap_control::feedback::OscFeedback::encode_patch(&lumap_core::params::ParamPatch {
                address: lumap_core::params::ParamAddress::parse("/surfce/door/opacity").unwrap(),
                value: lumap_core::params::ParamValue::Number(0.5),
            })
            .unwrap();
        client.send_to(&pkt, addr).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(3);
        while editor.osc_refused_count() == 0 && Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            editor.poll_osc();
        }
        assert_eq!(editor.osc_refused_count(), 1);
        let rig = StatusRig {
            editor,
            canvas: CanvasState::default(),
            pace: crate::editor::pace::Pace::default(),
            banner: crate::update::flow::Banner::None,
            moved: crate::editor::moved::Watch::default(),
            actions: Actions::default(),
            cpu: None,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 120.0))
            .build_ui_state(
                |ui, r: &mut StatusRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let sctx = StatusBarCtx {
                        editor: &r.editor,
                        canvas: &r.canvas,
                        pace: &r.pace,
                        now: Instant::now(),
                        banner: &r.banner,
                        moved: &r.moved,
                        keeping_room: false,
                        workspace: Workspace::Design,
                        selection: &Selection::None,
                        info_hint: None,
                        cpu: None,
                    };
                    status_bar(ui, &sctx, &mut r.actions);
                    crate::editor::panels::show_mode::osc_refused_ui::window(
                        ui.ctx(),
                        &mut r.editor,
                    );
                },
                rig,
            );
        h.run_steps(2);
        let expected =
            "1 OSC message refused. Last: /surfce/door/opacity is not an address lumap knows";
        assert!(h.query_by_label(expected).is_some());
        h.get_by_label(expected).click();
        h.run_steps(2);
        assert!(h.query_by_label("Refused OSC messages").is_some());
    }

    #[test]
    fn slow_source_shows_named_notice_and_lighter_queues_step_down() {
        struct SlowOnce(bool);
        impl lumap_sources::FrameSource for SlowOnce {
            fn frame(&mut self, _t: f64) -> Option<std::sync::Arc<lumap_sources::Frame>> {
                if self.0 {
                    std::thread::sleep(std::time::Duration::from_millis(18));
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

        let mut editor = Editor::new(demo_project(), None);
        editor.project.sources.push(lumap_core::project::Source {
            id: "winter".into(),
            kind: lumap_core::project::SourceKind::Generator {
                pattern: lumap_core::project::GeneratorKind::Aurora,
                speed: 1.0,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
        let expected_label = format!(
            "{} is slow here",
            lumap_core::project::GeneratorKind::Aurora.label()
        );
        editor
            .sources
            .insert("winter".into(), Box::new(SlowOnce(true)));
        editor.sources.poll();
        assert!(editor.sources.is_late("winter"));

        let rig = StatusRig {
            editor,
            canvas: CanvasState::default(),
            pace: crate::editor::pace::Pace::default(),
            banner: crate::update::flow::Banner::None,
            moved: crate::editor::moved::Watch::default(),
            actions: Actions::default(),
            cpu: None,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 80.0))
            .build_ui_state(
                |ui, r: &mut StatusRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let sctx = StatusBarCtx {
                        editor: &r.editor,
                        canvas: &r.canvas,
                        pace: &r.pace,
                        now: Instant::now(),
                        banner: &r.banner,
                        moved: &r.moved,
                        keeping_room: false,
                        workspace: Workspace::Design,
                        selection: &Selection::None,
                        info_hint: None,
                        cpu: None,
                    };
                    status_bar(ui, &sctx, &mut r.actions);
                },
                rig,
            );
        h.run_steps(2);
        assert!(h.query_by_label(expected_label.as_str()).is_some());
        h.get_by_label("Lighter").click();
        h.run_steps(1);
        let queued = h
            .ctx
            .data(|d| d.get_temp::<String>(egui::Id::unique("lumap.lighter_source")));
        assert_eq!(queued.as_deref(), Some("winter"));
    }

    #[test]
    fn slow_source_at_quarter_rate_disables_lighter_button() {
        struct SlowOnce(bool);
        impl lumap_sources::FrameSource for SlowOnce {
            fn frame(&mut self, _t: f64) -> Option<std::sync::Arc<lumap_sources::Frame>> {
                if self.0 {
                    std::thread::sleep(std::time::Duration::from_millis(18));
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

        let mut editor = Editor::new(demo_project(), None);
        editor.project.sources.push(lumap_core::project::Source {
            id: "winter".into(),
            kind: lumap_core::project::SourceKind::Generator {
                pattern: lumap_core::project::GeneratorKind::Aurora,
                speed: 1.0,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
        editor
            .sources
            .insert("winter".into(), Box::new(SlowOnce(true)));
        editor
            .sources
            .set_rate_divisors(std::collections::HashMap::from([("winter".into(), 4)]));
        editor.sources.poll();
        let rig = StatusRig {
            editor,
            canvas: CanvasState::default(),
            pace: crate::editor::pace::Pace::default(),
            banner: crate::update::flow::Banner::None,
            moved: crate::editor::moved::Watch::default(),
            actions: Actions::default(),
            cpu: None,
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 80.0))
            .build_ui_state(
                |ui, r: &mut StatusRig| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let sctx = StatusBarCtx {
                        editor: &r.editor,
                        canvas: &r.canvas,
                        pace: &r.pace,
                        now: Instant::now(),
                        banner: &r.banner,
                        moved: &r.moved,
                        keeping_room: false,
                        workspace: Workspace::Design,
                        selection: &Selection::None,
                        info_hint: None,
                        cpu: None,
                    };
                    status_bar(ui, &sctx, &mut r.actions);
                },
                rig,
            );
        h.run_steps(2);
        assert!(h.get_by_label("Lighter").accesskit_node().is_disabled());
    }
}
