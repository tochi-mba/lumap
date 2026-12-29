//! *Bring it to life* Library section, picture picker, delete confirmation, preview drawing,
//! and inspector controls for [`SourceKind::BringToLife`].

use super::super::super::Editor;
use super::super::Actions;
use super::content::{grid, matches_query, Tile};
use super::content_previews::tile_response;
use super::library_menu::LibraryMenu;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use lumap_core::project::{BringToLife, MediaTreatment, Source, SourceKind};
use lumap_session::brought_media;
use lumap_vision::room_fx::bring_to_life as fx;

/// Section header in the Library (under "In this show").
pub const HEADER: &str = "Bring it to life";
/// Label for the destructive button that empties `<show>.media/`.
pub const DELETE_ALL_LABEL: &str = "Delete everything I brought";
/// Prompt shown when the person clicks a treatment and the show has no pictures yet.
pub const ADD_PHOTO_FIRST: &str = "Add a photo first";
/// Prompt shown when a treatment prefers a room scan that has not been captured yet.
pub const NEEDS_SCAN_SHORT: &str = "This needs a scan of the room";
/// Confirmation dialog heading for [`DELETE_ALL_LABEL`].
pub const DELETE_CONFIRM_TITLE: &str = "Delete everything you brought?";
/// Confirmation action label inside the delete dialog.
pub const DELETE_CONFIRM_ACTION: &str = "Delete files";
/// Cancel action label inside the delete dialog.
pub const DELETE_CANCEL_LABEL: &str = "Keep files";

const UI_STATE_KEY: &str = "lumap-bring-to-life-ui-state";
const SELECTED_MEDIA_KEY: &str = "lumap-selected-media-source";

#[derive(Debug, Clone, Default)]
struct UiState {
    picking: Option<MediaTreatment>,
    confirm_delete: bool,
    last_error: Option<String>,
}

fn load_state(ctx: &egui::Context) -> UiState {
    ctx.data(|d| d.get_temp::<UiState>(egui::Id::unique(UI_STATE_KEY)))
        .unwrap_or_default()
}

fn save_state(ctx: &egui::Context, state: UiState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(UI_STATE_KEY), state));
}

/// Remembers the image source id currently selected in the Library (if any) so clicking a
/// *Bring it to life* tile works in one click.
pub fn note_selected_media(ctx: &egui::Context, source_id: Option<&str>) {
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(SELECTED_MEDIA_KEY),
            source_id.map(str::to_string),
        );
    });
}

fn remembered_media(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<Option<String>>(egui::Id::unique(SELECTED_MEDIA_KEY)))
        .flatten()
}

/// Image sources currently in the show that can be brought to life.
#[must_use]
pub fn show_pictures(editor: &Editor) -> Vec<String> {
    editor
        .project
        .sources
        .iter()
        .filter(|s| matches!(s.kind, SourceKind::Image { .. }))
        .map(|s| s.id.clone())
        .collect()
}

/// Applies `treatment` to `content` on `projector` as one undo step.
///
/// Validates that the picture opens cleanly via [`lumap_session::room::bring_to_life`] before
/// creating the source when a local file is resolved.
pub fn apply_treatment(
    editor: &mut Editor,
    treatment: MediaTreatment,
    content: &str,
    projector: Option<&str>,
) -> Result<String, String> {
    if editor.show_mode {
        return Err("Leave show mode before adding a treatment.".into());
    }
    let proj = super::room::target_projector(editor, projector)
        .ok_or_else(|| "Add a projector in Rig first.".to_string())?;
    let base_dir = editor.base_dir();
    if let Some(path) = lumap_session::room::bring_to_life::resolve_picture_path(
        &editor.project,
        editor.path.as_deref(),
        &base_dir,
        content,
    ) {
        if path.exists() {
            lumap_session::room::bring_to_life::load_cutout_picture(&path)?;
        }
    }
    let kind = SourceKind::BringToLife(BringToLife {
        projector: proj.clone(),
        content: content.to_string(),
        treatment,
        ..BringToLife::default()
    });
    let mut created = String::new();
    let label = format!("{} with {content}", treatment.label());
    let ok = editor.edit_named(label, |p| {
        let id = p.fresh_id(kind.label());
        p.sources.push(Source {
            id: id.clone(),
            kind: kind.clone(),
        });
        let target_surface = p.surfaces_for_output(&proj).first().map(|s| s.id.clone());
        if let Some(sid) = target_surface {
            p.put_on(&sid, &id);
        }
        created = id;
    });
    if !ok {
        return Err("Could not add treatment.".into());
    }
    editor.reload_sources();
    editor.status = if editor.scans.get(&proj).is_some() {
        format!("{} is ready on {proj} using {content}.", treatment.label())
    } else {
        format!(
            "{} added on {proj}. {}",
            treatment.label(),
            fx::NO_SCAN_MESSAGE
        )
    };
    Ok(created)
}

