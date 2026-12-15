//! Designing on the room: the library's "Design on the room" section, and the controls of a
//! room view and of the room's edges.

use super::super::super::room_view::{laid_over_room, lay_over_room, take_off_room};
use super::super::super::Editor;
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
            .add_enabled(scanned, egui::Button::new("Lay over the room"))
            .on_disabled_hover_text("Scan the room in Rig first")
            .clicked()
        {
            lay(editor, &pick);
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
}
