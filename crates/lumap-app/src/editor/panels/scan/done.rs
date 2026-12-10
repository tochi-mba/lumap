//! What a finished scan found. The wall as the projector sees it, with the room's edges
//! glowing on it, everything that stands off the wall shaded by how far it stands off, and the
//! surfaces lumap found drawing themselves in, best first. While the reveal plays on the real
//! wall the same moments play here over the photo.

use super::super::super::scan::{reveal, Kind, ScanData, ScanSession, CAMERA_MOVED};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{caption, fit, inked, pane, spoken, texture, uv, ScanUi};
use crate::theme::{LIVE, SIGNAL};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use std::sync::Arc;
use std::time::Instant;

/// The found surfaces start drawing in this long after the results show, one this long after
/// the other, each taking this long (seconds).
const FIRST: f32 = 0.35;
const APART: f32 = 0.3;
const DRAWING: f32 = 0.7;
/// The most found surfaces drawn and listed.
const MOST: usize = 12;

/// The pictures of one projector's results, as textures.
pub(super) struct Results {
    /// The scan they show, by where it is kept.
    key: usize,
    photo: egui::TextureHandle,
    edges: egui::TextureHandle,
    relief: Option<egui::TextureHandle>,
    /// When they were first shown (egui time): the found surfaces draw in from then.
    shown: f64,
}

/// What a finished scan found.
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &Editor,
    session: &ScanSession,
    skipped: &[String],
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if session.kind == Kind::Drift {
        drift(ui, session, actions);
        return;
    }
    let scanned: Vec<String> = session
        .projectors()
        .filter(|id| editor.scans.get(id).is_some())
        .map(str::to_string)
        .collect();
    let ui_state = &mut state.scan_ui;
    let chosen = ui_state
        .chosen
        .clone()
        .filter(|c| scanned.contains(c))
        .or_else(|| scanned.first().cloned());
    if scanned.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for id in &scanned {
                if ui
                    .selectable_label(chosen.as_ref() == Some(id), id)
                    .clicked()
                {
                    ui_state.chosen = Some(id.clone());
                }
            }
        });
        ui.add_space(4.0);
    }
    if let Some(scan) = chosen.as_ref().and_then(|id| editor.scans.get(id)) {
        result(ui, editor, session, &scan, ui_state);
    }
    for problem in session.problems() {
        ui.label(RichText::new(problem).color(LIVE));
    }
    if !skipped.is_empty() {
        ui.label(
            RichText::new(format!(
                "Left out, because they are not on a display: {}.",
                skipped.join(", ")
            ))
            .weak()
            .small(),
        );
    }
    ui.add_space(6.0);
    controller_beacon_banner(ui, editor, state, actions);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "See them in Map").clicked() {
            actions.review_found = true;
        }
        if !scanned.is_empty()
            && ui
                .button("Show it on the wall")
                .on_hover_text(
                    "Draws the room's edges and found surfaces on the real wall for a few \
                     seconds — and flashes the pinned controller lightbar as the beam crosses \
                     it. If they sit beside the real edges, something moved: scan again.",
                )
                .clicked()
        {
            actions.scan_reveal = true;
        }
        if editor.scans.ready().len() > 1 && ui.button("Use measured blends").clicked() {
            actions.measured_blends = true;
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}

