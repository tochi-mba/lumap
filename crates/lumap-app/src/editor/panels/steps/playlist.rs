//! Step 4 Show right-panel card for building and running a multi-show `Playlist`.

use super::super::super::playlist::PlaylistAction;
use super::super::{Actions, PanelState};
use super::controllers::card;
use super::music_menus::{setlist_show, RECORDING_OFF};
use crate::settings::RecordPolicy;
use eframe::egui::{self, RichText};
use lumap_core::playlist::PlaylistPhase;

/// The setlist's name, and saving and opening it as a `.lumap-setlist.toml` file.
fn setlist_row(
    ui: &mut egui::Ui,
    runner: &mut lumap_core::playlist::PlaylistRunner,
    last: &crate::editor::setlist::LastSetlist,
    active: bool,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(RichText::new("Setlist name").weak().small());
        ui.add(
            egui::TextEdit::singleline(&mut runner.playlist.name)
                .desired_width(140.0)
                .hint_text("Friday night"),
        )
        .labelled_by(label.id);
        if ui
            .add_enabled(
                !runner.playlist.entries.is_empty(),
                egui::Button::new("Save setlist"),
            )
            .on_hover_text("Save these shows in order as a .lumap-setlist.toml file")
            .on_disabled_hover_text("Add a show first")
            .clicked()
        {
            actions.playlist = Some(PlaylistAction::SaveSetlist);
        }
        if ui
            .add_enabled(!active, egui::Button::new("Open setlist"))
            .on_hover_text("Open a saved .lumap-setlist.toml in place of this playlist")
            .on_disabled_hover_text("Stop the playlist first")
            .clicked()
        {
            actions.playlist = Some(PlaylistAction::OpenSetlist);
        }
        open_last(ui, last, active, actions);
    });
}

/// "Open last setlist": greyed out with the reason when there is none, its file is gone or the
/// playlist runs. Shared with LIVE LOCK's Setlist section.
pub fn open_last(
    ui: &mut egui::Ui,
    last: &crate::editor::setlist::LastSetlist,
    active: bool,
    actions: &mut Actions,
) {
    let why = if active {
        Some("Stop the playlist first")
    } else {
        last.blocked()
    };
    if ui
        .add_enabled(
            why.is_none(),
            egui::Button::new(crate::editor::setlist::OPEN_LAST),
        )
        .on_hover_text(last.hover())
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        actions.playlist = Some(PlaylistAction::OpenLastSetlist);
    }
}

/// What taking a show out does, also while it is on.
pub(super) const REMOVE_HELP: &str = "Take this show off the setlist (its file stays where it \
                                      is). One that is on plays on to its end";

/// A small arrow that moves a show in the list, greyed out with the reason while it cannot.
fn move_button(ui: &mut egui::Ui, arrow: &str, help: &str, blocked: Option<&str>) -> bool {
    ui.add_enabled(blocked.is_none(), egui::Button::new(arrow).small())
        .on_hover_text(help)
        .on_disabled_hover_text(blocked.unwrap_or_default())
        .clicked()
}

