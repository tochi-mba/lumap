//! Step 2, Map: the surfaces. Layers on the left for the projector being mapped, a toolbar
//! with a tab per projector, a small action bar beside the selected surface on the canvas, and
//! a surface panel whose numbers are folded into Precise.

use super::super::super::canvas::{CanvasState, CanvasView};
use super::super::super::handles::{handles, Mapping};
use super::super::super::{AlignOp, Editor, Selection};
use super::super::shell::Step;
use super::super::{param_slider, param_toggle, rename_box, Actions, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::midimap::MidiMode;
use lumap_core::params::ParamValue;
use lumap_core::project::{BlendMode, Surface};
use lumap_core::warp::WarpKind;

/// The projector the canvas shows: the one the selection is on, else the canvas's own choice,
/// else the first.
pub fn current_projector(editor: &Editor, canvas: &CanvasState) -> Option<String> {
    let from_selection = match &editor.selection {
        Selection::Output(id) => Some(id.clone()),
        Selection::Surface { id, .. } => editor.project.surface(id).map(|s| s.output.clone()),
        Selection::None | Selection::Source(_) => None,
    };
    from_selection
        .or_else(|| canvas.output.clone())
        .filter(|o| editor.project.output(o).is_some())
        .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
}

/// Plain words for a blend mode.
pub fn blend_label(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "Normal",
        BlendMode::Add => "Brighten (add)",
        BlendMode::Screen => "Light (screen)",
        BlendMode::Multiply => "Darken (multiply)",
    }
}

/// The toolbar above the canvas: projector tabs, mutually exclusive view switcher,
/// Map tools (scoped to Step 2 in Projector view), and the unified Overlays popover.
#[allow(clippy::too_many_lines)]
pub fn toolbar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    step: Step,
) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(8.0);
        let current = current_projector(editor, canvas);
        let ids: Vec<String> = editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.clone())
            .collect();
        let any_scan = editor
            .project
            .outputs
            .iter()
            .any(|o| editor.scans.get(&o.id).is_some());
        if !(step == Step::Setup && canvas.is_stage()) {
            // One tab per projector: clicking returns to Projector view and selects that projector.
            for id in &ids {
                let active =
                    canvas.view == CanvasView::Projector && current.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(active, id)
                    .on_hover_text("Show this projector on the canvas")
                    .clicked()
                {
                    canvas.view = CanvasView::Projector;
                    canvas.output = Some(id.clone());
                    editor.selection = Selection::Output(id.clone());
                    editor.extra_selected.clear();
                }
            }
            if !ids.is_empty() {
                ui.separator();
            }
        }
        // Mutually exclusive 3-way view selector.
        if ui
            .selectable_label(canvas.view == CanvasView::Projector, "Projector")
            .on_hover_text("View the selected projector's output")
            .clicked()
        {
            canvas.view = CanvasView::Projector;
        }
        if any_scan
            && ui
                .selectable_label(canvas.view == CanvasView::WholeRoom, "Whole room")
                .on_hover_text(
                    "The room as the camera sees it, lit by every scanned projector; click a \
                     surface to select it",
                )
                .clicked()
        {
            canvas.view = CanvasView::WholeRoom;
        }
        if ui
            .selectable_label(canvas.view == CanvasView::Stage, "Stage view")
            .on_hover_text("Every placed projector on your desktop (T)")
            .clicked()
        {
            canvas.view = if canvas.view == CanvasView::Stage {
                CanvasView::Projector
            } else {
                CanvasView::Stage
            };
        }

        let scan = current.as_deref().and_then(|o| editor.scans.get(o));
        if step == Step::Map && canvas.view == CanvasView::Projector {
            ui.separator();
            if let Some(out) = current.clone() {
                if ui.button("Add surface").clicked() {
                    editor.add_surface(&out);
                }
            }
            let selected = match &editor.selection {
                Selection::Surface { id, .. } => Some(id.clone()),
                _ => None,
            };
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Add cut-out"))
                .on_hover_text("A shape that hides (or alone shows) part of the selected surface")
                .clicked()
            {
                if let Some(id) = selected {
                    editor.add_mask(&id);
                }
            }
            mappings_toolbar_menu(ui, editor, state, actions);
            super::map_views::seen_from_combo(ui, editor, canvas, current.as_deref());
            if let Some(scan) = &scan {
                ui.separator();
                ui.toggle_value(
                    &mut canvas.show_found,
                    format!("Find surfaces ({})", scan.found.len()),
                )
                .on_hover_text("Surfaces the scan found; click one to use it");
                if ui
                    .button("Balance levels")
                    .on_hover_text(
                        "Bring pale surfaces down so they do not glare beside dark ones, from \
                         how much light each sent back in the scan",
                    )
                    .clicked()
                {
                    if let Err(e) = super::super::super::levels::balance(editor) {
                        editor.status = e;
                    }
                }
                ui.menu_button("Straight screen", |ui| {
                    ui.label(
                        RichText::new("Upright and rectangular from where the camera stood")
                            .small()
                            .weak(),
                    );
                    for (label, clear) in [("Whole picture", false), ("Clear wall only", true)] {
                        if ui.button(label).clicked() {
                            if let Some(o) = current.as_deref() {
                                let add = super::super::super::wall::add_straight_screen;
                                editor.status = match add(editor, o, clear) {
                                    Ok(_) => {
                                        "Added a straight screen. Drag its corners to fine-tune."
                                            .into()
                                    }
                                    Err(e) => e,
                                };
                            }
                            ui.close();
                        }
                    }
                });
                let picking = canvas.tool == super::super::super::canvas::Tool::Pick;
                if ui
                    .selectable_label(picking, "Pick an object")
                    .on_hover_text("Click an object on the wall photo to outline it")
                    .clicked()
                {
                    canvas.tool = if picking {
                        super::super::super::canvas::Tool::Edit
                    } else {
                        super::super::super::canvas::Tool::Pick
                    };
                    canvas.picked = None;
                }
                let pinning = canvas.tool == super::super::super::canvas::Tool::Pin;
                if ui
                    .selectable_label(pinning, "Pin a point")
                    .on_hover_text(
                        "Click the wall photo to put a named pin on the selected surface",
                    )
                    .clicked()
                {
                    canvas.tool = if pinning {
                        super::super::super::canvas::Tool::Edit
                    } else {
                        super::super::super::canvas::Tool::Pin
                    };
                }
                ui.toggle_value(&mut canvas.hands_map, "Hands")
                    .on_hover_text(
                        "Pinch near a corner on the wall to grab it (needs Edit on the wall)",
                    );
            }
        }
        if canvas.view != CanvasView::Stage {
            ui.separator();
            overlays_menu(ui, editor, canvas, scan.as_ref());
            ui.toggle_value(&mut canvas.handles.snap, "Snap")
                .on_hover_text("Snap corners to the grid, edges and centre (S)");
            ui.toggle_value(&mut editor.edit_on_wall, "Edit on the wall")
                .on_hover_text("Show the handles on the projectors too, and drag them there");
            if canvas.view == CanvasView::Projector
                && ui.button("Fit view").on_hover_text("0").clicked()
            {
                canvas.reset_view();
            }
        }
    });
}