fn controller_beacon_banner(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    use super::super::super::scan::beacon::{describe_location, BeaconView};
    let connected = editor.game.gamepad_state.connected || editor.game.gamepad_state.hid_connected;
    let located = editor.project.game.located_controllers();
    let running = matches!(editor.game.beacon_view, Some(BeaconView::Running(_)));
    if !connected && located.is_empty() && editor.game.beacon_view.is_none() {
        return;
    }
    if running {
        ui.ctx().request_repaint();
    }
    let scan_btn_label =
        if let lumap_core::game::LampTarget::Pad(idx) = editor.project.game.lightbar.target {
            format!("Scan Pad {}", idx + 1)
        } else if editor.game.gamepad_state.hid_count > 1 {
            format!(
                "Scan all {} controllers",
                editor.game.gamepad_state.hid_count
            )
        } else {
            "Scan controller light".to_string()
        };
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(
            1.0,
            if running { SIGNAL } else { crate::theme::LINE },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &editor.game.beacon_view {
                Some(BeaconView::Running(msg)) => {
                    ui.horizontal_wrapped(|ui| {
                        crate::theme::pill(ui, "Locating controller", true);
                        ui.label(RichText::new(msg.as_str()).small());
                        if ui.small_button("Cancel locate").clicked() {
                            actions.locate_controller = Some(false);
                        }
                    });
                }
                Some(BeaconView::Failed(why)) => {
                    ui.label(RichText::new(why).color(LIVE).small());
                    ui.horizontal_wrapped(|ui| {
                        if connected && ui.small_button("Retry controller light").clicked() {
                            actions.locate_controller = Some(true);
                        }
                        if ui.small_button("Skip controller").clicked() {
                            actions.locate_controller = Some(false);
                            state.scan_ui.dismiss_beacon = true;
                        }
                    });
                }
                None => {
                    if !located.is_empty() {
                        let is_edge = editor.scans.ready().iter().any(|s| {
                            super::super::super::light_bridge::resolve_all_pads(
                                editor,
                                &s.projector,
                            )
                            .iter()
                            .any(|p| p.edge)
                        });
                        let pill_text = if let Some(sum) = editor
                            .game
                            .beacon_summary
                            .as_ref()
                            .filter(|s| s.total_probed > 1)
                        {
                            format!("{} of {} in view", located.len(), sum.total_probed)
                        } else {
                            "Controller pinned".to_string()
                        };
                        let loc_text = located
                            .iter()
                            .map(|l| describe_location(l))
                            .collect::<Vec<_>>()
                            .join(" · ");
                        ui.horizontal_wrapped(|ui| {
                            crate::theme::pill(ui, &pill_text, true);
                            ui.label(RichText::new(loc_text).small());
                            if let Some(sum) = &editor.game.beacon_summary {
                                if !sum.out_of_view_hids.is_empty() {
                                    let oov = sum
                                        .out_of_view_hids
                                        .iter()
                                        .map(|i| format!("Pad {}", i + 1))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    ui.label(
                                        RichText::new(format!("{oov} out of view (free for play)"))
                                            .weak()
                                            .small(),
                                    );
                                }
                            }
                            if is_edge {
                                ui.label(
                                    RichText::new(
                                        "Edge portal · sweep & Light Bridge jump off nearest wall edge",
                                    )
                                    .weak()
                                    .small(),
                                );
                            }
                            if connected && ui.small_button("Re-locate controller").clicked() {
                                actions.locate_controller = Some(true);
                            }
                        });
                    } else if connected && !state.scan_ui.dismiss_beacon {
                        let prompt = if editor.game.gamepad_state.hid_count > 1 {
                            format!(
                                "{} controllers connected — pulse each lightbar to locate prop pad(s) in view?",
                                editor.game.gamepad_state.hid_count
                            )
                        } else {
                            "Controller connected — also locate its position in the room using its lightbar?"
                                .to_string()
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(prompt).small());
                            if crate::theme::primary_button(ui, &scan_btn_label).clicked() {
                                actions.locate_controller = Some(true);
                            }
                            if ui.button("Skip controller").clicked() {
                                state.scan_ui.dismiss_beacon = true;
                            }
                        });
                    }
                }
            }
        });
}

