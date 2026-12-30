//! Film & Story Kit export dialog and 1-click Import Creator Film / Folder dialog for Blender,
//! After Effects, `DaVinci` Resolve, Premiere, `TouchDesigner`, and AI-video creators.

use crate::editor::film_kit_chooser::{validate_picked_path, FilmKitTarget};
use crate::editor::{Editor, LumapApp};
use eframe::egui::{self, RichText};
use lumap_session::stage_kit::film_kit::{build_film_kit_manifest, CreatorFilmImportReport};
use std::path::Path;

/// Button that opens the Film & Story Kit export dialog.
pub const FILM_KIT: &str = "Export Film & Story Kit...";
/// Heading of the Film & Story Kit export dialog.
pub const FILM_KIT_TITLE: &str = "Film & Story Kit";
/// Primary export button inside the Film & Story Kit dialog.
pub const FILM_KIT_EXPORT: &str = "Export Film & Story Kit";
/// Button that opens the native folder browser for Film & Story Kit export.
pub const FILM_KIT_BROWSE: &str = "Browse export folder...";
/// Closes the Film & Story Kit export dialog.
pub const FILM_KIT_CLOSE: &str = "Close film kit dialog";

/// Button that opens the Import Creator Film / Folder dialog.
pub const IMPORT_CREATOR_FILM: &str = "Import Creator Film / Folder...";
/// Heading of the Import Creator Film dialog.
pub const IMPORT_FILM_TITLE: &str = "Import Creator Film / Folder";
/// Picks a folder of per-surface renders via the native dialog.
pub const IMPORT_PICK_FOLDER: &str = "Choose render folder...";
/// Picks a single 1920x1080 master video or image via the native dialog.
pub const IMPORT_PICK_MASTER: &str = "Choose master video or image...";
/// Applies the entered folder or master film path onto surfaces.
pub const IMPORT_FILM_APPLY: &str = "Import onto surfaces";
/// Closes the Import Creator Film dialog.
pub const IMPORT_FILM_CLOSE: &str = "Close import film dialog";

const STATE_ID: &str = "lumap-film-kit-ui-state";

#[derive(Clone, Default)]
struct FilmKitUiState {
    export_open: bool,
    export_folder: String,
    export_notice: Option<Result<String, String>>,
    import_open: bool,
    import_path: String,
    import_report: Option<Result<CreatorFilmImportReport, String>>,
    pick_request: Option<(FilmKitTarget, u64)>,
}

fn load_state(ctx: &egui::Context) -> FilmKitUiState {
    ctx.data_mut(|d| {
        d.get_temp::<FilmKitUiState>(egui::Id::unique(STATE_ID))
            .unwrap_or_default()
    })
}

fn save_state(ctx: &egui::Context, state: FilmKitUiState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(STATE_ID), state));
}

/// Renders **Export Film & Story Kit...** and **Import Creator Film / Folder...** right beside
/// **Export Complete Game Kit...**.
pub fn open_buttons(ui: &mut egui::Ui) {
    let mut state = load_state(ui.ctx());
    let mut changed = false;
    if ui
        .button(FILM_KIT)
        .on_hover_text(
            "Writes film-kit.json (corners, Bezier grids, rectified texture sizes, masks, \
             room features, SafeMap, and beat/lyric markers), white-on-black masks, \
             uv-guide.png, room-backdrop.png, and a Blender 4/5 startup script",
        )
        .clicked()
    {
        state.export_open = true;
        state.export_notice = None;
        changed = true;
    }
    if ui
        .button(IMPORT_CREATOR_FILM)
        .on_hover_text(
            "Matches a folder of <surface_id>.mp4/.png renders (plus optional markers.json) or \
             a single 1920x1080 master video onto your surfaces in one undo step",
        )
        .clicked()
    {
        state.import_open = true;
        state.import_report = None;
        changed = true;
    }
    if changed {
        save_state(ui.ctx(), state);
    }
}

