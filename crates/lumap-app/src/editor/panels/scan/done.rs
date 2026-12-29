//! What a finished scan found. The wall as the projector sees it, with the room's edges
//! glowing on it, everything that stands off the wall shaded by how far it stands off, and the
//! surfaces lumap found drawing themselves in, best first. While the reveal plays on the real
//! wall the same moments play here over the photo.

use super::super::super::scan::map_room::{self, Place};
use super::super::super::scan::{reveal, Kind, ScanData, ScanSession, CAMERA_MOVED};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::done_menu::RevealNow;
use super::{caption, fit, inked, mapped, pane, spots, texture, uv, ScanUi};
use crate::theme::{INFO, LIVE, MUTED, OVERLAY_CLUTTER, OVERLAY_SHADOW, SIGNAL};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use lumap_core::project::{RoomEffect, SourceKind};
use lumap_session::state::try_out::STOP_FIRST;
use std::sync::Arc;

#[path = "done_facts.rs"]
mod done_facts;
#[path = "next_look_decide.rs"]
mod next_look_decide;
#[path = "next_look_ui.rs"]
mod next_look_ui;
#[path = "trust_ui.rs"]
mod trust_ui;

use done_facts::{drift, facts, Facts};

/// The found surfaces start drawing in this long after the results show, one this long after
/// the other, each taking this long (seconds).
const FIRST: f32 = 0.35;
const APART: f32 = 0.3;
const DRAWING: f32 = 0.7;
/// The longest the last of many waits for its turn.
const ALL_BEGUN: f32 = 4.0;
/// More found surfaces than this are listed in a box that scrolls.
const MANY: usize = 12;

/// The pictures of one projector's results, as textures.
pub(super) struct Results {
    /// The scan they show, by where it is kept.
    key: usize,
    photo: egui::TextureHandle,
    edges: egui::TextureHandle,
    /// The reveal's frame while it plays, and which moment it is of.
    playing: std::cell::RefCell<Option<(f32, egui::TextureHandle)>>,
    relief: Option<egui::TextureHandle>,
    /// Every reading's depth by the room's two-view rule, grey (`None` without a rule).
    grey_depth: Option<egui::TextureHandle>,
    /// Hatched unsure-reading overlay in projector space (`None` without an error picture).
    unsure: Option<egui::TextureHandle>,
    /// Plain-English summary line for the unsure-reading view.
    unsure_line: Option<String>,
    focus: Option<egui::TextureHandle>,
    /// Share of pixels `(sharp%, soft%, blurred%)` across measured projector space.
    focus_stats: Option<(f64, f64, f64)>,
    unreached: Option<egui::TextureHandle>,
    /// When they were first shown (egui time): the found surfaces draw in from then.
    shown: f64,
}

/// What a finished scan found.
pub(super) fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    session: &ScanSession,
    skipped: &[String],
    max_h: f32,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    for lost in session.lost_cameras() {
        ui.add(egui::Label::new(RichText::new(lost).color(crate::theme::WARNING).small()).wrap());
    }
    if session.kind == Kind::Drift {
        drift(ui, session, actions);
        return;
    }
    let (scanned, chosen) = choose_scanned_projector(ui, editor, session, &mut state.scan_ui);
    let mut next_look = next_look_ui::Said::default();
    if let Some(scan) = chosen.as_ref().and_then(|id| editor.scans.get(id)) {
        if !editor.show_mode {
            if let Some(proven) = &scan.stats.proven {
                proven_banner(ui, proven, actions);
            }
        }
        trust_ui::show_async(ui, &scan, editor.show_mode, actions);
        let (did, said) = result(
            ui,
            editor,
            session,
            &scan,
            max_h,
            &mut state.scan_ui,
            actions,
        );
        next_look = said;
        if let Some(pressed) = next_look.pressed.take() {
            follow_advice(editor, &scan, pressed, state, actions);
        }
        if let Some((index, name)) = did.renamed {
            editor.scans.rename_found(&scan.projector, index, &name);
        }
        if let Some(index) = did.switched {
            if let Some(place) = map_room::places(editor, &scan.projector).get(index) {
                mapped::turn_over(editor, &scan.projector, place);
            }
        }
    }
    show_notes_and_skipped(ui, session, skipped);
    if let Some(id) = &chosen {
        super::tape_ui::kept(ui, editor, Some(id), state, actions);
    }
    ui.add_space(6.0);
    controller_beacon_banner(ui, editor, state, actions);
    let quality = chosen
        .as_deref()
        .and_then(|id| editor.scans.get(id))
        .map(|scan| {
            lumap_session::scan::session::story::judge_scan(
                scan.as_ref(),
                session.closing_check(),
                session.suspect_pairs().len(),
            )
            .quality
        });
    action_buttons(
        ui,
        editor,
        &scanned,
        chosen,
        next_look.offers,
        quality,
        state.scan_ui.reveal_played,
        actions,
    );
}

