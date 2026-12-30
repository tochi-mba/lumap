//! Aiming the camera. When the white and black photos show a view that would spoil the scan,
//! the scan stops and the sheet becomes an aiming aid: the camera's picture, large, with the
//! projection's outline following the camera as it is moved, a bar and an arrow on every side
//! the projection runs off, and a frame to fill when it is too small. Once the view has looked
//! right for a moment the scan checks again by itself.

use super::super::super::camera::CameraHub;
use super::super::super::scan::preview::aim_layers;
use super::super::super::scan::{ScanSession, AIM_HOLD};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::preflight::SWITCH_CAMERA;
use super::{camera_texture, caption, fit, inked, pane, texture, uv};
use crate::theme::{LIVE, SIGNAL, TEXT};
use eframe::egui::{self, Color32, Rect, RichText, Stroke};
use lumap_vision::framing::{Framing, Problem, Side};
use std::time::Instant;

/// The share of the camera's picture the dashed frame asks the projection to fill.
const FILL: f32 = 0.7;

/// Said when the picture is still burnt after lumap turned its own light down.
const TRIED_DIMMER: &str = "lumap already turned its own light down, and that was not enough.";

/// The projection's outline as textures, and the check of the view they came from.
pub(super) struct Aim {
    /// Which check: [`ScanSession::aim_count`].
    check: u64,
    outline: egui::TextureHandle,
    room: egui::TextureHandle,
}

/// Said when the camera sees none of the projector's light.
const BLIND_ADVICE: &str =
    "The camera does not see the projector's light. Turn it towards the lit \
     wall, or choose another camera.";

/// The aiming view: the picture, what is wrong, and what to do about it.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    session: &ScanSession,
    advice: &[String],
    max_h: f32,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    let shape = camera_texture(ui, state);
    // The view as the camera has it now; until its first live check, as the photos had it.
    let view = session.aim_view().or(session.framing());
    let check = session.aim_count();
    match view {
        Some(view) if state.scan_ui.aim.as_ref().is_none_or(|a| a.check != check) => {
            let (outline, room) = aim_layers(&view.footprint);
            let soft = egui::TextureOptions::LINEAR;
            state.scan_ui.aim = Some(Aim {
                check,
                outline: texture(ui.ctx(), "scan-aim-outline", &outline, soft),
                room: texture(ui.ctx(), "scan-aim-room", &room, soft),
            });
        }
        Some(_) => {}
        None => state.scan_ui.aim = None,
    }
    let guide = session.aim_guide();
    let good = view.is_some_and(Framing::good);
    let avail_w = ui.available_width();
    let max_pic_h = (max_h - 150.0).clamp(180.0, 420.0);
    if avail_w >= 620.0 {
        let width = (avail_w * 0.58).min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        let side_w = (avail_w - width - 16.0).max(160.0);
        ui.horizontal_top(|ui| {
            draw_preview(ui, size, shape, view, guide.as_ref(), good, state);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                draw_guidance(
                    ui,
                    editor,
                    hub,
                    session,
                    advice,
                    guide.as_ref(),
                    good,
                    actions,
                );
            });
        });
    } else {
        let width = avail_w.min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        draw_preview(ui, size, shape, view, guide.as_ref(), good, state);
        ui.add_space(8.0);
        draw_guidance(
            ui,
            editor,
            hub,
            session,
            advice,
            guide.as_ref(),
            good,
            actions,
        );
    }
}

fn draw_preview(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    shape: f32,
    view: Option<&Framing>,
    guide: Option<&lumap_vision::sighting::AimGuide>,
    good: bool,
    state: &PanelState,
) {
    let (rect, _) = pane(ui, size, "What the camera sees");
    let picture = fit(rect, shape);
    let painter = ui.painter_at(rect);
    if let Some((_, tex)) = &state.camera_tex {
        painter.image(tex.id(), picture, uv(), Color32::WHITE);
    }
    if let Some(aim) = &state.scan_ui.aim {
        painter.image(aim.room.id(), picture, uv(), Color32::from_black_alpha(130));
        let colour = if good { SIGNAL } else { LIVE };
        painter.image(aim.outline.id(), picture, uv(), colour);
    }
    if let Some(view) = view {
        marks(&painter, picture, view);
    }
    if let Some(guide) = guide {
        super::super::steps::camera::paint_aim_overlay(&painter, picture, guide);
    }
    caption(&painter, rect, "AIM THE CAMERA");
}

