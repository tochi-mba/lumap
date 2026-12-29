//! Per-room ambient scene file wiring for the editor.

use super::state::ambient_room::{
    read_room_id, room_id_for, write_room_id, RoomAmbient, DEFAULT_ROOM_ID,
};
use super::{Editor, LumapApp};
use eframe::egui::{self, RichText};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Pending non-blocking offer to copy the previous room's ambient scene into a newly opened
/// show from a different room.
#[derive(Debug, Clone)]
pub(crate) struct RoomSwitchOffer {
    pub prev_room: String,
    pub ambient: RoomAmbient,
}

fn offers() -> &'static Mutex<HashMap<u64, RoomSwitchOffer>> {
    static MAP: OnceLock<Mutex<HashMap<u64, RoomSwitchOffer>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn rename_drafts() -> &'static Mutex<HashMap<u64, String>> {
    static MAP: OnceLock<Mutex<HashMap<u64, String>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns the pending room-switch offer for `session_id`, if any.
pub(crate) fn pending_offer(session_id: u64) -> Option<RoomSwitchOffer> {
    offers()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&session_id)
        .cloned()
}

/// Clears any pending room-switch offer for `session_id`.
pub(crate) fn clear_offer(session_id: u64) {
    offers()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&session_id);
}

fn set_offer(session_id: u64, offer: RoomSwitchOffer) {
    offers()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(session_id, offer);
}

fn last_good_path(path: &Path) -> PathBuf {
    path.with_extension("last.toml")
}

/// Settings directory holding `settings.toml`, legacy `ambient-room.toml`, and `rooms/<id>/`.
pub(super) fn settings_dir() -> PathBuf {
    RoomAmbient::settings_dir()
}

/// For `<settings>/rooms/<id>/ambient-room.toml`, returns `(<settings>, <id>)`.
fn room_location(path: &Path) -> Option<(PathBuf, String)> {
    if path.file_name()? != "ambient-room.toml" {
        return None;
    }
    let room_dir = path.parent()?;
    let id = room_dir.file_name()?.to_str()?.to_string();
    let rooms_dir = room_dir.parent()?;
    if rooms_dir.file_name()? != "rooms" {
        return None;
    }
    Some((rooms_dir.parent()?.to_path_buf(), id))
}

/// Returns the settings directory implied by `path`, whether per-room or legacy.
fn settings_dir_of(path: &Path) -> Option<PathBuf> {
    room_location(path).map(|(dir, _)| dir).or_else(|| {
        (path.file_name()? == "ambient-room.toml")
            .then(|| path.parent().map(Path::to_path_buf))
            .flatten()
    })
}

/// Attaches `editor` to its show's own room file inside `dir/rooms/<id>/ambient-room.toml`,
/// migrating a legacy single `ambient-room.toml` into `default` once without deleting it.
pub(super) fn attach_for_show_in(mut editor: Editor, dir: &Path) -> Editor {
    let room_id = room_id_for(&editor.project);
    editor.use_room_in(dir, &room_id);
    editor
}

/// Attaches `editor` to its show's own room file inside the active settings directory.
pub(super) fn attach_for_show(editor: Editor) -> Editor {
    let dir = settings_dir();
    attach_for_show_in(editor, &dir)
}

/// Keeps a new show in the previous show's room and carries that room's ambient scene and
/// projectors onto it.
pub(super) fn preserve_for_new(next: &mut Editor, previous: &Editor) {
    if let Some(id) = read_room_id(&previous.project) {
        write_room_id(&mut next.project, &id);
    }
    next.preserve_room_ambient_from(previous);
}

/// Carries out `Pending::NewKeepOutputs`, keeping the previous show's room id, room file, and
/// ambient scene matched to its kept projectors.
pub(super) fn new_keep_outputs(app: &mut LumapApp) -> bool {
    let prev_id = read_room_id(&app.editor.project);
    let prev_file = app.editor.room_file.clone();
    let prev_note = app.editor.room_note().map(str::to_string);
    let prev_scene = RoomAmbient::capture(&app.editor.project);
    clear_offer(app.editor.session_id);
    app.reset_placed_check();
    let _ = super::lab::rig::new(app, Some(lumap_control::lab::Keep::Outputs));
    if let Some(id) = prev_id {
        write_room_id(&mut app.editor.project, &id);
    }
    app.editor.room_file = prev_file;
    app.editor.set_room_note(prev_note);
    if let Some(room) = prev_scene {
        app.editor.take_room_ambient(&room);
    }
    app.editor.sync_soundboard_audio();
    true
}

