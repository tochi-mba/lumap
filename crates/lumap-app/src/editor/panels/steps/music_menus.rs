//! Right-click menus on Perform's Show deck: a song of the music, a show of the setlist and the
//! last recording. They are shortcuts to what the cards already do, so their items are named
//! apart from the buttons that can be on screen with them.

use super::super::super::playlist::PlaylistAction;
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::playlist::PlaylistRunner;
use std::path::Path;

/// Plays the music from the start of this song.
pub const PLAY_FROM: &str = "Play from this song";
/// Halves the song's tempo, as the Beat & energy card's x0.5 does.
pub const HALVE: &str = "Halve its tempo";
/// Doubles it.
pub const DOUBLE: &str = "Double its tempo";
/// Listens to this song alone afresh and makes the show again, the other songs as kept.
pub const LISTEN_ONE: &str = "Listen to this song again";
/// Listens to every song afresh and makes the show from them, as "Listen again" does.
pub const LISTEN: &str = "Listen to the songs again";
/// Makes the show again to the music, as "Make the show again" does.
pub const REBUILD: &str = "Rebuild the cues to the music";
/// Makes only this song's made cues again; the other songs' cues and your own stay.
pub const REBUILD_SONG: &str = "Rebuild cues on this track";
/// Moves the song up, as "Move song up" does.
pub const SONG_UP: &str = "Move this song up";
/// Moves it down.
pub const SONG_DOWN: &str = "Move this song down";
/// Takes the song off the music, as "Remove song" does.
pub const REMOVE_SONG: &str = "Take this song off";

/// Plays the setlist from this show, as "Play from here" does.
pub const PLAY_SETLIST: &str = "Play the setlist from this show";
/// Moves the show earlier in the setlist.
pub const SHOW_EARLIER: &str = "Move this show earlier";
/// Moves it later.
pub const SHOW_LATER: &str = "Move this show later";
/// Records the show when it plays, as "Record this show" does.
pub const RECORD_IT: &str = "Record it when it plays";
/// Why a show in the setlist cannot be ticked to be recorded.
pub const RECORDING_OFF: &str = "Record by itself, on the Recording card, is set to Never.";
/// Takes the show off the setlist, as "Remove" does.
pub const REMOVE_SHOW: &str = "Take it off the setlist";

/// Opens the folder of the last take.
pub const SHOW_TAKE: &str = "Show this take in its folder";
/// Copies the take's path.
pub const COPY_TAKE: &str = "Copy this take's path";
/// Asks, then deletes the take's films from the disk.
pub const DELETE_TAKE: &str = "Delete this take";

/// Why the editor will not change the music now, or `None` when it will.
fn locked(editor: &Editor) -> Option<&'static str> {
    if editor.show_mode {
        Some("The show is locked live: unlock it to change the music.")
    } else if editor.maker.busy() {
        Some("Listening to the music and building cues...")
    } else {
        None
    }
}

/// How long a show made from here runs: as the show maker card would make it.
fn show_seconds(editor: &Editor, state: &PanelState) -> f64 {
    let music = &editor.project.soundtrack;
    if music.is_empty() || !state.show_to_music {
        state.show_minutes * 60.0
    } else {
        music.total_seconds()
    }
}