#[allow(clippy::too_many_arguments)]
#[allow(
    clippy::too_many_lines,
    reason = "draws camera aim guidance states in one panel"
)]
fn draw_guidance(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    session: &ScanSession,
    advice: &[String],
    guide: Option<&lumap_vision::sighting::AimGuide>,
    good: bool,
    actions: &mut Actions,
) {
    let view = session.aim_view().or(session.framing());
    if let Some(walk) = session.walk_status(Instant::now()) {
        draw_walk_guidance(ui, &walk, actions);
        return;
    }
    let blocking = view.is_some_and(|v| v.problems.iter().any(Problem::is_blocking));
    let show_mode = super::super::dialogs::help_topics::is_show_mode(ui.ctx());
    let outputs_open = super::super::dialogs::help_topics::has_open_outputs(ui.ctx());
    let heading_topic = super::super::dialogs::help_topics::error_topic("Fix the camera first");
    let heading_resp = ui
        .horizontal(|ui| {
            let resp = ui.label(
                RichText::new("Fix the camera first")
                    .family(crate::theme::strong_family())
                    .size(17.0)
                    .color(LIVE),
            );
            super::super::dialogs::help_topics::why_link_button(
                ui,
                "Fix the camera first",
                show_mode,
                outputs_open,
            );
            resp
        })
        .inner;
    if let Some(g) = guide {
        if !blocking {
            let ann = if g.words.is_empty() {
                g.detail.clone()
            } else {
                format!("{}. {}", g.words, g.detail)
            };
            heading_resp
                .ctx
                .accesskit_node_builder(heading_resp.id, |node| {
                    node.set_role(egui::accesskit::Role::Status);
                    node.set_live(egui::accesskit::Live::Polite);
                    node.set_label(ann);
                });
        }
    }
    if blocking {
        let blind_resp = ui.add(egui::Label::new(BLIND_ADVICE).wrap());
        if guide.is_some() {
            blind_resp
                .ctx
                .accesskit_node_builder(blind_resp.id, |node| {
                    node.set_role(egui::accesskit::Role::Status);
                    node.set_live(egui::accesskit::Live::Polite);
                    node.set_label(BLIND_ADVICE);
                });
        }
    } else {
        for a in advice {
            let topic = super::super::dialogs::help_topics::error_topic(a);
            if topic == heading_topic {
                ui.add(egui::Label::new(a).wrap());
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Label::new(a).wrap());
                    super::super::dialogs::help_topics::why_link_button(
                        ui,
                        a,
                        show_mode,
                        outputs_open,
                    );
                });
            }
        }
    }
    if session.dimming_failed() {
        ui.add(egui::Label::new(TRIED_DIMMER).wrap());
    }
    // Advice is what the photos showed; the camera may have moved too far back since.
    let far = session.aim_view().and_then(Framing::far);
    if let Some(far) = far.filter(|_| !advice.iter().any(|a| a.starts_with("Come closer:"))) {
        ui.add(egui::Label::new(far).wrap());
    }
    let bars = session
        .aim_view()
        .or(session.framing())
        .and_then(Framing::bars);
    if let Some(bars) = bars.filter(|bars| !advice.contains(bars)) {
        ui.add(egui::Label::new(bars).wrap());
    }
    ui.add_space(6.0);
    guidance_buttons(ui, editor, hub, blocking, actions);
    ui.add_space(8.0);
    legend(ui, session, good);
    ui.add_space(8.0);
    now(ui, session, good);
    ui.add(
        egui::Label::new(
            RichText::new(if session.dimmed() {
                "The projector is lit white, turned down on purpose, so you can see what the \
                 camera sees."
            } else {
                "The projector is lit white so you can see what the camera sees."
            })
            .weak()
            .small(),
        )
        .wrap(),
    );
}