/// Handles a click on a `Tile::BringToLife(treatment)` tile from [`super::content`].
pub fn handle_tile_click(
    editor: &mut Editor,
    projector: Option<&str>,
    treatment: MediaTreatment,
    ctx: &egui::Context,
) {
    let mut ui_state = load_state(ctx);
    let selected_image = remembered_media(ctx)
        .or_else(|| match &editor.selection {
            super::super::super::Selection::Source(id) => Some(id.clone()),
            _ => None,
        })
        .filter(|id| {
            editor
                .project
                .source(id)
                .is_some_and(|s| matches!(s.kind, SourceKind::Image { .. }))
        });
    if let Some(pic) = selected_image {
        match apply_treatment(editor, treatment, &pic, projector) {
            Ok(_) => {
                ui_state.picking = None;
                ui_state.last_error = None;
            }
            Err(err) => {
                ui_state.last_error = Some(err.clone());
                editor.problem(err);
            }
        }
    } else {
        ui_state.picking = Some(treatment);
        ui_state.last_error = None;
    }
    save_state(ctx, ui_state);
}

/// Renders the *Bring it to life* section in both `Filter::Media` and `Filter::All`.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    query: &str,
    actions: &mut Actions,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let matching: Vec<MediaTreatment> = MediaTreatment::ALL
        .into_iter()
        .filter(|t| matches_query(query, t.label(), &format!("bring it to life {}", t.blurb())))
        .collect();
    let show_delete = matches_query(query, DELETE_ALL_LABEL, "bring it to life media delete");
    if matching.is_empty() && !show_delete {
        return (false, None);
    }
    let ctx = ui.ctx().clone();
    let mut ui_state = load_state(&ctx);
    let mut clicked = None;

    let heading = format!("{HEADER} ({})", matching.len());
    crate::theme::section_header(ui, &heading);

    if !matching.is_empty() {
        grid(ui, |ui| {
            for treatment in &matching {
                ui.vertical(|ui| {
                    let tile = Tile::BringToLife(*treatment);
                    let (resp, _) =
                        tile_response(ui, &tile, treatment.label(), treatment.blurb(), |_| None);
                    menu.attach(ui, &resp, editor, &tile, treatment.label());
                    if resp.clicked() {
                        clicked = Some(tile);
                    }
                    ui.label(RichText::new(treatment.keeps_line()).weak().small());
                });
            }
        });
    }

    let target_proj = super::room::target_projector(editor, None);
    let has_scan = target_proj
        .as_deref()
        .is_some_and(|p| editor.scans.get(p).is_some());
    if !has_scan && matching.iter().any(|t| t.needs_scan()) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(NEEDS_SCAN_SHORT).weak().small())
                .on_hover_text(fx::NO_SCAN_MESSAGE);
            if ui
                .small_button("Scan room")
                .on_hover_text("Open Rig to scan the room")
                .clicked()
            {
                actions.open_stage_view = true;
            }
        });
    }

    if let Some(err) = ui_state.last_error.clone() {
        ui.label(RichText::new(err).color(crate::theme::WARNING).small());
    }

    if let Some(treatment) = ui_state.picking {
        render_picture_picker(
            ui,
            editor,
            treatment,
            target_proj.as_deref(),
            actions,
            &mut ui_state,
        );
    }

    render_delete_row(ui, editor, actions, &mut ui_state);
    save_state(&ctx, ui_state);
    (true, clicked)
}

fn render_picture_picker(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    treatment: MediaTreatment,
    projector: Option<&str>,
    actions: &mut Actions,
    ui_state: &mut UiState,
) {
    let pics = show_pictures(editor);
    ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Pick a picture for {}", treatment.label())).strong());
            if ui.small_button("Cancel").clicked() {
                ui_state.picking = None;
            }
        });
        if pics.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(ADD_PHOTO_FIRST).small());
                if ui.button("Add media…").clicked() {
                    actions.add_media = true;
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for pic in pics {
                let btn = ui.button(&pic);
                btn.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Use {pic} for {}", treatment.label()),
                    )
                });
                if btn.clicked() {
                    match apply_treatment(editor, treatment, &pic, projector) {
                        Ok(_) => {
                            ui_state.picking = None;
                            ui_state.last_error = None;
                        }
                        Err(err) => {
                            ui_state.last_error = Some(err.clone());
                            editor.problem(err);
                        }
                    }
                }
            }
            if ui.button("Add media…").clicked() {
                actions.add_media = true;
            }
        });
    });
}

