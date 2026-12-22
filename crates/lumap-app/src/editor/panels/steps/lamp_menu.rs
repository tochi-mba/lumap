//! The Room Lamp's right-click menu, on each Controller Lamp tile: shade presets, put the lamp
//! out, hand it back to the show, and a quick rumble and flash to check the controller.

use super::super::super::Editor;
use super::super::missing;
use super::lamp_ui::choose;
use eframe::egui::{self, RichText};
use lumap_core::game::RumblePulse;
use lumap_core::haptics::{LampChoice, LampTile};
use std::time::{Duration, Instant};

/// Puts the lamp out (the Lamp off tile).
pub const EXTINGUISH: &str = "Turn the lamp off";
/// Hands the lamp back to the show (the Follow Show tile, not holding a shade).
pub const SYNC: &str = "Sync with scene";
/// A short rumble and a flash of the lamp.
pub const TEST: &str = "Test rumble + flash";

/// The shade presets: `(item, colour)`.
pub const PRESETS: [(&str, [u8; 3]); 3] = [
    ("Warm 2700K", [255, 169, 87]),
    ("Cool Daylight", [232, 240, 255]),
    ("Neon Cyan", [0, 255, 255]),
];

/// How long the test flash lasts.
const FLASH: Duration = Duration::from_millis(1500);

/// What the menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Shade([u8; 3]),
    Out,
    Sync,
    Test,
}

/// Gives a Controller Lamp tile `r` the lamp's menu.
pub fn attach(r: &egui::Response, editor: &mut Editor) {
    let mut pick = None;
    let blackout = editor.project.blackout;
    r.context_menu(|ui| {
        for (name, rgb) in PRESETS {
            if ui
                .button(name)
                .on_hover_text("Hold this shade (Follow Show, holding it)")
                .clicked()
            {
                pick = Some(Pick::Shade(rgb));
            }
        }
        if ui
            .button(SYNC)
            .on_hover_text("The lamp takes the show's colour again: cues, OSC and the shade chips")
            .clicked()
        {
            pick = Some(Pick::Sync);
        }
        ui.separator();
        if ui
            .add_enabled(!blackout, egui::Button::new(TEST))
            .on_hover_text("A short rumble (when Vibration is on) and a white flash of the lamp")
            .on_disabled_hover_text(
                "Clear Blackout first: it keeps the lamp dark and the motors still.",
            )
            .clicked()
        {
            pick = Some(Pick::Test);
        }
        missing::blackout(ui, editor, "test the lamp");
        if ui
            .button(RichText::new(EXTINGUISH).color(crate::theme::LIVE))
            .on_hover_text(
                "The lamp stays dark. Press another tile, or undo, and it brings it back.",
            )
            .clicked()
        {
            pick = Some(Pick::Out);
        }
        if pick.is_some() {
            ui.close();
        }
    });
    if let Some(pick) = pick {
        apply(editor, pick);
    }
}

fn apply(editor: &mut Editor, pick: Pick) {
    let now = LampChoice::from_config(&editor.project.game.lightbar);
    match pick {
        Pick::Shade(rgb) => {
            // The shade and the hold in one undo step, so the colour is seen at once.
            editor.game_settings(|g| {
                g.lightbar.rgb = rgb;
                LampChoice {
                    tile: LampTile::FollowShow,
                    hold_shade: true,
                    ..now
                }
                .apply(&mut g.lightbar);
            });
            let (on, off) = (
                editor.project.game.lightbar.flash_on,
                editor.project.game.lightbar.flash_off,
            );
            editor.set_lightbar(rgb, on, off);
        }
        Pick::Out => choose(editor, now.with_tile(LampTile::Off)),
        Pick::Sync => choose(
            editor,
            LampChoice {
                tile: LampTile::FollowShow,
                hold_shade: false,
                ..now
            },
        ),
        Pick::Test => test(editor),
    }
}

/// A tap of rumble and a white flash of the lamp, as identifying a controller does.
fn test(editor: &mut Editor) {
    if editor.project.blackout {
        return;
    }
    editor.trigger_rumble(RumblePulse::TAP);
    editor.rules.notice_lightbar = Some(([255, 255, 255], true, Instant::now() + FLASH));
    editor.status = "Testing the controller: a tap of rumble and a flash of the lamp".into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn tile(e: &Editor) -> LampTile {
        LampChoice::from_config(&e.project.game.lightbar).tile
    }

    #[test]
    fn presets_hold_their_shade_and_the_others_switch_the_lamp() {
        let mut e = Editor::new(demo_project(), None);
        apply(&mut e, Pick::Shade(PRESETS[0].1));
        assert_eq!(e.project.game.lightbar.rgb, PRESETS[0].1);
        let held = LampChoice::from_config(&e.project.game.lightbar);
        assert_eq!(held.tile, LampTile::FollowShow);
        assert!(held.hold_shade);
        apply(&mut e, Pick::Out);
        assert_eq!(tile(&e), LampTile::Off);
        apply(&mut e, Pick::Sync);
        let synced = LampChoice::from_config(&e.project.game.lightbar);
        assert_eq!(synced.tile, LampTile::FollowShow);
        assert!(!synced.hold_shade);
        e.undo();
        assert_eq!(tile(&e), LampTile::Off, "one step each");
    }

    #[test]
    fn the_test_flashes_the_lamp_unless_blacked_out() {
        let mut e = Editor::new(demo_project(), None);
        apply(&mut e, Pick::Test);
        assert!(e.rules.notice_lightbar.is_some());
        let mut dark = Editor::new(demo_project(), None);
        dark.project.blackout = true;
        apply(&mut dark, Pick::Test);
        assert!(dark.rules.notice_lightbar.is_none());
    }
}