fn overlays_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    scan: Option<&std::sync::Arc<crate::editor::scan::ScanData>>,
) {
    let has_scan = scan.is_some();
    let has_focus = scan.is_some_and(|s| s.sharp.width > 0);
    let has_features = scan.is_some_and(|s| !s.features.is_empty());
    let has_unreached = scan.is_some_and(|s| s.unreached.mask.width > 0);
    let comp_on = editor.project.companion.enabled;
    let active_count = [
        has_scan && canvas.wall_photo,
        has_scan && canvas.focus.preview,
        has_focus && canvas.focus.map,
        has_unreached && canvas.show_unreached,
        has_features && canvas.show_features,
        has_scan && canvas.show_found,
        comp_on && canvas.companion.show_dead_zones,
        canvas.show_grid,
    ]
    .into_iter()
    .filter(|&b| b)
    .count();
    let title = if active_count > 0 {
        format!("Overlays ({active_count})")
    } else {
        "Overlays".to_string()
    };
    let menu_resp = ui.menu_button(title, |ui| {
        if has_scan {
            ui.checkbox(&mut canvas.wall_photo, "Wall photo")
                .on_hover_text("What this projector sees, from the camera scan");
            if canvas.wall_photo {
                ui.horizontal(|ui| {
                    let lbl = ui.label("Photo opacity");
                    ui.add(
                        egui::Slider::new(&mut canvas.wall_opacity, 0.1..=1.0).show_value(false),
                    )
                    .labelled_by(lbl.id);
                });
            }
            ui.checkbox(&mut canvas.focus.preview, "Room preview")
                .on_hover_text(
                    "Simulates the room's blur, cast shadows, and ambient washout from the scan. \
                     Projector windows stay sharp",
                );
            ui.add_enabled_ui(has_focus, |ui| {
                ui.checkbox(&mut canvas.focus.map, "Focus map")
                    .on_hover_text("How sharp this projector's picture is across the room");
            });
            ui.add_enabled_ui(has_unreached, |ui| {
                ui.checkbox(&mut canvas.show_unreached, "Unreached shadows")
                    .on_hover_text("Camera areas blocked by nearer objects in the projector beam");
            });
            ui.add_enabled_ui(has_features, |ui| {
                ui.checkbox(&mut canvas.show_features, "Room features")
                    .on_hover_text("Physical ledges, lips, corners, and clutter found in the scan");
            });
            ui.checkbox(&mut canvas.show_found, "Found surfaces")
                .on_hover_text("Surfaces detected by the scan");
            ui.separator();
        }
        if comp_on {
            ui.checkbox(&mut canvas.companion.show_dead_zones, "AI dead zones")
                .on_hover_text("Blurry, shadowed, clutter, and manual dead zones avoided by AI");
        }
        ui.checkbox(&mut canvas.show_grid, "Grid")
            .on_hover_text("Alignment grid on the canvas (G)");
    });
    menu_resp
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Overlays"));
}

