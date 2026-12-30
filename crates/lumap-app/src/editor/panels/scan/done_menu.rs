//! The right-click menu on what a finished scan found: on the picture and on each found
//! surface's row. Shortcuts to the buttons under the results (Map, the reveal, an effect on
//! the wall, a close-up pass, Claude) and the picture's layers.

use super::super::Actions;
use eframe::egui;
use lumap_core::project::RoomEffect;

/// Goes to Design with the wall photo and the found surfaces, as "See them in Design" does.
pub const REVIEW: &str = "Review them in Design";
/// Plays the reveal on the real wall.
pub const REVEAL: &str = "Play the room on the wall";
/// Stops the reveal while it plays on the wall.
pub const REVEAL_STOP: &str = "Stop playing the room";
/// Plays the reveal once more, after it has played.
pub const REVEAL_AGAIN: &str = "Play it again";
/// What the sheet says while the reveal plays.
pub const REVEAL_PLAYING: &str =
    "Playing on your wall now. Press any key or click anywhere to skip it.";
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
pub const FEATURES: &str = "Show the room's edges";
/// A found surface's row: rename it.
pub const RENAME_FOUND: &str = "Rename this surface";

/// The room effects the menu offers, as it names them.
pub const EFFECTS: [(&str, RoomEffect); 3] = [
    ("Try snow", RoomEffect::Snow),
    ("Try trace", RoomEffect::Trace),
    ("Try bounce", RoomEffect::Bounce),
];

/// Where the reveal is, and so what its button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealNow {
    /// It has not played for this scan.
    Waiting,
    /// It plays on the wall.
    Playing,
    /// It has played.
    Played,
}

impl RevealNow {
    /// Where it is, from whether it plays and whether it has played.
    #[must_use]
    pub fn of(playing: bool, played: bool) -> Self {
        match (playing, played) {
            (true, _) => Self::Playing,
            (false, true) => Self::Played,
            (false, false) => Self::Waiting,
        }
    }

    /// The button and what it says when pointed at.
    #[must_use]
    pub fn button(self) -> (&'static str, &'static str) {
        const HINT: &str = "A pulse of light spreads over your real wall, finds its edges and \
                            surfaces, and lights your lamps as it reaches them. If the lines \
                            sit beside the real edges, scan again.";
        match self {
            Self::Playing => (REVEAL_STOP, "Gives the wall and the lamps back now"),
            Self::Played => (REVEAL_AGAIN, HINT),
            Self::Waiting => (REVEAL, HINT),
        }
    }
}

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

/// The menu for the results of `projector`'s scan. Returns `true` when the user clicked
/// [`REVEAL_STOP`] to end a running wall reveal.
pub fn show(
    ui: &mut egui::Ui,
    projector: &str,
    reveal: RevealNow,
    show_mode: bool,
    active_try: Option<RoomEffect>,
    layers: &mut Layers,
    actions: &mut Actions,
) -> bool {
    let mut stop_reveal = false;
    if ui
        .button(REVIEW)
        .on_hover_text("Go to Design with the wall photo and the found surfaces showing")
        .clicked()
    {
        actions.review_found = true;
        ui.close();
    }
    let (reveal_label, reveal_hint) = reveal.button();
    if ui.button(reveal_label).on_hover_text(reveal_hint).clicked() {
        if reveal == RevealNow::Playing {
            stop_reveal = true;
        } else {
            actions.scan_reveal = true;
        }
        ui.close();
    }
    ui.menu_button(TRY, |ui| {
        for (label, effect) in EFFECTS {
            let item = crate::theme::Switch::choice(active_try == Some(effect), label);
            if ui
                .add_enabled(!show_mode, item)
                .on_disabled_hover_text("Stop the show before trying an effect from the scan.")
                .clicked()
            {
                actions.try_effect = Some(effect);
                ui.close();
            }
        }
        if show_mode {
            ui.label(egui::RichText::new("Stop the show first").weak().small());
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
    stop_reveal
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

    #[test]
    fn the_reveals_button_says_what_a_press_does_now() {
        assert_eq!(RevealNow::of(false, false).button().0, REVEAL);
        assert_eq!(RevealNow::of(true, false).button().0, REVEAL_STOP);
        assert_eq!(RevealNow::of(true, true).button().0, REVEAL_STOP);
        assert_eq!(RevealNow::of(false, true).button().0, REVEAL_AGAIN);
    }
}
