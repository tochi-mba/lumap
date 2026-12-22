//! The scan sheet: a stage for watching lumap learn the room. While a scan runs it shows the
//! camera's picture with the projector's pixel grid draped over the real wall, the wall
//! developing like a photograph from the projector's point of view, and how the camera is
//! keeping up (`stage`, `meters`). When the camera's view needs fixing it becomes an aiming
//! aid that follows the camera live (`adjust`); when the scan lands it shows what was found,
//! and can play that back on the wall itself (`done`).

mod adjust;
mod done;
pub mod done_menu;
mod meters;
pub mod place_by_light;
pub mod preflight;
pub mod relief_view;
mod spots;
mod stage;
pub mod studio;
pub mod walkaround_ui;
pub use walkaround_ui::WalkDepth;

pub use studio::StudioTab;

use super::super::camera::CameraHub;
use super::super::scan::{Kind, Phase, Progress, ScanSession};
use super::super::Editor;
use super::{Actions, PanelState};
use eframe::egui::{self, RichText, Stroke};
use std::time::Instant;

/// The choice of a careful scan beside "Scan the room".
pub const CAREFULLY: &str = "Scan carefully (slower, for daylight)";

/// How often the camera's picture is made into a texture, in seconds.
const CAMERA_EVERY: f64 = 0.08;

/// What the sheet keeps from frame to frame.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct ScanUi {
    /// The layers of the two pictures while a scan runs.
    layers: Option<stage::Layers>,
    /// The projection's outline while the camera is being aimed.
    aim: Option<adjust::Aim>,
    /// The pictures of what a scan found.
    results: Option<done::Results>,
    /// The reveal has played on the wall since this scan began.
    pub(crate) reveal_played: bool,
    /// The projector whose results show.
    pub(in crate::editor) chosen: Option<String>,
    /// Leave what stands off the wall unshaded.
    flat: bool,
    /// Show Focus blur heat layer on the Scan Done preview.
    done_focus: bool,
    /// Show Unreached shadows layer on the Scan Done preview.
    done_unreached: bool,
    /// Hide trouble overlay boxes on the Scan Done preview.
    done_hide_troubles: bool,
    /// Show the room's edges on the Scan Done preview.
    done_features: bool,
    /// Show every reading's depth by the room's rule, grey, on the Scan Done preview.
    done_grey_depth: bool,
    /// The found surface or trouble spot pointed at in the results, and a rename under way.
    spots: spots::Pointing,
    /// When the scan was first seen running, and finished (egui time).
    began: Option<f64>,
    ended: Option<f64>,
    /// User dismissed the post-scan controller-light prompt for this scan.
    pub(super) dismiss_beacon: bool,
    /// Active Room Calibration Studio track when idle or finished.
    pub tab: StudioTab,
}

