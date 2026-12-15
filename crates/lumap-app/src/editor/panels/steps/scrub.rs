//! Pause and the scrub, on the safety bus beside the running show's clock: the show's cues, its
//! fade and its music held where they are and let go, or moved to another place together.

use super::super::super::state::Transport;
use super::super::super::Editor;
use eframe::egui::{self, RichText};

/// The accessible name of the scrub bar.
pub const SCRUB_LABEL: &str = "Show position";
/// What the bus says at the end of a part that waits for GO.
pub const WAITS_LABEL: &str = "WAITS FOR GO";

/// The Pause (or Resume) button and the scrub bar for the running show `running`.
pub fn pause_and_scrub(ui: &mut egui::Ui, editor: &mut Editor, running: &Transport, now: f64) {
    // At the end of a part that waits for it, GO is the button to press.
    let waits = editor.cues.waiting.is_some();
    let paused = editor.show_paused();
    let (text, hover) = if paused {
        (
            "Resume show",
            "Let the show run on from where it was paused (/cue/resume)",
        )
    } else {
        (
            "Pause show",
            "Hold the show where it is: the fade, the next cue and the music (/cue/pause)",
        )
    };
    if waits {
        crate::theme::pill_tone(ui, WAITS_LABEL, crate::theme::PillTone::Signal);
    } else {
        if ui.button(text).on_hover_text(hover).clicked() {
            editor.toggle_pause(now);
        }
        if paused {
            crate::theme::pill_tone(ui, "PAUSED", crate::theme::PillTone::Live);
        }
    }
    let Some(total) = running.total.filter(|t| t.is_finite() && *t > 0.0) else {
        return;
    };
    let id = egui::Id::unique("lumap-show-scrub");
    // While the bar is dragged it shows where it is held; the show moves when it is let go,
    // so a drag does not start a decoder on every frame.
    let mut at = ui
        .data(|d| d.get_temp::<f64>(id))
        .unwrap_or(running.elapsed)
        .clamp(0.0, total);
    let label = ui.label(RichText::new(SCRUB_LABEL).weak().small());
    let r = ui
        .add(
            egui::Slider::new(&mut at, 0.0..=total)
                .show_value(false)
                .trailing_fill(true),
        )
        .labelled_by(label.id)
        .on_hover_text("Drag to move the show and its music to another place (/cue/seek)");
    if r.dragged() {
        ui.data_mut(|d| d.insert_temp(id, at));
    }
    if r.drag_stopped() || (r.changed() && !r.dragged()) {
        ui.data_mut(|d| d.remove::<f64>(id));
        editor.seek_show(at, now);
    }
}
