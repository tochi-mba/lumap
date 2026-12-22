//! Designing on the room: the library's "Design on the room" section, and the controls of a
//! room view and of the room's edges.

use super::super::super::room::whole::{
    hidden_strip_for_surface, read_hidden_strip, write_hidden_strip, HiddenStripSettings,
    StripColour, StripWhere, MAX_STRIP_GAP_PX, MAX_STRIP_REACH_PX, MIN_STRIP_GAP_PX,
    MIN_STRIP_REACH_PX,
};
use super::super::super::room_view::{laid_over_room, lay_over_room, take_off_room};
use super::super::super::{Editor, Selection};
use super::super::missing::{self, Step, Want};
use eframe::egui::{self, RichText};
use lumap_core::project::SourceKind;

/// What the library offers to lay over the room in place of content the show already has.
pub const EDGES: &str = "Edges of the room";

/// The colour new room edges are drawn in: the REX signal.
const EDGE_COLOR: [f32; 4] = [0.84, 1.0, 0.25, 1.0];

/// Content a room view can show: everything but room views, by id.
fn choices(editor: &Editor) -> Vec<String> {
    editor
        .project
        .sources
        .iter()
        .filter(|s| !matches!(s.kind, SourceKind::RoomView { .. }))
        .map(|s| s.id.clone())
        .collect()
}

/// Puts what [`lay`] picked over every scanned projector.
pub const PUT_OVER: &str = "Put it over the whole room";
/// Takes what [`lay`] put over the room off it, in the same place.
pub const TAKE_OFF: &str = "Take it off the room";

/// The content that `pick` has over the room now, if it has any.
fn laid(editor: &Editor, pick: &str) -> Option<String> {
    let content = if pick == EDGES {
        let edges =
            |s: &&lumap_core::project::Source| matches!(s.kind, SourceKind::RoomEdges { .. });
        editor.project.sources.iter().find(edges)?.id.clone()
    } else {
        pick.to_string()
    };
    laid_over_room(editor, &content).map(|_| content)
}

/// Lays `pick` over the room: a source id, or [`EDGES`] for the edges of the first scanned
/// projector (the show's, or new ones). Says how it went in the status line.
pub fn lay(editor: &mut Editor, pick: &str) {
    let content = if pick == EDGES {
        let Some(projector) = editor
            .project
            .outputs
            .iter()
            .find(|o| o.scan.is_some())
            .map(|o| o.id.clone())
        else {
            editor.problem("Scan the room in Rig first: a room view draws through the scans.");
            return;
        };
        let found = editor.project.sources.iter().find(
            |s| matches!(&s.kind, SourceKind::RoomEdges { projector: p, .. } if *p == projector),
        );
        match found {
            Some(s) => s.id.clone(),
            None => editor.add_source(SourceKind::RoomEdges {
                projector,
                color: EDGE_COLOR,
                speed: 1.0,
            }),
        }
    } else {
        pick.to_string()
    };
    match lay_over_room(editor, &content) {
        Ok(_) => editor.yield_stage_for_content("room view"),
        Err(e) => editor.problem(e),
    }
}

/// The library's "Design on the room" section.
pub fn library_section(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, "Design on the room");
    ui.label(
        RichText::new(
            "Lay content over the camera's view of the room: each scanned projector shows its \
             share, so one picture runs across every surface and projector.",
        )
        .weak()
        .small(),
    );
    let key = egui::Id::unique("lumap-room-view-pick");
    let mut pick: String = ui
        .data_mut(|d| d.get_temp(key))
        .unwrap_or_else(|| EDGES.to_string());
    let mut options = vec![EDGES.to_string()];
    options.extend(choices(editor));
    if !options.contains(&pick) {
        pick = EDGES.to_string();
    }
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Room view of")
            .width((ui.available_width() - 90.0).clamp(90.0, 180.0))
            .truncate()
            .selected_text(pick.clone())
            .show_ui(ui, |ui| {
                for o in &options {
                    ui.selectable_value(&mut pick, o.clone(), o.as_str());
                }
            });
        let scanned = editor.project.outputs.iter().any(|o| o.scan.is_some());
        if let Some(content) = laid(editor, &pick) {
            if ui
                .button(TAKE_OFF)
                .on_hover_text("From every projector it was put on")
                .clicked()
            {
                take_off_room(editor, &content);
            }
        } else if ui
            .add_enabled(scanned, egui::Button::new(PUT_OVER))
            .on_disabled_hover_text("Scan the room first: it is laid over what the camera saw.")
            .clicked()
        {
            lay(editor, &pick);
        }
        if !scanned {
            let step = Step::for_scan(editor, None);
            let wants = vec![Want::LayOverRoom(pick.clone())];
            missing::row(ui, editor, step, "put it over the room", wants);
        }
    });
    ui.data_mut(|d| d.insert_temp(key, pick));
    ui.add_space(6.0);
}