fn draw_walk_guidance(
    ui: &mut egui::Ui,
    walk: &lumap_session::scan::walk_views::WalkStatus,
    actions: &mut Actions,
) {
    let tone = if walk.hold_still_progress > 0.0 {
        SIGNAL
    } else {
        TEXT
    };
    ui.horizontal(|ui| {
        if walk.hold_still_progress > 0.0 {
            draw_hold_ring(ui, walk.hold_still_progress);
        }
        let resp = ui.add(
            egui::Label::new(
                RichText::new(walk.message)
                    .family(crate::theme::strong_family())
                    .size(17.0)
                    .color(tone),
            )
            .wrap(),
        );
        resp.ctx.accesskit_node_builder(resp.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_label(walk.message);
        });
    });
    ui.add_space(4.0);
    let detail = if walk.tags_seen == 0 {
        "Point the camera at the black and white squares on the wall.".to_string()
    } else {
        format!(
            "Seeing {} tags ({} {} kept).",
            walk.tags_seen,
            walk.kept_views,
            if walk.kept_views == 1 {
                "view"
            } else {
                "views"
            }
        )
    };
    ui.add(egui::Label::new(RichText::new(detail).weak().small()).wrap());
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Scan")
            .on_hover_text("Start scanning right away without waiting for the countdown.")
            .clicked()
        {
            actions.scan_accept = true;
        }
        if ui
            .button("Stop scanning")
            .on_hover_text("Stop the walk and cancel the scan. Nothing changes.")
            .clicked()
        {
            actions.scan_cancel = true;
        }
    });
}

fn draw_hold_ring(ui: &mut egui::Ui, progress: f32) {
    let size = 24.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let center = rect.center();
    let r = size * 0.42;
    let painter = ui.painter();
    painter.circle_stroke(center, r, Stroke::new(3.0, crate::theme::LINE));
    let steps = 28usize;
    let sweep = progress.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = -std::f32::consts::FRAC_PI_2 + sweep * t;
            egui::pos2(center.x + r * angle.cos(), center.y + r * angle.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(3.0, SIGNAL)));
}

fn guidance_buttons(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    blocking: bool,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        if blocking {
            if crate::theme::primary_button(ui, "Try again")
                .on_hover_text("Look again after turning the camera towards the lit wall.")
                .clicked()
            {
                actions.scan_retry = true;
            }
            let device_names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
            if device_names.len() > 1 {
                let chosen = editor.project.camera.main_camera();
                let label = if chosen.is_empty() {
                    SWITCH_CAMERA.to_string()
                } else {
                    format!("Camera: {chosen}")
                };
                egui::ComboBox::from_id_salt("scan-adjust-switch-camera")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for n in &device_names {
                            if ui.selectable_label(*n == chosen, n).clicked() {
                                let n = n.clone();
                                editor.edit(move |p| p.camera.choose_main_camera(n));
                                actions.scan_retry = true;
                            }
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::accesskit::Role::ComboBox,
                            true,
                            SWITCH_CAMERA,
                        )
                    });
            }
        } else {
            if crate::theme::primary_button(ui, "Check again")
                .on_hover_text("Look again after you move the camera or the lights.")
                .clicked()
            {
                actions.scan_retry = true;
            }
            if ui
                .button("Scan anyway")
                .on_hover_text(
                    "Scan with the view as it is. Parts the camera cannot see will be missing \
                     from the scan.",
                )
                .clicked()
            {
                actions.scan_accept = true;
            }
        }
        if ui
            .button("Stop scanning")
            .on_hover_text("Cancel the scan. Nothing changes.")
            .clicked()
        {
            actions.scan_cancel = true;
        }
    });
}