/// Collapsible card in `ShowTab::Show` for running multiple shows in sequence.
#[allow(clippy::too_many_lines)]
pub fn playlist_card(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions) {
    let last = state.last_setlist.clone();
    let may_record = state.record_policy != RecordPolicy::Off;
    let runner = &mut state.playlist;
    let pill_text = match &runner.phase {
        PlaylistPhase::Idle => lumap_core::words::count(runner.playlist.entries.len(), "show"),
        PlaylistPhase::Countdown { index, remaining } => {
            format!("{} in {:.0}s", index + 1, remaining.ceil().max(0.0))
        }
        PlaylistPhase::Playing { index } => {
            format!("Playing {} / {}", index + 1, runner.playlist.entries.len())
        }
        PlaylistPhase::PlayingRemoved { .. } => "Playing, off the list".into(),
        PlaylistPhase::Gap {
            next_index,
            remaining,
        } => format!(
            "Next ({}) in {:.0}s",
            next_index + 1,
            remaining.ceil().max(0.0)
        ),
        PlaylistPhase::Finished => "Done".into(),
    };
    let active = runner.phase.is_active();
    card(ui, "Setlist", &pill_text, active, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("+ Current show")
                .on_hover_text("Append the currently open saved show to the playlist")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::AddCurrent);
            }
            if ui
                .button("+ Add show…")
                .on_hover_text("Pick another .lumap.toml project to play in sequence")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::AddFile);
            }
            if !runner.playlist.entries.is_empty()
                && !active
                && ui.button("Play from start").clicked()
            {
                actions.playlist = Some(PlaylistAction::PlayFrom(0));
            }
            if active {
                if ui.button("Skip next").clicked() {
                    actions.playlist = Some(PlaylistAction::SkipNext);
                }
                if crate::theme::danger_button(ui, "Stop playlist").clicked() {
                    actions.playlist = Some(PlaylistAction::Stop);
                }
            }
        });
        setlist_row(ui, runner, &last, active, actions);
        ui.checkbox(
            &mut runner.playlist.return_to_ambient,
            "Return to ambient at the end",
        );
        if runner.playlist.entries.is_empty() {
            ui.label(
                RichText::new("No shows in playlist yet. Add saved shows to play them in a row.")
                    .weak()
                    .small(),
            );
            return;
        }
        let len = runner.playlist.entries.len();
        for i in 0..len {
            ui.separator();
            let title = runner.playlist.entries[i].display_name();
            let (earlier, later) = (runner.move_blocked(i, false), runner.move_blocked(i, true));
            ui.horizontal(|ui| {
                let name = ui.add(
                    egui::Label::new(RichText::new(format!("{}. {title}", i + 1)).strong())
                        .sense(egui::Sense::click()),
                );
                name.context_menu(|ui| {
                    setlist_show(ui, runner, actions, i, may_record);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Remove")
                        .on_hover_text(REMOVE_HELP)
                        .clicked()
                    {
                        actions.playlist = Some(PlaylistAction::Remove(i));
                    }
                    if i + 1 < len && move_button(ui, "↓", "Move later", later) {
                        actions.playlist = Some(PlaylistAction::MoveDown(i));
                    }
                    if i > 0 && move_button(ui, "↑", "Move earlier", earlier) {
                        actions.playlist = Some(PlaylistAction::MoveUp(i));
                    }
                    if ui
                        .small_button("Play from here")
                        .on_hover_text("Resume the playlist starting from this show")
                        .clicked()
                    {
                        actions.playlist = Some(PlaylistAction::PlayFrom(i));
                    }
                });
            });
            let Some(entry) = runner.playlist.entries.get_mut(i) else {
                break;
            };
            ui.horizontal_wrapped(|ui| {
                let mut gap = entry.gap_seconds;
                let gap_lbl = ui.label(RichText::new("Pause between shows").weak().small());
                if ui
                    .add(
                        egui::DragValue::new(&mut gap)
                            .speed(0.5)
                            .range(0.0..=3600.0)
                            .suffix(" s"),
                    )
                    .labelled_by(gap_lbl.id)
                    .changed()
                {
                    entry.gap_seconds = gap;
                }
                let mut cd = entry.countdown_seconds;
                let cd_lbl = ui.label(RichText::new("Count down before each").weak().small());
                if ui
                    .add(
                        egui::DragValue::new(&mut cd)
                            .speed(0.5)
                            .range(0.0..=600.0)
                            .suffix(" s"),
                    )
                    .labelled_by(cd_lbl.id)
                    .changed()
                {
                    entry.countdown_seconds = cd;
                }
                ui.add_enabled(
                    may_record,
                    egui::Checkbox::new(&mut entry.record, "Record this show"),
                )
                .on_disabled_hover_text(RECORDING_OFF);
            });
        }
        if !may_record {
            ui.label(RichText::new(RECORDING_OFF).weak().small());
        }
    });
}