/// Controls for a `RoomView` or `RoomEdges` source; nothing for other kinds.
#[allow(clippy::too_many_lines)]
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    match kind {
        SourceKind::RoomView { content } => {
            ui.separator();
            let mut chosen = content.clone();
            egui::ComboBox::from_label("Shows")
                .selected_text(chosen.clone())
                .show_ui(ui, |ui| {
                    for c in choices(editor) {
                        let label = c.clone();
                        ui.selectable_value(&mut chosen, c, label);
                    }
                });
            if chosen != *content {
                editor.yield_stage_for_content("room view");
                editor.edit_source(id, |k| {
                    if let SourceKind::RoomView { content } = k {
                        content.clone_from(&chosen);
                    }
                });
            }
            ui.label(
                RichText::new(
                    "Laid over the camera's whole view of the room. Each projector shows its \
                     share through its scan; a surface showing it ignores its own corners.",
                )
                .weak()
                .small(),
            );
            let outputs: Vec<(String, bool)> = editor
                .project
                .outputs
                .iter()
                .map(|o| (o.id.clone(), o.scan.is_some()))
                .collect();
            for (out, has_scan) in outputs {
                let text = match editor.room_views.cells(&out) {
                    Some((cells, 0)) => format!("{out}: {cells} cells"),
                    Some((cells, stepped)) => {
                        format!("{out}: {cells} cells, {stepped} left out at depth steps")
                    }
                    None if editor.scans.loading(&out) => format!("{out}: loading the scan"),
                    None if has_scan => format!("{out}: its scan is not in yet"),
                    None => format!("{out}: no scan, so nothing shows there"),
                };
                ui.label(RichText::new(text).weak().small());
            }
            if ui.button("Lay over every scanned projector").clicked() {
                let content = content.clone();
                if let Err(e) = lay_over_room(editor, &content) {
                    editor.problem(e);
                }
            }
        }
        SourceKind::RoomEdges {
            projector,
            color,
            speed,
        } => {
            ui.separator();
            let mut chosen = projector.clone();
            egui::ComboBox::from_label("Edges from")
                .selected_text(chosen.clone())
                .show_ui(ui, |ui| {
                    let outs: Vec<String> = editor
                        .project
                        .outputs
                        .iter()
                        .map(|o| o.id.clone())
                        .collect();
                    for o in outs {
                        let label = o.clone();
                        ui.selectable_value(&mut chosen, o, label);
                    }
                });
            if chosen != *projector {
                editor.edit_source(id, |k| {
                    if let SourceKind::RoomEdges { projector, .. } = k {
                        projector.clone_from(&chosen);
                    }
                });
            }
            ui.label(
                RichText::new(
                    "Found in the scan's photo of the room with the projector dark. Show them \
                     through a room view.",
                )
                .weak()
                .small(),
            );
            let mut c = *color;
            ui.horizontal(|ui| {
                let label = ui.label("Line colour");
                let cr = ui
                    .color_edit_button_rgba_unmultiplied(&mut c)
                    .labelled_by(label.id);
                #[allow(clippy::float_cmp)]
                if cr.changed() && c != *color {
                    editor.edit_source_live(id, false, |k| {
                        if let SourceKind::RoomEdges { color, .. } = k {
                            *color = c;
                        }
                    });
                }
                super::super::finish_drag(editor, &cr);
                crate::editor::panels::param_menu::colour_menu(&cr, editor, id);
            });
            let mut sp = *speed;
            let r = ui.add(egui::Slider::new(&mut sp, 0.0..=4.0).text("Light speed"));
            super::super::apply_source_drag(editor, id, &r, |k| {
                if let SourceKind::RoomEdges { speed, .. } = k {
                    *speed = sp;
                }
            });
            ui.label(
                RichText::new(format!("OSC: /source/{id}/speed"))
                    .weak()
                    .small(),
            );
        }
        _ => {}
    }
}

