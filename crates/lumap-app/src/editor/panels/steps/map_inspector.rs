//! Surface inspector panel, cut-out masks, and precise corner/mesh controls.

use super::super::super::{camera::CameraHub, AlignOp, Editor, Selection};
use super::super::shell::Workspace;
use super::super::{param_slider, param_toggle, rename_box, Actions, PanelState, SurfaceTab};
use super::map::{blend_label, pins_section};
use crate::editor::scan::align::sheet as align_sheet;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::params::ParamValue;
use lumap_core::project::{BlendMode, Surface};
use lumap_core::warp::{BezierMesh, WarpKind};

fn cached_occlusion_note(
    ctx: &egui::Context,
    scan: &std::sync::Arc<crate::editor::scan::ScanData>,
    surface: &Surface,
) -> Option<String> {
    #[derive(Clone)]
    struct CachedOcc {
        scan_ptr: usize,
        warp: WarpKind,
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
    ui.heading(format!("Surface {id}"));
    batch_selection_card(ui, editor);
    if rename_box(ui, editor, state, id) {
        return;
    }
    let Some(surface) = editor.project.surface(id).cloned() else {
        return;
    };

    let mut switched_away = false;
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (SurfaceTab::Content, "Content"),
            (SurfaceTab::Transform, "Transform"),
            (SurfaceTab::MasksPins, "Masks & Pins"),
        ] {
            if ui
                .selectable_label(state.surface_tab == tab, label)
                .clicked()
            {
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
            cut_outs(ui, editor, id, mask, &surface);
            pins_section(ui, editor, id);
        }
    }

    ui.add_space(10.0);
    if crate::theme::danger_button(ui, "Delete surface").clicked() {
        editor.selection = Selection::Surface {
            id: id.to_string(),
            mask: None,
        };
        editor.delete_selection();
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
            if let Some(s) = p.surface_mut(&sid) {
                s.source = source;
            }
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
        super::super::source_settings::source_transport(ui, editor, &surface.source, &src_kind);
        super::super::source_settings::source_settings(
            ui,
            editor,
            &surface.source,
            camera,
            state,
            actions,
            &src_kind,
        );
    }
}