/// Mappings menu inside the Map toolbar: save the current spot, recall one, or export/import.
fn mappings_toolbar_menu(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.menu_button("Mappings", |ui| {
        super::super::shell::room_spots_menu_items(ui, &editor.project.name, state, actions, true);
    });
}

/// The left panel on Map: the current projector's surfaces, top first, with drag handles to
/// reorder them.
pub fn layers_panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::left("lumap-left")
        .default_size((vp_w * 0.22).clamp(200.0, 260.0))
        .size_range(185.0..=(vp_w * 0.38).max(220.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
            let Some(out) = current_projector(editor, canvas) else {
                ui.heading("Layers");
                crate::theme::empty_state(
                    ui,
                    "No projector yet",
                    "Add one in step 1, Setup, then come back to draw its surfaces.",
                );
                room_spots_section(ui, editor, state, actions);
                return;
            };
            ui.horizontal_wrapped(|ui| {
                ui.heading("Layers");
                if ui
                    .small_button("+ surface")
                    .on_hover_text("Add a surface to this projector")
                    .clicked()
                {
                    editor.add_surface(&out);
                }
            });
            ui.label(RichText::new(format!("On {out}, top first")).weak().small());
            ui.add_space(4.0);
            // Bottom to top as stored; drawn top first.
            let ordered: Vec<(String, bool, bool, String)> = editor
                .project
                .surfaces_for_output(&out)
                .iter()
                .map(|s| (s.id.clone(), s.visible, s.locked, s.source.clone()))
                .collect();
            if ordered.is_empty() {
                crate::theme::empty_state(
                    ui,
                    "No surfaces yet",
                    "Add one for each thing you want to light, then drag its corners onto it.",
                );
                if editor.scans.get(&out).is_some()
                    && ui
                        .button("Use whole scanned wall")
                        .on_hover_text("Create a full-frame surface aligned 1:1 with the scan")
                        .clicked()
                {
                    editor.add_surface(&out);
                }
            }
            if canvas.show_found && editor.scans.get(&out).is_some() {
                ui.label(
                    RichText::new(
                        "Click any green outline on the wall photo to turn it into a surface.",
                    )
                    .color(crate::theme::SIGNAL)
                    .small(),
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("lumap-layers-scroll")
                .max_height((ui.available_height() - 180.0).max(120.0))
                .show(ui, |ui| {
                    for pos in (0..ordered.len()).rev() {
                        layer_row(ui, editor, &ordered, pos);
                    }
                });
            ui.add_space(6.0);
            ui.label(
                RichText::new("Drag the dots to reorder. Right-click a layer for more.")
                    .weak()
                    .small(),
            );
            ui.separator();
            room_spots_section(ui, editor, state, actions);
        });
}

fn room_spots_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    egui::CollapsingHeader::new("Saved room spots")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("lumap-room-spots-scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    super::super::shell::room_spots_menu_items(
                        ui,
                        &editor.project.name,
                        state,
                        actions,
                        false,
                    );
                });
        });
}