/// Right-click on song `i` of the music.
pub fn song(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, i: usize) {
    let count = editor.project.soundtrack.tracks.len();
    if i >= count {
        ui.label("This song is gone.");
        return;
    }
    let start = editor
        .project
        .soundtrack
        .segments()
        .iter()
        .find(|s| s.track == i)
        .map(|s| s.start);
    if ui
        .add_enabled(start.is_some(), egui::Button::new(PLAY_FROM))
        .on_hover_text("Hear the music from the start of this song, without the cues")
        .on_disabled_hover_text("The music is cut short before this song plays.")
        .clicked()
    {
        if let Some(at) = start {
            editor.play_music_from(at, editor.sources.time());
        }
        ui.close();
    }
    ui.separator();
    let why = locked(editor);
    let heard = editor.song_beat(i).is_some();
    let tempo_why =
        why.or((!heard).then_some("Make the show first: lumap hears the song's tempo then."));
    for (label, factor) in [(HALVE, 0.5), (DOUBLE, 2.0)] {
        if ui
            .add_enabled(tempo_why.is_none(), egui::Button::new(label))
            .on_hover_text("When the show maker heard it twice too fast or too slow")
            .on_disabled_hover_text(tempo_why.unwrap_or_default())
            .clicked()
        {
            editor.scale_bpm(i, factor);
            ui.close();
        }
    }
    let seconds = show_seconds(editor, state);
    if ui
        .add_enabled(why.is_none(), egui::Button::new(LISTEN_ONE))
        .on_hover_text(
            "Hear only this song afresh (tempo, bars, loud passages) and make the show again; \
             the other songs keep what was heard in them",
        )
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        editor.listen_to_song(i, seconds);
        ui.close();
    }
    if ui
        .add_enabled(why.is_none(), egui::Button::new(LISTEN))
        .on_hover_text("Hear every song afresh (tempo, bars, loud passages) and make the show")
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        editor.listen_and_make(seconds);
        ui.close();
    }
    let rebuild_why = why.or(editor
        .project
        .surfaces
        .is_empty()
        .then_some("Map a surface first: the show's looks go on the surfaces."));
    if ui
        .add_enabled(rebuild_why.is_none(), egui::Button::new(REBUILD))
        .on_hover_text("Make the show again from every song, in one undo step; your cues stay")
        .on_disabled_hover_text(rebuild_why.unwrap_or_default())
        .clicked()
    {
        editor.make_show(seconds);
        ui.close();
    }
    let song_why = editor.rebuild_song_blocked(i);
    if ui
        .add_enabled(song_why.is_none(), egui::Button::new(REBUILD_SONG))
        .on_hover_text(
            "Make only this song's cues again, to what was heard in it now, in one undo step; \
             the other songs' cues and your own stay as they are",
        )
        .on_disabled_hover_text(song_why.unwrap_or_default())
        .clicked()
    {
        editor.rebuild_song_cues(i, seconds);
        ui.close();
    }
    ui.separator();
    song_order(ui, editor, state, i, count, why);
}

/// The song menu's move and remove items.
fn song_order(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    i: usize,
    count: usize,
    why: Option<&'static str>,
) {
    let up_why = why.or((i == 0).then_some("It is the first song already."));
    if ui
        .add_enabled(up_why.is_none(), egui::Button::new(SONG_UP))
        .on_disabled_hover_text(up_why.unwrap_or_default())
        .clicked()
    {
        if editor.move_song(i, -1) {
            state.song = Some(i - 1);
        }
        ui.close();
    }
    let down_why = why.or((i + 1 >= count).then_some("It is the last song already."));
    if ui
        .add_enabled(down_why.is_none(), egui::Button::new(SONG_DOWN))
        .on_disabled_hover_text(down_why.unwrap_or_default())
        .clicked()
    {
        if editor.move_song(i, 1) {
            state.song = Some(i + 1);
        }
        ui.close();
    }
    if ui
        .add_enabled(
            why.is_none(),
            egui::Button::new(RichText::new(REMOVE_SONG).color(crate::theme::LIVE)),
        )
        .on_hover_text("Take it off the music (undo brings it back)")
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        if editor.remove_song(i) {
            state.song = None;
        }
        ui.close();
    }
}

