//! The wall widget's inspector: its kind, style, words and colour, then what that kind needs
//! (the timer's minutes, a countdown's date, a folder or file, the look of an Audio scope, a
//! Habit grid's check-in) and the opt-in internet fetch.

use super::super::super::Editor;
use super::super::param_menu::{colour_menu, moved, param_menu, plain};
use super::super::{draft_area, draft_field, finish_drag, midi_learn_button, Actions, PanelState};
use super::ambient_widgets::{timer_controls, widget_text_hint};
use eframe::egui;
use lumap_core::midimap::MidiMode;
use lumap_core::params::ParamValue;
use lumap_core::project::{mode_label, SourceKind, WidgetConfig, WidgetKind};
use lumap_sources::widget::{
    advice, endings, habit, letters_left_out, todo_ordered, weather, WidgetTime, MAX_TODO_SHOWN,
};

#[path = "widget_date_picker.rs"]
mod date_picker;
#[cfg(test)]
pub use date_picker::{
    APPLY_DATE_LABEL, INCLUDE_TIME_LABEL, NEXT_MONTH_LABEL, PICK_DATE_LABEL, PREV_MONTH_LABEL,
};

/// Checkbox label for enabling gentle ending moments on Timer and Countdown widgets.
pub const CELEBRATE_LABEL: &str = "Celebrate at the end";

/// Checkbox label for automatically advancing to the next Timer block after `"Done"`.
pub const AUTO_NEXT_LABEL: &str = "Start the next one by itself";

/// Inline validation message shown beside a Countdown target date field when the typed value
/// is not a valid date.
pub const INVALID_DATE_MSG: &str = "That is not a date. Pick one, or type 2027-01-01.";

/// Button label for explicitly sharing the selected widget source onto another surface.
pub const SHARE_WIDGET_LABEL: &str = "Show this one here too";

/// Button label for undoing the most recent tick written to a file-backed to-do list.
pub const UNDO_FILE_TICK_LABEL: &str = "Undo last file tick";

fn clear_draft(draft: &mut Option<(String, String)>, key: &str) {
    if draft.as_ref().is_some_and(|(k, _)| k == key) {
        *draft = None;
    }
}

/// Live inspector controls for [`SourceKind::Widget`].
pub fn widget_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let SourceKind::Widget(cfg) = kind else {
        return;
    };
    ui.separator();
    surface_header_and_share(ui, editor, id, cfg);
    wall_notes(ui, editor, id, cfg);
    let mut next = cfg.clone();
    let mut discrete = false;
    let w = (ui.available_width() - 12.0).clamp(80.0, 190.0);
    let (mut changed, col_r) = widget_basic_fields(ui, id, &mut next, &mut discrete, state, w);
    if widget_kind_controls(ui, editor, id, &mut next, &mut discrete, state, actions, w) {
        changed = true;
    }
    if changed {
        apply_widget(editor, id, cfg, next, discrete);
    }
    if let Some(col_r) = &col_r {
        finish_drag(editor, col_r);
        colour_menu(col_r, editor, id);
    }
    super::ambient_inspectors::style_pack_tint_note(ui, editor);
    super::text_places_ui::offer(ui, editor, id, 36);
    super::ambient_inspectors::people_policy_controls(ui, editor, id, state);
}

fn widget_basic_fields(
    ui: &mut egui::Ui,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    w: f32,
) -> (bool, Option<egui::Response>) {
    use lumap_core::project::WidgetStyle;
    let mut changed = false;
    egui::ComboBox::from_label("Widget kind")
        .selected_text(next.kind.label())
        .show_ui(ui, |ui| {
            for k in WidgetKind::ALL {
                if ui.selectable_value(&mut next.kind, k, k.label()).changed() {
                    changed = true;
                    *discrete = true;
                }
            }
        });
    egui::ComboBox::from_label("Widget style")
        .selected_text(next.style.label())
        .show_ui(ui, |ui| {
            for s in WidgetStyle::ALL {
                if ui.selectable_value(&mut next.style, s, s.label()).changed() {
                    changed = true;
                    *discrete = true;
                }
            }
        });
    ui.horizontal(|ui| {
        let lbl = ui.label("Title");
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("widget-title:{id}"),
            &next.title,
            w,
            "No heading",
        );
        r.labelled_by(lbl.id);
        if let Some(t) = done {
            next.title = t;
            changed = true;
            *discrete = true;
        }
    });
    changed |= widget_text_field(ui, id, next, discrete, state, w);
    if ui
        .checkbox(&mut next.wide, "Wide widget layout")
        .on_hover_text(format!(
            "Draws the widget wide while no surface shows it. On a surface it always takes that \
             surface's shape. OSC: /source/{id}/wide"
        ))
        .changed()
    {
        changed = true;
        *discrete = true;
    }
    let col_r = if next.kind == WidgetKind::PhotoFrame {
        None
    } else {
        let r = ui
            .horizontal(|ui| {
                let lbl = ui.label("Accent colour");
                ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                    .labelled_by(lbl.id)
            })
            .inner;
        changed |= r.changed();
        Some(r)
    };
    (changed, col_r)
}