/// The scan sheet: the unified Room Calibration Studio modal (Pre-Flight, Quick Scan,
/// progress stage, results, and the "Check & fine-tune" checklist).
#[allow(clippy::too_many_arguments)]
pub fn sheet(
    ctx: &egui::Context,
    editor: &mut Editor,
    hub: &mut CameraHub,
    session: Option<&ScanSession>,
    closer: Option<&crate::editor::scan::closer::Progress>,
    skipped: &[String],
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let progress = session.map(ScanSession::progress);
    let want_cam = session.is_none()
        || progress
            .as_ref()
            .is_some_and(|p| matches!(p.phase, Phase::Showing | Phase::Adjust(_)))
        || matches!(
            editor.game.beacon_view,
            Some(crate::editor::scan::beacon::BeaconView::Running(_))
        );
    if want_cam {
        state.want_camera = true;
    }
    if progress
        .as_ref()
        .is_none_or(|p| !matches!(p.phase, Phase::Adjust(_)))
    {
        state.scan_ui.aim = None;
    }
    let vp = ctx.content_rect();
    let width = (vp.width() - 64.0).clamp(320.0, 1180.0);
    let max_h = (vp.height() - 80.0).max(260.0);
    let modal = egui::Modal::new(egui::Id::unique("lumap-scan"))
        .frame(
            egui::Frame::new()
                .fill(crate::theme::PANEL)
                .stroke(Stroke::new(1.0, crate::theme::LINE))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .id_salt("lumap-scan-modal-scroll")
                .auto_shrink([false, true])
                .max_height(max_h)
                .show(ui, |ui| {
                    if let (Some(sess), Some(prog)) = (session, progress.as_ref()) {
                        sheet_body(
                            ui, editor, hub, sess, prog, closer, skipped, max_h, state, actions,
                        );
                    } else {
                        studio::idle_body(ui, editor, hub, state, actions);
                    }
                });
        });
    if modal.should_close() && session.is_none_or(ScanSession::finished) && closer.is_none() {
        actions.scan_close = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn sheet_body(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    session: &ScanSession,
    progress: &Progress,
    closer: Option<&crate::editor::scan::closer::Progress>,
    skipped: &[String],
    max_h: f32,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let t = ui.input(|i| i.time);
    if session.finished() {
        state.scan_ui.ended.get_or_insert(t);
    } else {
        state.scan_ui.began.get_or_insert(t);
    }
    if session.finished() && closer.is_none() && matches!(progress.phase, Phase::Done) {
        studio::studio_tabs(ui, state);
        ui.add_space(6.0);
        if state.scan_ui.tab == StudioTab::Verify {
            studio::verify_tab(ui, editor, hub, state, actions);
            return;
        }
    } else {
        header(ui, session, progress);
        ui.add_space(8.0);
    }
    match &progress.phase {
        Phase::Showing | Phase::Decoding => {
            stage::show(ui, session, progress, max_h, state);
            meters::show(ui, session, progress);
            extra_cameras(ui, session);
            if progress.phase == Phase::Showing {
                ui.add_space(6.0);
                if ui.button("Stop scanning").clicked() {
                    actions.scan_cancel = true;
                }
            }
        }
        Phase::Adjust(advice) => adjust::show(ui, session, advice, max_h, state, actions),
        // The scan has landed and checks what it is unsure of, close up.
        Phase::Done if closer.is_some() => {
            if let Some(p) = closer {
                crate::editor::scan::closer::sheet::show(ui, p, Some(&editor.scans), actions);
            }
        }
        Phase::Done => done::show(ui, editor, session, skipped, max_h, state, actions),
        Phase::Failed(why) => {
            let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
            let in_use = hub
                .resolve_kept(&editor.project.camera.main_camera())
                .unwrap_or_default();
            let health = hub.health(&in_use);
            if let Some(rec) = preflight::after_scan(&health, why, !names.is_empty()) {
                preflight::recovery_card(ui, &rec, &names, &in_use, editor, hub, actions);
            } else {
                ui.label(RichText::new(why).color(crate::theme::LIVE));
            }
            if !editor.scans.ready().is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Your previous room scan is still saved and active.")
                        .color(crate::theme::SIGNAL)
                        .small(),
                );
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Try again").clicked() {
                    actions.scan = Some((session.kind, None));
                }
                if session.kind != Kind::Drift
                    && ui
                        .button("Try again carefully (slower, for daylight)")
                        .clicked()
                {
                    actions.scan_careful = true;
                    actions.scan = Some((session.kind, None));
                }
                if ui.button("Close").clicked() {
                    actions.scan_close = true;
                }
            });
        }
        Phase::Cancelled => {
            ui.label("Stopped.");
            if !editor.scans.ready().is_empty() {
                ui.label(
                    RichText::new("Your previous room scan is still saved and active.")
                        .color(crate::theme::SIGNAL)
                        .small(),
                );
            }
            if ui.button("Close").clicked() {
                actions.scan_close = true;
            }
        }
    }
}

fn match_photo(
    ui: &mut egui::Ui,
    label: &str,
    scan: &lumap_session::scan::ScanData,
    quad: Option<[lumap_core::geom::Vec2; 4]>,
) {
    let key = ui.scope_id().with((label, &scan.folder, &scan.projector));
    let cached = ui.data(|d| d.get_temp::<egui::TextureHandle>(key));
    let image = cached.unwrap_or_else(|| {
        let handle = texture(
            ui.ctx(),
            label,
            &scan.camera_photo(),
            egui::TextureOptions::LINEAR,
        );
        ui.data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
    });
    ui.vertical(|ui| {
        ui.label(label);
        let size = image.size_vec2();
        let rect = ui
            .image((image.id(), size * (170.0 / size.x.max(size.y))))
            .rect;
        if let Some(points) = quad {
            let outline =
                points.map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32) * rect.size() / size);
            ui.painter().add(egui::Shape::closed_line(
                outline.to_vec(),
                Stroke::new(2.0, egui::Color32::YELLOW),
            ));
        }
    });
}