/// Right-click on show `i` of the setlist.
pub fn setlist_show(
    ui: &mut egui::Ui,
    runner: &mut PlaylistRunner,
    actions: &mut Actions,
    i: usize,
    may_record: bool,
) {
    let (earlier, later) = (runner.move_blocked(i, false), runner.move_blocked(i, true));
    let Some(entry) = runner.playlist.entries.get_mut(i) else {
        ui.label("This show is gone.");
        return;
    };
    if ui
        .button(PLAY_SETLIST)
        .on_hover_text("Run the setlist starting from this show")
        .clicked()
    {
        actions.playlist = Some(PlaylistAction::PlayFrom(i));
        ui.close();
    }
    let mut record = entry.record;
    if ui
        .add_enabled(may_record, egui::Checkbox::new(&mut record, RECORD_IT))
        .on_disabled_hover_text(RECORDING_OFF)
        .on_hover_text("Film the wall through the camera while this show plays")
        .clicked()
    {
        entry.record = record;
        ui.close();
    }
    ui.separator();
    if ui
        .add_enabled(earlier.is_none(), egui::Button::new(SHOW_EARLIER))
        .on_disabled_hover_text(earlier.unwrap_or_default())
        .clicked()
    {
        actions.playlist = Some(PlaylistAction::MoveUp(i));
        ui.close();
    }
    if ui
        .add_enabled(later.is_none(), egui::Button::new(SHOW_LATER))
        .on_disabled_hover_text(later.unwrap_or_default())
        .clicked()
    {
        actions.playlist = Some(PlaylistAction::MoveDown(i));
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new(REMOVE_SHOW).color(crate::theme::LIVE))
        .on_hover_text(super::playlist::REMOVE_HELP)
        .clicked()
    {
        actions.playlist = Some(PlaylistAction::Remove(i));
        ui.close();
    }
}

/// Right-click on a take's line (the last recording, a take's film or its cut). Deleting it
/// opens the confirm-first dialog for the take as the last scan listed it (`listed`, `None`
/// when no scan has listed it, and then no delete is offered); nothing is read from the disk
/// or deleted from the menu itself.
pub fn take(
    ui: &mut egui::Ui,
    actions: &mut Actions,
    file: &Path,
    listed: Option<&super::record_cut::DeleteTake>,
    delete: &mut Option<super::record_cut::DeleteTake>,
) {
    let folder = file.parent().map(Path::to_path_buf);
    if ui
        .add_enabled(folder.is_some(), egui::Button::new(SHOW_TAKE))
        .on_hover_text(file.display().to_string())
        .on_disabled_hover_text("This take has no folder lumap can open.")
        .clicked()
    {
        actions.open_folder = folder;
        ui.close();
    }
    if ui.button(COPY_TAKE).clicked() {
        ui.ctx().copy_text(file.display().to_string());
        ui.close();
    }
    ui.separator();
    if ui
        .add_enabled(
            listed.is_some(),
            egui::Button::new(RichText::new(DELETE_TAKE).color(crate::theme::LIVE)),
        )
        .on_hover_text("Asks first, then deletes the take's films from the disk for good")
        .on_disabled_hover_text(super::record_cut::NOT_LISTED)
        .clicked()
    {
        *delete = listed.cloned();
        ui.close();
    }
}

/// A take's menu: by a right-click on its line, and from the "..." beside it, which says "More
/// for `what`".
pub fn take_menu(
    ui: &mut egui::Ui,
    line: &egui::Response,
    what: &str,
    actions: &mut Actions,
    file: &Path,
    state: &mut PanelState,
) {
    // Built from what the last scan listed: a menu never reads the recording folders.
    let listed = state.cut.delete_of(file);
    let delete = &mut state.cut.delete;
    line.context_menu(|ui| take(ui, actions, file, listed.as_ref(), delete));
    crate::theme::more(ui, what, |ui| {
        take(ui, actions, file, listed.as_ref(), delete);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_items_are_named_apart_from_the_buttons_beside_them() {
        for (mine, theirs) in [
            (LISTEN, "Listen again"),
            (REBUILD, "Rebuild show"),
            (REBUILD, "Make the show again"),
            (PLAY_SETLIST, "Play from here"),
            (RECORD_IT, "Record this show"),
            (REMOVE_SHOW, "Remove"),
            (SHOW_TAKE, "Open recordings folder"),
        ] {
            assert_ne!(mine, theirs);
        }
    }
}