/// Settings card for Hidden Strip Lights (`Where`, `Reach`, `Colour`, `Gap`, audio swell).
pub(in crate::editor::panels) fn hidden_strip_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let active = match &editor.selection {
        Selection::Surface { id, .. } => hidden_strip_for_surface(&editor.project, id),
        Selection::Source(id) => {
            read_hidden_strip(&editor.project, id).map(|cfg| (id.clone(), cfg))
        }
        _ => None,
    };
    let Some((source_id, mut cfg)) = active else {
        return;
    };
    let mut changed = false;
    let mut done_drag = false;
    crate::theme::card_frame().show(ui, |ui| {
        hidden_strip_fields_ui(ui, &source_id, &mut cfg, &mut changed, &mut done_drag);
    });
    if changed {
        let next: HiddenStripSettings = cfg;
        editor.edit_named("Edit Hidden Strip Lights", |p| {
            write_hidden_strip(p, &source_id, next.clone());
        });
        editor.sync_live_sources();
    }
    if done_drag {
        editor.commit();
    }
    ui.add_space(4.0);
}

fn hidden_strip_fields_ui(
    ui: &mut egui::Ui,
    source_id: &str,
    cfg: &mut HiddenStripSettings,
    changed: &mut bool,
    done_drag: &mut bool,
) {
    ui.label(
        RichText::new(format!("Hidden Strip Lights ({})", cfg.target_surface))
            .small()
            .strong(),
    );
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Where");
        egui::ComboBox::from_id_salt(("hidden-strip-where", source_id))
            .selected_text(cfg.where_mode.label())
            .show_ui(ui, |ui| {
                for w in StripWhere::ALL {
                    if ui
                        .selectable_value(&mut cfg.where_mode, w, w.label())
                        .clicked()
                    {
                        *changed = true;
                    }
                }
            })
            .response
            .labelled_by(lbl.id);
    });
    let rr = ui
        .add(
            egui::Slider::new(&mut cfg.reach_px, MIN_STRIP_REACH_PX..=MAX_STRIP_REACH_PX)
                .text("Reach (px)"),
        )
        .on_hover_text("How far out onto the wall the glow reaches");
    *changed |= rr.changed();
    *done_drag |= rr.drag_stopped() || rr.lost_focus();
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Colour");
        egui::ComboBox::from_id_salt(("hidden-strip-colour", source_id))
            .selected_text(cfg.colour_mode.label())
            .show_ui(ui, |ui| {
                for c in StripColour::ALL {
                    if ui
                        .selectable_value(&mut cfg.colour_mode, c, c.label())
                        .clicked()
                    {
                        *changed = true;
                    }
                }
            })
            .response
            .labelled_by(lbl.id);
    });
    if cfg.colour_mode == StripColour::TwoColours {
        ui.horizontal(|ui| {
            let la = ui.label("Colour A");
            let ca = ui
                .color_edit_button_rgba_unmultiplied(&mut cfg.color_a)
                .labelled_by(la.id);
            *changed |= ca.changed();
            *done_drag |= ca.drag_stopped() || ca.lost_focus();
            let lb = ui.label("Colour B");
            let cb = ui
                .color_edit_button_rgba_unmultiplied(&mut cfg.color_b)
                .labelled_by(lb.id);
            *changed |= cb.changed();
            *done_drag |= cb.drag_stopped() || cb.lost_focus();
        });
    }
    let gr = ui
        .add(
            egui::Slider::new(&mut cfg.gap_px, MIN_STRIP_GAP_PX..=MAX_STRIP_GAP_PX)
                .text("Gap (px)"),
        )
        .on_hover_text("Dark margin kept right next to the mapped outline");
    *changed |= gr.changed();
    *done_drag |= gr.drag_stopped() || gr.lost_focus();
    if crate::theme::toggle(ui, &mut cfg.audio_reactive, "Swell with music").changed() {
        *changed = true;
    }
}

