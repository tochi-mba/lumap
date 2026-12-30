//! Surface inspector panel: its three tabs, and the Transform tab's Appearance, Arrange, Crop
//! and Verify sections. Shape is in `surface_shape`, Precise in `surface_precise`, cut-outs in
//! `surface_masks`, and the values shown as percentages in `surface_values`.

use super::super::super::{camera::CameraHub, AlignOp, Editor, Selection};
use super::super::shell::Workspace;
use super::super::{param_toggle, rename_box, Actions, PanelState, SurfaceTab};
use super::map::{blend_label, pins_section};
use super::surface_values::{percent_slider, LEVEL_HINT, OPACITY_HINT};
use crate::editor::scan::align::sheet as align_sheet;
use eframe::egui::{self, RichText};
use lumap_core::autoshow::{cast_surfaces, surface_cards};
use lumap_core::lock_guard::{LOCKED_BADGE_WORD, LOCKED_HOVER_HINT};
use lumap_core::project::{BlendMode, Surface};

fn cached_occlusion_note(
    ctx: &egui::Context,
    scan: &std::sync::Arc<crate::editor::scan::ScanData>,
    surface: &Surface,
) -> Option<String> {
    #[derive(Clone)]
    struct CachedOcc {
        scan_ptr: usize,
        warp: lumap_core::warp::WarpKind,
        note: Option<String>,
    }
    let scan_ptr = std::sync::Arc::as_ptr(scan) as usize;
    let key = egui::Id::NULL.with(("lumap-occlusion-cache", &surface.id));
    if let Some(hit) = ctx.data(|d| d.get_temp::<CachedOcc>(key)) {
        if hit.scan_ptr == scan_ptr && hit.warp == surface.warp {
            return hit.note;
        }
    }
    let note = crate::editor::scan::surface::occlusion_note(scan, surface);
    ctx.data_mut(|d| {
        d.insert_temp(
            key,
            CachedOcc {
                scan_ptr,
                warp: surface.warp.clone(),
                note: note.clone(),
            },
        );
    });
    note
}

/// The surface panel with 3 focused tabs (`Content` | `Transform` | `Masks & Pins`).
pub fn surface_panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    mask: Option<usize>,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::notice(ui, &format!("Surface {id}"), crate::theme::SIGNAL);
    if state.workspace == Workspace::Design && ui.small_button("Reveal in layers").clicked() {
        state.design_tab = super::super::DesignTab::Surfaces;
        state.hide_library_rail = false;
        if ui.ctx().content_rect().width() < 960.0 {
            state.hide_inspector = true;
            state.compact_inspector = false;
        }
        state.reveal_layer = Some(id.to_owned());
        if lumap_core::autoshow::is_made(id) {
            state.show_made = true;
        }
        if let Some(group) = editor
            .project
            .group_of_surface(id)
            .filter(|group| group.collapsed)
        {
            let group = group.id.clone();
            editor.toggle_group_collapsed(&group);
        }
    }
    batch_selection_card(ui, editor);
    if rename_box(ui, editor, state, id) {
        return;
    }
    let Some(surface) = editor.project.surface(id).cloned() else {
        return;
    };
    if surface.locked {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            crate::theme::icons::paint_icon(
                ui.painter(),
                rect,
                crate::theme::icons::Icon::Lock,
                crate::theme::SIGNAL,
            );
            crate::theme::pill(ui, LOCKED_BADGE_WORD, false);
        })
        .response
        .on_hover_text(LOCKED_HOVER_HINT);
    }
    nicknames_box(ui, editor, &surface);
    part_line(ui, editor, id);

    let mut switched_away = false;
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (SurfaceTab::Content, "Content"),
            (SurfaceTab::Transform, "Transform"),
            (SurfaceTab::MasksPins, "Masks & Pins"),
        ] {
            if crate::theme::choice(ui, state.surface_tab == tab, label).clicked() {
                state.surface_tab = tab;
                if tab != SurfaceTab::MasksPins && mask.is_some() {
                    editor.selection = Selection::Surface {
                        id: id.to_string(),
                        mask: None,
                    };
                    switched_away = true;
                }
            }
        }
    });
    if !switched_away && mask.is_some() {
        state.surface_tab = SurfaceTab::MasksPins;
    }
    ui.separator();

    match state.surface_tab {
        SurfaceTab::Content => {
            surface_content_tab(ui, editor, id, &surface, camera, state, actions);
        }
        SurfaceTab::Transform => {
            surface_transform_tab(ui, editor, id, &surface, state, actions);
        }
        SurfaceTab::MasksPins => {
            super::surface_masks::cut_outs(ui, editor, id, mask, &surface);
            pins_section(ui, editor, id);
        }
    }

    ui.add_space(10.0);
    let del = ui
        .add_enabled_ui(!surface.locked, |ui| {
            crate::theme::danger_button(ui, &format!("Delete {id}"))
                .on_disabled_hover_text(LOCKED_HOVER_HINT)
        })
        .inner;
    if del.clicked() {
        if lumap_session::scan::map_room::is_cut_child(&editor.project, id) {
            lumap_session::scan::map_room::delete_child_filling_wall(editor, id);
        } else {
            editor.selection = Selection::Surface {
                id: id.to_string(),
                mask: None,
            };
            editor.delete_selection();
        }
    }
}