/// One layer: drag handle, eye, name, content, lock.
fn layer_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    ordered: &[(String, bool, bool, String)],
    pos: usize,
) {
    let (sid, visible, locked, source) = &ordered[pos];
    let (sid, visible, locked, source) = (sid.as_str(), *visible, *locked, source.as_str());
    let selected = matches!(&editor.selection, Selection::Surface { id, .. } if id == sid)
        || editor.extra_selected.iter().any(|e| e == sid);
    let row = ui.horizontal(|ui| {
        // The drag handle: six dots, painted.
        let (grip, grip_response) = ui.allocate_exact_size(egui::vec2(12.0, 20.0), Sense::drag());
        for (dx, dy) in [
            (3.0, 5.0),
            (8.0, 5.0),
            (3.0, 10.0),
            (8.0, 10.0),
            (3.0, 15.0),
            (8.0, 15.0),
        ] {
            ui.painter()
                .circle_filled(grip.min + egui::vec2(dx, dy), 1.3, crate::theme::MUTED);
        }
        grip_response
            .on_hover_cursor(egui::CursorIcon::Grab)
            .dnd_set_drag_payload(sid.to_string());
        let mut v = visible;
        let shown = ui.checkbox(&mut v, "").on_hover_text("Show or hide");
        // No text beside it, so it is named for the surface it shows or hides.
        shown.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::accesskit::Role::CheckBox,
                true,
                v,
                format!("Show or hide {sid}"),
            )
        });
        if shown.changed() {
            editor.set_param(&format!("/surface/{sid}/visible"), ParamValue::Bool(v));
            editor.commit();
        }
        let r = ui.selectable_label(selected, sid);
        if r.clicked() {
            let shift = ui.input(|i| i.modifiers.shift);
            editor.select_surface(sid, shift);
        }
        r.context_menu(|ui| surface_context_menu(ui, editor, sid, locked));
        if locked {
            crate::theme::pill(ui, "locked", false);
        }
        ui.label(RichText::new(source).weak().small());
        if let Some(level) = editor
            .project
            .surface(sid)
            .map(|s| s.level)
            .filter(|l| *l < 1.0)
        {
            level_bar(ui, level);
        }
        if ordered.len() > 1 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let down = ui
                    .add_enabled(pos > 0, egui::Button::new("↓").small())
                    .on_hover_text("Move layer down (behind)")
                    .on_disabled_hover_text("Already at the back");
                let down_lbl = format!("Move {sid} backward");
                down.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, down_lbl.clone())
                });
                if down.clicked() {
                    editor.move_surface(sid, -1);
                }
                let up = ui
                    .add_enabled(pos + 1 < ordered.len(), egui::Button::new("↑").small())
                    .on_hover_text("Move layer up (in front)")
                    .on_disabled_hover_text("Already in front");
                let up_lbl = format!("Move {sid} forward");
                up.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, up_lbl.clone())
                });
                if up.clicked() {
                    editor.move_surface(sid, 1);
                }
            });
        }
    });
    // Dropping a layer here moves it to this layer's place.
    let target = ui.interact(
        row.response.rect,
        ui.scope_id().with(("layer", sid)),
        Sense::hover(),
    );
    if let Some(dragged) = target.dnd_hover_payload::<String>() {
        if dragged.as_str() != sid {
            ui.painter().hline(
                row.response.rect.x_range(),
                row.response.rect.top(),
                Stroke::new(2.0, crate::theme::SIGNAL),
            );
        }
    }
    if let Some(dragged) = target.dnd_release_payload::<String>() {
        if let Some(from) = ordered.iter().position(|(id, ..)| id == dragged.as_str()) {
            editor.move_surface(&dragged, pos as i32 - from as i32);
        }
    }
}

/// A small bar on a layer that is drawn below full level: how far up it is.
fn level_bar(ui: &mut egui::Ui, level: f64) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, crate::theme::LINE);
    let mut lit = rect;
    #[allow(clippy::cast_possible_truncation)]
    lit.set_width(rect.width() * level.clamp(0.0, 1.0) as f32);
    painter.rect_filled(lit, 2.0, crate::theme::MUTED);
    response.on_hover_text(format!("Level {:.0} %", level * 100.0));
}

