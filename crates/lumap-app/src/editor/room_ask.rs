//! "Is this still `<Room>`?" confirmation card, known-room listing, camera-missing copy, and
//! room-grouped recent shows for the welcome page.

use super::state::ambient_room::{
    read_room_id, room_id_for, sanitize_room_id, write_room_id, RoomAmbient,
};
use super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::project::Project;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Why lumap is unsure the current computer is still in the show's room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomWhy {
    /// Connected displays do not match the ones remembered for this room.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "room-changed prompt awaiting display/move trigger wiring"
        )
    )]
    DisplaysChanged,
    /// The camera moved-check stayed unsure across consecutive comparisons.
    DifferentWall,
}

/// Interactive step inside the room-confirmation card.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Ask,
    NewName {
        draft: String,
        error: Option<String>,
    },
    PickKnown,
    Done {
        message: String,
        offer_scan: bool,
    },
}

/// Per-session state of the room-confirmation card.
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    room_id: String,
    why: RoomWhy,
    step: Step,
    /// Deferred by Esc: show compact `"Room not confirmed"` + `"Answer now"` line.
    deferred: bool,
    /// Confirmed or answered once this session: do not re-ask automatically.
    settled: bool,
    /// Remembered display signature that triggered this prompt (prevents re-raising every frame).
    seen_displays: Vec<String>,
}

fn states() -> &'static Mutex<HashMap<u64, State>> {
    static MAP: OnceLock<Mutex<HashMap<u64, State>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(test)]
pub(crate) fn clear_session(session_id: u64) {
    states()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&session_id);
}

/// Human-readable room label from a stored room id (never invents a room name for `default`).
#[must_use]
pub fn display_room_name(room_id: &str) -> String {
    let clean = sanitize_room_id(room_id);
    if clean == "default" {
        return "Default room".to_string();
    }
    let spaced = clean.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => "Default room".to_string(),
    }
}

/// Plain-English camera message when the show's saved camera is not plugged into this room.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "room-changed prompt awaiting display/move trigger wiring"
    )
)]
#[must_use]
pub fn missing_camera_message(wanted_camera: &str) -> String {
    format!("The camera this show used ({wanted_camera}) is not here. Choose the one in this room.")
}

/// Known room ids under `settings_dir/rooms/` plus `current`, sorted alphabetically.
#[must_use]
pub fn known_rooms_in(settings_dir: &Path, current: &str) -> Vec<String> {
    let mut ids = vec![sanitize_room_id(current)];
    if let Ok(entries) = std::fs::read_dir(settings_dir.join("rooms")) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    let clean = sanitize_room_id(name);
                    if !ids.contains(&clean) {
                        ids.push(clean);
                    }
                }
            }
        }
    }
    ids.sort();
    ids
}

/// Raises the room confirmation card at most once for a display mismatch or different wall.
/// Never raises during a live show or recording.
pub(crate) fn maybe_ask(
    session_id: u64,
    room_id: &str,
    why: RoomWhy,
    current_displays: &[String],
    busy: bool,
) -> bool {
    if busy {
        return false;
    }
    let mut map = states().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(st) = map.get(&session_id) {
        if st.settled || st.seen_displays == current_displays {
            return false;
        }
    }
    map.insert(
        session_id,
        State {
            room_id: sanitize_room_id(room_id),
            why,
            step: Step::Ask,
            deferred: false,
            settled: false,
            seen_displays: current_displays.to_vec(),
        },
    );
    true
}

/// True when `session_id` currently has an active (unsettled) room confirmation card or reminder.
#[cfg(test)]
pub(crate) fn is_asked(session_id: u64) -> bool {
    states()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&session_id)
        .is_some_and(|st| !st.settled)
}

