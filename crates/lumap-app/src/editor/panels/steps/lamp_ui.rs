//! Room Lamp & Granular Controller Lab UI controls (colour, brightness, animated effects,
//! priority mode selector, independent left/right motor strength, Hz pulse rate, & flash timing).

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::game::{
    LampEffect, LampMode, LampTarget, RumblePulse, MAX_DEADZONE_PERCENT, MAX_RATE_HZ, MAX_RUMBLE_MS,
};

/// Draws the Room Lamp mode selector, brightness/effect bar, colour swatches, and granular lab.
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor) {
    target_pad_row(ui, editor);
    mode_and_brightness_row(ui, editor);
    ui.add_space(4.0);
    lightbar_row(ui, editor);
    ui.add_space(4.0);
    granular_lab(ui, editor);
}

fn target_pad_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let hid_count = editor.game.gamepad_state.hid_count;
    let located = editor.project.game.located_controllers();
    let cur = editor.project.game.lightbar.target;
    if hid_count <= 1 && located.len() <= 1 && matches!(cur, LampTarget::Auto) {
        return;
    }
    let max_located = located
        .iter()
        .filter_map(|l| l.hid_index)
        .max()
        .map_or(0, |m| m + 1);
    let slots = hid_count.max(max_located).clamp(1, 4);
    let in_view_slots: [bool; 4] =
        std::array::from_fn(|i| located.iter().any(|l| l.hid_index == Some(i as u8)));

    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Prop / Lamp pad").weak().small());
        let pill_btn = |ui: &mut egui::Ui, label: &str, active: bool| {
            let txt = RichText::new(label).small();
            let btn = if active {
                egui::Button::new(txt.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(txt)
            };
            ui.add(btn)
        };
        if pill_btn(ui, "Auto (in view)", cur == LampTarget::Auto)
            .on_hover_text(
                "Drive only controllers spotted in camera view — keep out-of-view gameplay pads untouched",
            )
            .clicked()
        {
            editor.game_settings(|g| g.lightbar.target = LampTarget::Auto);
        }
        for idx in 0..slots {
            let in_view = in_view_slots[usize::from(idx)];
            let label = if in_view {
                format!("Pad {} · in view", idx + 1)
            } else {
                format!("Pad {}", idx + 1)
            };
            if pill_btn(ui, &label, cur == LampTarget::Pad(idx)).clicked() {
                editor.game_settings(|g| g.lightbar.target = LampTarget::Pad(idx));
            }
            if ui
                .small_button("Flash")
                .on_hover_text(format!("Flash Pad {} white briefly + tap to identify", idx + 1))
                .clicked()
            {
                editor.identify_controller(idx);
            }
        }
        if pill_btn(ui, "All pads", cur == LampTarget::All).clicked() {
            editor.game_settings(|g| g.lightbar.target = LampTarget::All);
        }
    });
    if cur != LampTarget::All {
        ui.label(
            RichText::new(
                "Only the chosen prop pad runs Room Lamp, Light Bridge & Show cues — other pads \
                 stay free for gameplay.",
            )
            .weak()
            .small(),
        );
    }
    ui.add_space(4.0);
}

fn mode_and_brightness_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let cur_mode = editor.project.game.lightbar.lamp_mode;
    let cur_eff = editor.project.game.lightbar.effect;
    let mut bri = editor.project.game.lightbar.brightness;

    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Lamp mode").weak().small());
        for mode in LampMode::ALL {
            let active = cur_mode == mode;
            let txt = RichText::new(mode.label()).small();
            let btn = if active {
                egui::Button::new(txt.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(txt)
            };
            if ui.add(btn).clicked() {
                editor.game_settings(|g| g.lightbar.lamp_mode = mode);
            }
        }
    });

    ui.horizontal_wrapped(|ui| {
        let blbl = ui.label(RichText::new("Lamp glow").weak().small());
        if ui
            .add(egui::Slider::new(&mut bri, 0..=100).suffix("%"))
            .labelled_by(blbl.id)
            .on_hover_text("Master brightness for Show Cue, Ambient Lamp, and Manual Lamp")
            .changed()
        {
            editor.game_settings(|g| g.lightbar.brightness = bri);
        }
        for eff in LampEffect::ALL {
            let active = cur_eff == eff;
            let txt = RichText::new(eff.label()).small();
            let btn = if active {
                egui::Button::new(txt.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(txt)
            };
            if ui.add(btn).clicked() {
                editor.game_settings(|g| g.lightbar.effect = eff);
            }
        }
    });
}