fn choose_scanned_projector(
    ui: &mut egui::Ui,
    editor: &Editor,
    session: &ScanSession,
    ui_state: &mut ScanUi,
) -> (Vec<String>, Option<String>) {
    let scanned: Vec<String> = session
        .projectors()
        .filter(|id| editor.scans.get(id).is_some())
        .map(str::to_string)
        .collect();
    let chosen = ui_state
        .chosen
        .clone()
        .filter(|c| scanned.contains(c))
        .or_else(|| scanned.first().cloned());
    if scanned.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for id in &scanned {
                if crate::theme::choice(ui, chosen.as_ref() == Some(id), id).clicked() {
                    ui_state.chosen = Some(id.clone());
                }
            }
        });
        ui.add_space(4.0);
    }
    (scanned, chosen)
}

fn show_notes_and_skipped(ui: &mut egui::Ui, session: &ScanSession, skipped: &[String]) {
    if !session.told().is_empty() {
        ui.label(session.told());
    }
    for problem in session.problems() {
        ui.label(RichText::new(problem).color(LIVE));
    }
    for note in session.notes() {
        ui.add(egui::Label::new(RichText::new(note).weak()).wrap());
    }
    camera_told(ui, session);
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
}

/// Goes where the advice on another look points: to the walk around the room, to a new scan or
/// to the corners.
fn follow_advice(
    editor: &mut Editor,
    scan: &ScanData,
    pressed: next_look_ui::Pressed,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    match pressed {
        next_look_ui::Pressed::Go(place) => {
            super::walkaround_ui::go_on_from(editor, state, scan, &place);
            actions.scan_close = true;
        }
        next_look_ui::Pressed::Again => {
            actions.scan = Some((Kind::Full, Some(scan.projector.clone())));
        }
        next_look_ui::Pressed::ByHand => {
            actions.review_found = true;
            editor.status = "Click a found surface to put it in the show, then drag its corners \
                             onto its edges in the wall photo."
                .into();
        }
    }
}

/// What lumap set on the camera for the scan, or why it could not.
pub(super) fn camera_told(ui: &mut egui::Ui, session: &ScanSession) {
    if let Some(told) = session.camera_told() {
        ui.add(egui::Label::new(RichText::new(told).weak().small()).wrap());
    }
}

/// The effects to try on the wall. One that is on says so, and the same press takes it off.
fn try_on_wall(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    let on = editor.trying().and_then(|t| match t.kind {
        SourceKind::Room { effect, .. } => Some(effect),
        _ => None,
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Try on your wall now:")
                .family(crate::theme::strong_family())
                .small()
                .color(SIGNAL),
        );
        for (label, effect) in [
            ("Snow that settles", RoomEffect::Snow),
            ("Trace the room", RoomEffect::Trace),
            ("Bouncing light", RoomEffect::Bounce),
        ] {
            let tile = crate::theme::Switch::choice(on == Some(effect), label);
            if ui
                .add_enabled(!editor.show_mode, tile)
                .on_hover_text("Lights the whole wall. Press again to take it off.")
                .on_disabled_hover_text(STOP_FIRST)
                .clicked()
            {
                actions.try_effect = Some(effect);
            }
        }
        if editor.show_mode {
            ui.label(RichText::new("Stop the show first").weak().small());
        }
    });
    if let Some(effect) = on {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("On your wall now, not in your show.").small());
            if ui
                .button(super::done_menu::KEEP)
                .on_hover_text("Adds it to your show and opens it in Design. Undo takes it out.")
                .clicked()
            {
                actions.quick_room_effect = Some(effect);
            }
        });
    }
}