/// Connects `moved::Watch::wall_looks_different()` to the room confirmation card.
#[allow(
    dead_code,
    reason = "room-changed prompt awaiting display/move trigger wiring"
)]
pub(crate) fn note_moved_unsure(
    editor: &Editor,
    watch: &super::moved::Watch,
    current_displays: &[String],
) -> bool {
    if !watch.wall_looks_different() {
        return false;
    }
    maybe_ask(
        editor.session_id,
        &room_id_for(&editor.project),
        RoomWhy::DifferentWall,
        current_displays,
        editor.show_mode || editor.recording,
    )
}

/// Shows any 7-day-ahead warnings for unsaved shows' scans on the start page and marks each
/// shown folder warned so deletion can proceed after 30 days.
pub(crate) fn unsaved_warnings_card(
    ui: &mut egui::Ui,
    warnings: &[lumap_session::scan::home::UnsavedWarning],
    actions: &mut super::panels::Actions,
) {
    if warnings.is_empty() {
        return;
    }
    crate::theme::card_frame().show(ui, |ui| {
        crate::theme::section_header(ui, "Unsaved scans");
        for w in warnings {
            lumap_session::scan::home::mark_unsaved_warned(&w.folder);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&w.message)
                        .small()
                        .color(crate::theme::WARNING),
                );
                if ui.small_button("Open it").clicked() {
                    actions.open = true;
                }
            });
        }
    });
    ui.add_space(16.0);
}

/// Groups recent show paths under room headings: the active room first, other rooms
/// alphabetically, and shows with no `room = "<id>"` last under `"No room yet"`.
#[must_use]
pub fn group_recent_by_room(
    paths: &[PathBuf],
    current_room: Option<&str>,
) -> Vec<(String, Vec<PathBuf>)> {
    let mut named: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    let mut none: Vec<PathBuf> = Vec::new();
    for path in paths {
        let id = std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str::<Project>(&raw).ok())
            .and_then(|p| read_room_id(&p));
        match id {
            Some(room_id) => named.entry(room_id).or_default().push(path.clone()),
            None => none.push(path.clone()),
        }
    }
    let mut out = Vec::new();
    if let Some(cur) = current_room.map(sanitize_room_id) {
        if let Some(list) = named.remove(&cur) {
            out.push((display_room_name(&cur), list));
        }
    }
    for (id, list) in named {
        out.push((display_room_name(&id), list));
    }
    if !none.is_empty() {
        out.push(("No room yet".to_string(), none));
    }
    out
}

/// Renders the room confirmation card (editor window only, never during a live show or scan).
pub(crate) fn show(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.show_mode || editor.recording {
        return;
    }
    let sid = editor.session_id;
    let Some(mut st) = states()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&sid)
        .cloned()
    else {
        return;
    };
    if st.settled {
        if let Step::Done {
            message,
            offer_scan,
        } = &st.step
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(message).small());
                if *offer_scan && ui.small_button("Scan this projector").clicked() {
                    editor.status = "Open Rig and press Scan to scan this projector.".into();
                }
            });
        }
        return;
    }
    if st.deferred {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Room not confirmed")
                    .small()
                    .color(crate::theme::WARNING),
            );
            if ui.small_button("Answer now").clicked() {
                st.deferred = false;
                st.step = Step::Ask;
                states()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(sid, st);
            }
        });
        return;
    }
    let label = display_room_name(&st.room_id);
    let reason = match st.why {
        RoomWhy::DisplaysChanged => {
            format!("The screens plugged in are not the ones lumap knows for {label}.")
        }
        RoomWhy::DifferentWall => "The camera sees a different wall.".to_string(),
    };
    let settings_dir = RoomAmbient::settings_dir();
    let known = known_rooms_in(&settings_dir, &room_id_for(&editor.project));
    let mut keep: Option<State> = Some(st.clone());
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.deferred = true;
        states()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(sid, st);
        return;
    }
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(RichText::new(format!("Is this still {label}?")).strong());
        ui.label(RichText::new(reason).small().color(crate::theme::MUTED));
        match &mut st.step {
            Step::Ask => {
                keep = Some(show_ask_buttons(ui, editor, &st, &label));
            }
            Step::NewName { .. } => {
                keep = Some(show_new_name(
                    ui,
                    editor,
                    &mut st,
                    &label,
                    &known,
                    &settings_dir,
                ));
            }
            Step::PickKnown => {
                keep = Some(show_pick_known(ui, editor, &st, &known, &settings_dir));
            }
            Step::Done { .. } => {}
        }
    });
    let mut map = states().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(next) = keep {
        map.insert(sid, next);
    } else {
        map.remove(&sid);
    }
}