/// Attaches a freshly opened show to its own room file without ever silently merging the
/// previous show's pins, followers, surfaces, or ambient pieces into it. When the opened show
/// explicitly names another room with a saved scene, loads that room's scene cleanly without
/// marking the show unsaved.
pub(super) fn switch_for_open(opened: &mut Editor, previous: &Editor) {
    let prev_id = read_room_id(&previous.project)
        .or_else(|| {
            previous
                .room_file
                .as_deref()
                .and_then(room_location)
                .map(|(_, id)| id)
        })
        .unwrap_or_else(|| DEFAULT_ROOM_ID.to_string());
    let dir = previous.room_file.as_deref().and_then(settings_dir_of);
    let explicit_next = read_room_id(&opened.project);
    let switching_room = explicit_next.as_deref().is_some_and(|next| next != prev_id);
    if switching_room {
        if let Some(next_id) = explicit_next.as_deref() {
            opened.room_file = None;
            opened.set_room_note(None);
            if let Some(dir) = dir.as_deref() {
                if !opened.show_mode {
                    let applied = opened.use_room_in(dir, next_id);
                    let had_file = RoomAmbient::room_path_in(dir, next_id).is_file();
                    if (applied || had_file) && opened.room_note().is_none() {
                        opened.status =
                            format!("This show is in {next_id}. Its own ambient scene is back.");
                    }
                    if let Some(prev_scene) = RoomAmbient::capture(&previous.project)
                        .filter(|a| !a.ambient.pieces.is_empty())
                    {
                        set_offer(
                            opened.session_id,
                            RoomSwitchOffer {
                                prev_room: prev_id.clone(),
                                ambient: prev_scene,
                            },
                        );
                    }
                }
                if opened.room_file.is_none() {
                    opened.room_file = Some(RoomAmbient::room_path_in(dir, next_id));
                }
            }
        }
    } else {
        clear_offer(opened.session_id);
        // Same room or legacy show with no `room`: attach its room file without merging
        // `previous.project`'s edits into `opened.project`. Legacy shows stay in the default
        // room rather than inheriting another named room from `previous`.
        let target_id = explicit_next.as_deref().unwrap_or(DEFAULT_ROOM_ID);
        opened.room_file = dir
            .as_deref()
            .map(|d| RoomAmbient::room_path_in(d, target_id))
            .or_else(|| {
                explicit_next
                    .is_some()
                    .then(|| previous.room_file.clone())
                    .flatten()
            });
        if explicit_next.is_some() && opened.room_note().is_none() {
            opened.set_room_note(previous.room_note().map(str::to_string));
        }
    }
    opened.dirty = false;
    opened.sync_soundboard_audio();
}

/// Keeps a per-room `editor.room_file` aligned with the project's current room ID (for example
/// after `Ctrl+Z` undoes an inline room rename), leaving legacy flat paths untouched.
pub(crate) fn sync_room_file(editor: &mut Editor) {
    if editor.show_mode {
        return;
    }
    let Some((dir, current_file_id)) = editor.room_file.as_deref().and_then(room_location) else {
        return;
    };
    let project_id = room_id_for(&editor.project);
    let expected = RoomAmbient::room_path_in(&dir, &project_id);
    if current_file_id != project_id && editor.room_file.as_deref() != Some(expected.as_path()) {
        editor.room_file = Some(expected);
    }
}

/// Renders the inline room name, damaged-file backup recovery button, and non-blocking
/// cross-room ambient-scene offer inside the Ambient workspace's first card.
pub(crate) fn show_room_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    sync_room_file(editor);
    show_room_name(ui, editor);
    show_backup_recovery(ui, editor);
    show_switch_offer(ui, editor);
}

fn show_room_name(ui: &mut egui::Ui, editor: &mut Editor) {
    let sid = editor.session_id;
    let current = room_id_for(&editor.project);
    let editing = rename_drafts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&sid)
        .cloned();
    if let Some(mut draft) = editing {
        ui.horizontal(|ui| {
            let lbl = ui.label("Room name");
            let resp = ui
                .add(egui::TextEdit::singleline(&mut draft).desired_width(140.0))
                .labelled_by(lbl.id);
            if !resp.has_focus() && ui.memory(|m| m.focused().is_none()) {
                resp.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if esc {
                rename_drafts()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&sid);
            } else if enter {
                let next = draft.trim().to_string();
                rename_drafts()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&sid);
                if !next.is_empty() && !editor.show_mode {
                    let room_dir = editor.room_file.as_deref().and_then(settings_dir_of);
                    let id_copy = next.clone();
                    editor.edit_named("Rename room", move |p| {
                        write_room_id(p, &id_copy);
                    });
                    if let Some(dir) = room_dir {
                        editor.room_file = Some(RoomAmbient::room_path_in(&dir, &next));
                    }
                }
            } else if resp.lost_focus() {
                rename_drafts()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&sid);
            } else {
                rename_drafts()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(sid, draft);
            }
        });
    } else if ui
        .add(egui::Button::new(RichText::new(format!("Room: {current}")).small()).frame(false))
        .on_hover_text("Click to rename this room. Enter keeps, Escape cancels.")
        .clicked()
        && !editor.show_mode
    {
        rename_drafts()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(sid, current);
    }
}