fn action_buttons(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    scanned: &[String],
    chosen: Option<String>,
    ask_next_look: bool,
    quality: Option<lumap_session::scan::session::story::ScanQuality>,
    played: bool,
    actions: &mut Actions,
) {
    use lumap_session::scan::session::story::ScanQuality;
    let mapping = mapped::show(ui, editor, chosen.as_deref(), scanned.len() > 1, actions);
    let reveal_now = RevealNow::of(editor.reveal.is_some(), played);
    if !scanned.is_empty() {
        ui.add_space(6.0);
        try_on_wall(ui, editor, actions);
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        match quality {
            Some(ScanQuality::ScanAgain) => {
                if crate::theme::primary_button(ui, "Scan again").clicked() {
                    actions.scan = Some((Kind::Full, chosen.clone()));
                }
                if ui.button("Use it anyway").clicked() {
                    actions.review_found = true;
                }
            }
            Some(ScanQuality::Usable) => {
                if ui.button("See them in Design").clicked() {
                    actions.review_found = true;
                }
                if ui.button("Scan again").clicked() {
                    actions.scan = Some((Kind::Full, chosen.clone()));
                }
            }
            _ => {
                let clicked = if ask_next_look || mapping {
                    ui.button("See them in Design").clicked()
                } else {
                    crate::theme::primary_button(ui, "See them in Design").clicked()
                };
                if clicked {
                    actions.review_found = true;
                }
            }
        }
        let (reveal_label, reveal_hint) = reveal_now.button();
        if !scanned.is_empty() && ui.button(reveal_label).on_hover_text(reveal_hint).clicked() {
            if reveal_now == RevealNow::Playing {
                editor.stop_reveal();
            } else {
                actions.scan_reveal = true;
            }
        }
        if !scanned.is_empty() && ui.button("Fix it with Claude").clicked() {
            actions.fix_scan_with_claude = chosen.or_else(|| scanned.first().cloned());
        }
        if !scanned.is_empty()
            && ui
                .button(super::studio::SHARPEN)
                .on_hover_text(
                    "Use this when small or fiddly areas were not mapped precisely: a close-up \
                     pass over the scan's unsure places",
                )
                .clicked()
        {
            actions.closer_unsure = true;
        }
        if editor.scans.ready().len() > 1 && ui.button("Use measured blends").clicked() {
            actions.measured_blends = true;
        }
        if ui.button("Close").clicked() {
            actions.scan_close = true;
        }
    });
    if reveal_now == RevealNow::Playing {
        ui.label(RichText::new(super::done_menu::REVEAL_PLAYING).small());
    }
}

fn controller_beacon_banner(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    use super::super::steps::locate_ui::{self, Status};
    let now = locate_ui::status(editor);
    let failed = editor.game.beacon_view.is_some()
        && now != Status::Locating
        && !state.scan_ui.dismiss_beacon;
    // Asked once: a controller that is on and not located yet, until the user skips it.
    let offer = now == Status::NotLocated && !failed && !state.scan_ui.dismiss_beacon;
    if !failed && !offer && !matches!(now, Status::Locating | Status::Located) {
        return;
    }
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(
            1.0,
            if now == Status::Locating {
                SIGNAL
            } else {
                crate::theme::LINE
            },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if offer {
                let several = editor.project.game.active_lamps().count() > 1;
                let words = if several {
                    "Your lamps are on: lumap can also find where each one stands, from its \
                     light."
                } else {
                    "A controller is on: lumap can also find where it sits in the room, from \
                     its light."
                };
                ui.label(RichText::new(words).small());
            }
            locate_ui::row(
                ui,
                editor,
                actions,
                "Games and the Light Bridge use where it sits.",
            );
            if (offer || failed) && ui.small_button("Skip controller").clicked() {
                actions.locate_controller = Some(false);
                state.scan_ui.dismiss_beacon = true;
            }
        });
}

