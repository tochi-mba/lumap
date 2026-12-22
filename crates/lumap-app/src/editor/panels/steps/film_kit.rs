//! Film & Story Kit export dialog and 1-click Import Creator Film / Folder dialog for Blender,
//! After Effects, `DaVinci` Resolve, Premiere, `TouchDesigner`, and AI-video creators.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::stage_kit::film_kit::{build_film_kit_manifest, CreatorFilmImportReport};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerTarget {
    ExportFolder,
    ImportFolder,
    ImportMaster,
}

#[derive(Clone)]
struct PendingPick {
    target: PickerTarget,
    rx: Arc<Mutex<Receiver<Option<PathBuf>>>>,
}

#[derive(Clone, Default)]
struct FilmKitUiState {
    export_open: bool,
    export_folder: String,
    export_notice: Option<Result<String, String>>,
    import_open: bool,
    import_path: String,
    import_report: Option<Result<CreatorFilmImportReport, String>>,
    pending_pick: Option<PendingPick>,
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

/// True while the export or the import window is open.
#[must_use]
pub fn is_open(ctx: &egui::Context) -> bool {
    let state = load_state(ctx);
    state.export_open || state.import_open
}

/// Opens the export window, as its button does.
#[cfg(test)]
pub fn open_export(ctx: &egui::Context) {
    let mut state = load_state(ctx);
    state.export_open = true;
    save_state(ctx, state);
}

/// Closes both windows, and forgets a folder still being chosen for one of them.
pub fn close(ctx: &egui::Context) {
    let mut state = load_state(ctx);
    if state.export_open || state.import_open || state.pending_pick.is_some() {
        state.export_open = false;
        state.import_open = false;
        state.pending_pick = None;
        save_state(ctx, state);
    }
}

/// Draws the Film & Story Kit export and Import Creator Film modals when open.
pub fn dialogs(ctx: &egui::Context, editor: &mut Editor) {
    let mut state = load_state(ctx);
    poll_picker(ctx, editor, &mut state);
    if state.export_open {
        export_dialog(ctx, editor, &mut state);
    }
    if state.import_open {
        import_dialog(ctx, editor, &mut state);
    }
    save_state(ctx, state);
}

fn start_picker(ctx: &egui::Context, state: &mut FilmKitUiState, target: PickerTarget) {
    if state.pending_pick.is_some() {
        return;
    }
    let pick_fn = move || match target {
        PickerTarget::ExportFolder | PickerTarget::ImportFolder => {
            rfd::FileDialog::new().pick_folder()
        }
        PickerTarget::ImportMaster => {
            let mut exts: Vec<&str> = crate::editor::state::MEDIA_EXTENSIONS.to_vec();
            exts.push("json");
            rfd::FileDialog::new()
                .add_filter("Creator film or markers", &exts)
                .pick_file()
        }
    };
    if lumap_sources::live_input::os::file_dialogs_require_main_thread() {
        let (tx, rx) = sync_channel(1);
        let _ = tx.send(pick_fn());
        state.pending_pick = Some(PendingPick {
            target,
            rx: Arc::new(Mutex::new(rx)),
        });
        return;
    }
    let (tx, rx) = sync_channel(1);
    if std::thread::Builder::new()
        .name("lumap-film-kit-picker".into())
        .spawn(move || {
            let _ = tx.send(pick_fn());
        })
        .is_ok()
    {
        state.pending_pick = Some(PendingPick {
            target,
            rx: Arc::new(Mutex::new(rx)),
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}

fn poll_picker(ctx: &egui::Context, editor: &mut Editor, state: &mut FilmKitUiState) {
    let Some(pending) = state.pending_pick.take() else {
        return;
    };
    let recv = pending.rx.lock().ok().map(|g| g.try_recv());
    match recv {
        Some(Err(TryRecvError::Empty)) => {
            state.pending_pick = Some(pending);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        Some(Ok(Some(path))) => match pending.target {
            PickerTarget::ExportFolder => {
                state.export_folder = path.display().to_string();
                run_export(editor, state, &path);
            }
            PickerTarget::ImportFolder | PickerTarget::ImportMaster => {
                state.import_path = path.display().to_string();
                run_import(editor, state, &path);
            }
        },
        Some(Ok(None) | Err(TryRecvError::Disconnected)) | None => {}
    }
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
                    start_picker(ctx, state, PickerTarget::ExportFolder);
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
                        start_picker(ctx, state, PickerTarget::ExportFolder);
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
                    start_picker(ctx, state, PickerTarget::ImportFolder);
                }
                if ui
                    .button(IMPORT_PICK_MASTER)
                    .on_hover_text("Browse for a single 1920x1080 master video or PNG")
                    .clicked()
                {
                    start_picker(ctx, state, PickerTarget::ImportMaster);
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
        let mut st = load_state(&h.ctx);
        st.export_folder = dir.path().display().to_string();
        save_state(&h.ctx, st);
        settle(&mut h);
        click(&mut h, FILM_KIT_EXPORT);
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
        let mut st = load_state(&h.ctx);
        st.import_path = render_dir.path().display().to_string();
        save_state(&h.ctx, st);
        settle(&mut h);
        click(&mut h, IMPORT_FILM_APPLY);
        assert!(h
            .query_all_by_label_contains("Matched 1 surface")
            .next()
            .is_some());
        click(&mut h, IMPORT_FILM_CLOSE);
        assert!(h.query_by_label(IMPORT_FILM_TITLE).is_none());
    }

    #[test]
    fn the_film_kit_sheets_hold_the_keys_and_escape_closes_them() {
        use crate::editor::ui_tests::sheet_keys_tests::holds_the_keys_and_closes_on_escape;
        let _settings = settings_guard();
        let mut h = harness(Editor::new(demo_project(), None));
        workspace(&mut h, "Interactive");
        if h.query_by_label(FILM_KIT).is_none() {
            click(&mut h, crate::editor::panels::steps::game::DEV_SECTION);
        }
        click(&mut h, FILM_KIT);
        assert!(is_open(&h.ctx));
        holds_the_keys_and_closes_on_escape(&mut h, FILM_KIT_TITLE);
        assert!(!is_open(&h.ctx));
        // The import has a text box, which takes the keyboard when clicked and not before.
        click(&mut h, IMPORT_CREATOR_FILM);
        holds_the_keys_and_closes_on_escape(&mut h, IMPORT_FILM_TITLE);
        assert!(!is_open(&h.ctx));
    }
}