/// Compare uncertain matches before replacing the previous room map.
pub(crate) fn review_places(ctx: &egui::Context, session: &mut ScanSession, editor: &Editor) {
    use lumap_session::scan::rematch::SurfaceAction;
    egui::Window::new("Review surface positions")
        .collapsible(false)
        .resizable(true)
        .show(ctx, |ui| {
            let mut ready = true;
            let mut answer = None;
            egui::ScrollArea::vertical()
                .max_height(350.0)
                .show(ui, |ui| {
                    for plan in session.proposals() {
                        ui.heading(&plan.projector);
                        ui.label(plan.summary());
                        for action in &plan.actions {
                            if let SurfaceAction::Ask {
                                surface_id,
                                question,
                                old_cam_quad,
                                new_cam_quad,
                                ..
                            } = action
                            {
                                ui.label(format!("{surface_id}: {question}"));
                                ui.horizontal(|ui| {
                                    if let Some(old) = editor.scans.get(&plan.projector) {
                                        match_photo(ui, "Before", &old, *old_cam_quad);
                                    }
                                    if let Some(new) = session.proposed_scan(&plan.projector) {
                                        match_photo(ui, "Now", new, *new_cam_quad);
                                    }
                                });
                                ui.horizontal(|ui| {
                                    if ui.button("Yes, move it").clicked() {
                                        answer = Some((
                                            plan.projector.clone(),
                                            surface_id.clone(),
                                            true,
                                        ));
                                    }
                                    if ui.button("No, keep it dark").clicked() {
                                        answer = Some((
                                            plan.projector.clone(),
                                            surface_id.clone(),
                                            false,
                                        ));
                                    }
                                });
                            }
                        }
                        ready &= plan.ask_count == 0;
                    }
                });
            if let Some((projector, id, yes)) = answer {
                session.answer_match(&projector, &id, yes);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ready, egui::Button::new("Use new places"))
                    .on_disabled_hover_text("Answer each match question first.")
                    .clicked()
                {
                    session.choose_places(true);
                }
                if ui.button("Keep the old places").clicked() {
                    session.choose_places(false);
                }
                if ui
                    .button("Keep the old scan")
                    .on_hover_text("Puts the new scan away. The show stays as it was.")
                    .clicked()
                {
                    session.reject();
                }
            });
        });
}

fn extra_cameras(ui: &mut egui::Ui, session: &ScanSession) {
    let cams = session.extra_cameras();
    if cams.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Participating cameras:").weak().small());
        for cam in cams {
            let (text, tone) = match (&cam.lost, cam.lag) {
                (Some(_), _) => (
                    format!("{} (left out)", cam.name),
                    crate::theme::PillTone::Live,
                ),
                (None, Some(lag)) => (
                    format!("{} ({} ms behind)", cam.name, lag.as_millis()),
                    crate::theme::PillTone::Signal,
                ),
                (None, None) => (
                    format!("{} (timing)", cam.name),
                    crate::theme::PillTone::Warning,
                ),
            };
            let pill = crate::theme::pill_tone(ui, &text, tone);
            if let Some(why) = &cam.lost {
                pill.on_hover_text(why);
            }
        }
    });
}

/// The title, which projector is up (and how the others stand), and the time left.
fn header(ui: &mut egui::Ui, session: &ScanSession, progress: &Progress) {
    let title = match session.kind {
        Kind::Full => "Scanning the room",
        Kind::Drift => "Checking alignment",
        Kind::Realign => "Re-aligning",
    };
    ui.horizontal(|ui| {
        ui.heading(title);
        if session.finished() {
            return;
        }
        ui.add_space(8.0);
        if progress.of > 1 {
            // Every projector of the scan, and how it stands.
            for (i, id) in session.projectors().enumerate() {
                let (state, tone) = match i.cmp(&progress.index) {
                    std::cmp::Ordering::Less => ("done", crate::theme::PillTone::Signal),
                    std::cmp::Ordering::Equal if progress.phase == Phase::Decoding => {
                        ("done", crate::theme::PillTone::Signal)
                    }
                    std::cmp::Ordering::Equal => ("scanning", crate::theme::PillTone::Warning),
                    std::cmp::Ordering::Greater => ("waiting", crate::theme::PillTone::Neutral),
                };
                crate::theme::pill_tone(ui, &format!("{id}: {state}"), tone);
            }
        } else {
            ui.label(RichText::new(&progress.projector).weak());
        }
        if progress.careful {
            crate::theme::pill_tone(ui, "careful, for daylight", crate::theme::PillTone::Warning)
                .on_hover_text(
                    "Each stripe is photographed slowly and fainter ones are read: the room's \
                 light washes the projector out, or a careful scan was asked for.",
                );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(left) = session.time_left(Instant::now()) {
                ui.label(RichText::new(meters::to_go(left)).weak());
            }
        });
    });
}

/// The whole of a texture.
fn uv() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