/// One projector's results: the picture, and beside it the facts.
fn result(
    ui: &mut egui::Ui,
    editor: &Editor,
    session: &ScanSession,
    scan: &Arc<ScanData>,
    ui_state: &mut ScanUi,
) {
    let t = ui.input(|i| i.time);
    let key = Arc::as_ptr(scan) as usize;
    if ui_state.results.as_ref().is_none_or(|r| r.key != key) {
        let ctx = ui.ctx();
        let soft = egui::TextureOptions::LINEAR;
        ui_state.results = Some(Results {
            key,
            photo: texture(ctx, "scan-photo", &scan.photo, soft),
            edges: texture(ctx, "scan-edges", &reveal::glow(&scan.edges, 960), soft),
            relief: scan
                .relief(480)
                .map(|relief| texture(ctx, "scan-relief", &relief, soft)),
            shown: t,
        });
    }
    let took = ui_state
        .began
        .zip(ui_state.ended)
        .map(|(began, ended)| ended - began);
    let mut flat = ui_state.flat;
    let Some(results) = &ui_state.results else {
        return;
    };
    let width = (ui.available_width() * 0.62).floor();
    let size = egui::vec2(width, (width * 9.0 / 16.0).round());
    ui.horizontal_top(|ui| {
        let (rect, response) = pane(ui, size, "What the projector sees");
        let (pw, ph) = (scan.photo.width.max(1), scan.photo.height.max(1));
        let picture = fit(rect, pw as f32 / ph as f32);
        let painter = ui.painter_at(rect);
        painter.image(results.photo.id(), picture, uv(), Color32::WHITE);
        if let (false, Some(relief)) = (flat, &results.relief) {
            painter.image(relief.id(), picture, uv(), SIGNAL.gamma_multiply(0.4));
        }
        let playing = editor
            .reveal
            .as_ref()
            .filter(|r| r.covers(&scan.projector))
            .and_then(|r| r.at(Instant::now()));
        let ctrls: Vec<reveal::RevealController> =
            super::super::super::light_bridge::resolve_all_pads(editor, &scan.projector)
                .into_iter()
                .map(|p| reveal::RevealController {
                    pos: p.pos,
                    edge: p.edge,
                    hid_index: p.hid_index,
                    label: p.label,
                })
                .collect();
        if let Some(moment) = playing {
            // The reveal on the wall, as it is right now.
            let edges = results.edges.id();
            reveal::paint(
                &painter,
                picture,
                moment,
                edges,
                &scan.found,
                (pw, ph),
                0.75,
                &ctrls,
            );
            ui.ctx().request_repaint();
        } else {
            let edges = SIGNAL.gamma_multiply(0.3);
            painter.image(results.edges.id(), picture, uv(), edges);
            let age = (t - results.shown) as f32;
            if found(&painter, picture, scan, age) {
                ui.ctx().request_repaint();
            }
            if !ctrls.is_empty() {
                for c in &ctrls {
                    paint_controller_preview(&painter, picture, c, t as f32);
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
        caption(&painter, rect, "THROUGH THE PROJECTOR");
        if let Some(at) = response.hover_pos().filter(|p| picture.contains(*p)) {
            let nearest = ctrls
                .iter()
                .map(|c| {
                    let cp = egui::pos2(
                        picture.min.x + c.pos[0].clamp(0.0, 1.0) * picture.width(),
                        picture.min.y + c.pos[1].clamp(0.0, 1.0) * picture.height(),
                    );
                    (c, cp.distance(at))
                })
                .filter(|(_, d)| *d <= 20.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(c, _)| c);
            let tip = if let Some(c) = nearest {
                controller_hover_text(editor, scan, c)
            } else {
                let px = ((at.x - picture.min.x) / picture.width() * pw as f32) as u32;
                let py = ((at.y - picture.min.y) / picture.height() * ph as f32) as u32;
                standing(scan, px.min(pw - 1), py.min(ph - 1))
            };
            response.on_hover_text_at_pointer(tip);
        }
        ui.add_space(8.0);
        ui.vertical(|ui| {
            facts(ui, editor, session, scan, &ctrls, took);
            if results.relief.is_some() {
                let mut shade = !flat;
                ui.add_space(4.0);
                if ui
                    .checkbox(&mut shade, "Shade what stands off the wall")
                    .on_hover_text(
                        "Everything the scan found in front of the wall, or on another wall: \
                         the stronger the shade, the further off it stands.",
                    )
                    .changed()
                {
                    flat = !shade;
                }
            }
        });
    });
    ui_state.flat = flat;
}

/// What stands at a projector pixel: the wall, something off it, or nothing the camera saw.
fn standing(scan: &ScanData, x: u32, y: u32) -> String {
    match scan.off_wall(x, y) {
        Some((off, true)) => format!("{off:.0} px off the wall"),
        Some((_, false)) => "On the wall".into(),
        None if scan.map.get(x, y).is_none() => "Not seen by the camera".into(),
        None => format!("Projector pixel {x}, {y}"),
    }
}

/// Draws the found surfaces as far as they have drawn in `age` seconds after the results
/// showed: each outline runs round its surface, then its name appears. True while any is
/// still drawing.
fn found(painter: &egui::Painter, picture: Rect, scan: &ScanData, age: f32) -> bool {
    let (w, h) = (
        scan.photo.width.max(1) as f32,
        scan.photo.height.max(1) as f32,
    );
    let mut drawing = false;
    for (i, surface) in scan.found.iter().take(MOST).enumerate() {
        let share = ((age - FIRST - APART * i as f32) / DRAWING).clamp(0.0, 1.0);
        drawing |= share < 1.0;
        if share <= 0.0 {
            continue;
        }
        let points: Vec<Pos2> = surface
            .points
            .iter()
            .map(|p| {
                egui::pos2(
                    picture.min.x + p.x as f32 / w * picture.width(),
                    picture.min.y + p.y as f32 / h * picture.height(),
                )
            })
            .collect();
        // Slow, fast, slow.
        let eased = share * share * (3.0 - 2.0 * share);
        let line = reveal::drawn(&points, eased);
        if line.len() > 1 {
            painter.add(egui::Shape::line(line, Stroke::new(2.0, SIGNAL)));
        }
        if let (true, Some(first)) = (share >= 1.0, points.first()) {
            inked(
                painter,
                *first + egui::vec2(5.0, 4.0),
                egui::Align2::LEFT_TOP,
                &surface.label,
                11.0,
                SIGNAL,
            );
        }
    }
    drawing
}

fn controller_hover_text(
    editor: &Editor,
    scan: &ScanData,
    ctrl: &reveal::RevealController,
) -> String {
    let located = editor.project.game.located_controllers();
    let loc = located
        .iter()
        .copied()
        .find(|l| ctrl.hid_index.is_some() && l.hid_index == ctrl.hid_index)
        .or_else(|| located.first().copied());
    if ctrl.edge {
        let cam = loc.map_or([0.0, 0.0], |l| l.camera_pos);
        format!(
            "{} edge portal (camera {:.0}%, {:.0}% -> {} {:.0}%, {:.0}%). \
             Use \"Show it on the wall\" to flash its LED as the sweep crosses.",
            ctrl.label,
            cam[0] * 100.0,
            cam[1] * 100.0,
            scan.projector,
            ctrl.pos[0] * 100.0,
            ctrl.pos[1] * 100.0
        )
    } else if let Some(surf) = loc.and_then(|l| l.surface_id.as_deref()) {
        format!(
            "{} on {surf} ({}: {:.0}%, {:.0}%). \
             Use \"Show it on the wall\" to flash its LED as the sweep crosses.",
            ctrl.label,
            scan.projector,
            ctrl.pos[0] * 100.0,
            ctrl.pos[1] * 100.0
        )
    } else {
        format!(
            "{} in {} ({:.0}%, {:.0}%). \
             Use \"Show it on the wall\" to flash its LED as the sweep crosses.",
            ctrl.label,
            scan.projector,
            ctrl.pos[0] * 100.0,
            ctrl.pos[1] * 100.0
        )
    }
}

fn paint_controller_preview(
    painter: &egui::Painter,
    picture: Rect,
    ctrl: &reveal::RevealController,
    time_s: f32,
) {
    let at = egui::pos2(
        picture.min.x + ctrl.pos[0].clamp(0.0, 1.0) * picture.width(),
        picture.min.y + ctrl.pos[1].clamp(0.0, 1.0) * picture.height(),
    );
    let pulse = 0.5 + 0.5 * (time_s * 3.0).sin();
    let cyan = Color32::from_rgb(56, 189, 248);
    let r = (picture.height() * 0.025).max(8.0);
    painter.circle_filled(at, r * (1.55 + 0.35 * pulse), cyan.gamma_multiply(0.16));
    painter.circle_stroke(
        at,
        r * 1.08,
        Stroke::new(3.2, Color32::from_black_alpha(170)),
    );
    painter.circle_stroke(at, r * (0.95 + 0.08 * pulse), Stroke::new(1.8, cyan));
    painter.circle_filled(at, r * 0.3, Color32::WHITE);

    if ctrl.edge {
        let dir = if ctrl.pos[0] >= 0.9 {
            egui::vec2(1.0, 0.0)
        } else if ctrl.pos[0] <= 0.1 {
            egui::vec2(-1.0, 0.0)
        } else if ctrl.pos[1] >= 0.9 {
            egui::vec2(0.0, 1.0)
        } else if ctrl.pos[1] <= 0.1 {
            egui::vec2(0.0, -1.0)
        } else {
            egui::vec2(1.0, 0.0)
        };
        let perp = egui::vec2(-dir.y, dir.x);
        let tip = at + dir * (r * 1.9);
        let back = at + dir * (r * 1.3);
        let st = Stroke::new(1.8, cyan);
        painter.line_segment([back + perp * (r * 0.38), tip], st);
        painter.line_segment([back - perp * (r * 0.38), tip], st);
    }

    let label = if ctrl.edge {
        format!("{} ->", ctrl.label)
    } else {
        ctrl.label.clone()
    };
    let flip_x = ctrl.pos[0] > 0.78;
    let flip_y = ctrl.pos[1] > 0.88;
    let align = match (flip_x, flip_y) {
        (true, true) => egui::Align2::RIGHT_BOTTOM,
        (true, false) => egui::Align2::RIGHT_TOP,
        (false, true) => egui::Align2::LEFT_BOTTOM,
        (false, false) => egui::Align2::LEFT_TOP,
    };
    let offset = egui::vec2(
        if flip_x { -(r + 5.0) } else { r + 5.0 },
        if flip_y { -(r * 0.6) } else { -(r * 0.5) },
    );
    inked(painter, at + offset, align, &label, 11.0, cyan);
}

/// The facts of one projector's scan.
fn facts(
    ui: &mut egui::Ui,
    editor: &Editor,
    session: &ScanSession,
    scan: &ScanData,
    ctrls: &[reveal::RevealController],
    took: Option<f64>,
) {
    ui.label(
        RichText::new(&scan.projector)
            .family(crate::theme::strong_family())
            .size(17.0),
    );
    ui.label(format!("{:.0}% seen", scan.stats.coverage * 100.0))
        .on_hover_text("The share of this projector's pixels the camera saw.");
    let cut = scan.map.cut_off_edges(scan.corr.cam_w, scan.corr.cam_h);
    if let Some(edge) = cut.first() {
        ui.label(
            RichText::new(format!("cut off at the {edge:?}: aim the camera wider").to_lowercase())
                .color(LIVE),
        );
    }
    ui.label(format!("{} surface(s) found", scan.found.len()));
    for (i, surface) in scan.found.iter().take(MOST).enumerate() {
        ui.label(
            RichText::new(format!("{}. {}", i + 1, surface.label))
                .weak()
                .small(),
        );
    }
    let cyan = Color32::from_rgb(56, 189, 248);
    for c in ctrls {
        let summary = if c.edge {
            format!(
                "{} · edge portal ({:.0}%, {:.0}%)",
                c.label,
                c.pos[0] * 100.0,
                c.pos[1] * 100.0
            )
        } else {
            format!(
                "{} · in beam ({:.0}%, {:.0}%)",
                c.label,
                c.pos[0] * 100.0,
                c.pos[1] * 100.0
            )
        };
        ui.label(RichText::new(summary).color(cyan).small())
            .on_hover_text(controller_hover_text(editor, scan, c));
    }
    if let Some(sum) = &editor.game.beacon_summary {
        if !sum.out_of_view_hids.is_empty() {
            let oov = sum
                .out_of_view_hids
                .iter()
                .map(|i| format!("Pad {}", i + 1))
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(
                RichText::new(format!(
                    "{oov} out of camera view (stays free for gameplay)"
                ))
                .weak()
                .small(),
            );
        }
    }
    if scan.stats.troubles.iter().any(|t| t.kind == "washed") {
        // Said first: it is the room, and it is the easiest thing to put right.
        ui.label(
            RichText::new(
                "Daylight washed out the pale surfaces: close the curtains or scan after dark.",
            )
            .color(LIVE),
        );
    }
    for trouble in &scan.stats.troubles {
        let what = match trouble.kind.as_str() {
            "clipped" => "Too bright to read",
            "washed" => "Washed out by room light",
            _ => "Blurred",
        };
        let [x, y, w, h] = trouble.area;
        ui.label(
            RichText::new(format!("{what} near ({}, {})", x + w / 2, y + h / 2))
                .color(LIVE)
                .small(),
        )
        .on_hover_text(&trouble.text);
    }
    ui.add_space(4.0);
    let (cw, ch) = scan.stats.camera_size;
    let (pw, ph) = scan.stats.projector_size;
    ui.label(
        RichText::new(format!("{pw} x {ph} projector, {cw} x {ch} camera"))
            .weak()
            .small(),
    );
    if let Some(took) = took {
        ui.label(
            RichText::new(format!("Scanned in {}", spoken(took)))
                .weak()
                .small(),
        );
    }
    if let Some(lag) = session.lag().filter(|l| l.as_millis() >= 250) {
        ui.label(
            RichText::new(format!(
                "The camera ran {:.1} s behind; lumap waited for it.",
                lag.as_secs_f64()
            ))
            .weak()
            .small(),
        );
    }
}

/// What a drift check found.
fn drift(ui: &mut egui::Ui, session: &ScanSession, actions: &mut Actions) {
    let reports = session.drifts();
    for d in reports {
        let text = if d.camera_moved > CAMERA_MOVED {
            format!(
                "{}: the camera moved since the scan. Scan again.",
                d.projector
            )
        } else if d.mean < 2.0 {
            format!("{}: where it was scanned.", d.projector)
        } else {
            format!("{}: moved {:.0} px since its scan.", d.projector, d.mean)
        };
        ui.label(text);
    }
    for problem in session.problems() {
        ui.label(RichText::new(problem).color(LIVE));
    }
    ui.horizontal(|ui| {
        if reports.iter().any(|d| d.mean >= 2.0)
            && crate::theme::primary_button(ui, "Re-align").clicked()
        {
            actions.scan = Some((Kind::Realign, None));
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
}