fn widget_text_field(
    ui: &mut egui::Ui,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    w: f32,
) -> bool {
    if matches!(
        next.kind,
        WidgetKind::MoonSun | WidgetKind::PhotoFrame | WidgetKind::SystemHud
    ) {
        return false;
    }
    let mut changed = false;
    let lbl = ui.label("Text");
    let (r, done) = draft_area(
        ui,
        &mut state.draft,
        &format!("widget-text:{id}"),
        &next.text,
        w + 40.0,
        widget_text_hint(next.kind),
    );
    r.labelled_by(lbl.id)
        .on_hover_text(format!("OSC: /source/{id}/text"));
    if let Some(t) = done {
        next.text = t;
        changed = true;
        *discrete = true;
    }
    let note = if !next.path.trim().is_empty()
        && matches!(
            next.kind,
            WidgetKind::TodoList | WidgetKind::DayAgenda | WidgetKind::KineticType
        ) {
        Some("File text overrides the Text box above.")
    } else if next.kind == WidgetKind::WeatherLocal && next.allow_internet {
        Some("Live weather overrides the Text box above.")
    } else {
        None
    };
    if let Some(msg) = note {
        ui.label(egui::RichText::new(msg).small().color(crate::theme::MUTED));
    }
    changed
}

/// Shows which surface(s) display this widget and offers an explicit menu to share the same
/// source onto another surface without duplicating silently.
fn surface_header_and_share(ui: &mut egui::Ui, editor: &mut Editor, id: &str, cfg: &WidgetConfig) {
    let shown_on: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source == id)
        .map(|s| s.id.clone())
        .collect();
    let others: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source != id)
        .map(|s| s.id.clone())
        .collect();
    if !shown_on.is_empty() {
        let header = format!("{} on {}", cfg.kind.label(), shown_on.join(", "));
        ui.label(egui::RichText::new(&header).strong().small())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &header));
    }
    if !others.is_empty() {
        let mut pick: Option<String> = None;
        ui.menu_button(SHARE_WIDGET_LABEL, |ui| {
            for sid in &others {
                if ui.button(sid).clicked() {
                    pick = Some(sid.clone());
                    ui.close();
                }
            }
        });
        if let Some(target_sid) = pick {
            if editor.edit_named(format!("Show {id} on {target_sid}"), |p| {
                p.put_on(&target_sid, id);
            }) {
                editor.status = format!("{id} shown on {target_sid}");
            }
        }
    }
}

/// One parsed non-empty line in a to-do widget's text.
struct TodoEntry {
    line_idx: usize,
    done: bool,
    body: String,
}

/// Parses every non-empty line of a to-do text, matching the wall widget's `[x]` / `[X]` /
/// `[ ]` / `- ` / `* ` rules.
fn parse_todo_entries(text: &str) -> Vec<TodoEntry> {
    text.lines()
        .enumerate()
        .filter_map(|(line_idx, raw)| {
            let s = raw.trim();
            let (done, body) =
                if let Some(rest) = s.strip_prefix("[x]").or_else(|| s.strip_prefix("[X]")) {
                    (true, rest.trim())
                } else if let Some(rest) = s
                    .strip_prefix("[ ]")
                    .or_else(|| s.strip_prefix("- "))
                    .or_else(|| s.strip_prefix("* "))
                {
                    (false, rest.trim())
                } else {
                    (false, s)
                };
            (!body.is_empty()).then(|| TodoEntry {
                line_idx,
                done,
                body: body.to_string(),
            })
        })
        .collect()
}