fn lightbar_row(ui: &mut egui::Ui, editor: &mut Editor) {
    const CHIPS: &[(&str, [u8; 3])] = &[
        ("CandleGlow", [255, 132, 40]),
        ("Warm", [255, 188, 110]),
        ("Daylight", [232, 240, 255]),
        ("Signal", [232, 111, 44]),
        ("Cyan", [56, 189, 248]),
        ("Violet", [168, 85, 247]),
        ("Gold", [250, 204, 21]),
        ("Red", [239, 68, 68]),
        ("LED Off", [0, 0, 0]),
    ];
    let mut rgb = editor.project.game.lightbar.rgb;
    let flash_on = editor.project.game.lightbar.flash_on;
    let flash_off = editor.project.game.lightbar.flash_off;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Shade").weak().small());
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            editor.game_settings(|g| g.lightbar.rgb = rgb);
            editor.set_lightbar(rgb, flash_on, flash_off);
        }
        for &(name, col) in CHIPS {
            let active = rgb == col;
            let text = RichText::new(name).small();
            let btn = if active {
                egui::Button::new(text.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(text)
            };
            if ui.add(btn).clicked() {
                editor.game_settings(|g| g.lightbar.rgb = col);
                editor.set_lightbar(col, flash_on, flash_off);
            }
        }
    });
}

