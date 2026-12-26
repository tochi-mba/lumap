//! Hierarchical Scene Outliner (`Output -> Groups -> Surfaces -> Masks/Pins`):
//! full-row drag-to-reorder, pinned right-edge Eye/Lock toggles, truncated middle labels,
//! top/bottom-half drop zones + trailing back drop slot, and group fold/visibility/lock.

use super::super::super::canvas::CanvasState;
use super::super::super::{Editor, Selection};
use super::super::PanelState;
use super::map::current_projector;
use super::map_actions::surface_context_menu;
use crate::theme::icons::{icon_button, paint_icon, Icon};
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense, Stroke};
use lumap_core::params::ParamValue;
use lumap_core::project::SurfaceGroup;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
enum OutlinerDrag {
    Surface(String),
    Group(String),
}

enum OutlinerEntry {
    Group(SurfaceGroup),
    Surface { id: String, depth: usize },
}

fn push_cut_children(
    editor: &Editor,
    ordered: &[String],
    parent_id: &str,
    depth: usize,
    emitted: &mut HashSet<String>,
    entries: &mut Vec<OutlinerEntry>,
) {
    for entry in editor.project.cut_by_of(parent_id) {
        if ordered.contains(&entry.child)
            && editor.project.group_of_surface(&entry.child).is_none()
            && emitted.insert(entry.child.clone())
        {
            entries.push(OutlinerEntry::Surface {
                id: entry.child.clone(),
                depth,
            });
            push_cut_children(editor, ordered, &entry.child, depth + 1, emitted, entries);
        }
    }
}

fn build_entries(editor: &Editor, output: &str, show_made: bool) -> Vec<OutlinerEntry> {
    let ordered: Vec<String> = editor
        .project
        .surfaces_for_output(output)
        .into_iter()
        .filter(|s| show_made || !lumap_core::autoshow::is_made(&s.id))
        .map(|s| s.id.clone())
        .collect();
    let cut_children: HashSet<String> = editor
        .project
        .all_cut_by()
        .into_iter()
        .filter(|(parent_id, _)| ordered.contains(parent_id))
        .flat_map(|(_, list)| list.into_iter().map(|e| e.child))
        .filter(|cid| ordered.contains(cid))
        .collect();
    let mut emitted_groups = HashSet::new();
    let mut emitted_surfaces = HashSet::new();
    let mut entries = Vec::new();

    // Show empty groups for this output at the top so users can drag layers into them.
    for g in editor
        .project
        .groups
        .iter()
        .filter(|g| g.output == output && g.members.iter().all(|m| !ordered.contains(m)))
    {
        if emitted_groups.insert(g.id.clone()) {
            entries.push(OutlinerEntry::Group(g.clone()));
        }
    }

    for sid in ordered.iter().rev() {
        if let Some(group) = editor.project.group_of_surface(sid) {
            if group.output == output {
                if emitted_groups.insert(group.id.clone()) {
                    entries.push(OutlinerEntry::Group(group.clone()));
                }
                if !group.collapsed && emitted_surfaces.insert(sid.clone()) {
                    entries.push(OutlinerEntry::Surface {
                        id: sid.clone(),
                        depth: 1,
                    });
                    push_cut_children(
                        editor,
                        &ordered,
                        sid,
                        2,
                        &mut emitted_surfaces,
                        &mut entries,
                    );
                }
                continue;
            }
        }
        if cut_children.contains(sid) {
            continue;
        }
        if emitted_surfaces.insert(sid.clone()) {
            entries.push(OutlinerEntry::Surface {
                id: sid.clone(),
                depth: 0,
            });
            push_cut_children(
                editor,
                &ordered,
                sid,
                1,
                &mut emitted_surfaces,
                &mut entries,
            );
        }
    }
    entries
}