fn surface_content_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    surface: &Surface,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    super::content::warn(ui, editor, id);
    super::door_sides::section(ui, editor, id);
    if let Some(scan) = editor.scans.get(&surface.output) {
        if let Some(note) = cached_occlusion_note(ui.ctx(), &scan, surface) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(note).color(crate::theme::LIVE).small());
                if ui
                    .small_button("Show shadows")
                    .on_hover_text("Highlight unreached shadows and occluding edges on the canvas")
                    .clicked()
                {
                    actions.show_unreached = true;
                }
            });
        }
    }
    let mut source = surface.source.clone();
    let cb_w = (ui.available_width() - 72.0).clamp(96.0, 175.0);
    egui::ComboBox::from_label("Source")
        .width(cb_w)
        .truncate()
        .selected_text(&source)
        .show_ui(ui, |ui| {
            for s in &editor.project.sources {
                ui.selectable_value(&mut source, s.id.clone(), &s.id);
            }
        });
    if source != surface.source {
        editor.yield_stage_for_content("surface source");
        let sid = id.to_string();
        editor.edit(move |p| {
            p.put_on(&sid, &source);
        });
    }
    let sharers = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source == surface.source)
        .count();
    if sharers > 1 {
        ui.horizontal_wrapped(|ui| {
            crate::theme::pill_tone(
                ui,
                &format!("Shared by {sharers} surfaces"),
                crate::theme::PillTone::Warning,
            );
            if ui
                .small_button("Make unique")
                .on_hover_text(
                    "Clone this source into a dedicated copy so edits do not affect other surfaces",
                )
                .clicked()
            {
                editor.make_surface_source_unique(id);
            }
        });
    }
    if let Some(src_kind) = editor
        .project
        .source(&surface.source)
        .map(|s| s.kind.clone())
    {
        super::super::source_settings::source_settings(
            ui,
            editor,
            &surface.source,
            camera,
            state,
            actions,
            &src_kind,
        );
        ui.add_space(6.0);
        super::snow_dome_ui::snow_dome_controls(ui, editor);
    }
}

fn surface_transform_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    surface: &Surface,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    appearance(ui, editor, id, surface);
    super::media_fit::picture_shape(ui, editor, state, id, surface);
    super::surface_shape::shape_section(ui, editor, state, id, surface);

    crate::theme::section_header(ui, "Arrange");
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!surface.locked, |ui| {
            ui.menu_button("Align", |ui| {
                for (label, op) in [
                    ("Flip horizontal", AlignOp::FlipHorizontal),
                    ("Flip vertical", AlignOp::FlipVertical),
                    ("Rotate 90°", AlignOp::RotateQuarter),
                    ("Centre", AlignOp::Centre),
                    ("Match the content's shape", AlignOp::MatchSourceAspect),
                ] {
                    if ui.button(label).clicked() {
                        editor.align(id, op);
                        ui.close();
                    }
                }
            });
        })
        .response
        .on_disabled_hover_text(LOCKED_HOVER_HINT);
    });

    egui::CollapsingHeader::new("Crop")
        .id_salt(("crop", id))
        .show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Drag the box corners to use part of the content. The dimmed part is left \
                     out.",
                )
                .weak()
                .small(),
            );
            ui.add_enabled_ui(!surface.locked, |ui| {
                super::super::inspectors::crop_preview(ui, editor, state, id, surface);
            })
            .response
            .on_disabled_hover_text(LOCKED_HOVER_HINT);
        });

    egui::CollapsingHeader::new("Precise")
        .id_salt(("precise-surface", id))
        .show(ui, |ui| {
            super::surface_precise::precise(ui, editor, id, surface);
        });

    verify(ui, editor, id, surface, state, actions);
}