/// The surface's named pins: rename or remove each.
pub(super) fn pins_section(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let names: Vec<String> = editor
        .project
        .surface(id)
        .map(|s| s.pins.iter().map(|p| p.name.clone()).collect())
        .unwrap_or_default();
    if names.is_empty() {
        return;
    }
    crate::theme::section_header(ui, "Pins");
    for name in names {
        ui.horizontal(|ui| {
            let key = ui.scope_id().with(("pin", id, &name));
            let mut text = ui
                .data_mut(|d| d.get_temp::<String>(key))
                .unwrap_or_else(|| name.clone());
            let label = ui.label("Pin");
            let r = ui
                .add(egui::TextEdit::singleline(&mut text).desired_width(120.0))
                .labelled_by(label.id);
            if r.lost_focus() && text != name {
                if let Err(e) = crate::editor::square::pins::rename(editor, id, &name, &text) {
                    editor.status = e;
                }
                ui.data_mut(|d| d.remove::<String>(key));
            } else if r.changed() {
                ui.data_mut(|d| d.insert_temp(key, text));
            }
            ui.push_id(("pin-rm", id, &name), |ui| {
                let rm_btn = ui.button("Remove");
                let rm_label = format!("Remove {name}");
                rm_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, rm_label.clone())
                });
                if rm_btn.clicked() {
                    crate::editor::square::pins::unpin(editor, id, &name);
                }
            });
        });
    }
}

/// One picture across surfaces: the selected ones, or the whole room.
fn picture_menu(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, scanned: bool) {
    use crate::editor::square::picture::{lay, own, Frame};
    let mut group = editor.selected_surfaces();
    if !group.iter().any(|s| s == sid) {
        group.push(sid.to_string());
    }
    let shared = editor
        .project
        .surface(sid)
        .is_some_and(|s| s.source_quad.is_some());
    if scanned {
        let source = editor.project.surface(sid).map(|s| s.source.clone());
        if group.len() > 1
            && ui
                .button(format!("Share one picture ({} surfaces)", group.len()))
                .on_hover_text(
                    "This surface's content, laid across all of them as the camera sees them",
                )
                .clicked()
        {
            if let Err(e) = lay(editor, &group, Frame::Together, source.as_deref()) {
                editor.status = e;
            }
            ui.close();
        }
        if ui
            .button("Across the room")
            .on_hover_text(
                "This surface's content laid over the camera's whole view, every surface showing the part where it stands",
            )
            .clicked()
        {
            if let Err(e) = lay(editor, &[], Frame::Room, source.as_deref()) {
                editor.status = e;
            }
            ui.close();
        }
    }
    if shared && ui.button("A picture of its own").clicked() {
        own(editor, &[sid.to_string()]);
        ui.close();
    }
    if scanned || shared {
        ui.separator();
    }
}

/// Right-click on a layer.
fn surface_context_menu(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, locked: bool) {
    let quad = editor
        .project
        .surface(sid)
        .is_some_and(|s| matches!(s.warp, lumap_core::warp::WarpKind::Quad(_)));
    let scanned = editor
        .project
        .surface(sid)
        .is_some_and(|s| editor.scans.get(&s.output).is_some());
    if quad && scanned {
        for (label, checker) in [
            ("Square to the object", false),
            ("Square, with a checkerboard", true),
        ] {
            if ui
                .button(label)
                .on_hover_text(
                    "Move the corners so the picture is a rectangle on the face it lies on, as the camera sees it",
                )
                .clicked()
            {
                if let Err(e) = crate::editor::square::square_surface(editor, sid, checker) {
                    editor.status = e;
                }
                ui.close();
            }
        }
        ui.separator();
    }
    picture_menu(ui, editor, sid, scanned);
    if ui.button("Duplicate  (Ctrl+D)").clicked() {
        editor.duplicate_surface(sid);
        ui.close();
    }
    if ui
        .button(if locked { "Unlock  (L)" } else { "Lock  (L)" })
        .clicked()
    {
        editor.set_locked(sid, !locked);
        ui.close();
    }
    if ui.button("Bring to front").clicked() {
        editor.send_surface(sid, true);
        ui.close();
    }
    if ui.button("Send to back").clicked() {
        editor.send_surface(sid, false);
        ui.close();
    }
    if ui.button("Reset warp to full frame").clicked() {
        editor.set_warp(sid, WarpKind::default());
        editor.commit();
        ui.close();
    }
    if ui.button("Delete this surface").clicked() {
        editor.selection = Selection::Surface {
            id: sid.to_string(),
            mask: None,
        };
        editor.extra_selected.clear();
        editor.delete_selection();
        ui.close();
    }
}