#[allow(clippy::too_many_lines)]
fn surface_transform_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    surface: &Surface,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Appearance");
    param_toggle(ui, editor, "Visible", &format!("/surface/{id}/visible"));
    param_slider(
        ui,
        editor,
        "Opacity",
        &format!("/surface/{id}/opacity"),
        0.0..=1.0,
    );
    param_slider(
        ui,
        editor,
        "Level",
        &format!("/surface/{id}/level"),
        0.0..=1.0,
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

    crate::theme::section_header(ui, "Shape");
    let is_room_view = editor
        .project
        .source(&surface.source)
        .is_some_and(|s| matches!(s.kind, lumap_core::project::SourceKind::RoomView { .. }));
    if is_room_view {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.colored_label(crate::theme::LIVE, "Corners locked by Room View");
            ui.label(
                RichText::new(
                    "This surface draws through the whole-room scan mesh rather than corner pins.",
                )
                .weak()
                .small(),
            );
            if ui.small_button("Convert to Quad").clicked() {
                editor.convert_room_view_surface_to_quad(id);
            }
        });
        ui.add_space(4.0);
    }
    match &surface.warp {
        WarpKind::Quad(_) => {
            ui.label(
                RichText::new("Four corners: drag them onto the object. Shift-drag moves it all.")
                    .weak()
                    .small(),
            );
            if ui
                .button("Make it curved")
                .on_hover_text("A Bezier mesh with as many patches as set under Precise")
                .clicked()
            {
                let (cols, rows) = (state.mesh_cols.max(1), state.mesh_rows.max(1));
                match surface.warp.to_bezier(cols, rows) {
                    Ok(b) => {
                        editor.set_warp(id, WarpKind::Bezier(b));
                        editor.commit();
                    }
                    Err(e) => state.error = Some(e.to_string()),
                }
            }
            let has_scan = editor.scans.get(&surface.output).is_some();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(has_scan, egui::Button::new("Snap to edges"))
                    .on_hover_text(
                        "Snap each side of this quad to the strongest edges in the room scan",
                    )
                    .on_disabled_hover_text("Scan the room in Setup first")
                    .clicked()
                {
                    if let Err(err) = editor.snap_surface_to_edges(id, 10.0) {
                        state.error = Some(err);
                    }
                }
                if ui
                    .add_enabled(has_scan, egui::Button::new("Make level"))
                    .on_hover_text(
                        "Square this quad to real horizontal and vertical on the scanned wall",
                    )
                    .on_disabled_hover_text("Scan the room in Setup first")
                    .clicked()
                {
                    if let Err(err) = editor.make_surface_level(id) {
                        state.error = Some(err);
                    }
                }
            });
        }
        WarpKind::Bezier(b) => {
            ui.label(
                RichText::new(format!(
                    "Curved: {}×{} patches. Drag the control points onto the curve.",
                    b.cols, b.rows
                ))
                .weak()
                .small(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Flatten the curve").clicked() {
                    if let Ok(flat) = WarpKind::Quad(b.outer_quad()).to_bezier(b.cols, b.rows) {
                        editor.set_warp(id, WarpKind::Bezier(flat));
                        editor.commit();
                    }
                }
                if ui.button("Back to four corners").clicked() {
                    editor.set_warp(id, WarpKind::Quad(b.outer_quad()));
                    editor.commit();
                }
            });
        }
    }
    if ui
        .button("Reset shape")
        .on_hover_text("Fill the projector again")
        .clicked()
    {
        editor.set_warp(id, WarpKind::default());
        editor.commit();
    }
    let has_scan = editor.scans.get(&surface.output).is_some();
    let shared = surface.source_quad.is_some();
    if has_scan || shared {
        ui.horizontal_wrapped(|ui| {
            use crate::editor::square::picture::{lay, own, Frame};
            if has_scan && matches!(surface.warp, WarpKind::Quad(_))
                && ui
                    .button("Square to the object")
                    .on_hover_text(
                        "Move corners so the picture is a rectangle on the object as the camera sees it",
                    )
                    .clicked()
            {
                if let Err(e) = crate::editor::square::square_surface(editor, id, false) {
                    editor.status = e;
                }
            }
            if has_scan {
                let mut group = editor.selected_surfaces();
                if !group.iter().any(|s| s == id) {
                    group.push(id.to_string());
                }
                if group.len() > 1
                    && ui
                        .button(format!("Share one picture ({})", group.len()))
                        .on_hover_text(
                            "Lay this surface's content across all selected surfaces as one picture",
                        )
                        .clicked()
                {
                    let src = surface.source.clone();
                    if let Err(e) = lay(editor, &group, Frame::Together, Some(&src)) {
                        editor.status = e;
                    }
                }
                if ui
                    .button("Across the room")
                    .on_hover_text(
                        "Lay this surface's content across every scanned surface in the room",
                    )
                    .clicked()
                {
                    let src = surface.source.clone();
                    if let Err(e) = lay(editor, &[], Frame::Room, Some(&src)) {
                        editor.status = e;
                    }
                }
            }
            if shared && ui.button("A picture of its own").clicked() {
                own(editor, &[id.to_string()]);
            }
        });
    }

    crate::theme::section_header(ui, "Arrange");
    ui.horizontal_wrapped(|ui| {
        ui.menu_button("Align", |ui| {
            for (label, op) in [
                ("Flip horizontal", AlignOp::FlipHorizontal),
                ("Flip vertical", AlignOp::FlipVertical),
                ("Rotate 90°", AlignOp::RotateQuarter),
                ("Fit the projector", AlignOp::FitOutput),
                ("Centre", AlignOp::Centre),
                ("Match the content's shape", AlignOp::MatchSourceAspect),
            ] {
                if ui.button(label).clicked() {
                    editor.align(id, op);
                    ui.close();
                }
            }
        });
    });

    egui::CollapsingHeader::new("Crop")
        .id_salt(("crop", id))
        .show(ui, |ui| {
            ui.label(
                RichText::new("Drag the box corners to use part of the content.")
                    .weak()
                    .small(),
            );
            super::super::inspectors::crop_preview(ui, editor, state, id, surface);
        });

    egui::CollapsingHeader::new("Precise")
        .id_salt(("precise-surface", id))
        .show(ui, |ui| precise(ui, editor, state, id, surface));

    if has_scan && matches!(state.workspace, Workspace::Design | Workspace::Rig) {
        crate::theme::section_header(ui, "Verify & refine");
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(crate::editor::scan::closer::sheet::SCAN_CLOSER)
                .on_hover_text("Re-scan just this surface's area in fine detail")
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
            if ui
                .button("Check the outline")
                .on_hover_text("Project a thin outline on the wall and measure edge alignment")
                .clicked()
            {
                actions.outline_check_surface = Some(id.to_string());
            }
            align_sheet::start_button(ui, actions, Some(id));
            if ui
                .button("Calibration Studio…")
                .on_hover_text("Open Room Calibration Studio (Drift, Alignment, Position, Glare)")
                .clicked()
            {
                actions.open_calibration_studio = Some(super::super::scan::StudioTab::Verify);
            }
        });
    } else if matches!(state.workspace, Workspace::Design | Workspace::Rig) {
        crate::theme::section_header(ui, "Verify & refine");
        ui.horizontal_wrapped(|ui| {
            align_sheet::start_button(ui, actions, Some(id));
            if ui
                .button("Calibration Studio…")
                .on_hover_text("Open Room Calibration Studio")
                .clicked()
            {
                actions.open_calibration_studio = Some(super::super::scan::StudioTab::QuickScan);
            }
        });
    }
}