/// Settings card for soft-edged warm solid lights (White, Warm amber, Candlelight, Daylight).
pub(super) fn solid_light_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    use lumap_sources::borrow_colour_src::is_borrow_colour_source;
    use lumap_sources::last_light_src::is_last_light_source;
    use lumap_sources::solid_soft::{
        SolidLightSettings, MAX_SOFT_EDGE_PCT, MAX_WARMTH_K, MIN_SOFT_EDGE_PCT, MIN_WARMTH_K,
    };
    let sid = match &editor.selection {
        Selection::Surface { id, .. } => editor
            .project
            .surface(id)
            .map(|s| s.source.clone())
            .filter(|src_id| {
                !is_last_light_source(&editor.project, src_id)
                    && !is_borrow_colour_source(&editor.project, src_id)
                    && !super::super::super::room::whole::is_hidden_strip_source(
                        &editor.project,
                        src_id,
                    )
                    && !lumap_core::snow_dome::is_snow_dome_source(&editor.project, src_id)
                    && editor
                        .project
                        .source(src_id)
                        .is_some_and(|s| matches!(s.kind, SourceKind::Solid { .. }))
            }),
        _ => None,
    };
    let Some(source_id) = sid else {
        return;
    };
    let current =
        SolidLightSettings::read_from_project(&editor.project, &source_id).unwrap_or_default();
    let mut warmth = current.warmth_k;
    let mut soft = current.soft_edge_pct;
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(
            RichText::new(format!("Light settings ({source_id})"))
                .small()
                .strong(),
        );
        let wr = ui
            .add(egui::Slider::new(&mut warmth, MIN_WARMTH_K..=MAX_WARMTH_K).text("Warmth (K)"))
            .on_hover_text("1800 K candle amber to 6500 K neutral daylight");
        let sr = ui
            .add(
                egui::Slider::new(&mut soft, MIN_SOFT_EDGE_PCT..=MAX_SOFT_EDGE_PCT)
                    .text("Soft edge (%)"),
            )
            .on_hover_text("Feathers smoothly to #000000 before reaching the edge");
        if wr.changed() || sr.changed() {
            let next = SolidLightSettings {
                warmth_k: warmth,
                soft_edge_pct: soft,
            };
            editor.edit_named("Adjust Light solid", |p| {
                SolidLightSettings::write_to_project(p, &source_id, next);
            });
            editor.sync_live_sources();
        }
        crate::editor::panels::finish_drag(editor, &wr);
        crate::editor::panels::finish_drag(editor, &sr);
    });
    ui.add_space(4.0);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn the_edges_of_the_room_are_made_once_and_laid_over_it() {
        let mut p = demo_project();
        p.outputs[1].scan = Some("demo.scan/right".into());
        let mut e = Editor::new(p, None);
        lay(&mut e, EDGES);
        let edges: Vec<&str> = e
            .project
            .sources
            .iter()
            .filter(|s| matches!(&s.kind, SourceKind::RoomEdges { projector, .. } if projector == "right"))
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(edges, ["room-edges"]);
        assert!(
            e.project.source("room-room-edges").is_some(),
            "{:?}",
            e.project.sources
        );
        lay(&mut e, EDGES);
        assert_eq!(
            e.project
                .sources
                .iter()
                .filter(|s| matches!(s.kind, SourceKind::RoomEdges { .. }))
                .count(),
            1
        );
        assert!(!choices(&e).contains(&"room-room-edges".to_string()));
        let mut plain = Editor::new(demo_project(), None);
        lay(&mut plain, EDGES);
        assert!(plain.status.contains("Scan the room"), "{}", plain.status);
        lay(&mut plain, "grid");
        assert!(plain.status.contains("Scan the room"), "{}", plain.status);
    }

    #[test]
    fn put_over_the_whole_room_toggles_to_take_off_and_hidden_strip_controls_render() {
        use egui_kittest::kittest::Queryable as _;
        let mut p = demo_project();
        p.outputs[0].scan = Some("demo.scan/left".into());
        let mut editor = Editor::new(p, None);
        let _ = lumap_session::room::whole::apply_hidden_strip(&mut editor, "logo").unwrap();
        editor.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(380.0, 520.0))
            .build_ui_state(
                |ui, ed: &mut Editor| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    library_section(ui, ed);
                    hidden_strip_controls(ui, ed);
                },
                editor,
            );
        h.run_steps(2);
        let place = h.get_by_label(PUT_OVER).rect();
        h.get_by_label(PUT_OVER).click();
        h.run_steps(2);
        assert!(h.get_by_label(TAKE_OFF).rect().intersects(place));
        h.get_by_label(TAKE_OFF).click();
        h.run_steps(2);
        assert!(h.query_by_label(PUT_OVER).is_some());
        assert!(h.query_by_label("Where").is_some());
        assert!(h.query_all_by_label("Reach (px)").next().is_some());
        assert!(h.query_by_label("Colour").is_some());
        assert!(h.query_all_by_label("Gap (px)").next().is_some());
        assert!(h.query_by_label("Swell with music").is_some());
    }
}