/// The largest rectangle of `aspect` (width over height) that fits in `rect`, centred.
fn fit(rect: egui::Rect, aspect: f32) -> egui::Rect {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        16.0 / 9.0
    };
    let size = if rect.width() > rect.height() * aspect {
        egui::vec2(rect.height() * aspect, rect.height())
    } else {
        egui::vec2(rect.width(), rect.width() / aspect)
    };
    egui::Rect::from_center_size(rect.center(), size)
}

/// A picture as a texture. A picture with no pixels becomes one clear pixel.
fn texture(
    ctx: &egui::Context,
    name: &str,
    picture: &lumap_vision::Rgba,
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    let image = if picture.width == 0 || picture.height == 0 {
        egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0; 4])
    } else {
        egui::ColorImage::from_rgba_unmultiplied(
            [picture.width as usize, picture.height as usize],
            &picture.data,
        )
    };
    ctx.load_texture(name, image, options)
}

/// Keeps the camera's newest picture as a texture, and says its shape (width over height).
fn camera_texture(ui: &egui::Ui, state: &mut PanelState) -> f32 {
    let t = ui.input(|i| i.time);
    if let Some(frame) = state.camera_frame.clone() {
        let stale = state
            .camera_tex
            .as_ref()
            .is_none_or(|(at, _)| t - *at >= CAMERA_EVERY);
        if stale && frame.width > 0 && frame.height > 0 {
            let image =
                crate::editor::thumbs::downscale_rgba(&frame.rgba, frame.width, frame.height, 960);
            if let Some((at, tex)) = &mut state.camera_tex {
                tex.set(image, egui::TextureOptions::LINEAR);
                *at = t;
            } else {
                let tex =
                    ui.ctx()
                        .load_texture("camera-preview", image, egui::TextureOptions::LINEAR);
                state.camera_tex = Some((t, tex));
            }
        }
    }
    state.camera_tex.as_ref().map_or(16.0 / 9.0, |(_, tex)| {
        let size = tex.size_vec2();
        size.x / size.y.max(1.0)
    })
}

/// A dark pane of the stage, named for screen readers and tests.
fn pane(ui: &mut egui::Ui, size: egui::Vec2, name: &str) -> (egui::Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 8.0, crate::theme::INK);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
    (rect, response)
}

/// A small caption in a pane's corner, on a dark backing so it reads over any picture.
fn caption(painter: &egui::Painter, pane: egui::Rect, text: &str) {
    let font = egui::FontId::new(10.0, crate::theme::strong_family());
    let galley = painter.layout_no_wrap(text.to_string(), font, crate::theme::MUTED);
    let at = pane.min + egui::vec2(10.0, 9.0);
    let back = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(5.0, 3.0));
    painter.rect_filled(back, 4.0, crate::theme::INK.gamma_multiply(0.82));
    painter.galley(at, galley, crate::theme::MUTED);
}

/// Text with a dark edge, to read over a picture.
fn inked(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    size: f32,
    colour: egui::Color32,
) {
    let font = egui::FontId::proportional(size);
    let shadow = egui::Color32::from_black_alpha(210);
    painter.text(
        at + egui::vec2(1.0, 1.0),
        anchor,
        text,
        font.clone(),
        shadow,
    );
    painter.text(at, anchor, text, font, colour);
}

/// A length of time the way the sheet says it: "48 s", "1 min 20 s".
fn spoken(seconds: f64) -> String {
    let secs = seconds.max(0.0).round() as u64;
    if secs >= 60 {
        format!("{} min {} s", secs / 60, secs % 60)
    } else {
        format!("{secs} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fits_its_pane_whatever_its_shape() {
        let pane = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(320.0, 180.0));
        // The pane's own shape fills it.
        assert_eq!(fit(pane, 16.0 / 9.0), pane);
        // A squarer picture stands in the middle, full height.
        let square = fit(pane, 1.0);
        assert_eq!(square.size(), egui::vec2(180.0, 180.0));
        assert_eq!(square.center(), pane.center());
        // A wider one lies across it, full width.
        let wide = fit(pane, 4.0);
        assert_eq!(wide.size(), egui::vec2(320.0, 80.0));
        assert_eq!(wide.center(), pane.center());
        // A shape that is no shape is taken for the pane's.
        assert_eq!(fit(pane, f32::NAN), pane);
        assert_eq!(fit(pane, 0.0), pane);
    }

    #[test]
    fn times_are_said_in_seconds_then_minutes() {
        assert_eq!(spoken(0.2), "0 s");
        assert_eq!(spoken(47.6), "48 s");
        assert_eq!(spoken(80.0), "1 min 20 s");
        assert_eq!(spoken(-3.0), "0 s");
    }
}