/// Cut-outs (masks): shapes that hide what is inside them, or show only what is inside.
fn cut_outs(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    mask: Option<usize>,
    surface: &Surface,
) {
    crate::theme::section_header(ui, "Cut-outs");
    if surface.masks.is_empty() {
        ui.label(
            RichText::new(
                "None. Add a cut-out to hide part of the surface, or a window to show only part.",
            )
            .weak()
            .small(),
        );
    }
    if ui.small_button("+ cut-out").clicked() {
        editor.add_mask(id);
    }
    for (i, m) in surface.masks.iter().enumerate() {
        let selected = mask == Some(i);
        let kind = if m.subtract { "Cut-out" } else { "Window" };
        if ui
            .selectable_label(
                selected,
                format!("{kind} {} · {} points", i + 1, m.points.len()),
            )
            .clicked()
        {
            editor.selection = Selection::Surface {
                id: id.to_string(),
                mask: if selected { None } else { Some(i) },
            };
        }
        if selected {
            let mut edited = m.clone();
            let mut live_changed = false;
            let mut commit_now = false;
            let rf = ui.add(egui::Slider::new(&mut edited.feather, 0.0..=0.3).text("Feather"));
            live_changed |= rf.changed();
            let cb_changed = ui
                .checkbox(
                    &mut edited.subtract,
                    "Hide what is inside (off: show only inside)",
                )
                .changed();
            live_changed |= cb_changed;
            commit_now |= cb_changed;
            ui.horizontal(|ui| {
                if ui.button("Add point").clicked() {
                    let last = edited.points.last().copied().unwrap_or_default();
                    let first = edited.points.first().copied().unwrap_or_default();
                    edited.points.push(last.lerp(first, 0.5));
                    live_changed = true;
                    commit_now = true;
                }
                if crate::theme::danger_button(ui, "Delete cut-out").clicked() {
                    editor.selection = Selection::Surface {
                        id: id.to_string(),
                        mask: Some(i),
                    };
                    editor.delete_selection();
                }
            });
            if live_changed && edited != *m {
                let mut masks = surface.masks.clone();
                masks[i] = edited;
                editor.set_masks(id, masks);
            }
            if commit_now {
                editor.commit();
            } else {
                super::super::finish_drag(editor, &rf);
            }
        }
    }
}