/// Replaces one line of `text` with `[x] <body>` or `[ ] <body>`, keeping all other lines intact.
fn toggle_todo_line(text: &str, target_line: usize, done: bool) -> String {
    let mark = if done { "[x]" } else { "[ ]" };
    let mut out = text
        .lines()
        .enumerate()
        .map(|(i, raw)| {
            if i != target_line {
                return raw.to_string();
            }
            let s = raw.trim();
            let body = s
                .strip_prefix("[x]")
                .or_else(|| s.strip_prefix("[X]"))
                .or_else(|| s.strip_prefix("[ ]"))
                .or_else(|| s.strip_prefix("- "))
                .or_else(|| s.strip_prefix("* "))
                .map_or(s, str::trim);
            format!("{mark} {body}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[derive(Clone)]
struct TodoFileCache {
    path_key: String,
    mtime: Option<std::time::SystemTime>,
    text: String,
}

#[derive(Clone)]
struct TodoFileUndo {
    path: std::path::PathBuf,
    previous: String,
    item: String,
}

/// Safely reads a local regular to-do file after checking consent and size limits.
fn read_local_todo_file(
    raw_path: &str,
    base_dir: &std::path::Path,
) -> Option<(std::path::PathBuf, Option<std::time::SystemTime>, String)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || !lumap_sources::local_path::is_local(trimmed) {
        return None;
    }
    if !lumap_sources::widget::files::check_widget_file(trimmed).can_read_contents() {
        return None;
    }
    let resolved = lumap_sources::resolve(trimmed, base_dir);
    let meta = std::fs::metadata(&resolved).ok()?;
    if !meta.is_file() || meta.len() > lumap_sources::widget::files::TEXT_CAP {
        return None;
    }
    let text = std::fs::read_to_string(&resolved).ok()?;
    Some((resolved, meta.modified().ok(), text))
}

/// Writes `text` to `path` via a sibling temp file, falling back to direct write if rename fails.
fn write_todo_file(path: &std::path::Path, text: &str) -> Result<(), String> {
    let file_name = path.file_name().map_or_else(
        || "todo.txt".to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let temp = path.with_file_name(format!("{file_name}.lumap-tmp"));
    if std::fs::write(&temp, text).is_ok() {
        if std::fs::rename(&temp, path).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(&temp);
    }
    std::fs::write(path, text).map_err(|e| format!("Could not save {}: {e}", path.display()))
}

fn load_cached_todo_file(
    ui: &mut egui::Ui,
    editor: &Editor,
    cache_id: egui::Id,
    trimmed: &str,
    mtime: Option<std::time::SystemTime>,
) -> Option<String> {
    let cached = ui.data(|d| d.get_temp::<TodoFileCache>(cache_id));
    if let Some(c) = cached {
        if c.path_key == trimmed && c.mtime == mtime {
            return Some(c.text);
        }
    }
    let (_, next_mtime, loaded) = read_local_todo_file(trimmed, &editor.base_dir())?;
    ui.data_mut(|d| {
        d.insert_temp(
            cache_id,
            TodoFileCache {
                path_key: trimmed.to_string(),
                mtime: next_mtime,
                text: loaded.clone(),
            },
        );
    });
    Some(loaded)
}

struct TodoFileTarget<'a> {
    cache_id: egui::Id,
    undo_id: egui::Id,
    resolved: &'a std::path::Path,
    trimmed: &'a str,
}

fn save_todo_file_toggle(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    target: &TodoFileTarget<'_>,
    previous: &str,
    entry: &TodoEntry,
    checked: bool,
) {
    let updated = toggle_todo_line(previous, entry.line_idx, checked);
    match write_todo_file(target.resolved, &updated) {
        Ok(()) => {
            let saved_mtime = std::fs::metadata(target.resolved)
                .ok()
                .and_then(|m| m.modified().ok());
            ui.data_mut(|d| {
                d.insert_temp(
                    target.undo_id,
                    TodoFileUndo {
                        path: target.resolved.to_path_buf(),
                        previous: previous.to_string(),
                        item: entry.body.clone(),
                    },
                );
                d.insert_temp(
                    target.cache_id,
                    TodoFileCache {
                        path_key: target.trimmed.to_string(),
                        mtime: saved_mtime,
                        text: updated,
                    },
                );
            });
            let verb = if checked { "Ticked" } else { "Unticked" };
            editor.status = format!("{verb} \"{}\"", entry.body);
        }
        Err(err) => editor.problem(err),
    }
}

fn todo_file_checkbox_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, raw_path: &str) {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || !lumap_sources::local_path::is_local(trimmed) {
        return;
    }
    if !lumap_sources::widget::files::check_widget_file(trimmed).can_read_contents() {
        return;
    }
    let resolved = lumap_sources::resolve(trimmed, &editor.base_dir());
    let mtime = std::fs::metadata(&resolved)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .and_then(|m| m.modified().ok());
    let target = TodoFileTarget {
        cache_id: ui.make_persistent_id(("widget-todo-file-cache", id)),
        undo_id: ui.make_persistent_id(("widget-todo-file-undo", id)),
        resolved: &resolved,
        trimmed,
    };
    let Some(text) = load_cached_todo_file(ui, editor, target.cache_id, trimmed, mtime) else {
        return;
    };
    for entry in parse_todo_entries(&text) {
        let mut checked = entry.done;
        if ui.checkbox(&mut checked, &entry.body).changed() {
            save_todo_file_toggle(ui, editor, &target, &text, &entry, checked);
            return;
        }
    }
    if let Some(undo) = ui
        .data(|d| d.get_temp::<TodoFileUndo>(target.undo_id))
        .filter(|u| u.path == resolved)
    {
        if ui.small_button(UNDO_FILE_TICK_LABEL).clicked() {
            match write_todo_file(&undo.path, &undo.previous) {
                Ok(()) => {
                    let saved_mtime = std::fs::metadata(&undo.path)
                        .ok()
                        .and_then(|m| m.modified().ok());
                    ui.data_mut(|d| {
                        d.remove::<TodoFileUndo>(target.undo_id);
                        d.insert_temp(
                            target.cache_id,
                            TodoFileCache {
                                path_key: trimmed.to_string(),
                                mtime: saved_mtime,
                                text: undo.previous,
                            },
                        );
                    });
                    editor.status = format!("Undid change to \"{}\"", undo.item);
                }
                Err(err) => editor.problem(err),
            }
        }
    }
}

fn todo_checkbox_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
) -> bool {
    if next.kind != WidgetKind::TodoList {
        return false;
    }
    if !next.path.trim().is_empty() {
        todo_file_checkbox_controls(ui, editor, id, &next.path);
        return false;
    }
    if next.text.trim().is_empty() {
        return false;
    }
    let entries = parse_todo_entries(&next.text);
    if entries.is_empty() {
        return false;
    }
    let mut changed = false;
    for entry in entries {
        let mut checked = entry.done;
        if ui.checkbox(&mut checked, &entry.body).changed() {
            next.text = toggle_todo_line(&next.text, entry.line_idx, checked);
            clear_draft(&mut state.draft, &format!("widget-text:{id}"));
            changed = true;
            *discrete = true;
        }
    }
    changed
}

fn todo_status_line(cfg: &WidgetConfig) -> Option<String> {
    if cfg.kind != WidgetKind::TodoList {
        return None;
    }
    let file = lumap_sources::widget::files::todo_text(&cfg.path);
    let list = todo_ordered(file.as_deref().unwrap_or(&cfg.text), MAX_TODO_SHOWN);
    (list.total > MAX_TODO_SHOWN).then(|| {
        format!(
            "Showing {MAX_TODO_SHOWN} of {}: {} still to do.",
            list.total, list.open_count
        )
    })
}

/// What the wall does not say: what to do for a widget with nothing to show yet, to-do count
/// guidance, the letters its font does not have, and the surfaces it is stretched on.
fn wall_notes(ui: &mut egui::Ui, editor: &Editor, id: &str, cfg: &WidgetConfig) {
    // Countdown shows its own inline validation copy directly beside Target date.
    if cfg.kind != WidgetKind::Countdown {
        if let Some(said) = advice(cfg) {
            ui.label(&said)
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        }
    }
    if let Some(line) = todo_status_line(cfg) {
        ui.label(&line)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &line));
    }
    if let Some(notice) =
        lumap_sources::widget::layout::missing_letters_notice(&letters_left_out(cfg))
    {
        ui.label(&notice)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &notice));
    }
    let stretched = lumap_sources::stretched_on(&editor.project, id);
    if !stretched.is_empty() {
        let msg = format!(
            "Drawn for its largest surface, so it looks stretched on {}. Give that surface a \
             widget of its own.",
            stretched.join(", ")
        );
        ui.label(&msg)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &msg));
    }
}