/// Renders the hierarchical Scene Outliner for the active projector (used in `Design` & `Perform`).
pub fn scene_outliner(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    reserve_bottom: f32,
) {
    ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
    let Some(out) = current_projector(editor, canvas) else {
        ui.heading("Layers");
        crate::theme::empty_state(
            ui,
            "No projector yet",
            "Add one in Rig, then come back to draw its surfaces.",
        );
        return;
    };

    layer_actions(ui, editor, &out);
    ui.label(RichText::new(format!("On {out}, top first")).weak().small());
    ui.add_space(4.0);

    let ordered_count = editor.project.surfaces_for_output(&out).len();
    let group_count = editor
        .project
        .groups
        .iter()
        .filter(|g| g.output == out)
        .count();
    if ordered_count == 0 && group_count == 0 {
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
            RichText::new("Click any green outline on the wall photo to turn it into a surface.")
                .color(crate::theme::SIGNAL)
                .small(),
        );
    }

    super::made_filter::toggle(ui, editor, state, &out);
    let entries = build_entries(editor, &out, state.show_made);
    let reveal = state.reveal_layer.take();
    egui::ScrollArea::vertical()
        .id_salt("lumap-layers-scroll")
        .auto_shrink([false, false])
        .max_height((ui.available_height() - reserve_bottom).max(120.0))
        .show(ui, |ui| {
            for entry in entries {
                match entry {
                    OutlinerEntry::Group(group) => group_row(ui, editor, &group),
                    OutlinerEntry::Surface { id, depth } => {
                        surface_row(
                            ui,
                            editor,
                            &id,
                            depth,
                            reveal.as_deref() == Some(id.as_str()),
                        );
                        surface_children_rows(ui, editor, &id, depth + 1);
                    }
                }
            }
            if ordered_count > 0 {
                bottom_drop_slot(ui, editor);
            }
        });
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "Drag any row to change the layer order (top draws in front). Ctrl+[ / Ctrl+] \
             moves the selection back or forward. Right-click a row to rename a group and more.",
        )
        .weak()
        .small(),
    );
}

fn paint_grip(painter: &egui::Painter, rect: Rect) {
    for (dx, dy) in [
        (3.0, 5.0),
        (8.0, 5.0),
        (3.0, 10.0),
        (8.0, 10.0),
        (3.0, 15.0),
        (8.0, 15.0),
    ] {
        painter.circle_filled(rect.min + vec2(dx, dy), 1.3, crate::theme::MUTED);
    }
}

fn pointer_drop_y(ui: &egui::Ui, fallback: f32) -> f32 {
    ui.input(|i| {
        i.pointer
            .latest_pos()
            .or_else(|| i.pointer.hover_pos())
            .or_else(|| i.pointer.interact_pos())
    })
    .map_or(fallback, |p| p.y)
}

fn group_row(ui: &mut egui::Ui, editor: &mut Editor, group: &SurfaceGroup) {
    let row_w = ui.available_width().max(120.0);
    let row_h = 24.0;
    let (row_rect, _) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());

    ui.painter()
        .rect_filled(row_rect, 4.0, crate::theme::RAISED.linear_multiply(0.55));
    paint_grip(
        ui.painter(),
        Rect::from_min_size(
            pos2(row_rect.left() + 2.0, row_rect.top() + 2.0),
            vec2(12.0, 20.0),
        ),
    );

    let eye_rect = Rect::from_min_size(
        pos2(row_rect.right() - 50.0, row_rect.top()),
        vec2(24.0, 24.0),
    );
    let lock_rect = Rect::from_min_size(
        pos2(row_rect.right() - 24.0, row_rect.top()),
        vec2(24.0, 24.0),
    );
    let chevron_rect = Rect::from_min_size(
        pos2(row_rect.left() + 14.0, row_rect.top()),
        vec2(24.0, 24.0),
    );
    let more_rect = eye_rect.translate(vec2(-26.0, 0.0));
    let body_left = chevron_rect.right() + 2.0;
    let body_right = (more_rect.left() - 4.0).max(body_left + 16.0);
    let body_rect = Rect::from_min_max(
        pos2(body_left, row_rect.top()),
        pos2(body_right, row_rect.bottom()),
    );

    let drag_rect = Rect::from_min_max(
        pos2(row_rect.left(), row_rect.top()),
        pos2(body_right, row_rect.bottom()),
    );
    let row_resp = ui.interact(
        drag_rect,
        ui.scope_id().with(("outliner-group-drag", &group.id)),
        Sense::click_and_drag(),
    );
    row_resp
        .clone()
        .on_hover_cursor(egui::CursorIcon::Grab)
        .dnd_set_drag_payload(OutlinerDrag::Group(group.id.clone()));
    if row_resp.clicked() {
        editor.toggle_group_collapsed(&group.id);
    }
    row_resp.context_menu(|ui| group_context_menu(ui, editor, group));

    let chevron_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(chevron_rect), |ui| {
        icon_button(
            ui,
            if group.collapsed {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            },
            14.0,
            crate::theme::TEXT,
            &format!("Toggle group {}", group.name),
        )
    });
    crate::theme::expands(&chevron_resp.inner, !group.collapsed);
    if chevron_resp.inner.clicked() {
        editor.toggle_group_collapsed(&group.id);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        ui.horizontal(|ui| {
            let (icon_box, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            paint_icon(ui.painter(), icon_box, Icon::Layers, crate::theme::MUTED);
            let title = format!("{} ({})", group.name, group.members.len());
            ui.add(
                egui::Label::new(RichText::new(title).strong())
                    .truncate()
                    .selectable(false),
            );
        });
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(more_rect), |ui| {
        crate::theme::more(ui, &group.name, |ui| group_context_menu(ui, editor, group));
    });
    group_pinned_controls(ui, editor, group, eye_rect, lock_rect);
    group_drop_target(ui, editor, row_rect, group);
}