/// Appearance: whether the surface shows, how solid and how bright it is, how it mixes with
/// what is behind it, and where it sits among the layers.
fn appearance(ui: &mut egui::Ui, editor: &mut Editor, id: &str, surface: &Surface) {
    crate::theme::section_header(ui, "Appearance");
    param_toggle(ui, editor, "Visible", &format!("/surface/{id}/visible"));
    percent_slider(
        ui,
        editor,
        "Opacity",
        &format!("/surface/{id}/opacity"),
        OPACITY_HINT,
    );
    percent_slider(
        ui,
        editor,
        "Level",
        &format!("/surface/{id}/level"),
        LEVEL_HINT,
    );
    let mut mode = surface.blend_mode;
    let blend_w = (ui.available_width() - 72.0).clamp(96.0, 175.0);
    egui::ComboBox::from_label("Blend")
        .width(blend_w)
        .truncate()
        .selected_text(blend_label(mode))
        .show_ui(ui, |ui| {
            for m in [
                BlendMode::Normal,
                BlendMode::Add,
                BlendMode::Screen,
                BlendMode::Multiply,
            ] {
                ui.selectable_value(&mut mode, m, blend_label(m));
            }
        });
    if mode != surface.blend_mode {
        let sid = id.to_string();
        editor.edit(move |p| {
            if let Some(s) = p.surface_mut(&sid) {
                s.blend_mode = mode;
            }
        });
    }
    let layer_count = editor.project.surfaces_for_output(&surface.output).len();
    if layer_count > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label("Layer order");
            for (btn_lbl, a11y_lbl, tip, op) in [
                (
                    "Front",
                    "Bring layer to front",
                    "Bring in front of all layers (Ctrl+Shift+])",
                    (true, 0),
                ),
                (
                    "Up",
                    "Move layer up",
                    "Move one layer forward (Ctrl+])",
                    (false, 1),
                ),
                (
                    "Down",
                    "Move layer down",
                    "Move one layer behind (Ctrl+[)",
                    (false, -1),
                ),
                (
                    "Back",
                    "Send layer to back",
                    "Send behind all layers (Ctrl+Shift+[)",
                    (false, 0),
                ),
            ] {
                let r = ui.small_button(btn_lbl).on_hover_text(tip);
                r.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, a11y_lbl)
                });
                if r.clicked() {
                    if op.1 == 0 {
                        editor.send_surface(id, op.0);
                    } else {
                        editor.move_surface(id, op.1);
                    }
                }
            }
        });
    }
}