#[allow(clippy::too_many_lines)]
fn granular_lab(ui: &mut egui::Ui, editor: &mut Editor) {
    egui::CollapsingHeader::new("Granular motor, speed & lightbar lab")
        .default_open(false)
        .show(ui, |ui| {
            let mut left_pct = (editor.game.custom_left * 100.0).round() as u8;
            let mut right_pct = (editor.game.custom_right * 100.0).round() as u8;
            let mut ms = editor.game.custom_ms;
            let mut hz = editor.game.custom_hz;

            egui::Grid::new("lumap-controller-lab")
                .num_columns(2)
                .spacing(egui::vec2(8.0, 4.0))
                .show(ui, |ui| {
                    let l_lbl = ui.label(RichText::new("Heavy (L)").small());
                    if ui
                        .add(egui::Slider::new(&mut left_pct, 0..=100).suffix("%"))
                        .labelled_by(l_lbl.id)
                        .changed()
                    {
                        editor.game.custom_left = f32::from(left_pct) / 100.0;
                    }
                    ui.end_row();

                    let r_lbl = ui.label(RichText::new("Light (R)").small());
                    if ui
                        .add(egui::Slider::new(&mut right_pct, 0..=100).suffix("%"))
                        .labelled_by(r_lbl.id)
                        .changed()
                    {
                        editor.game.custom_right = f32::from(right_pct) / 100.0;
                    }
                    ui.end_row();

                    let hz_lbl = ui.label(RichText::new("Pulse speed").small());
                    if ui
                        .add(
                            egui::Slider::new(&mut hz, 0.0..=MAX_RATE_HZ)
                                .step_by(0.5)
                                .suffix(" Hz"),
                        )
                        .labelled_by(hz_lbl.id)
                        .on_hover_text("0 Hz = steady solid rumble; 1..30 Hz = rhythmic pulse")
                        .changed()
                    {
                        editor.game.custom_hz = hz;
                    }
                    ui.end_row();

                    let d_lbl = ui.label(RichText::new("Duration").small());
                    if ui
                        .add(egui::Slider::new(&mut ms, 50..=MAX_RUMBLE_MS).suffix(" ms"))
                        .labelled_by(d_lbl.id)
                        .changed()
                    {
                        editor.game.custom_ms = ms;
                    }
                    ui.end_row();
                });

            ui.horizontal_wrapped(|ui| {
                let vib = editor.project.game.vibration && !editor.project.blackout;
                if ui
                    .add_enabled(vib, egui::Button::new("Fire custom"))
                    .clicked()
                {
                    editor.trigger_rumble(RumblePulse::with_rate(
                        editor.game.custom_left,
                        editor.game.custom_right,
                        editor.game.custom_ms,
                        editor.game.custom_hz,
                    ));
                }
                if ui.button("Stop rumble").clicked() {
                    editor.trigger_rumble(RumblePulse::STOP);
                }
                for &(name, preset) in &[
                    ("Tap", RumblePulse::TAP),
                    ("Brick", RumblePulse::BRICK),
                    ("Portal", RumblePulse::PORTAL),
                    ("Heartbeat", RumblePulse::HEARTBEAT),
                    ("Max 100%", RumblePulse::MAX),
                ] {
                    if ui.add_enabled(vib, egui::Button::new(name)).clicked() {
                        editor.game.custom_left = preset.left;
                        editor.game.custom_right = preset.right;
                        editor.game.custom_ms = preset.duration_ms;
                        editor.game.custom_hz = preset.rate_hz;
                        editor.trigger_rumble(preset);
                    }
                }
            });

            ui.separator();
            let mut flash_on = editor.project.game.lightbar.flash_on;
            let mut flash_off = editor.project.game.lightbar.flash_off;
            let mut reactive = editor.project.game.lightbar.reactive;
            let rgb = editor.project.game.lightbar.rgb;
            let mut flash_changed = false;
            ui.horizontal_wrapped(|ui| {
                let on_lbl = ui.label(RichText::new("Flash ON").small());
                flash_changed |= ui
                    .add(egui::Slider::new(&mut flash_on, 0..=255))
                    .labelled_by(on_lbl.id)
                    .changed();
                let off_lbl = ui.label(RichText::new("Flash OFF").small());
                flash_changed |= ui
                    .add(egui::Slider::new(&mut flash_off, 0..=255))
                    .labelled_by(off_lbl.id)
                    .changed();
                if flash_changed {
                    editor.game_settings(|g| {
                        g.lightbar.flash_on = flash_on;
                        g.lightbar.flash_off = flash_off;
                    });
                    editor.set_lightbar(rgb, flash_on, flash_off);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for &(label, on, off) in &[
                    ("Flash steady", 0, 0),
                    ("Flash slow", 35, 35),
                    ("Flash strobe", 10, 10),
                ] {
                    if ui.button(label).clicked() {
                        editor.game_settings(|g| {
                            g.lightbar.flash_on = on;
                            g.lightbar.flash_off = off;
                        });
                        editor.set_lightbar(rgb, on, off);
                    }
                }
                if ui
                    .checkbox(&mut reactive, "React to game events")
                    .changed()
                {
                    editor.game_settings(|g| g.lightbar.reactive = reactive);
                }
            });

            let mut dz = editor.project.game.stick_deadzone;
            ui.horizontal_wrapped(|ui| {
                let dz_lbl = ui.label(RichText::new("Stick deadzone").small());
                if ui
                    .add(egui::Slider::new(&mut dz, 0..=MAX_DEADZONE_PERCENT).suffix("%"))
                    .labelled_by(dz_lbl.id)
                    .changed()
                {
                    editor.game_settings(|g| g.stick_deadzone = dz);
                }
            });

            let snippet = format!(
                "OSC: /game/rumble \"{:.2},{:.2},{},{:.1}\"  |  /game/lightbar \"{},{},{},{},{}\"\n\
                 Unity: LumapHaptics.Pulse({:.2}f, {:.2}f, {}, {:.1}f);",
                editor.game.custom_left,
                editor.game.custom_right,
                editor.game.custom_ms,
                editor.game.custom_hz,
                rgb[0],
                rgb[1],
                rgb[2],
                editor.project.game.lightbar.flash_on,
                editor.project.game.lightbar.flash_off,
                editor.game.custom_left,
                editor.game.custom_right,
                editor.game.custom_ms,
                editor.game.custom_hz,
            );
            ui.label(RichText::new(snippet).monospace().weak().small());
            ui.label(
                RichText::new(
                    "DS4Windows tip: set Lightbar Mode to Passthru if DS4Windows resets your custom colour.",
                )
                .weak()
                .small(),
            );
        });
}