fn group_pinned_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    group: &SurfaceGroup,
    eye_rect: Rect,
    lock_rect: Rect,
) {
    let eye_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(eye_rect), |ui| {
        icon_button(
            ui,
            if group.visible {
                Icon::Eye
            } else {
                Icon::EyeOff
            },
            15.0,
            if group.visible {
                crate::theme::TEXT
            } else {
                crate::theme::MUTED
            },
            &format!("Show group {}", group.name),
        )
        .on_hover_text("Show or hide all surfaces in this group")
    });
    crate::theme::says_on(&eye_resp.inner, group.visible);
    if eye_resp.inner.clicked() {
        editor.set_group_visible(&group.id, !group.visible);
    }

    let lock_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(lock_rect), |ui| {
        icon_button(
            ui,
            if group.locked {
                Icon::Lock
            } else {
                Icon::Unlock
            },
            15.0,
            if group.locked {
                crate::theme::SIGNAL
            } else {
                crate::theme::MUTED
            },
            &format!("Lock group {}", group.name),
        )
        .on_hover_text("Lock or unlock all surfaces in this group")
    });
    crate::theme::says_on(&lock_resp.inner, group.locked);
    if lock_resp.inner.clicked() {
        editor.set_group_locked(&group.id, !group.locked);
    }
}

fn group_drop_target(ui: &mut egui::Ui, editor: &mut Editor, row_rect: Rect, group: &SurfaceGroup) {
    let drop_target = ui.interact(
        row_rect,
        ui.scope_id().with(("outliner-group-drop", &group.id)),
        Sense::hover(),
    );
    if let Some(dragged) = drop_target.dnd_hover_payload::<OutlinerDrag>() {
        if matches!(&*dragged, OutlinerDrag::Surface(s) if !group.members.iter().any(|m| m == s)) {
            ui.painter().rect_stroke(
                row_rect,
                4.0,
                Stroke::new(1.5, crate::theme::SIGNAL),
                egui::StrokeKind::Inside,
            );
        }
    }
    if let Some(dragged) = drop_target.dnd_release_payload::<OutlinerDrag>() {
        if let OutlinerDrag::Surface(sid) = &*dragged {
            editor.set_surface_group(sid, Some(&group.id));
        }
    }
}

/// The group menu's name field and its button.
pub const GROUP_NAME: &str = "New group name";
/// Renames the group to what is typed in [`GROUP_NAME`].
pub const RENAME_GROUP: &str = "Rename group";