/// What the marks on the picture mean, so each line of advice can be found on it. Only the
/// marks that are drawn now are listed.
fn legend(ui: &mut egui::Ui, session: &ScanSession, good: bool) {
    let Some(view) = session.aim_view().or(session.framing()) else {
        return;
    };
    let swatch = |ui: &mut egui::Ui, colour: Color32, text: &str| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 10.0), egui::Sense::hover());
            ui.painter().line_segment(
                [r.left_center(), r.right_center()],
                Stroke::new(3.0, colour),
            );
            ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
        });
    };
    ui.add_space(6.0);
    ui.label(RichText::new("On the picture").small().strong());
    if good {
        swatch(ui, SIGNAL, "Outline: the projector's light, all in view");
    } else {
        swatch(
            ui,
            LIVE,
            "Outline: the projector's light as the camera sees it now",
        );
    }
    let cut = view
        .problems
        .iter()
        .any(|p| matches!(p, Problem::CutOff(_)));
    if cut {
        swatch(
            ui,
            LIVE,
            "Bar and arrow: the light runs off this side, turn the camera that way",
        );
    }
    let small = |p: &Problem| matches!(p, Problem::Small(_) | Problem::Far(_));
    if view.problems.iter().any(small) {
        swatch(
            ui,
            TEXT,
            "Dashed frame: move closer until the outline fills about this much",
        );
    }
}

/// How the view looks right now, and what happens next.
fn now(ui: &mut egui::Ui, session: &ScanSession, good: bool) {
    if session.aim_view().is_none() {
        return;
    }
    if !good {
        ui.label(
            RichText::new("Move the camera: the outline follows it.")
                .weak()
                .small(),
        );
        return;
    }
    let text = match session.auto_check_in(Instant::now()) {
        Some(wait) => format!(
            "That looks right. Hold it there: checking again in {:.1} s.",
            wait.as_secs_f64().min(AIM_HOLD.as_secs_f64())
        ),
        None => "That looks right. Press Check again.".to_string(),
    };
    ui.label(RichText::new(text).color(SIGNAL));
}

/// What is wrong with the view, drawn where it is wrong.
fn marks(painter: &egui::Painter, picture: Rect, view: &Framing) {
    for problem in &view.problems {
        match problem {
            Problem::CutOff(sides) => {
                for side in sides {
                    cut_off(painter, picture, *side);
                }
            }
            Problem::Small(_) | Problem::Far(_) => {
                let frame = Rect::from_center_size(picture.center(), picture.size() * FILL);
                let corners = [
                    frame.left_top(),
                    frame.right_top(),
                    frame.right_bottom(),
                    frame.left_bottom(),
                    frame.left_top(),
                ];
                painter.extend(egui::Shape::dashed_line(
                    &corners,
                    Stroke::new(1.5, TEXT.gamma_multiply(0.85)),
                    9.0,
                    6.0,
                ));
                inked(
                    painter,
                    frame.left_top() + egui::vec2(6.0, 5.0),
                    egui::Align2::LEFT_TOP,
                    "Fill about this much",
                    11.0,
                    TEXT,
                );
            }
            Problem::Blind
            | Problem::Dim
            | Problem::Blocked(_)
            | Problem::Washed(_)
            | Problem::Burnt(_)
            | Problem::Overlit(_)
            | Problem::Bars(_) => {}
        }
    }
}