/// Draws the Film & Story Kit export and Import Creator Film modals when open.
pub fn dialogs(ctx: &egui::Context, editor: &mut Editor) {
    let mut state = load_state(ctx);
    if state.export_open {
        export_dialog(ctx, editor, &mut state);
    }
    if state.import_open {
        import_dialog(ctx, editor, &mut state);
    }
    save_state(ctx, state);
}

fn start_picker(
    ctx: &egui::Context,
    state: &mut FilmKitUiState,
    target: FilmKitTarget,
    session_id: u64,
) {
    state.pick_request = Some((target, session_id));
    ctx.request_repaint();
}

/// Runs a request through the app's shared picker and applies the reply to its dialog.
pub(in crate::editor) fn choose_requested(app: &mut LumapApp, ctx: &egui::Context) {
    let mut state = load_state(ctx);
    let Some((target, session_id)) = state.pick_request.take() else {
        return;
    };
    save_state(ctx, state);
    if app.editor.session_id != session_id {
        app.editor.status = "The show changed. Choose the file again.".into();
        return;
    }
    let ctx = ctx.clone();
    app.choose(
        move |dialogs| match target {
            FilmKitTarget::ExportFolder | FilmKitTarget::ImportFolder => dialogs.pick_folder(),
            FilmKitTarget::ImportMaster => dialogs.pick_creator_film(),
        },
        move |app, picked| {
            if let Some(path) = picked {
                apply_pick(&ctx, &mut app.editor, target, &path);
            }
        },
    );
}

fn apply_pick(ctx: &egui::Context, editor: &mut Editor, target: FilmKitTarget, path: &Path) {
    let mut state = load_state(ctx);
    let validation = validate_picked_path(target, path);
    match target {
        FilmKitTarget::ExportFolder if state.export_open => match validation {
            Ok(()) => {
                state.export_folder = path.display().to_string();
                run_export(editor, &mut state, path);
            }
            Err(reason) => state.export_notice = Some(Err(reason.into())),
        },
        FilmKitTarget::ImportFolder | FilmKitTarget::ImportMaster if state.import_open => {
            match validation {
                Ok(()) => {
                    state.import_path = path.display().to_string();
                    run_import(editor, &mut state, path);
                }
                Err(reason) => state.import_report = Some(Err(reason.into())),
            }
        }
        _ => return,
    }
    save_state(ctx, state);
}

fn run_export(editor: &mut Editor, state: &mut FilmKitUiState, dir: &Path) {
    match editor.export_film_kit(dir) {
        Ok(report) => {
            state.export_notice = Some(Ok(format!(
                "Exported {} files ({}x{} at {} fps) to {}",
                report.files.len(),
                report.manifest.canvas_width,
                report.manifest.canvas_height,
                report.manifest.fps,
                dir.display()
            )));
        }
        Err(err) => {
            state.export_notice = Some(Err(err.to_string()));
        }
    }
}

fn run_import(editor: &mut Editor, state: &mut FilmKitUiState, path: &Path) {
    match editor.import_creator_film(path) {
        Ok(report) => state.import_report = Some(Ok(report)),
        Err(err) => state.import_report = Some(Err(err.to_string())),
    }
}