fn group_context_menu(ui: &mut egui::Ui, editor: &mut Editor, group: &SurfaceGroup) {
    let key = ui.make_persistent_id(("lumap-rename-group", &group.id));
    let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut renamed = false;
    ui.horizontal(|ui| {
        let label = ui.label(GROUP_NAME);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .desired_width(120.0)
                    .hint_text(group.name.as_str()),
            )
            .labelled_by(label.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.small_button(RENAME_GROUP).clicked() || enter) && !name.trim().is_empty() {
            renamed = editor.rename_group(&group.id, name.trim());
        }
    });
    if renamed {
        ui.data_mut(|d| d.remove::<String>(key));
        ui.close();
        return;
    }
    ui.data_mut(|d| d.insert_temp(key, name));
    ui.separator();
    if ui.button("Move group forward").clicked() {
        editor.move_group(&group.id, 1);
        ui.close();
    }
    if ui.button("Move group backward").clicked() {
        editor.move_group(&group.id, -1);
        ui.close();
    }
    if ui.button("Bring group to front").clicked() {
        editor.send_group(&group.id, true);
        ui.close();
    }
    if ui.button("Send group to back").clicked() {
        editor.send_group(&group.id, false);
        ui.close();
    }
    ui.separator();
    if ui
        .button(if group.visible {
            "Hide group"
        } else {
            "Show group"
        })
        .clicked()
    {
        editor.set_group_visible(&group.id, !group.visible);
        ui.close();
    }
    if ui
        .button(if group.locked {
            "Unlock group"
        } else {
            "Lock group"
        })
        .clicked()
    {
        editor.set_group_locked(&group.id, !group.locked);
        ui.close();
    }
    if ui.button("Ungroup").clicked() {
        editor.ungroup(&group.id);
        ui.close();
    }
}

fn surface_row(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, depth: usize, reveal: bool) {
    let Some(surface) = editor.project.surface(sid).cloned() else {
        return;
    };
    let visible = surface.visible;
    let locked = surface.locked;
    let selected = matches!(&editor.selection, Selection::Surface { id, .. } if id == sid)
        || editor.extra_selected.iter().any(|e| e == sid);

    let row_w = ui.available_width().max(120.0);
    let row_h = ui.spacing().interact_size.y.max(24.0);
    let (row_rect, _) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());
    if reveal {
        ui.scroll_to_rect(row_rect, Some(egui::Align::Center));
    }

    paint_surface_selection(ui, row_rect, selected);

    let indent = depth as f32 * 14.0;
    let grip_rect = Rect::from_min_size(
        pos2(row_rect.left() + indent + 2.0, row_rect.top() + 2.0),
        vec2(12.0, 20.0),
    );
    paint_grip(ui.painter(), grip_rect);

    let eye_rect = Rect::from_min_size(
        pos2(row_rect.right() - 50.0, row_rect.top()),
        vec2(24.0, 24.0),
    );
    let lock_rect = Rect::from_min_size(
        pos2(row_rect.right() - 24.0, row_rect.top()),
        vec2(24.0, 24.0),
    );
    let row_id = ui.scope_id().with(("outliner-surf-row", sid));
    // The way to the row's menu without a right-click, on the row that is in hand.
    let in_hand =
        selected || ui.rect_contains_pointer(row_rect) || ui.memory(|m| m.has_focus(row_id));
    let more_rect = eye_rect.translate(vec2(-26.0, 0.0));
    let body_left = grip_rect.right() + 4.0;
    let body_end = if in_hand { more_rect } else { eye_rect };
    let body_right = (body_end.left() - 4.0).max(body_left + 16.0);
    let body_rect = Rect::from_min_max(
        pos2(body_left, row_rect.top()),
        pos2(body_right, row_rect.bottom()),
    );

    let drag_rect = Rect::from_min_max(
        pos2(row_rect.left() + indent, row_rect.top()),
        pos2(body_right, row_rect.bottom()),
    );
    let row_resp = ui.interact(drag_rect, row_id, Sense::click_and_drag());
    row_resp
        .clone()
        .on_hover_cursor(egui::CursorIcon::Grab)
        .dnd_set_drag_payload(OutlinerDrag::Surface(sid.to_string()));
    if row_resp.clicked() {
        let (shift, ctrl) =
            ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command));
        if ctrl {
            editor.toggle_surface_selection(sid);
        } else if shift {
            editor.select_surface_range(&surface.output, sid);
        } else {
            editor.select_surface(sid, false);
        }
    }
    row_resp.context_menu(|ui| surface_context_menu(ui, editor, sid, locked));

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        ui.horizontal(|ui| {
            let name_color = if selected {
                crate::theme::SIGNAL
            } else if visible {
                crate::theme::TEXT
            } else {
                crate::theme::MUTED
            };
            ui.add(
                egui::Label::new(RichText::new(sid).color(name_color))
                    .truncate()
                    .selectable(false),
            );
            if locked {
                crate::theme::pill(ui, "locked", false);
            }
            if surface.level < 1.0 {
                level_bar(ui, surface.level);
            }
            if ui.available_width() > 36.0 {
                ui.add(
                    egui::Label::new(RichText::new(&surface.source).weak().small())
                        .truncate()
                        .selectable(false),
                );
            }
        });
    });

    if in_hand {
        surface_more(ui, editor, sid, more_rect, (locked, selected));
    }
    surface_pinned_controls(ui, editor, sid, visible, locked, eye_rect, lock_rect);
    surface_drop_target(ui, editor, row_rect, sid);
}