#[allow(clippy::too_many_arguments)]
/// Applies the widget panel's `next` over `cfg`: every field but the fetch box as any edit; the
/// Allow internet fetch box alone, when ticked, is a consent control.
fn apply_widget(
    editor: &mut Editor,
    id: &str,
    cfg: &WidgetConfig,
    mut next: WidgetConfig,
    discrete: bool,
) {
    let fetch = next.allow_internet && !cfg.allow_internet;
    next.allow_internet = cfg.allow_internet;
    editor.edit_source_live(id, discrete, |k| *k = SourceKind::Widget(next));
    if fetch {
        editor.by_consent_control(|e| {
            e.edit_source_live(id, true, |k| {
                if let SourceKind::Widget(w) = k {
                    w.allow_internet = true;
                }
            })
        });
    }
}

fn widget_kind_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    actions: &mut Actions,
    w: f32,
) -> bool {
    let mut changed = room_controls(ui, editor, id, next, discrete);
    if next.kind == WidgetKind::TimerPomodoro {
        let mut mins = next.minutes as f32;
        let r = ui
            .horizontal(|ui| {
                let r = ui.add(egui::Slider::new(&mut mins, 1.0..=90.0).text("Minutes"));
                midi_learn_button(
                    ui,
                    editor,
                    &format!("/source/{id}/minutes"),
                    MidiMode::Fader,
                );
                r
            })
            .inner;
        param_menu(
            &r,
            editor,
            &format!("/source/{id}/minutes"),
            Some((1.0, 90.0)),
            plain,
        );
        if moved(&r) {
            next.minutes = mins.round().max(1.0) as u32;
            changed = true;
        }
        finish_drag(editor, &r);
        let mut celebrate = endings::celebrate_enabled(next);
        if ui
            .checkbox(&mut celebrate, CELEBRATE_LABEL)
            .on_hover_text("Shows a soft closing ring and Done when the timer reaches zero.")
            .changed()
        {
            endings::set_celebrate(next, celebrate);
            changed = true;
            *discrete = true;
        }
        let mut auto_next = endings::auto_next_enabled(next);
        if ui
            .checkbox(&mut auto_next, AUTO_NEXT_LABEL)
            .on_hover_text(
                "Starts the next Pomodoro block automatically after Done. Plain timers always stop at zero.",
            )
            .changed()
        {
            endings::set_auto_next(next, auto_next);
            changed = true;
            *discrete = true;
        }
        changed |= timer_controls(ui, editor, id, next, discrete);
    } else if next.kind == WidgetKind::Countdown {
        changed |= countdown_date_controls(ui, id, next, discrete, state, w);
    } else if matches!(
        next.kind,
        WidgetKind::PhotoFrame
            | WidgetKind::TodoList
            | WidgetKind::DayAgenda
            | WidgetKind::KineticType
    ) {
        if next.kind == WidgetKind::TodoList {
            changed |= todo_checkbox_controls(ui, editor, id, next, discrete, state);
        }
        changed |= path_widget_controls(ui, editor, id, next, discrete, state, actions, w);
    }
    changed |= internet_controls(ui, editor, id, next, discrete, state, w);
    changed
}

