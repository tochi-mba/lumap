//! Pause and the scrub, on the safety bus beside the running show's clock: the show's cues, its
//! fade and its music held where they are and let go, or moved to another place together. After
//! *Stop all*, the way back: take it back, or start again from a place on the same bar.

use super::super::super::state::Transport;
use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::soundtrack::clock;
use std::time::Duration;

/// The accessible name of the scrub bar.
pub const SCRUB_LABEL: &str = "Show position";
/// What the bus says at the end of a part that waits for GO.
pub const WAITS_LABEL: &str = "WAITS FOR GO";
/// Lets a show that was just stopped go on as if it had not been.
pub const TAKE_BACK: &str = "Take it back";
/// Starts a stopped show at the place it was stopped, or the one the bar was moved to.
pub const START_AGAIN: &str = "Start again from here";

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
    scrub(ui, editor, running.elapsed, running.total, now);
}

/// *Take it back*, for as long as the last *Stop all* can be. It stands beside *Stop all*, never
/// in its place: a doubled press of *Stop all* must not start the show again.
pub fn take_back(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    if !editor.can_take_back_stop(now) {
        return;
    }
    // It goes by itself when its time is up, also when nothing else draws.
    ui.ctx().request_repaint_after(Duration::from_millis(500));
    if ui
        .button(TAKE_BACK)
        .on_hover_text(
            "The show was stopped: let the fade, the cues, the countdown and the music go on \
             from where they were. Offered for 10 seconds.",
        )
        .clicked()
    {
        editor.take_back_stop(now);
    }
}

/// Where a stopped show stands, *Start again from here* and the bar that moves that place.
pub fn stopped(ui: &mut egui::Ui, editor: &mut Editor, now: f64) {
    let Some((at, total)) = editor.stopped_place() else {
        return;
    };
    ui.label(
        RichText::new(format!("Stopped at {}", clock(at)))
            .size(16.0)
            .family(crate::theme::strong_family())
            .color(crate::theme::TEXT),
    );
    if ui
        .button(START_AGAIN)
        .on_hover_text("Start the show and its music at the place on the bar")
        .clicked()
    {
        editor.start_again_from_stop(now);
        return;
    }
    scrub(ui, editor, at, total, now);
}

/// The bar that shows `elapsed` seconds of a show `total` long, and moves the show when it is
/// let go. Nothing for a show without an end.
fn scrub(ui: &mut egui::Ui, editor: &mut Editor, elapsed: f64, total: Option<f64>, now: f64) {
    let Some(total) = total.filter(|t| t.is_finite() && *t > 0.0) else {
        return;
    };
    let id = egui::Id::unique("lumap-show-scrub");
    // While the bar is dragged it shows where it is held; the show moves when it is let go,
    // so a drag does not start a decoder on every frame.
    let mut at = ui
        .data(|d| d.get_temp::<f64>(id))
        .unwrap_or(elapsed)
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