/// A bar along the side the projection runs off, and an arrow to turn the camera that way.
fn cut_off(painter: &egui::Painter, picture: Rect, side: Side) {
    const THICK: f32 = 5.0;
    const ARROW: f32 = 34.0;
    let (bar, tip, way) = match side {
        Side::Left => (
            Rect::from_min_max(
                picture.left_top(),
                picture.left_bottom() + egui::vec2(THICK, 0.0),
            ),
            picture.left_center(),
            egui::vec2(-1.0, 0.0),
        ),
        Side::Right => (
            Rect::from_min_max(
                picture.right_top() - egui::vec2(THICK, 0.0),
                picture.right_bottom(),
            ),
            picture.right_center(),
            egui::vec2(1.0, 0.0),
        ),
        Side::Top => (
            Rect::from_min_max(
                picture.left_top(),
                picture.right_top() + egui::vec2(0.0, THICK),
            ),
            picture.center_top(),
            egui::vec2(0.0, -1.0),
        ),
        Side::Bottom => (
            Rect::from_min_max(
                picture.left_bottom() - egui::vec2(0.0, THICK),
                picture.right_bottom(),
            ),
            picture.center_bottom(),
            egui::vec2(0.0, 1.0),
        ),
    };
    painter.rect_filled(bar, 0.0, LIVE);
    // From inside the picture towards the side, stopping short of the bar.
    let from = tip - way * (ARROW + THICK + 12.0);
    painter.arrow(from, way * ARROW, Stroke::new(3.0, LIVE));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use lumap_core::geom::Vec2;
    use lumap_core::project::demo_project;
    use lumap_vision::carry_tags::{CARRY_WALL_LINE, HOLD_STILL_LINE};
    use lumap_vision::tags::Tag;
    use std::time::Duration;

    fn sample_tags() -> Vec<Tag> {
        (0..16u32)
            .map(|id| {
                let px = f64::from(id % 4) * 100.0 + 50.0;
                let py = f64::from(id / 4) * 100.0 + 50.0;
                let quad = [
                    Vec2::new(px, py),
                    Vec2::new(px + 40.0, py),
                    Vec2::new(px + 40.0, py + 40.0),
                    Vec2::new(px, py + 40.0),
                ];
                Tag {
                    number: id,
                    projector: quad,
                    camera: quad,
                }
            })
            .collect()
    }

    #[test]
    fn carry_walk_shows_accessible_sentence_and_starts_after_two_seconds_still() {
        let mut editor = Editor::new(demo_project(), None);
        let id = editor.project.outputs[0].id.clone();
        let t0 = Instant::now();
        let dir = std::env::temp_dir().join("lumap-adjust-walk-test");
        let mut session = ScanSession::start(
            lumap_session::scan::Kind::Full,
            &editor,
            &[id],
            "cam",
            dir,
            t0,
        );
        session.start_walk(&mut editor, t0);
        assert!(session.walk_status(t0).is_some());
        assert_eq!(session.walk_status(t0).unwrap().message, CARRY_WALL_LINE);

        session.feed_walk_tags_for_test(&mut editor, &sample_tags(), t0);
        let t1 = t0 + Duration::from_secs(1);
        session.feed_walk_tags_for_test(&mut editor, &sample_tags(), t1);
        let st = session.walk_status(t1).unwrap();
        assert_eq!(st.message, HOLD_STILL_LINE);
        assert!(st.hold_still_progress > 0.0);

        let mut out = Actions::default();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 260.0))
            .build_ui(|ui| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                }
                draw_walk_guidance(ui, &st, &mut out);
            });
        h.run_steps(2);
        assert!(h.query_by_label(HOLD_STILL_LINE).is_some());
        assert!(h.query_by_label("Scan").is_some());
        assert!(h.query_by_label("Stop scanning").is_some());
        let has_live_status = h
            .query_all_by_role(egui::accesskit::Role::Status)
            .any(|n| n.accesskit_node().live() == egui::accesskit::Live::Polite);
        assert!(has_live_status);
        drop(h);
        assert!(!out.scan_accept);
        assert!(!out.scan_cancel);

        // Holding still for 2 seconds starts the scan automatically with no click.
        let t2 = t0 + Duration::from_secs(2);
        session.feed_walk_tags_for_test(&mut editor, &sample_tags(), t2);
        assert_eq!(session.phase(), &lumap_session::scan::Phase::Showing);
        assert!(session.walk_one_place_line().is_some());
    }
}