fn countdown_date_controls(
    ui: &mut egui::Ui,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    w: f32,
) -> bool {
    let mut changed = false;
    let key = format!("widget-date:{id}");
    ui.horizontal(|ui| {
        let lbl = ui.label("Target date");
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &key,
            &next.target_date,
            w,
            "2027-06-19, 2027-06-19 18:30 or New Year",
        );
        r.labelled_by(lbl.id);
        if let Some(d) = done {
            next.target_date = d;
            changed = true;
            *discrete = true;
        }
    });
    changed |= date_picker::pick_date_button(ui, id, &key, next, discrete, state);
    if !next.target_date.trim().is_empty()
        && lumap_sources::widget::countdown(&next.target_date, 0, 0).is_none()
    {
        ui.label(
            egui::RichText::new(INVALID_DATE_MSG)
                .small()
                .color(crate::theme::WARNING),
        )
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, INVALID_DATE_MSG));
    }
    let mut celebrate = endings::celebrate_enabled(next);
    if ui
        .checkbox(&mut celebrate, CELEBRATE_LABEL)
        .on_hover_text("Shows a soft closing celebration when the date arrives, then counts up.")
        .changed()
    {
        endings::set_celebrate(next, celebrate);
        changed = true;
        *discrete = true;
    }
    changed
}

