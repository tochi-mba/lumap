//! Unified Room Lamp & Granular Controller Lab UI controls (colour, brightness, animated effects,
//! priority mode selector, ambient lamp schedule, independent motor strength, Hz pulse rate, & flash timing).

use super::super::super::Editor;
use super::super::Actions;
use eframe::egui::{self, RichText};
use lumap_core::game::{
    day_cycle_rgb, eval_light_bridge, AmbientLampMode, LampEffect, LampMode, RumblePulse,
    MAX_RATE_HZ, MAX_RUMBLE_MS,
};

/// Why the rumble buttons are greyed out.
const VIBRATION_OFF: &str =
    "Tick Vibration in the controller's settings (and clear Blackout) to feel these.";

/// Shared rumble preset choices `(label, spec, pulse)` used by both Room Lamp and Automations.
pub const RUMBLE_CHOICES: &[(&str, &str, RumblePulse)] = &[
    ("Tap", "tap", RumblePulse::TAP),
    ("Brick", "brick", RumblePulse::BRICK),
    ("Portal", "portal", RumblePulse::PORTAL),
    ("Heartbeat", "heartbeat", RumblePulse::HEARTBEAT),
    ("Max 100%", "max", RumblePulse::MAX),
];

/// Status pill text and highlight flag for the Room Lamp card.
pub fn pill(editor: &Editor) -> (String, bool) {
    let owner = editor.game.lamp_owner;
    let on = owner != "Off" && !editor.project.blackout;
    (owner.to_string(), on)
}

/// Draws the unified Room Lamp card (active priority owner, mode, brightness/effects, colour
/// swatches, ambient lamp schedule, and granular motor/flash lab).
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let owner = editor.game.lamp_owner;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Active owner").weak().small());
        crate::theme::pill_tone(
            ui,
            owner,
            if owner == "Off" || editor.project.blackout {
                crate::theme::PillTone::Neutral
            } else {
                crate::theme::PillTone::Signal
            },
        );
        if let Some(dim) = editor.power.controller_dim {
            let pct = (dim.factor * 100.0).round() as u32;
            crate::theme::pill_tone(ui, &format!("Eco dim {pct}%"), crate::theme::PillTone::Live)
                .on_hover_text(format!(
                "Lightbar dimmed and rumble trimmed ({}). Configure in Settings → Power & battery.",
                editor.power.reason
            ));
            if ui.small_button("Power settings").clicked() {
                actions.open_settings = true;
            }
        }
    });
    ui.add_space(4.0);
    mode_and_brightness_row(ui, editor);
    ui.add_space(4.0);
    lightbar_row(ui, editor);
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    ambient_schedule_row(ui, editor, actions);
    ui.add_space(4.0);
    granular_lab(ui, editor);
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
        let bri_r = ui
            .add(egui::Slider::new(&mut bri, 0..=100).suffix("%"))
            .labelled_by(blbl.id)
            .on_hover_text("Master brightness for Show Cue, Ambient Lamp, and Manual Lamp");
        if bri_r.changed() {
            editor.game_settings_live(false, |g| g.lightbar.brightness = bri);
        }
        if bri_r.drag_stopped() || bri_r.lost_focus() {
            editor.commit();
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
        ("Signal", [215, 255, 63]),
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

fn ambient_schedule_row(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let cur = editor.project.game.lightbar.ambient_lamp;
    let mut chosen = cur;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Room lamp (ambient)")
            .selected_text(chosen.label())
            .show_ui(ui, |ui| {
                for mode in AmbientLampMode::ALL {
                    ui.selectable_value(&mut chosen, mode, mode.label());
                }
            });
        if chosen != cur {
            editor.game_settings(|g| g.lightbar.ambient_lamp = chosen);
        }
        match chosen {
            AmbientLampMode::Off => {}
            AmbientLampMode::Fixed => {
                let mut rgb = editor.project.game.lightbar.ambient_rgb;
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    editor.game_settings(|g| g.lightbar.ambient_rgb = rgb);
                }
                for &(lbl, col) in &[
                    ("Amber shade", [255, 160, 72]),
                    ("Cool mist", [140, 200, 255]),
                ] {
                    if ui.small_button(lbl).clicked() {
                        editor.game_settings(|g| g.lightbar.ambient_rgb = col);
                    }
                }
            }
            AmbientLampMode::DayCycle => {
                let rgb = day_cycle_rgb(editor.local_hour());
                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    5.5,
                    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                );
                ui.label(RichText::new("Now").weak().small());
            }
            AmbientLampMode::LightBridge => {
                let bridge = eval_light_bridge(editor.sources.time(), [0.5, 0.5], &[]);
                let [r, g, b] = bridge.lamp_rgb;
                let (sw, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(sw.center(), 5.5, egui::Color32::from_rgb(r, g, b));
                ui.label(RichText::new(bridge.phase.label()).weak().small());
            }
        }
    });
    if chosen == AmbientLampMode::LightBridge {
        if let Some(loc) = &editor.project.game.controller_location {
            if let (Some(proj), Some(_)) = (&loc.projector, loc.projector_pos) {
                ui.label(
                    RichText::new(format!(
                        "Linked to controller on {proj} — light flows between room surfaces and the controller."
                    ))
                    .weak()
                    .small(),
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Controller seen outside scanned projector beams; re-locate inside a projector beam for wall hand-off.")
                            .weak()
                            .small(),
                    );
                    if ui.small_button("Locate for Light Bridge").clicked() {
                        actions.locate_controller = Some(true);
                    }
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Locate controller with the camera so projector light can enter and leave it.")
                        .weak()
                        .small(),
                );
                if ui.small_button("Locate for Light Bridge").clicked() {
                    actions.locate_controller = Some(true);
                }
            });
        }
    }
}

fn format_flash_ticks(ticks: f64, _: std::ops::RangeInclusive<usize>) -> String {
    let ms = (ticks * 10.0).round() as u32;
    if ms >= 1000 {
        format!("{:.2} s", f64::from(ms) / 1000.0)
    } else {
        format!("{ms} ms")
    }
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
                    .on_disabled_hover_text(VIBRATION_OFF)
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
                for &(name, _, preset) in RUMBLE_CHOICES {
                    if ui
                        .add_enabled(vib, egui::Button::new(name))
                        .on_disabled_hover_text(VIBRATION_OFF)
                        .clicked()
                    {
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
                    .add(egui::Slider::new(&mut flash_on, 0..=255).custom_formatter(format_flash_ticks))
                    .labelled_by(on_lbl.id)
                    .changed();
                let off_lbl = ui.label(RichText::new("Flash OFF").small());
                flash_changed |= ui
                    .add(egui::Slider::new(&mut flash_off, 0..=255).custom_formatter(format_flash_ticks))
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