fn render_delete_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    _actions: &mut Actions,
    ui_state: &mut UiState,
) {
    let count = editor.path.as_deref().map_or(0, brought_media::count_files);
    ui.add_space(4.0);
    let btn = ui
        .add_enabled_ui(!editor.show_mode, |ui| {
            crate::theme::danger_button(ui, DELETE_ALL_LABEL)
        })
        .inner;
    let btn = btn.on_disabled_hover_text(brought_media::LIVE_DELETE_MSG);
    let btn = btn.on_hover_text(
        "Empties the show's media folder. Pictures in your own folders are never touched.",
    );
    if btn.clicked() && !editor.show_mode {
        ui_state.confirm_delete = true;
    }

    if !ui_state.confirm_delete {
        return;
    }
    ui.group(|ui| {
        ui.label(RichText::new(DELETE_CONFIRM_TITLE).strong());
        let file_word = if count == 1 { "file" } else { "files" };
        ui.label(
            RichText::new(format!(
                "This removes {count} {file_word} from the show's media folder. \
Pictures in your own folders are not touched. Undo cannot bring deleted files back."
            ))
            .small(),
        );
        ui.horizontal(|ui| {
            if crate::theme::danger_button(ui, DELETE_CONFIRM_ACTION).clicked() {
                match editor.path.as_deref() {
                    Some(show_path) => {
                        match brought_media::delete_everything_brought(show_path, editor.show_mode)
                        {
                            Ok(removed) => {
                                let w = if removed == 1 { "file" } else { "files" };
                                editor.status = format!("Deleted {removed} brought {w}.");
                                ui_state.last_error = None;
                            }
                            Err(err) => {
                                ui_state.last_error = Some(err.clone());
                                editor.problem(err);
                            }
                        }
                    }
                    None => {
                        editor.status = "No brought media folder to empty yet.".into();
                    }
                }
                ui_state.confirm_delete = false;
            }
            if ui.button(DELETE_CANCEL_LABEL).clicked() {
                ui_state.confirm_delete = false;
            }
        });
    });
}

/// Draws the tile icon: a small face peeking round the edge of a wardrobe.
pub fn draw_preview(painter: &egui::Painter, img: Rect, _treatment: MediaTreatment) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let mid_x = img.left() + img.width() * 0.48;
    let wardrobe = Rect::from_min_max(
        Pos2::new(img.left() + 6.0, img.top() + 5.0),
        Pos2::new(mid_x, img.bottom() - 5.0),
    );
    let face_c = Pos2::new(mid_x + img.height() * 0.14, img.center().y);
    let face_r = (img.height() * 0.22).max(5.0);
    painter.circle_filled(face_c, face_r, crate::theme::SIGNAL);
    painter.circle_filled(
        Pos2::new(face_c.x + face_r * 0.34, face_c.y - face_r * 0.18),
        1.6,
        crate::theme::INK,
    );
    painter.rect_filled(wardrobe, 2.0, Color32::from_rgb(56, 48, 44));
    painter.rect_stroke(
        wardrobe,
        2.0,
        Stroke::new(1.0, crate::theme::MUTED),
        egui::StrokeKind::Inside,
    );
}

/// Inspector controls for [`SourceKind::BringToLife`].
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, cfg: &BringToLife) {
    ui.separator();
    ui.label(RichText::new(cfg.treatment.label()).strong());
    ui.label(RichText::new(cfg.treatment.keeps_line()).weak().small());

    if editor.scans.get(&cfg.projector).is_none() {
        ui.label(
            RichText::new(fx::NO_SCAN_MESSAGE)
                .color(crate::theme::WARNING)
                .small(),
        );
    }
    if !editor.rules.has_camera_observation() && !editor.presence.seeing {
        ui.label(RichText::new(fx::NO_CAMERA_MESSAGE).weak().small());
    }

    let mut shy_pct = (cfg.shyness * 100.0).round();
    let r = ui.add(
        egui::Slider::new(&mut shy_pct, 0.0..=100.0)
            .suffix("%")
            .text("Shyness"),
    );
    if crate::editor::panels::param_menu::moved(&r) {
        let next = (shy_pct / 100.0).clamp(0.0, 1.0);
        editor.edit_source_live(id, false, |k| {
            if let SourceKind::BringToLife(b) = k {
                b.shyness = next;
            }
        });
    }
    super::super::finish_drag(editor, &r);

    let mut size_pct = (cfg.size * 100.0).round();
    let r = ui.add(
        egui::Slider::new(&mut size_pct, 5.0..=60.0)
            .suffix("%")
            .text("Size"),
    );
    if crate::editor::panels::param_menu::moved(&r) {
        let next = (size_pct / 100.0).clamp(0.05, 0.60);
        editor.edit_source_live(id, false, |k| {
            if let SourceKind::BringToLife(b) = k {
                b.size = next;
            }
        });
    }
    super::super::finish_drag(editor, &r);

    let mut every_s = cfg.every_seconds;
    let r = ui.add(
        egui::Slider::new(&mut every_s, 5.0..=120.0)
            .suffix(" s")
            .text("Every"),
    );
    if crate::editor::panels::param_menu::moved(&r) {
        let next = every_s.clamp(5.0, 120.0);
        editor.edit_source_live(id, false, |k| {
            if let SourceKind::BringToLife(b) = k {
                b.every_seconds = next;
            }
        });
    }
    super::super::finish_drag(editor, &r);

    ui.label(
        RichText::new(if cfg.hiding_places.is_empty() {
            "Hiding places: all detected edges"
        } else {
            "Hiding places: selected edges"
        })
        .weak()
        .small(),
    );
}