#[allow(clippy::too_many_arguments)]
fn path_widget_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    actions: &mut Actions,
    w: f32,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let lbl = ui.label("Local folder / file");
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("widget-path:{id}"),
            &next.path,
            (w - 56.0).max(56.0),
            "Path to folder or file",
        );
        r.labelled_by(lbl.id);
        if let Some(p) = done {
            next.path = p;
            changed = true;
            *discrete = true;
        }
        if ui.small_button("Browse...").clicked() {
            actions.browse_widget_path =
                Some((id.to_string(), next.kind == WidgetKind::PhotoFrame));
        }
    });
    if next.kind == WidgetKind::PhotoFrame {
        let mut secs = next.photo_seconds;
        let r = ui
            .add(egui::Slider::new(&mut secs, 2.0..=120.0).text("Seconds per photo"))
            .on_hover_text(format!(
                "How long each photo stays before the next fades in. OSC: \
                 /source/{id}/photo_seconds"
            ));
        param_menu(
            &r,
            editor,
            &format!("/source/{id}/photo_seconds"),
            Some((2.0, 120.0)),
            plain,
        );
        if moved(&r) {
            next.photo_seconds = secs;
            changed = true;
        }
        finish_drag(editor, &r);
    }
    changed
}

/// The opt-in internet fetch and, for the weather, the place it is fetched for.
fn internet_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    w: f32,
) -> bool {
    let mut changed = false;
    if next.kind.supports_internet()
        && ui
            .checkbox(&mut next.allow_internet, "Allow internet fetch (opt-in)")
            .on_hover_text(
                "Fetches the weather for the place below every half hour from the free \
                 Open-Meteo service. The place's name goes to its geocoding service once; after \
                 that only the coordinates it answered with (three decimals) go to its forecast \
                 service.",
            )
            .changed()
    {
        changed = true;
        *discrete = true;
    }
    if next.kind == WidgetKind::WeatherLocal && next.allow_internet {
        ui.horizontal(|ui| {
            let lbl = ui.label("Weather place");
            let (r, done) = draft_field(
                ui,
                &mut state.draft,
                &format!("widget-place:{id}"),
                &next.place,
                w,
                "Town or city",
            );
            r.labelled_by(lbl.id);
            if let Some(p) = done {
                next.place = p;
                changed = true;
                *discrete = true;
            }
        });
        weather_trouble(ui, editor, &next.place);
    }
    changed
}

/// Why the wall has no new forecast for `place`, what it shows meanwhile, and a button to ask
/// again now. Nothing while all is well.
fn weather_trouble(ui: &mut egui::Ui, editor: &Editor, place: &str) {
    let Some(says) = editor.weather_says(place) else {
        return;
    };
    ui.label(
        egui::RichText::new(&says)
            .small()
            .color(crate::theme::WARNING),
    )
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &says));
    if ui
        .small_button("Ask for the weather now")
        .on_hover_text("Asks the weather service again at once, if the widget is on the wall.")
        .clicked()
    {
        weather::try_now(place);
    }
}