/// The "..." of a row. Pressing it picks the surface, so the row stays in hand.
fn surface_more(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    sid: &str,
    rect: Rect,
    (locked, selected): (bool, bool),
) {
    let more = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        crate::theme::more(ui, sid, |ui| surface_context_menu(ui, editor, sid, locked))
    });
    if more.inner.clicked() && !selected {
        editor.select_surface(sid, false);
    }
}

fn surface_pinned_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    sid: &str,
    visible: bool,
    locked: bool,
    eye_rect: Rect,
    lock_rect: Rect,
) {
    let eye_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(eye_rect), |ui| {
        icon_button(
            ui,
            if visible { Icon::Eye } else { Icon::EyeOff },
            15.0,
            if visible {
                crate::theme::TEXT
            } else {
                crate::theme::MUTED
            },
            &format!("Show {sid}"),
        )
        .on_hover_text("Show or hide")
    });
    crate::theme::says_on(&eye_resp.inner, visible);
    if eye_resp.inner.clicked() {
        if lumap_session::scan::map_room::is_cut_child(&editor.project, sid) {
            lumap_session::scan::map_room::set_child_visible(editor, sid, !visible);
        } else {
            editor.set_param(
                &format!("/surface/{sid}/visible"),
                ParamValue::Bool(!visible),
            );
            editor.commit();
        }
    }

    let lock_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(lock_rect), |ui| {
        icon_button(
            ui,
            if locked { Icon::Lock } else { Icon::Unlock },
            15.0,
            if locked {
                crate::theme::SIGNAL
            } else {
                crate::theme::MUTED
            },
            &format!("Lock {sid}"),
        )
        .on_hover_text("Lock or unlock (L)")
    });
    crate::theme::says_on(&lock_resp.inner, locked);
    if lock_resp.inner.clicked() {
        editor.set_locked(sid, !locked);
    }
}

fn surface_drop_target(ui: &mut egui::Ui, editor: &mut Editor, row_rect: Rect, sid: &str) {
    let drop_target = ui.interact(
        row_rect,
        ui.scope_id().with(("outliner-surf-drop", sid)),
        Sense::hover(),
    );
    if let Some(dragged) = drop_target.dnd_hover_payload::<OutlinerDrag>() {
        let valid = match &*dragged {
            OutlinerDrag::Surface(d) => d.as_str() != sid,
            OutlinerDrag::Group(gid) => editor
                .project
                .group(gid)
                .is_some_and(|g| !g.members.iter().any(|m| m == sid)),
        };
        if valid {
            let insert_above = pointer_drop_y(ui, row_rect.center().y) <= row_rect.center().y;
            let bar_y = if insert_above {
                row_rect.top()
            } else {
                row_rect.bottom()
            };
            ui.painter().hline(
                row_rect.x_range(),
                bar_y,
                Stroke::new(2.0, crate::theme::SIGNAL),
            );
        }
    }
    if let Some(dragged) = drop_target.dnd_release_payload::<OutlinerDrag>() {
        let insert_above = pointer_drop_y(ui, row_rect.center().y) <= row_rect.center().y;
        match &*dragged {
            OutlinerDrag::Surface(d) if d.as_str() != sid => {
                editor.reorder_surface_relative(d, sid, insert_above);
            }
            OutlinerDrag::Group(gid) => {
                editor.reorder_group_relative(gid, sid, insert_above);
            }
            OutlinerDrag::Surface(_) => {}
        }
    }
}