/// Corner positions in pixels, draw order, mesh size and MIDI learn.
#[allow(clippy::too_many_lines)]
fn precise(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &Surface,
) {
    let (w, h) = editor
        .project
        .output(&surface.output)
        .map_or((1.0, 1.0), |o| (f64::from(o.width), f64::from(o.height)));
    if let WarpKind::Quad(q) = &surface.warp {
        for (i, c) in q.corners.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Corner {}", i + 1));
                let (mut x, mut y) = (c.x * w, c.y * h);
                let rx = ui.add(
                    egui::DragValue::new(&mut x)
                        .speed(0.5)
                        .fixed_decimals(1)
                        .suffix(" px"),
                );
                let ry = ui.add(
                    egui::DragValue::new(&mut y)
                        .speed(0.5)
                        .fixed_decimals(1)
                        .suffix(" px"),
                );
                // One label for two fields: each is named for its own direction.
                let n = i + 1;
                rx.widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::SpinButton,
                        true,
                        format!("Corner {n} across"),
                    );
                    info.value = Some(x);
                    info
                });
                ry.widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::SpinButton,
                        true,
                        format!("Corner {n} down"),
                    );
                    info.value = Some(y);
                    info
                });
                if rx.changed() {
                    editor.set_param(
                        &format!("/surface/{id}/corner/{i}/x"),
                        ParamValue::Number(x / w),
                    );
                }
                if ry.changed() {
                    editor.set_param(
                        &format!("/surface/{id}/corner/{i}/y"),
                        ParamValue::Number(y / h),
                    );
                }
                if rx.drag_stopped() || ry.drag_stopped() || rx.lost_focus() || ry.lost_focus() {
                    editor.commit();
                }
            });
        }
    } else if let WarpKind::Bezier(b) = &surface.warp {
        bezier_precise(ui, editor, id, b, w, h);
    }
    if state.mesh_cols == 0 {
        state.mesh_cols = 2;
        state.mesh_rows = 2;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Curve patches");
        let (cols, rows) = (state.mesh_cols, state.mesh_rows);
        ui.add(
            egui::DragValue::new(&mut state.mesh_cols)
                .range(1..=BezierMesh::MAX_PATCHES)
                .prefix("cols "),
        )
        .widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::accesskit::Role::SpinButton,
                true,
                "Curve patches across",
            );
            info.value = Some(f64::from(cols));
            info
        });
        ui.add(
            egui::DragValue::new(&mut state.mesh_rows)
                .range(1..=BezierMesh::MAX_PATCHES)
                .prefix("rows "),
        )
        .widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::accesskit::Role::SpinButton,
                true,
                "Curve patches down",
            );
            info.value = Some(f64::from(rows));
            info
        });
        if let WarpKind::Bezier(b) = &surface.warp {
            if (state.mesh_cols, state.mesh_rows) != (b.cols, b.rows)
                && ui.small_button("Apply patches").clicked()
            {
                if let Ok(mut resampled) = BezierMesh::flat(state.mesh_cols, state.mesh_rows) {
                    let gw = resampled.width();
                    let gh = resampled.height();
                    for j in 0..gh {
                        let v = f64::from(j) / f64::from(gh - 1);
                        for i in 0..gw {
                            let u = f64::from(i) / f64::from(gw - 1);
                            resampled.set_point(i, j, b.evaluate(u, v));
                        }
                    }
                    editor.set_warp(id, WarpKind::Bezier(resampled));
                    editor.commit();
                }
            }
        }
    });
    if ui
        .button("MIDI learn opacity")
        .on_hover_text("Move a fader to map it to this surface's opacity")
        .clicked()
    {
        editor.arm_midi_learn(&format!("/surface/{id}/opacity"), MidiMode::Fader);
    }
}

fn batch_selection_card(ui: &mut egui::Ui, editor: &mut Editor) {
    let selected = editor.selected_surfaces();
    if selected.len() <= 1 {
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(format!("Batch actions ({} surfaces)", selected.len()));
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
                    ("Fit the projector", AlignOp::FitOutput),
                    ("Centre", AlignOp::Centre),
                    ("Match the content's shape", AlignOp::MatchSourceAspect),
                ] {
                    if ui.button(label).clicked() {
                        editor.align_selected(op);
                        ui.close();
                    }
                }
            });
        });
    });
    ui.add_space(4.0);
}

fn bezier_precise(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    b: &BezierMesh,
    w: f64,
    h: f64,
) {
    let gw = b.width() as usize;
    let gh = b.height() as usize;
    let corner_indices = [0, gw - 1, gw * gh - 1, gw * (gh - 1)];
    for (i, &idx) in corner_indices.iter().enumerate() {
        let Some(p) = b.control_points.get(idx).copied() else {
            continue;
        };
        ui.horizontal(|ui| {
            ui.label(format!("Corner {}", i + 1));
            let (mut x, mut y) = (p.x * w, p.y * h);
            let rx = ui.add(
                egui::DragValue::new(&mut x)
                    .speed(0.5)
                    .fixed_decimals(1)
                    .suffix(" px"),
            );
            let ry = ui.add(
                egui::DragValue::new(&mut y)
                    .speed(0.5)
                    .fixed_decimals(1)
                    .suffix(" px"),
            );
            if rx.changed() || ry.changed() {
                let next = lumap_core::geom::Vec2::new(x / w, y / h);
                let (new_warp, _) = crate::editor::handles::moved(
                    &WarpKind::Bezier(b.clone()),
                    None,
                    crate::editor::handles::Handle::Warp(idx),
                    next,
                    next - p,
                );
                if let Some(warp) = new_warp {
                    editor.set_warp(id, warp);
                }
            }
            if rx.drag_stopped() || ry.drag_stopped() || rx.lost_focus() || ry.lost_focus() {
                editor.commit();
            }
        });
    }
}