fn export_dialog(ctx: &egui::Context, editor: &mut Editor, state: &mut FilmKitUiState) {
    let manifest = build_film_kit_manifest(editor);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-film-kit-export"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(470.0);
            ui.heading(FILM_KIT_TITLE);
            ui.label(
                RichText::new(
                    "Exports film-kit.json, masks/*.png, uv-guide.png, darkened room-backdrop.png, \
                     open_in_blender.py (Blender 4/5), and README.txt.",
                )
                .weak()
                .small(),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Rectified surface texture sizes")
                    .family(crate::theme::strong_family()),
            );
            egui::ScrollArea::vertical()
                .max_height(130.0)
                .show(ui, |ui| {
                    for s in &manifest.surfaces {
                        ui.label(
                            RichText::new(format!(
                                "- {} ({}) -> {}x{} px",
                                s.id, s.role, s.recommended_tex_size[0], s.recommended_tex_size[1]
                            ))
                            .small(),
                        );
                    }
                    if manifest.surfaces.is_empty() {
                        ui.label(RichText::new("No mapped surfaces yet.").weak().small());
                    }
                });

            let beats = manifest
                .soundtrack
                .as_ref()
                .map_or(0, |st| st.beats_seconds.len());
            let markers = manifest
                .soundtrack
                .as_ref()
                .map_or(0, |st| st.markers.len());
            ui.label(
                RichText::new(format!(
                    "Includes {} room features, {} beats, {} markers.",
                    manifest.room_features.len(),
                    beats,
                    markers
                ))
                .weak()
                .small(),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let lbl = ui.label("Export folder");
                ui.add_sized(
                    [260.0, 22.0],
                    egui::TextEdit::singleline(&mut state.export_folder)
                        .hint_text("Choose or paste destination folder"),
                )
                .labelled_by(lbl.id)
                .on_hover_text("Destination folder for the Film & Story Kit");
                if ui
                    .button(FILM_KIT_BROWSE)
                    .on_hover_text("Pick a folder and write the Film & Story Kit")
                    .clicked()
                {
                    start_picker(ctx, state, FilmKitTarget::ExportFolder, editor.session_id);
                }
            });

            if let Some(notice) = &state.export_notice {
                ui.add_space(4.0);
                match notice {
                    Ok(msg) => {
                        ui.colored_label(crate::theme::SIGNAL, msg);
                    }
                    Err(err) => {
                        ui.colored_label(crate::theme::DANGER_FG, err);
                    }
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, FILM_KIT_EXPORT)
                    .on_hover_text("Write the Film & Story Kit to the chosen folder")
                    .clicked()
                {
                    let trimmed = state.export_folder.trim().to_string();
                    if trimmed.is_empty() {
                        start_picker(ctx, state, FilmKitTarget::ExportFolder, editor.session_id);
                    } else {
                        run_export(editor, state, Path::new(&trimmed));
                    }
                }
                if ui.button(FILM_KIT_CLOSE).clicked() {
                    close = true;
                }
            });
        });
    if close || modal.should_close() {
        state.export_open = false;
    }
}

fn import_dialog(ctx: &egui::Context, editor: &mut Editor, state: &mut FilmKitUiState) {
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-film-kit-import"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(480.0);
            ui.heading(IMPORT_FILM_TITLE);
            ui.label(
                RichText::new(
                    "Pick a folder of per-surface renders (<surface_id>.mp4/.png + optional \
                     markers.json) or a single 1920x1080 master video/PNG. Everything applies in \
                     one undo step.",
                )
                .weak()
                .small(),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let lbl = ui.label("Film path");
                ui.add_sized(
                    [340.0, 22.0],
                    egui::TextEdit::singleline(&mut state.import_path)
                        .hint_text("Folder of surface renders or master video file"),
                )
                .labelled_by(lbl.id)
                .on_hover_text("Folder or master media path to match onto mapped surfaces");
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(IMPORT_PICK_FOLDER)
                    .on_hover_text("Browse for a folder containing <surface_id>.mp4/.png files")
                    .clicked()
                {
                    start_picker(ctx, state, FilmKitTarget::ImportFolder, editor.session_id);
                }
                if ui
                    .button(IMPORT_PICK_MASTER)
                    .on_hover_text("Browse for a single 1920x1080 master video or PNG")
                    .clicked()
                {
                    start_picker(ctx, state, FilmKitTarget::ImportMaster, editor.session_id);
                }
            });

            if let Some(res) = &state.import_report {
                ui.add_space(6.0);
                render_import_checklist(ui, res);
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let trimmed = state.import_path.trim().to_string();
                let can_apply = !trimmed.is_empty();
                if crate::theme::primary_button_enabled(
                    ui,
                    can_apply,
                    IMPORT_FILM_APPLY,
                    "Choose a film file or render folder first",
                )
                .on_hover_text("Match files and apply them to surfaces in a single undo step")
                .clicked()
                {
                    run_import(editor, state, Path::new(&trimmed));
                }
                if ui.button(IMPORT_FILM_CLOSE).clicked() {
                    close = true;
                }
            });
        });
    if close || modal.should_close() {
        state.import_open = false;
    }
}

