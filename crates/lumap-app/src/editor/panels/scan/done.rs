//! What a finished scan found. The wall as the projector sees it, with the room's edges
//! glowing on it, everything that stands off the wall shaded by how far it stands off, and the
//! surfaces lumap found drawing themselves in, best first. While the reveal plays on the real
//! wall the same moments play here over the photo.

use super::super::super::scan::map_room::{self, Place};
use super::super::super::scan::verdict::{self, Judged, Verdict};
use super::super::super::scan::{reveal, Kind, ScanData, ScanSession, CAMERA_MOVED};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::{caption, fit, inked, mapped, pane, spots, texture, uv, verdict_ui, ScanUi};
use crate::theme::{INFO, LIVE, MUTED, OVERLAY_CLUTTER, OVERLAY_SHADOW, SIGNAL};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use lumap_core::project::{RoomEffect, SourceKind};
use lumap_core::words::count;
use lumap_session::state::try_out::STOP_FIRST;
use std::sync::Arc;
use std::time::Instant;

#[path = "next_look_decide.rs"]
mod next_look_decide;
#[path = "next_look_ui.rs"]
mod next_look_ui;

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
    judged: Judged,
    photo: egui::TextureHandle,
    edges: egui::TextureHandle,
    relief: Option<egui::TextureHandle>,
    /// Every reading's depth by the room's two-view rule, grey (`None` without a rule).
    grey_depth: Option<egui::TextureHandle>,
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
                if crate::theme::choice(ui, chosen.as_ref() == Some(id), id).clicked() {
                    ui_state.chosen = Some(id.clone());
                }
            }
        });
        ui.add_space(4.0);
    }
    let mut next_look = next_look_ui::Said::default();
    let mut verdict = None;
    if let Some(scan) = chosen.as_ref().and_then(|id| editor.scans.get(id)) {
        let (did, said) = result(ui, editor, session, &scan, max_h, ui_state, actions);
        next_look = said;
        verdict = ui_state.results.as_ref().map(|r| r.judged.verdict);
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
    if let Some(id) = &chosen {
        super::tape_ui::kept(ui, editor, Some(id), state, actions);
    }
    ui.add_space(6.0);
    controller_beacon_banner(ui, editor, state, actions);
    action_buttons(
        ui,
        editor,
        &scanned,
        chosen,
        next_look.offers,
        verdict,
        actions,
    );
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
    verdict: Option<Verdict>,
    actions: &mut Actions,
) {
    let again = verdict == Some(Verdict::Again);
    let several = scanned.len() > 1;
    // One bright button on the sheet: advice on another look has its own.
    let bright = !again && !ask_next_look;
    let mapping = mapped::show(ui, editor, chosen.as_deref(), several, bright, actions);
    if !scanned.is_empty() {
        ui.add_space(6.0);
        try_on_wall(ui, editor, actions);
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        let scan_again = match verdict {
            Some(Verdict::Again) => crate::theme::primary_button(ui, "Scan again").clicked(),
            Some(Verdict::Usable) => ui.button("Scan again").clicked(),
            Some(Verdict::Good) | None => false,
        };
        if scan_again {
            actions.scan = Some((Kind::Full, chosen.clone()));
        }
        let design_clicked = if again {
            ui.button(verdict_ui::ANYWAY)
                .on_hover_text("Goes to Design with what this scan found.")
                .clicked()
        } else if ask_next_look || mapping {
            ui.button("See them in Design").clicked()
        } else {
            crate::theme::primary_button(ui, "See them in Design").clicked()
        };
        if design_clicked {
            actions.review_found = true;
        }
        let playing_reveal = editor.reveal.is_some();
        let reveal_label = if playing_reveal {
            super::done_menu::REVEAL_STOP
        } else {
            super::done_menu::REVEAL
        };
        let reveal_hint = if playing_reveal {
            "Stop playing the room's edges on the real wall"
        } else {
            "Draws the room's edges and found surfaces on the real wall - and sweeps \
             any located controller lightbar in sync. If outlines sit beside real edges, \
             scan again."
        };
        if !scanned.is_empty() && ui.button(reveal_label).on_hover_text(reveal_hint).clicked() {
            if playing_reveal {
                if let Some(reveal) = editor.reveal.take() {
                    if !editor.show_mode {
                        editor
                            .open_outputs
                            .retain(|id| !reveal.opened().contains(id));
                    }
                }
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
            judged: verdict::judge(scan, session.checked(&scan.projector)),
            photo: texture(ctx, "scan-photo", &scan.photo, soft),
            edges: texture(ctx, "scan-edges", &reveal::glow(&scan.edges, 960), soft),
            relief: scan
                .relief(480)
                .map(|relief| texture(ctx, "scan-relief", &relief, soft)),
            grey_depth: super::relief_view::in_projector(scan, 480)
                .map(|grey| texture(ctx, "scan-grey-depth", &grey, soft)),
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
    verdict_ui::show(ui, &results.judged);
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
        if results.focus.is_some() {
            crate::theme::toggle(ui, &mut show_focus, "How sharp")
                .on_hover_text("Overlay measured projector blur (yellow = soft, coral = blurred)");
        }
        if results.unreached.is_some() {
            crate::theme::toggle(ui, &mut show_unreached, "Where no light reaches")
                .on_hover_text("Overlay shadowed camera pixels blocked from projector light");
        }
        if !scan.stats.troubles.is_empty() {
            crate::theme::toggle(ui, &mut show_troubles, "What went wrong")
                .on_hover_text("Highlight clipped, washed-out, or blurred trouble regions");
        }
        if !scan.features.is_empty() {
            crate::theme::toggle(ui, &mut show_features, "Edges and corners")
                .on_hover_text("Edges that look good lit, and clutter better left dark");
        }
    });
    ui.add_space(4.0);
    let mut layers = super::done_menu::Layers {
        relief: results.relief.is_some().then_some(!flat),
        focus: results.focus.is_some().then_some(show_focus),
        unreached: results.unreached.is_some().then_some(show_unreached),
        troubles: (!scan.stats.troubles.is_empty()).then_some(show_troubles),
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
        let lamps = reveal::lamps_on_projector(editor, &scan.projector);
        let playing = editor
            .reveal
            .as_ref()
            .filter(|r| r.covers(&scan.projector))
            .and_then(|r| r.at(Instant::now()));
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
                &lamps,
            );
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
                let px = ((at.x - picture.min.x) / picture.width() * pw as f32) as u32;
                let py = ((at.y - picture.min.y) / picture.height() * ph as f32) as u32;
                let measured = standing(scan, px.min(pw - 1), py.min(ph - 1));
                response.on_hover_text_at_pointer(mapped::hint(&places, picture, at, &measured))
            }
            None => response,
        }
    };
    let pointing = &mut ui_state.spots;
    let mut hovered = None;
    let mut did = spots::Did::default();
    let mut next_look = next_look_ui::Said::default();
    let mut stop_reveal = false;
    let projector = scan.projector.as_str();
    let playing_reveal = editor.reveal.is_some();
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
                playing_reveal,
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
            judged: &results.judged,
            focus_stats: results.focus_stats,
            took,
        };
        did = facts(ui, &about, pointing, &mut hovered, &mut menu);
        // A scan to do again needs no advice on a second look at it.
        if results.judged.verdict != Verdict::Again {
            next_look = next_look_ui::show(ui, scan, &labels, key);
        }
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
            playing_reveal,
            show_mode,
            active_try,
            &mut layers,
            actions,
        );
    });
    if stop_reveal {
        actions.scan_reveal = false;
        if let Some(reveal) = editor.reveal.take() {
            if !editor.show_mode {
                editor
                    .open_outputs
                    .retain(|id| !reveal.opened().contains(id));
            }
        }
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
/// showed: each outline runs round its surface, then its name appears. One that is left out is
/// grey. True while any is still drawing.
fn found(painter: &egui::Painter, picture: Rect, places: &[Place], age: f32) -> bool {
    let mut drawing = false;
    let apart = APART.min(ALL_BEGUN / places.len().max(1) as f32);
    for (i, place) in places.iter().enumerate() {
        let left_out = !place.on() && !place.in_show();
        let colour = if left_out { MUTED } else { SIGNAL };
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
        // Slow, fast, slow.
        let eased = share * share * (3.0 - 2.0 * share);
        let line = reveal::drawn(&points, eased);
        if line.len() > 1 {
            painter.add(egui::Shape::line(line, Stroke::new(2.0, colour)));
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

/// What the facts column says about one projector's scan.
struct Facts<'a> {
    session: &'a ScanSession,
    scan: &'a ScanData,
    /// The found surfaces and how each stands.
    places: &'a [Place],
    /// A side of the projector's picture the camera missed, the worst first.
    cut: Option<lumap_vision::correspondence::Edge>,
    judged: &'a Judged,
    focus_stats: Option<(f64, f64, f64)>,
    took: Option<f64>,
}

/// The facts of one projector's scan. Its rows say what they point at (`hovered`) and open
/// `menu` when right-clicked; returns what was done to the found surfaces' rows.
fn facts(
    ui: &mut egui::Ui,
    about: &Facts<'_>,
    pointing: &mut spots::Pointing,
    hovered: &mut Option<spots::Spot>,
    menu: &mut dyn FnMut(&mut egui::Ui),
) -> spots::Did {
    let scan = about.scan;
    ui.label(
        RichText::new(&scan.projector)
            .family(crate::theme::strong_family())
            .size(17.0),
    );
    ui.label(format!("{:.0}% seen", scan.stats.coverage * 100.0))
        .on_hover_text("The share of this projector's pixels the camera saw.");
    if scan.stats.careful {
        let how = if scan.stats.merged {
            "Scanned carefully for daylight, over the earlier scan"
        } else {
            "Scanned carefully for daylight"
        };
        ui.label(RichText::new(how).weak().small()).on_hover_text(
            "Its stripes were photographed slowly and fainter ones read. Where only the coarse \
             stripes read, a place is known to within a band up to 32 projector pixels wide.",
        );
    }
    if let Some(edge) = about.cut {
        let edge_name = match edge {
            lumap_vision::correspondence::Edge::Left => "left edge",
            lumap_vision::correspondence::Edge::Right => "right edge",
            lumap_vision::correspondence::Edge::Top => "top edge",
            lumap_vision::correspondence::Edge::Bottom => "bottom edge",
        };
        ui.label(
            RichText::new(format!("Cut off at the {edge_name}: aim the camera wider")).color(LIVE),
        )
        .on_hover_text(
            "Part of the projector's picture fell outside the camera's view: the arrow on the \
             picture shows which side. Turn or step the camera back so the whole lit area is \
             inside the frame, then scan again.",
        );
    }
    if let Some(bars) = lumap_vision::framing::bars(&scan.white, &scan.black) {
        ui.add(egui::Label::new(RichText::new(bars.advice()).color(LIVE)).wrap())
            .on_hover_text(
                "This scan was taken like that. Each camera pixel had to cover more of the wall, \
                 so the edges came out coarser than this camera can see them. Turn the phone and \
                 scan again.",
            );
    }
    ui.label(format!(
        "{surfaces} found",
        surfaces = count(scan.found.len(), "surface")
    ))
    .on_hover_text(
        "Flat areas lumap found on the wall, named by shape and where they sit. Point at a \
             name to find it on the picture, press it to leave it out, double-click to rename it.",
    );
    let mut rows = |ui: &mut egui::Ui| spots::found_rows(ui, about.places, pointing, hovered, menu);
    let did = if about.places.len() > MANY {
        egui::ScrollArea::vertical()
            .id_salt("scan-done-found")
            .max_height(360.0)
            .show(ui, rows)
            .inner
    } else {
        rows(ui)
    };
    if scan.stats.troubles.iter().any(|t| t.kind == "washed") {
        // Said first: it is the room, and it is the easiest thing to put right.
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Daylight washed out the pale surfaces: close the curtains or scan after dark.",
                )
                .color(LIVE),
            )
            .wrap(),
        );
    }
    if !scan.stats.troubles.is_empty() {
        let found = spots::summary(&spots::tally(scan));
        ui.add(
            egui::Label::new(
                RichText::new(format!("{found}. Point at one to find it on the picture."))
                    .weak()
                    .small(),
            )
            .wrap(),
        );
        spots::trouble_rows(ui, scan, pointing, hovered);
    }
    ui.add_space(4.0);
    super::studio::collapsible_diagnostics(
        ui,
        about.session,
        scan,
        about.judged,
        about.focus_stats,
        about.took,
    );
    did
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use lumap_core::project::demo_project;

    #[test]
    fn try_on_wall_shows_stop_first_when_live_and_play_room_toggles_to_stop() {
        let mut editor = Editor::new(demo_project(), None);
        editor.show_mode = true;
        let scanned = vec!["left".to_string()];
        let actions = Actions::default();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 200.0))
            .build_ui_state(
                |ui, (ed, act): &mut (Editor, Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    action_buttons(ui, ed, &scanned, Some("left".into()), false, None, act);
                },
                (editor, actions),
            );
        h.run_steps(2);
        assert!(h
            .get_by_label("Snow that settles")
            .accesskit_node()
            .is_disabled());
        assert!(h.query_by_label("Stop the show first").is_some());
        assert!(h.query_by_label(super::super::done_menu::REVEAL).is_some());

        h.state_mut().0.show_mode = false;
        h.state_mut().0.reveal = Some(reveal::Reveal::new(
            vec!["left".into()],
            Vec::new(),
            Instant::now(),
        ));
        h.run_steps(2);
        assert!(h.query_by_label("Stop the show first").is_none());
        assert!(h
            .query_by_label(super::super::done_menu::REVEAL_STOP)
            .is_some());
        h.get_by_label(super::super::done_menu::REVEAL_STOP).click();
        h.run_steps(2);
        assert!(h.state().0.reveal.is_none());
        assert!(h.query_by_label(super::super::done_menu::REVEAL).is_some());
    }
}