/// Verify and refine: look closer at this surface's area, and the one alignment check (its
/// outline goes up on the wall, the camera measures how far each side is from the real edge,
/// and the sheet offers the corrections).
fn verify(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    surface: &Surface,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if !matches!(state.workspace, Workspace::Design | Workspace::Rig) {
        return;
    }
    let has_scan = editor.scans.get(&surface.output).is_some();
    crate::theme::section_header(ui, "Verify & refine");
    ui.horizontal_wrapped(|ui| {
        if has_scan {
            if ui
                .button(crate::editor::scan::closer::sheet::SCAN_CLOSER)
                .on_hover_text(
                    "Use this when this one surface's edges look rough: re-scans just its area \
                     close up. Sharpen unsure spots (Rig > Check & fine-tune) does the whole room.",
                )
                .clicked()
            {
                if state.closeup_slow {
                    actions.closeup_surface = Some((id.to_string(), true));
                } else {
                    actions.scan_closer = Some(id.to_string());
                }
            }
            ui.checkbox(&mut state.closeup_slow, "Slowly, for daylight")
                .on_hover_text("Median 7 settled frames at full brightness for washed-out rooms");
        }
        align_sheet::start_button(ui, actions, Some(id));
        if ui
            .button("Calibration Studio…")
            .on_hover_text("Open Room Calibration Studio (Drift, Alignment, Position, Glare)")
            .clicked()
        {
            actions.open_calibration_studio = Some(if has_scan {
                super::super::scan::StudioTab::Verify
            } else {
                super::super::scan::StudioTab::QuickScan
            });
        }
    });
    if has_scan {
        // Of the whole picture the projector shows, so it names the projector.
        for words in editor.wall_advice(&surface.output) {
            let line = format!("On {}, {words}.", surface.output);
            ui.add(
                egui::Label::new(RichText::new(line).small().color(crate::theme::WARNING)).wrap(),
            );
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
    }
}

fn batch_selection_card(ui: &mut egui::Ui, editor: &mut Editor) {
    let selected = editor.selected_surfaces();
    if selected.len() <= 1 {
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(format!("Batch actions ({} surfaces)", selected.len()));
        let mut surfaces = selected.iter().filter_map(|id| editor.project.surface(id));
        if let Some(first) = surfaces.next() {
            let (mut visibility, mut lock, mut opacity, mut level) = (false, false, false, false);
            for surface in surfaces {
                visibility |= surface.visible != first.visible;
                lock |= surface.locked != first.locked;
                opacity |= (surface.opacity - first.opacity).abs() > 0.005;
                level |= (surface.level - first.level).abs() > 0.005;
            }
            let mixed = [
                (visibility, "visibility"),
                (lock, "lock"),
                (opacity, "opacity"),
                (level, "level"),
            ]
            .into_iter()
            .filter_map(|(mixed, name)| mixed.then_some(name))
            .collect::<Vec<_>>();
            if !mixed.is_empty() {
                ui.label(format!("Mixed values: {}", mixed.join(", "))).on_hover_text(
                    "Individual properties below apply to the primary selection. Batch actions apply to every selected surface.",
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Show all").clicked() {
                editor.set_selected_visible(true);
            }
            if ui.small_button("Hide all").clicked() {
                editor.set_selected_visible(false);
            }
            if ui.small_button("Lock all").clicked() {
                editor.set_selected_locked(true);
            }
            if ui.small_button("Unlock all").clicked() {
                editor.set_selected_locked(false);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Duplicate all").clicked() {
                editor.duplicate_selected_surfaces();
            }
            if ui.small_button("Delete selected").clicked() {
                editor.delete_selection();
            }
            ui.menu_button("Align all", |ui| {
                for (label, op) in [
                    ("Flip horizontal", AlignOp::FlipHorizontal),
                    ("Flip vertical", AlignOp::FlipVertical),
                    ("Rotate 90°", AlignOp::RotateQuarter),
                    ("Fill the whole picture", AlignOp::FitOutput),
                    ("Centre", AlignOp::Centre),
                    ("Match the content's shape", AlignOp::MatchSourceAspect),
                ] {
                    if ui.button(label).clicked() {
                        editor.align_selected(op);
                        ui.close();
                    }
                }
            });
            super::surface_shape::fit_all_menu(ui, editor, &selected);
        });
        super::surface_shape::fit_report(ui, editor, &selected);
    });
    ui.add_space(4.0);
}

/// What the people in the room call this surface ("the shelf"), comma-separated: the
/// companion's AI and the Co-Pilot find the surface by these names.
fn nicknames_box(ui: &mut egui::Ui, editor: &mut Editor, surface: &Surface) {
    let key = egui::Id::NULL.with(("lumap-surface-nicknames", &surface.id));
    let saved = surface.nicknames.join(", ");
    let mut text = ui
        .data(|d| d.get_temp::<String>(key))
        .unwrap_or_else(|| saved.clone());
    ui.horizontal(|ui| {
        let label = ui.label("Also called");
        let edit = ui
            .add(
                egui::TextEdit::singleline(&mut text)
                    .hint_text("the shelf, the big wall")
                    .desired_width(180.0),
            )
            .labelled_by(label.id)
            .on_hover_text(
                "Names people use for this surface, so the AI companion knows which one they mean.",
            );
        if edit.lost_focus() && text != saved {
            let names: Vec<String> = text.split(',').map(str::to_string).collect();
            if let Err(e) = editor.set_surface_nicknames(&surface.id, &names) {
                editor.problem(e);
            }
            ui.data_mut(|d| d.remove::<String>(key));
        } else if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(key, text.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(key));
        }
    });
}

/// The part *Make the show* gives this surface; nothing for a surface the show maker made.
fn part_line(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    let parts = cast_surfaces(&surface_cards(&editor.project));
    if let Some(part) = parts.get(id) {
        ui.label(format!("Part in a made show: {}", part.label()))
            .on_hover_text(format!(
                "{} lumap guesses it from the surface's names (in English), size and shape.",
                part.say()
            ));
    }
}