fn show_backup_recovery(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.show_mode || editor.room_note().is_none() {
        return;
    }
    let Some(file) = editor.room_file.clone() else {
        return;
    };
    let backup = last_good_path(&file);
    if ui.small_button("Use the last good one").clicked() {
        if let Some(saved) = RoomAmbient::load_from_path(&backup) {
            editor.edit_named("Use the last good room scene", move |p| {
                let _ = saved.apply_to(p);
            });
            editor.set_room_note(None);
            editor.status = "Restored the last good ambient scene for this room.".into();
        } else {
            editor.status = "No saved backup was found for this room.".into();
        }
    }
}

fn show_switch_offer(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.show_mode {
        return;
    }
    let Some(offer) = pending_offer(editor.session_id) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "Bring the {}'s ambient scene into this show?",
                offer.prev_room
            ))
            .small(),
        );
        if ui.small_button("Bring it").clicked() {
            editor.apply_room_merge(&offer.ambient);
            clear_offer(editor.session_id);
        }
        let leave = ui.small_button("Leave this show as it is");
        if leave.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            clear_offer(editor.session_id);
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::state::ambient::{Content, Put};
    use crate::editor::state::ambient_room::{
        migrate_legacy_file, read_room_id, write_room_id, DEFAULT_ROOM_ID,
    };
    use lumap_core::project::{demo_project, ClockFace, Project, SourceKind};

    fn put_clock(surface: &str, id: &str) -> Put {
        Put {
            id: id.into(),
            surface: surface.into(),
            content: Content::Kind(SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: Some(0.9),
            blend: None,
            hours: None,
            sound: None,
        }
    }

    #[test]
    fn attach_for_show_uses_default_room_for_legacy_show_and_migrates_once() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy = tmp.path().join("ambient-room.toml");
        let mut seed = Editor::new(demo_project(), None);
        seed.use_room_file(legacy.clone());
        let surf = seed.project.surfaces[0].id.clone();
        seed.ambient_put(put_clock(&surf, "legacy-clock")).unwrap();
        seed.ambient_settings(|a| a.enabled = true);
        seed.flush_disk_writer();
        let legacy_bytes = std::fs::read(&legacy).unwrap();

        let show = demo_project();
        assert_eq!(read_room_id(&show), None);
        let attached = attach_for_show_in(Editor::new(show, None), tmp.path());
        let default_file = RoomAmbient::room_path_in(tmp.path(), DEFAULT_ROOM_ID);
        assert_eq!(attached.room_file.as_deref(), Some(default_file.as_path()));
        assert_eq!(attached.project.ambient.pieces[0].id, "legacy-clock");
        assert_eq!(std::fs::read(&legacy).unwrap(), legacy_bytes);
        assert_eq!(migrate_legacy_file(tmp.path()).unwrap(), None);
    }

    #[test]
    fn editor_round_trip_bedroom_new_living_room_back_to_bedroom() {
        let tmp = tempfile::tempdir().unwrap();
        let bed_show = tmp.path().join("bedroom.lumap.toml");
        let mut bed_proj = demo_project();
        write_room_id(&mut bed_proj, "bedroom");
        let mut bed = attach_for_show_in(Editor::new(bed_proj, Some(bed_show.clone())), tmp.path());
        let surf = bed.project.surfaces[0].id.clone();
        bed.ambient_put(put_clock(&surf, "bed-clock")).unwrap();
        bed.ambient_settings(|a| a.enabled = true);
        bed.flush_disk_writer();
        bed.project.save(&bed_show).unwrap();

        let bed_file = RoomAmbient::room_path_in(tmp.path(), "bedroom");
        let bed_room_bytes = std::fs::read(&bed_file).unwrap();
        let bed_show_bytes = std::fs::read(&bed_show).unwrap();

        let mut liv_proj = Project::default();
        write_room_id(&mut liv_proj, "living-room");
        let mut liv = Editor::new(liv_proj, None);
        liv.adopt_services(&mut bed);
        liv.preserve_room_ambient_from(&bed);
        assert!(liv.project.ambient.pieces.is_empty());
        assert_eq!(
            liv.room_file.as_deref(),
            Some(RoomAmbient::room_path_in(tmp.path(), "living-room").as_path())
        );
        liv.edit(|p| {
            p.outputs.push(demo_project().outputs[0].clone());
            p.surfaces.push(demo_project().surfaces[0].clone());
        });
        liv.ambient_put(put_clock(&surf, "sofa-clock")).unwrap();
        liv.ambient_settings(|a| a.enabled = true);
        liv.flush_disk_writer();
        assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);

        let mut back = Editor::open(&bed_show).unwrap();
        back.adopt_services(&mut liv);
        back.preserve_room_ambient_from(&liv);
        back.flush_disk_writer();
        assert_eq!(back.room_file.as_deref(), Some(bed_file.as_path()));
        assert_eq!(back.project.ambient.pieces[0].id, "bed-clock");
        assert!(!back.dirty);
        assert_eq!(std::fs::read(&bed_file).unwrap(), bed_room_bytes);
        assert_eq!(std::fs::read(&bed_show).unwrap(), bed_show_bytes);
    }
}