/// What every widget shares beyond its words: the look of a kind that has several, and the
/// brightness cap; and a Habit grid's check-in for today.
fn room_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
) -> bool {
    let mut changed = false;
    let modes = next.kind.modes();
    if !modes.is_empty() {
        egui::ComboBox::from_label("Widget mode")
            .selected_text(mode_label(next.mode_name()))
            .show_ui(ui, |ui| {
                for m in modes {
                    let on = next.mode_name() == *m;
                    if ui.selectable_label(on, mode_label(m)).clicked() && !on {
                        next.mode = (*m).to_string();
                        changed = true;
                        *discrete = true;
                    }
                }
            })
            .response
            .on_hover_text(format!("OSC: /source/{id}/mode"));
    }
    let mut peak = next.peak;
    let r = ui
        .add(egui::Slider::new(&mut peak, 0.05..=1.0).text("Widget brightness cap"))
        .on_hover_text(format!(
            "The brightest the widget is ever drawn, for a dark room or an OLED-black wall. \
             OSC: /source/{id}/peak"
        ));
    param_menu(
        &r,
        editor,
        &format!("/source/{id}/peak"),
        Some((0.05, 1.0)),
        plain,
    );
    if moved(&r) {
        next.peak = peak;
        changed = true;
    }
    finish_drag(editor, &r);
    if next.kind == WidgetKind::HabitGrid {
        changed |= habit_controls(ui, id, next, discrete);
    }
    changed
}

/// The Habit grid's streak and the button that checks today in, or takes it back.
fn habit_controls(
    ui: &mut egui::Ui,
    id: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
) -> bool {
    let time = WidgetTime::now(0.0, 0.0);
    let today = habit::today(&time);
    let s = habit::streaks(&habit::days(&next.checkins), habit::local_day(&time));
    let streak_line = format!(
        "Streak {} days, best {}, {} in all",
        s.current, s.best, s.total
    );
    ui.label(&streak_line)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &streak_line));
    let (label, value) = if s.today {
        ("Undo today's check-in", format!("-{today}"))
    } else {
        ("Check in today", today)
    };
    let clicked = ui
        .button(label)
        .on_hover_text(format!(
            "Also POST /api/widget/habit from a phone shortcut. OSC: /source/{id}/checkin"
        ))
        .clicked();
    if clicked && next.apply(&["checkin"], &ParamValue::Text(value)) == Some(true) {
        *discrete = true;
        return true;
    }
    false
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "test assertions")]
mod tests {
    use super::*;

    #[test]
    fn todo_status_line_reports_shown_total_and_open_counts() {
        let mut cfg = WidgetConfig::preset(WidgetKind::TodoList);
        cfg.text = (1..=6)
            .map(|i| format!("[x] Done {i}"))
            .chain((1..=34).map(|i| format!("[ ] Open {i}")))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            todo_status_line(&cfg).as_deref(),
            Some("Showing 6 of 40: 34 still to do.")
        );

        cfg.text = (1..=6)
            .map(|i| format!("[ ] Open {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(todo_status_line(&cfg), None);

        let note = WidgetConfig::preset(WidgetKind::MessageBoard);
        assert_eq!(todo_status_line(&note), None);
    }

    #[test]
    fn todo_toggle_updates_only_target_line() {
        let text = "[x] First\n- Second\n* Third\n";
        let toggled = toggle_todo_line(text, 1, true);
        assert_eq!(toggled, "[x] First\n[x] Second\n* Third\n");
        let untoggled = toggle_todo_line(&toggled, 0, false);
        assert_eq!(untoggled, "[ ] First\n[x] Second\n* Third\n");
    }

    #[test]
    fn todo_file_read_and_write_round_trip_and_refuse_missing() {
        let dir =
            std::env::temp_dir().join(format!("lumap-todo-inspector-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("tasks.txt");
        let initial = "[ ] Buy milk\n[x] Feed cat\n";
        write_todo_file(&file, initial).expect("write initial todo file");
        let (resolved, _, loaded) =
            read_local_todo_file(&file.to_string_lossy(), &dir).expect("read local todo file");
        assert_eq!(resolved, file);
        assert_eq!(loaded, initial);

        let updated = toggle_todo_line(&loaded, 0, true);
        write_todo_file(&file, &updated).expect("write updated todo file");
        let (_, _, after) =
            read_local_todo_file(&file.to_string_lossy(), &dir).expect("re-read todo file");
        assert_eq!(after, "[x] Buy milk\n[x] Feed cat\n");

        assert!(read_local_todo_file("", &dir).is_none());
        assert!(read_local_todo_file("\\\\server\\share\\todo.txt", &dir).is_none());
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&dir);
    }
}