fn render_import_checklist(ui: &mut egui::Ui, res: &Result<CreatorFilmImportReport, String>) {
    match res {
        Err(err) => {
            ui.colored_label(crate::theme::DANGER_FG, format!("Could not import: {err}"));
        }
        Ok(report) => {
            ui.colored_label(crate::theme::SIGNAL, report.summary_line());
            ui.label(
                RichText::new(format!("Mode: {}", report.mode.label()))
                    .weak()
                    .small(),
            );
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    for item in &report.matched {
                        ui.label(
                            RichText::new(format!(
                                "[x] {} <- {} ({})",
                                item.surface_id, item.file_name, item.kind_label
                            ))
                            .small(),
                        );
                    }
                    if report.markers_imported > 0 {
                        ui.label(
                            RichText::new(format!(
                                "[x] Imported {} markers into show cues",
                                report.markers_imported
                            ))
                            .small(),
                        );
                    }
                    if !report.unmatched_surfaces.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "Left untouched: {}",
                                report.unmatched_surfaces.join(", ")
                            ))
                            .weak()
                            .small(),
                        );
                    }
                });
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::panels::FakeDialogs;
    use crate::editor::ui_tests::{click, harness, settings_guard, settle, workspace};
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::demo_project;

    #[test]
    fn film_kit_export_and_import_dialogs_round_trip_in_ui() {
        let _settings = settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let mut h = harness(Editor::new(demo_project(), None));
        workspace(&mut h, "Interactive");
        if h.query_by_label(FILM_KIT).is_none() {
            click(&mut h, crate::editor::panels::steps::game::DEV_SECTION);
        }
        assert!(h.query_by_label(FILM_KIT).is_some());
        assert!(h.query_by_label(IMPORT_CREATOR_FILM).is_some());

        // Export Film & Story Kit modal opens and exports to folder.
        click(&mut h, FILM_KIT);
        assert!(h.query_by_label(FILM_KIT_TITLE).is_some());
        h.state_mut().panels.dialogs = Box::new(FakeDialogs {
            folder: Some(dir.path().to_path_buf()),
            ..FakeDialogs::default()
        });
        click(&mut h, FILM_KIT_BROWSE);
        settle(&mut h);
        assert!(dir.path().join("film-kit.json").is_file());
        assert!(dir.path().join("open_in_blender.py").is_file());
        click(&mut h, FILM_KIT_CLOSE);
        assert!(h.query_by_label(FILM_KIT_TITLE).is_none());

        // Import Creator Film / Folder modal imports matched files and shows summary checklist.
        let render_dir = tempfile::tempdir().unwrap();
        let first_id = h.state().editor.project.surfaces[0].id.clone();
        std::fs::write(render_dir.path().join(format!("{first_id}.png")), b"png").unwrap();

        click(&mut h, IMPORT_CREATOR_FILM);
        assert!(h.query_by_label(IMPORT_FILM_TITLE).is_some());
        h.state_mut().panels.dialogs = Box::new(FakeDialogs {
            folder: Some(render_dir.path().to_path_buf()),
            ..FakeDialogs::default()
        });
        click(&mut h, IMPORT_PICK_FOLDER);
        settle(&mut h);
        assert!(h
            .query_all_by_label_contains("Matched 1 surface")
            .next()
            .is_some());
        click(&mut h, IMPORT_FILM_CLOSE);
        assert!(h.query_by_label(IMPORT_FILM_TITLE).is_none());
    }
}