/// One projector's results: the picture, and beside it the facts. Returns what was done to the
/// found surfaces' rows and what was said about another look.
#[allow(clippy::too_many_lines)]
fn result(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    session: &ScanSession,
    scan: &Arc<ScanData>,
    max_h: f32,
    ui_state: &mut ScanUi,
    actions: &mut Actions,
) -> (spots::Did, next_look_ui::Said) {
    let t = ui.input(|i| i.time);
    let key = Arc::as_ptr(scan) as usize;
    if ui_state.results.as_ref().is_none_or(|r| r.key != key) {
        ui_state.spots.clear();
        let ctx = ui.ctx();
        let soft = egui::TextureOptions::LINEAR;
        let (focus_tex, focus_stats) = if scan.sharp.width > 0 {
            let field = lumap_vision::focus::field(&scan.sharp, &scan.map, 160);
            if field.any() {
                let mut total = 0usize;
                let (mut s, mut sf, mut bl) = (0usize, 0usize, 0usize);
                let mut rgba = Vec::with_capacity(field.px.len() * 4);
                for &p in &field.px {
                    rgba.extend_from_slice(&crate::editor::focus_view::heat(p));
                    if let Some(px) = p {
                        total += 1;
                        match lumap_vision::focus::Band::of(f64::from(px)) {
                            lumap_vision::focus::Band::Sharp => s += 1,
                            lumap_vision::focus::Band::Soft => sf += 1,
                            lumap_vision::focus::Band::Blurred => bl += 1,
                        }
                    }
                }
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [field.width as usize, field.height as usize],
                    &rgba,
                );
                let tex = ctx.load_texture("scan-done-focus", ci, soft);
                let denom = total.max(1) as f64;
                let stats = (
                    s as f64 / denom * 100.0,
                    sf as f64 / denom * 100.0,
                    bl as f64 / denom * 100.0,
                );
                (Some(tex), Some(stats))
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };
        let unreached_tex = scan
            .unreached_heat(
                240,
                [OVERLAY_SHADOW.r(), OVERLAY_SHADOW.g(), OVERLAY_SHADOW.b()],
            )
            .map(|u| texture(ctx, "scan-done-unreached", &u, soft));
        ui_state.results = Some(Results {
            key,
            photo: texture(ctx, "scan-photo", &scan.photo, soft),
            edges: texture(ctx, "scan-edges", &reveal::glow(&scan.edges, 960), soft),
            playing: std::cell::RefCell::default(),
            relief: scan
                .relief(480)
                .map(|relief| texture(ctx, "scan-relief", &relief, soft)),
            grey_depth: super::relief_view::in_projector(scan, 480)
                .map(|grey| texture(ctx, "scan-grey-depth", &grey, soft)),
            unsure: super::relief_view::unsure_in_projector(scan, 480)
                .map(|img| texture(ctx, "scan-unsure", &img, soft)),
            unsure_line: super::relief_view::unsure_summary(scan),
            focus: focus_tex,
            focus_stats,
            unreached: unreached_tex,
            shown: t,
        });
    }
    let took = ui_state
        .began
        .zip(ui_state.ended)
        .map(|(began, ended)| ended - began);
    let mut flat = ui_state.flat;
    let Some(results) = &ui_state.results else {
        return (spots::Did::default(), next_look_ui::Said::default());
    };
    let places = map_room::places(editor, &scan.projector);
    let labels: Vec<String> = places.iter().map(|p| p.name.clone()).collect();
    let pointed = ui_state.spots.shown();
    let cut = scan
        .map
        .cut_off_edges(scan.corr.cam_w, scan.corr.cam_h)
        .first()
        .copied();
    let mut show_focus = ui_state.done_focus;
    let mut show_unreached = ui_state.done_unreached;
    let mut show_troubles = !ui_state.done_hide_troubles;
    let mut show_features = ui_state.done_features;
    let mut show_grey_depth = ui_state.done_grey_depth;
    let unsure_id = ui.make_persistent_id(("scan-show-unsure", scan.projector.as_str()));
    let mut show_unsure = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(unsure_id))
        .unwrap_or(false);

    ui.horizontal_wrapped(|ui| {
        if results.relief.is_some() {
            let mut shade = !flat;
            crate::theme::toggle(ui, &mut shade, "How deep")
                .on_hover_text("Shade everything standing off the main wall");
            flat = !shade;
        }
        if results.grey_depth.is_some() {
            crate::theme::toggle(ui, &mut show_grey_depth, super::relief_view::GREY_BY_DEPTH)
                .on_hover_text(
                    "Every reading's depth by the room's own rule: one face, one tone. \
                     Clear where nothing was read or a reading cannot be right",
                );
        }
        if let Some(line) = &results.unsure_line {
            crate::theme::toggle(ui, &mut show_unsure, super::relief_view::SHOW_UNSURE)
                .on_hover_text(line);
        }
        if results.focus.is_some() {
            crate::theme::toggle(ui, &mut show_focus, "How sharp")
                .on_hover_text("Overlay measured projector blur (yellow = soft, coral = blurred)");
        }
        if results.unreached.is_some() {
            crate::theme::toggle(ui, &mut show_unreached, "Where no light reaches")
                .on_hover_text("Overlay shadowed camera pixels blocked from projector light");
        }
        let has_spot_troubles = scan
            .stats
            .troubles
            .iter()
            .any(|t| spots::is_spot_trouble(&t.kind));
        if has_spot_troubles {
            crate::theme::toggle(ui, &mut show_troubles, "What went wrong")
                .on_hover_text("Highlight clipped, washed-out, or blurred trouble regions");
        }
        if !scan.features.is_empty() {
            crate::theme::toggle(ui, &mut show_features, "Edges and corners")
                .on_hover_text("Edges that look good lit, and clutter better left dark");
        }
    });
    if let (true, Some(line)) = (show_unsure, results.unsure_line.as_deref()) {
        ui.add(egui::Label::new(RichText::new(line).weak().small()).wrap());
    }
    ui.add_space(4.0);
    let has_spot_troubles = scan
        .stats
        .troubles
        .iter()
        .any(|t| spots::is_spot_trouble(&t.kind));
    let mut layers = super::done_menu::Layers {
        relief: results.relief.is_some().then_some(!flat),
        focus: results.focus.is_some().then_some(show_focus),
        unreached: results.unreached.is_some().then_some(show_unreached),
        troubles: has_spot_troubles.then_some(show_troubles),
        features: (!scan.features.is_empty()).then_some(show_features),
    };

    let avail_w = ui.available_width();
    let max_pic_h = (max_h - 230.0).clamp(180.0, 380.0);
    let paint_done_pane = |ui: &mut egui::Ui, size: egui::Vec2| {
        let (rect, _) = pane(ui, size, "What the projector sees");
        // Over the pane, for its tooltip and its right-click menu.
        let response = ui.interact(
            rect,
            ui.make_persistent_id("scan-done-pane"),
            egui::Sense::click(),
        );
        let (pw, ph) = (scan.photo.width.max(1), scan.photo.height.max(1));
        let picture = fit(rect, pw as f32 / ph as f32);
        let painter = ui.painter_at(rect);
        painter.image(results.photo.id(), picture, uv(), Color32::WHITE);
        if let (true, Some(grey)) = (show_grey_depth, &results.grey_depth) {
            painter.image(grey.id(), picture, uv(), Color32::WHITE);
        }
        if let (false, Some(relief)) = (flat, &results.relief) {
            painter.image(relief.id(), picture, uv(), SIGNAL.gamma_multiply(0.4));
        }
        if show_focus {
            if let Some(focus_tex) = &results.focus {
                painter.image(focus_tex.id(), picture, uv(), Color32::WHITE);
            }
        }
        if show_unreached {
            if let Some(unreached_tex) = &results.unreached {
                painter.image(unreached_tex.id(), picture, uv(), Color32::WHITE);
            }
        }
        if show_unsure {
            if let Some(unsure_tex) = &results.unsure {
                painter.image(unsure_tex.id(), picture, uv(), Color32::WHITE);
            }
        }
        let playing = editor.reveal.as_ref();
        if let Some(moment) = playing.and_then(|r| r.picture(&scan.projector)) {
            // The very frame that is on the wall, over a hint of the room it lights.
            reveal::paint(
                &painter,
                picture,
                "sheet",
                &moment,
                &mut results.playing.borrow_mut(),
            );
            let light = (34.0 * moment.shut()).round() as u8;
            let hint = Color32::from_rgba_premultiplied(light, light, light, 0);
            painter.image(results.photo.id(), picture, uv(), hint);
            for lamp in editor.room_lamps() {
                let place = lamp.place.as_ref();
                let on = place.and_then(|p| reveal::controller_on_projector(p, &scan.projector));
                let Some([px, py]) = on else { continue };
                let at = picture.min + egui::vec2(px, py) * picture.size();
                let [r, g, b] = lamp.rgb;
                painter.circle_filled(at, 4.0, Color32::from_rgb(r, g, b));
                painter.circle_stroke(at, 5.0, Stroke::new(1.0, INFO));
            }
            ui.ctx().request_repaint();
        } else {
            let edges = SIGNAL.gamma_multiply(0.3);
            painter.image(results.edges.id(), picture, uv(), edges);
            let age = (t - results.shown) as f32;
            if found(&painter, picture, &places, age) {
                ui.ctx().request_repaint();
            }
            spots::paint_found(&painter, picture, scan, pointed);
            for lamp in editor.room_lamps() {
                let place = lamp.place.as_ref();
                let on = place.and_then(|p| reveal::controller_on_projector(p, &scan.projector));
                let Some([px, py]) = on else { continue };
                let at = egui::pos2(
                    picture.min.x + px * picture.width(),
                    picture.min.y + py * picture.height(),
                );
                painter.circle_stroke(at, 8.0, Stroke::new(1.8, INFO));
                painter.circle_filled(at, 2.8, INFO);
                inked(
                    &painter,
                    at + egui::vec2(10.0, -6.0),
                    egui::Align2::LEFT_TOP,
                    &lamp.name,
                    11.0,
                    INFO,
                );
            }
        }
        if show_features {
            for feat in scan.features.iter().filter(|f| f.sure || f.keep_dark) {
                if feat.outline.len() < 3 {
                    continue;
                }
                let col = if feat.keep_dark {
                    OVERLAY_CLUTTER
                } else {
                    INFO
                };
                let pts: Vec<Pos2> = feat
                    .outline
                    .iter()
                    .map(|p| {
                        egui::pos2(
                            picture.min.x + p.x as f32 * picture.width(),
                            picture.min.y + p.y as f32 * picture.height(),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, col)));
            }
        }
        spots::paint_troubles(&painter, picture, scan, show_troubles, pointed);
        if let Some(edge) = cut {
            spots::paint_cut_off(&painter, picture, edge);
        }
        caption(&painter, rect, "THROUGH THE PROJECTOR");
        match response.hover_pos().filter(|p| picture.contains(*p)) {
            Some(at) => {
                let px =
                    (((at.x - picture.min.x) / picture.width() * pw as f32) as u32).min(pw - 1);
                let py =
                    (((at.y - picture.min.y) / picture.height() * ph as f32) as u32).min(ph - 1);
                let measured = standing(scan, px, py);
                let mut tip = mapped::hint(&places, picture, at, &measured);
                if show_unsure {
                    if let Some(cam) = scan.map.get(px, py).filter(|c| c.x >= 0.0 && c.y >= 0.0) {
                        if let Some(why) =
                            super::relief_view::unsure_hint(scan, cam.x as u32, cam.y as u32, false)
                        {
                            tip.push('\n');
                            tip.push_str(&why);
                        }
                    }
                }
                response.on_hover_text_at_pointer(tip)
            }
            None => response,
        }
    };
    let job = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<std::sync::Mutex<lumap_session::scan::planes_job::Job>>>(
            egui::Id::unique("scan-done-planes-job"),
        )
        .clone()
    });
    let planes_summary = job.lock().ok().and_then(|mut j| j.poll(key, scan).cloned());
    if planes_summary.is_none() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
    let pointing = &mut ui_state.spots;
    let mut hovered = None;
    let mut did = spots::Did::default();
    let mut next_look = next_look_ui::Said::default();
    let mut stop_reveal = false;
    let mut scan_again = false;
    let projector = scan.projector.as_str();
    let reveal_now = RevealNow::of(editor.reveal.is_some(), ui_state.reveal_played);
    let active_try = editor.trying().and_then(|t| match t.kind {
        SourceKind::Room { effect, .. } => Some(effect),
        _ => None,
    });
    let show_mode = editor.show_mode;
    let mut side = |ui: &mut egui::Ui| {
        let mut menu = |ui: &mut egui::Ui| {
            stop_reveal |= super::done_menu::show(
                ui,
                projector,
                reveal_now,
                show_mode,
                active_try,
                &mut layers,
                actions,
            );
        };
        let about = Facts {
            session,
            scan,
            places: &places,
            cut,
            focus_stats: results.focus_stats,
            took,
            planes: planes_summary.as_ref(),
        };
        did = facts(
            ui,
            &about,
            pointing,
            &mut hovered,
            &mut scan_again,
            &mut menu,
        );
        next_look = next_look_ui::show(ui, scan, &labels, key);
    };
    let picture = if avail_w >= 640.0 {
        let width = (avail_w * 0.60).min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        let side_w = (avail_w - width - 16.0).max(160.0);
        ui.horizontal_top(|ui| {
            let picture = paint_done_pane(ui, size);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                side(ui);
            });
            picture
        })
        .inner
    } else {
        let width = avail_w.min(max_pic_h * 16.0 / 9.0).floor();
        let size = egui::vec2(width, (width * 9.0 / 16.0).round());
        let picture = paint_done_pane(ui, size);
        ui.add_space(8.0);
        side(ui);
        picture
    };
    let aspect = scan.photo.width.max(1) as f32 / scan.photo.height.max(1) as f32;
    let whole = fit(picture.rect, aspect);
    mapped::press(editor, &scan.projector, &places, &picture, whole);
    picture.context_menu(|ui| {
        stop_reveal |= super::done_menu::show(
            ui,
            projector,
            reveal_now,
            show_mode,
            active_try,
            &mut layers,
            actions,
        );
    });
    if stop_reveal {
        actions.scan_reveal = false;
        editor.stop_reveal();
    }
    if scan_again {
        actions.scan = Some((Kind::Full, Some(scan.projector.clone())));
    }
    flat = layers.relief.map_or(flat, |shade| !shade);
    show_focus = layers.focus.unwrap_or(show_focus);
    show_unreached = layers.unreached.unwrap_or(show_unreached);
    show_troubles = layers.troubles.unwrap_or(show_troubles);
    show_features = layers.features.unwrap_or(show_features);
    // The picture is drawn before the rows, so what a row points at shows a frame later.
    if ui_state.spots.hover(hovered) {
        ui.ctx().request_repaint();
    }
    ui_state.flat = flat;
    ui_state.done_focus = show_focus;
    ui_state.done_unreached = show_unreached;
    ui_state.done_hide_troubles = !show_troubles;
    ui_state.done_features = show_features;
    ui_state.done_grey_depth = show_grey_depth;
    ui.ctx().data_mut(|d| d.insert_temp(unsure_id, show_unsure));
    (did, next_look)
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
/// showed: each outline runs round its surface, lightly fills once closed, and shows its name.
/// Left-out faces are grey and doubtful faces use a dashed outline so doubt is never colour alone.
/// True while any is still drawing.
fn found(painter: &egui::Painter, picture: Rect, places: &[Place], age: f32) -> bool {
    let mut drawing = false;
    let apart = APART.min(ALL_BEGUN / places.len().max(1) as f32);
    for (i, place) in places.iter().enumerate() {
        let left_out = !place.on() && !place.in_show();
        let colour = if left_out { MUTED } else { SIGNAL };
        let fill = if left_out {
            MUTED.gamma_multiply(0.08)
        } else {
            SIGNAL.gamma_multiply(0.14)
        };
        let share = ((age - FIRST - apart * i as f32) / DRAWING).clamp(0.0, 1.0);
        drawing |= share < 1.0;
        if share <= 0.0 {
            continue;
        }
        let points: Vec<Pos2> = place
            .outline
            .iter()
            .map(|p| picture.min + egui::vec2(p.x as f32, p.y as f32) * picture.size())
            .collect();
        if share >= 1.0 && points.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(
                points.clone(),
                fill,
                Stroke::NONE,
            ));
        }
        // Slow, fast, slow.
        let eased = share * share * (3.0 - 2.0 * share);
        let line = reveal::drawn(&points, eased);
        if line.len() > 1 {
            let stroke = Stroke::new(2.0, colour);
            if place.doubt.is_some() {
                painter.extend(egui::Shape::dashed_line(&line, stroke, 5.0, 4.0));
            } else {
                painter.add(egui::Shape::line(line, stroke));
            }
        }
        if let (true, Some(first)) = (share >= 1.0, points.first()) {
            inked(
                painter,
                *first + egui::vec2(5.0, 4.0),
                egui::Align2::LEFT_TOP,
                &place.name,
                11.0,
                colour,
            );
        }
    }
    drawing
}

