//! How far lumap is with listening to the songs, and which it could not listen to and why.

use crate::editor::Editor;
use crate::theme::TARGET;
use eframe::egui::{self, RichText};

/// Listens once more to the songs that could not be listened to.
pub const TRY_AGAIN: &str = "Try to listen once more";
/// How many of them are named.
const NAMED: usize = 3;

/// Why what needs a listened song `track` is greyed out.
pub fn not_heard_why(editor: &Editor, track: usize) -> &'static str {
    if editor.unheard_songs().iter().any(|u| u.track == track) {
        "lumap could not listen to this song: the Beat & energy card says why."
    } else {
        "lumap has not listened to this song yet: this comes by itself when it has."
    }
}

/// The lines at the top of the card: what is listened to now, and what could not be.
pub(super) fn status(ui: &mut egui::Ui, editor: &mut Editor) {
    if let Some(l) = editor.listening() {
        ui.horizontal_wrapped(|ui| match (&l.song, l.waits) {
            (Some(song), _) => {
                ui.spinner();
                ui.label(format!("Listening: {} of {}", l.nth, l.of));
                ui.label(
                    RichText::new(format!(
                        "({song}). You can play and move the songs meanwhile."
                    ))
                    .weak()
                    .small(),
                );
            }
            (None, Some(until)) => {
                let text = format!("Listening to the songs waits {until}.");
                ui.label(RichText::new(text).weak().small());
            }
            // The show maker is at work: it listens to them itself.
            (None, None) => {}
        });
    }
    let unheard = editor.unheard_songs();
    if unheard.is_empty() {
        return;
    }
    for u in unheard.iter().take(NAMED) {
        let text = format!("lumap could not listen to {}: {}", u.song, u.why);
        ui.label(RichText::new(text).color(crate::theme::WARNING).small());
    }
    if unheard.len() > NAMED {
        let more = lumap_core::words::count(unheard.len() - NAMED, "more song");
        ui.label(RichText::new(format!("And {more}.")).weak().small());
    }
    // The program is missing, not the song.
    let hint = if unheard.iter().any(|u| u.why.contains("cannot run")) {
        "lumap listens with ffmpeg, which comes with it, and could not start it. Install lumap \
         again, then try once more."
    } else {
        "Is the file still there? The show treats such a song as steady."
    };
    ui.label(RichText::new(hint).weak().small());
    if ui
        .add_enabled(
            !editor.show_mode,
            egui::Button::new(TRY_AGAIN).min_size(egui::vec2(0.0, TARGET)),
        )
        .on_hover_text("When the file is back where it was")
        .on_disabled_hover_text("The show is locked live: unlock it to listen to songs.")
        .clicked()
    {
        editor.try_unheard_again();
    }
}