fn show_ask_buttons(ui: &mut egui::Ui, editor: &mut Editor, st: &State, label: &str) -> State {
    let mut next = st.clone();
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.horizontal_wrapped(|ui| {
        let yes_label = format!("Yes, this is {label}");
        let yes = crate::theme::primary_button(ui, &yes_label);
        if crate::theme::named(yes, &yes_label).clicked() || enter {
            next.settled = true;
            next.step = Step::Ask;
            editor.status = format!("Confirmed room: {label}.");
        }
        let new_btn = ui.button("A new room");
        if crate::theme::named(new_btn, "A new room").clicked() {
            next.step = Step::NewName {
                draft: String::new(),
                error: None,
            };
        }
        let known_btn = ui.button("Another room I have used");
        if crate::theme::named(known_btn, "Another room I have used").clicked() {
            next.step = Step::PickKnown;
        }
    });
    next
}

fn show_new_name(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    st: &mut State,
    old_label: &str,
    known: &[String],
    settings_dir: &Path,
) -> State {
    let Step::NewName { draft, error } = &mut st.step else {
        return st.clone();
    };
    let lbl = ui.label("What do you call this room?");
    let resp = ui
        .add(egui::TextEdit::singleline(draft).desired_width(200.0))
        .labelled_by(lbl.id);
    if let Some(err) = error.as_deref() {
        ui.label(RichText::new(err).small().color(crate::theme::WARNING));
    }
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && resp.has_focus();
    let submit = ui.button("Use this name").clicked() || enter;
    if submit {
        let raw = draft.trim().to_string();
        if raw.is_empty() {
            *error = Some("Give the room a name, for example Living room".to_string());
        } else {
            let id = sanitize_room_id(&raw);
            if known.contains(&id) {
                *error = Some("There is already a room called that. Use it?".to_string());
            } else {
                let new_label = display_room_name(&id);
                let id_copy = id.clone();
                editor.edit_named(format!("Switch to {new_label}"), move |p| {
                    write_room_id(p, &id_copy);
                });
                editor.room_file = Some(RoomAmbient::room_path_in(settings_dir, &id));
                let message = format!("{new_label} starts empty. {old_label} keeps its scene.");
                editor.status.clone_from(&message);
                st.settled = true;
                st.step = Step::Done {
                    message,
                    offer_scan: true,
                };
            }
        }
    }
    st.clone()
}

fn show_pick_known(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    st: &State,
    known: &[String],
    settings_dir: &Path,
) -> State {
    let mut next = st.clone();
    ui.horizontal_wrapped(|ui| {
        for id in known {
            let name = display_room_name(id);
            let btn = ui.button(&name);
            if crate::theme::named(btn, &format!("Use room {name}")).clicked() {
                let id_copy = id.clone();
                editor.edit_named(format!("Switch to {name}"), move |p| {
                    write_room_id(p, &id_copy);
                });
                editor.room_file = Some(RoomAmbient::room_path_in(settings_dir, id));
                let message = format!("This show is in {name}.");
                editor.status.clone_from(&message);
                next.settled = true;
                next.step = Step::Done {
                    message,
                    offer_scan: false,
                };
                break;
            }
        }
    });
    next
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "room_ask_tests.rs"]
mod tests;