pub(super) fn diagnostic_sizes(scan: &ScanData) -> (u32, u32, u32, u32) {
    let (cw, ch) = scan.stats.camera_size;
    let (pw, ph) = scan.stats.projector_size;
    (cw, ch, pw, ph)
}

fn proven_banner(
    ui: &mut egui::Ui,
    proven: &lumap_vision::proven_score::ProvenRecord,
    actions: &mut Actions,
) {
    let stale = proven.is_greyed_out();
    let colour = if stale {
        MUTED
    } else {
        ui.visuals().text_color()
    };
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = ui.add(
                egui::Label::new(RichText::new(&proven.headline).strong().color(colour)).wrap(),
            );
            head.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, &proven.headline)
            });
            if let Some(button) = proven.next_action() {
                if ui.button(button).clicked() {
                    if button == lumap_vision::proven_score::CHECK_AGAIN_BUTTON {
                        actions.align = Some(crate::editor::scan::align::Ask::Start {
                            surfaces: Vec::new(),
                            auto: false,
                        });
                    } else {
                        actions.closer_unsure = true;
                    }
                }
            }
            ui.collapsing("Details", |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} proven, {} close, {} unsure, {} hidden.",
                        proven.proven_count,
                        proven.close_count,
                        proven.unsure_count,
                        proven.hidden_count
                    ))
                    .small()
                    .color(MUTED),
                );
                let goal = match proven.scale_mm_per_px {
                    Some(scale) if scale.is_finite() && scale > 0.0 => format!(
                        "Within {:.1} camera pixels ({:.1} mm); error factor {:.2}x.",
                        proven.goal_px,
                        proven.goal_px * scale,
                        proven.sigma_scale
                    ),
                    _ => format!(
                        "Within {:.1} camera pixels; error factor {:.2}x.",
                        proven.goal_px, proven.sigma_scale
                    ),
                };
                ui.label(RichText::new(goal).small().color(MUTED));
            });
        });
    ui.add_space(6.0);
}

#[cfg(test)]
#[path = "done_tests.rs"]
mod tests;
