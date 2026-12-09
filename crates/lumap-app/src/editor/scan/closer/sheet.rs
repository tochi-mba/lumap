//! The close-up checks on screen: the "Scan closer" button on a surface's inspector, what the
//! checks are doing (inside the scan sheet after a scan, in a window of their own when asked
//! for by hand), and the button that skips them.

use super::{Progress, Step};
use crate::editor::panels::Actions;
use crate::theme;
use eframe::egui::{self, RichText};

/// The inspector's button.
pub const SCAN_CLOSER: &str = "Scan closer";
/// The button that skips the checks.
pub const SKIP: &str = "Skip the close-up checks";
/// The window's title when the checks were asked for by hand.
pub const TITLE: &str = "Checking close up";

/// "Scan closer" for surface `id`.
pub fn button(ui: &mut egui::Ui, actions: &mut Actions, id: &str) {
    if ui
        .button(SCAN_CLOSER)
        .on_hover_text(
            "Read this surface again close up: stripes only on it, lit for what is there and \
             finer at its edges, merged into the room scan. About a minute.",
        )
        .clicked()
    {
        actions.scan_closer = Some(id.to_string());
    }
}

/// A length of time the way the sheet says it: "48 s", "1 min 20 s".
fn spoken(left: std::time::Duration) -> String {
    let secs = left.as_secs_f64().round() as u64;
    if secs >= 60 {
        format!("about {} min {} s left", secs / 60, secs % 60)
    } else {
        format!("about {secs} s left")
    }
}

/// What the checks are doing, and the button that skips them.
pub fn show(ui: &mut egui::Ui, progress: &Progress, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        ui.spinner();
        ui.label(RichText::new(&progress.headline).strong());
    });
    ui.add_space(4.0);
    for (label, step) in &progress.items {
        ui.horizontal(|ui| {
            let state = match step {
                Step::Done(what) => what.clone(),
                Step::Now(a, b) => format!("reading: photo {} of {b}", (a + 1).min(*b)),
                Step::Waiting => "waiting".to_string(),
            };
            theme::pill(ui, label, false);
            ui.label(RichText::new(state).color(theme::MUTED));
        });
    }
    ui.add_space(4.0);
    ui.label(RichText::new(spoken(progress.left)).color(theme::MUTED));
    if progress.stopping {
        ui.label("Stopping after the place being merged.");
    } else if ui
        .button(SKIP)
        .on_hover_text("Keep the scan as it is: the places not yet read stay as the scan read them")
        .clicked()
    {
        actions.closer_skip = true;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}

/// The checks in a window of their own, when they were asked for by hand.
pub fn window(ctx: &egui::Context, progress: &Progress, actions: &mut Actions) {
    egui::Window::new(TITLE)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| show(ui, progress, actions));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_time_left_is_said_in_seconds_then_minutes() {
        assert_eq!(spoken(Duration::from_secs(47)), "about 47 s left");
        assert_eq!(spoken(Duration::from_secs(200)), "about 3 min 20 s left");
    }
}