/// The small action bar beside the selected surface on the canvas.
pub fn action_bar(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &PanelState,
) {
    let Selection::Surface { id, .. } = editor.selection.clone() else {
        return;
    };
    if canvas.view != CanvasView::Projector {
        return;
    }
    let Some(rect) = canvas.last_rect else {
        return;
    };
    let Some(surface) = editor.project.surface(&id).cloned() else {
        return;
    };
    if canvas.output.as_deref() != Some(surface.output.as_str()) {
        return;
    }
    let map = Mapping { rect };
    let points: Vec<egui::Pos2> = handles(&surface.warp, None)
        .into_iter()
        .map(|(_, p)| map.to_screen(p))
        .collect();
    let bbox = egui::Rect::from_points(&points);
    let vp = ctx.content_rect();
    let above = bbox.top() - 40.0 > rect.top().min(bbox.top());
    let raw_anchor = if above {
        egui::pos2(bbox.left(), bbox.top() - 40.0)
    } else {
        egui::pos2(bbox.left(), bbox.bottom() + 8.0)
    };
    let anchor = egui::pos2(
        raw_anchor
            .x
            .clamp(vp.left() + 8.0, (vp.right() - 280.0).max(vp.left() + 8.0)),
        raw_anchor
            .y
            .clamp(vp.top() + 8.0, (vp.bottom() - 44.0).max(vp.top() + 8.0)),
    );
    egui::Area::new(egui::Id::unique("lumap-surface-actions"))
        .fixed_pos(anchor)
        .constrain_to(vp.shrink(8.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(crate::theme::RAISED)
                .stroke(Stroke::new(1.0, crate::theme::LINE))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| actions(ui, editor, state, &id, &surface));
                });
        });
}

fn actions(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &PanelState,
    id: &str,
    surface: &Surface,
) {
    if ui
        .button(if surface.locked { "Unlock" } else { "Lock" })
        .on_hover_text("No handles, no accidental drags (L)")
        .clicked()
    {
        editor.set_locked(id, !surface.locked);
    }
    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
        editor.duplicate_surface(id);
    }
    if ui
        .button("Flip")
        .on_hover_text("Mirror left and right")
        .clicked()
    {
        editor.align(id, AlignOp::FlipHorizontal);
    }
    if ui
        .button("Rotate")
        .on_hover_text("A quarter turn")
        .clicked()
    {
        editor.align(id, AlignOp::RotateQuarter);
    }
    if ui
        .button("Fit")
        .on_hover_text("Cover the whole projector")
        .clicked()
    {
        editor.align(id, AlignOp::FitOutput);
    }
    if ui.button("Front").on_hover_text("Bring to front").clicked() {
        editor.send_surface(id, true);
    }
    if ui.button("Back").on_hover_text("Send to back").clicked() {
        editor.send_surface(id, false);
    }
    let curved = matches!(surface.warp, WarpKind::Bezier(_));
    if ui
        .button(if curved { "Corners" } else { "Curve" })
        .on_hover_text(if curved {
            "Back to four corners"
        } else {
            "Bend the surface onto a curved object"
        })
        .clicked()
    {
        let warp = match &surface.warp {
            WarpKind::Bezier(b) => Ok(WarpKind::Quad(b.outer_quad())),
            WarpKind::Quad(_) => surface
                .warp
                .to_bezier(state.mesh_cols.max(1), state.mesh_rows.max(1))
                .map(WarpKind::Bezier),
        };
        if let Ok(w) = warp {
            editor.set_warp(id, w);
            editor.commit();
        }
    }
    if crate::theme::danger_button(ui, "Delete").clicked() {
        editor.selection = Selection::Surface {
            id: id.to_string(),
            mask: None,
        };
        editor.extra_selected.clear();
        editor.delete_selection();
    }
}

pub use super::map_inspector::surface_panel;

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn blend_modes_have_plain_words_and_the_canvas_follows_the_selection() {
        assert_eq!(blend_label(BlendMode::Add), "Brighten (add)");
        assert_eq!(blend_label(BlendMode::Multiply), "Darken (multiply)");
        let mut e = Editor::new(demo_project(), None);
        let mut canvas = CanvasState::default();
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        canvas.output = Some("right".into());
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("right"));
        e.selection = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        canvas.output = Some("gone".into());
        e.selection = Selection::None;
        assert_eq!(current_projector(&e, &canvas).as_deref(), Some("left"));
        let empty = Editor::new(lumap_core::project::Project::default(), None);
        assert_eq!(current_projector(&empty, &canvas), None);
    }
}
