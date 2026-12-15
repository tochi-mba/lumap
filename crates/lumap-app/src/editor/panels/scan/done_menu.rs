//! The right-click menu on what a finished scan found: on the picture and on each found
//! surface's row. Shortcuts to the buttons under the results (Map, the reveal, an effect on
//! the wall, a close-up pass, Claude) and the picture's layers.

use super::super::Actions;
use eframe::egui;
use lumap_core::project::RoomEffect;

/// Goes to Design with the wall photo and the found surfaces, as "See them in Design" does.
pub const REVIEW: &str = "Review them in Design";
/// Plays the reveal on the real wall, as "Show it on the wall" does.
pub const REVEAL: &str = "Play the reveal on the wall";
/// The submenu of room effects to try on the wall.
pub const TRY: &str = "Try an effect on the wall";
/// Puts the effect that is being tried in the show.
pub const KEEP: &str = "Keep it in my show";
/// A close-up pass over the scan's unsure places.
pub const SHARPEN: &str = "Sharpen the unsure spots";
/// Asks Claude to fix the scan.
pub const CLAUDE: &str = "Fix the scan with Claude";
/// The layer switches.
pub const RELIEF: &str = "Shade the relief";
/// Shows the measured blur.
pub const FOCUS: &str = "Show the focus blur";
/// Shows what the projector cannot reach.
pub const UNREACHED: &str = "Show the unreached shadows";
/// Shows the trouble spots.
pub const TROUBLES: &str = "Show the trouble spots";
/// Outlines ledges, corners and clutter.
pub const FEATURES: &str = "Show the room features";
/// A found surface's row: rename it.
pub const RENAME_FOUND: &str = "Rename this surface";

/// The room effects the menu offers, as it names them.
pub const EFFECTS: [(&str, RoomEffect); 3] = [
    ("Try snow", RoomEffect::Snow),
    ("Try trace", RoomEffect::Trace),
    ("Try bounce", RoomEffect::Bounce),
];

/// The picture's layers: each is `None` when this scan has nothing to show for it, else
/// whether it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layers {
    /// Everything standing off the wall, shaded.
    pub relief: Option<bool>,
    /// The measured blur.
    pub focus: Option<bool>,
    /// The camera pixels the projector cannot reach.
    pub unreached: Option<bool>,
    /// Clipped, washed-out or blurred places.
    pub troubles: Option<bool>,
    /// Ledges, lips, corners and clutter.
    pub features: Option<bool>,
}

impl Layers {
    /// Each layer with its menu label and why it can be missing.
    fn each(&mut self) -> [(&mut Option<bool>, &'static str, &'static str); 5] {
        [
            (
                &mut self.relief,
                RELIEF,
                "This scan measured no depth to shade.",
            ),
            (
                &mut self.focus,
                FOCUS,
                "This scan has no sharpness photo to measure blur from.",
            ),
            (
                &mut self.unreached,
                UNREACHED,
                "The projector reaches everything the camera sees.",
            ),
            (
                &mut self.troubles,
                TROUBLES,
                "This scan found no trouble spots.",
            ),
            (
                &mut self.features,
                FEATURES,
                "This scan found no ledges, corners or clutter.",
            ),
        ]
    }
}

/// The menu for the results of `projector`'s scan.
pub fn show(ui: &mut egui::Ui, projector: &str, layers: &mut Layers, actions: &mut Actions) {
    if ui
        .button(REVIEW)
        .on_hover_text("Go to Design with the wall photo and the found surfaces showing")
        .clicked()
    {
        actions.review_found = true;
        ui.close();
    }
    if ui
        .button(REVEAL)
        .on_hover_text("Draw the room's edges and the found surfaces on the real wall")
        .clicked()
    {
        actions.scan_reveal = true;
        ui.close();
    }
    ui.menu_button(TRY, |ui| {
        for (label, effect) in EFFECTS {
            if ui.button(label).clicked() {
                actions.try_effect = Some(effect);
                ui.close();
            }
        }
    });
    if ui
        .button(SHARPEN)
        .on_hover_text("A close-up pass over the places this scan is unsure of")
        .clicked()
    {
        actions.closer_unsure = true;
        ui.close();
    }
    if ui
        .button(CLAUDE)
        .on_hover_text("Claude looks at this scan and puts right what it can")
        .clicked()
    {
        actions.fix_scan_with_claude = Some(projector.to_string());
        ui.close();
    }
    ui.separator();
    for (layer, label, missing) in layers.each() {
        let mut on = layer.unwrap_or(false);
        if ui
            .add_enabled(layer.is_some(), egui::Checkbox::new(&mut on, label))
            .on_disabled_hover_text(missing)
            .changed()
        {
            *layer = Some(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_is_listed_once_with_a_reason_it_can_be_missing() {
        let mut layers = Layers::default();
        let labels: Vec<&str> = layers.each().iter().map(|(_, l, _)| *l).collect();
        assert_eq!(labels, [RELIEF, FOCUS, UNREACHED, TROUBLES, FEATURES]);
        for (_, _, why) in layers.each() {
            assert!(why.ends_with('.'), "{why}");
        }
        // A switch flipped through the list lands on its own layer.
        *layers.each()[2].0 = Some(true);
        assert_eq!(layers.unreached, Some(true));
        assert_eq!(layers.relief, None);
    }
}