fn surface_children_rows(ui: &mut egui::Ui, editor: &mut Editor, sid: &str, depth: usize) {
    let Some((masks, pins)) = editor
        .project
        .surface(sid)
        .map(|s| (s.masks.clone(), s.pins.clone()))
    else {
        return;
    };
    if masks.is_empty() && pins.is_empty() {
        return;
    }
    let selected_mask = match &editor.selection {
        Selection::Surface { id, mask } if id == sid => *mask,
        _ => None,
    };
    let indent = depth as f32 * 14.0 + 18.0;
    for (idx, m) in masks.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let kind = if m.subtract { "Cut-out" } else { "Window" };
            let text = format!("{kind} {} ({} pts)", idx + 1, m.points.len());
            if ui
                .selectable_label(selected_mask == Some(idx), RichText::new(text).small())
                .clicked()
            {
                editor.selection = Selection::Surface {
                    id: sid.to_string(),
                    mask: Some(idx),
                };
            }
        });
    }
    for pin in pins {
        ui.horizontal(|ui| {
            ui.add_space(indent);
            if ui
                .selectable_label(
                    false,
                    RichText::new(format!("Pin: {}", pin.name)).weak().small(),
                )
                .clicked()
            {
                editor.select_surface(sid, false);
            }
        });
    }
}

fn bottom_drop_slot(ui: &mut egui::Ui, editor: &mut Editor) {
    let (bottom_rect, bottom_drop) =
        ui.allocate_exact_size(vec2(ui.available_width().max(120.0), 22.0), Sense::hover());
    if let Some(dragged) = bottom_drop.dnd_hover_payload::<OutlinerDrag>() {
        ui.painter().hline(
            bottom_rect.x_range(),
            bottom_rect.top() + 2.0,
            Stroke::new(2.0, crate::theme::SIGNAL),
        );
        let hint = match &*dragged {
            OutlinerDrag::Surface(_) => "Drop here to send to back",
            OutlinerDrag::Group(_) => "Drop group to send to back",
        };
        ui.painter().text(
            bottom_rect.center(),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::proportional(11.0),
            crate::theme::SIGNAL,
        );
    }
    if let Some(dragged) = bottom_drop.dnd_release_payload::<OutlinerDrag>() {
        match &*dragged {
            OutlinerDrag::Surface(sid) => editor.move_surface_to_bottom_ungrouped(sid),
            OutlinerDrag::Group(gid) => {
                editor.send_group(gid, false);
            }
        }
    }
}

/// A small bar on a layer that is drawn below full level: how far up it is.
fn level_bar(ui: &mut egui::Ui, level: f64) {
    let (rect, response) = ui.allocate_exact_size(vec2(20.0, 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, crate::theme::LINE);
    let mut lit = rect;
    #[allow(clippy::cast_possible_truncation)]
    lit.set_width(rect.width() * level.clamp(0.0, 1.0) as f32);
    painter.rect_filled(lit, 2.0, crate::theme::MUTED);
    response.on_hover_text(format!("Level {:.0} %", level * 100.0));
}

fn layer_actions(ui: &mut egui::Ui, editor: &mut Editor, out: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.heading("Layers");
        if ui
            .small_button("+ surface")
            .on_hover_text("Add a surface to this projector")
            .clicked()
        {
            editor.add_surface(out);
        }
        if ui
            .small_button("+ group")
            .on_hover_text("Create a collapsible group from selected surfaces on this projector")
            .clicked()
        {
            let members: Vec<String> = editor
                .selected_surfaces()
                .into_iter()
                .filter(|sid| editor.project.surface(sid).is_some_and(|s| s.output == out))
                .collect();
            let count = editor
                .project
                .groups
                .iter()
                .filter(|g| g.output == out)
                .count()
                + 1;
            editor.create_group(out, &format!("Group {count}"), &members);
        }
    });
}

fn paint_surface_selection(ui: &egui::Ui, row_rect: Rect, selected: bool) {
    if selected {
        ui.painter()
            .rect_filled(row_rect, 4.0, crate::theme::SELECTED);
        ui.painter().rect_filled(
            Rect::from_min_size(row_rect.min, vec2(2.5, row_rect.height())),
            1.0,
            crate::theme::SIGNAL,
        );
    }
}
