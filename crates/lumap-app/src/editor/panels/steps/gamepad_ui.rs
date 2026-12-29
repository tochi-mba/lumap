//! Live interactive `DualShock` 4 / `XInput` controller vector graphic for the Game Mode card.
//! Drawn strictly with the REX palette (`INK`, `PANEL`, `RAISED`, `LINE`, `TEXT`, `MUTED`,
//! `SIGNAL`) so pressed buttons, triggers, analog sticks, and touchpad touches animate live.

use super::super::super::Editor;
use super::super::{missing, Actions};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::game::{RumblePulse, MAX_DEADZONE_PERCENT};
use lumap_sources::live_input::gamepad::{
    apply_deadzone, GamepadButtons, GamepadSource, GamepadState,
};
use std::time::Instant;

/// Draws the controller status header, live vector graphic, vibration controls, and Room Lamp.
#[allow(clippy::too_many_lines)]
pub fn widget(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let pad = editor.game.gamepad_state;
    let rumbling = editor
        .game
        .rumble_flash_until
        .is_some_and(|until| Instant::now() < until);
    let conn = pad.connected;
    let dz = f32::from(editor.project.game.stick_deadzone) / 100.0;
    let blink_on = lightbar_blink_on(editor.game.active_flash, ui.input(|i| i.time));
    let bar_rgb = if editor.project.blackout || !blink_on {
        [0, 0, 0]
    } else {
        player_light(editor)
    };
    let several = super::pads_ui::several(editor);

    let card = egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(Stroke::new(
            1.0,
            if rumbling {
                crate::theme::SIGNAL
            } else if conn || !editor.game.pads.pads.is_empty() {
                crate::theme::SIGNAL.linear_multiply(0.45)
            } else {
                crate::theme::LINE
            },
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let pills = header_pills(&pad, rumbling, editor.game.lamp_owner, several);
            let any = conn || !editor.game.pads.pads.is_empty();
            header_row(ui, any, &header_words(editor, several), &pills);
            ui.add_space(4.0);
            if several {
                // Several controllers: which is which comes first, Player 1's picture after.
                super::pads_ui::section(ui, editor, actions);
                ui.add_space(4.0);
            }
            let diagram_key = ui.make_persistent_id("lumap-gamepad-diagram-open");
            let show_diagram = if conn && !several {
                true
            } else {
                ui.data_mut(|d| d.get_temp::<bool>(diagram_key).unwrap_or(false))
            };
            if !conn || several {
                let mut open = show_diagram;
                if ui
                    .small_button(if open {
                        "Hide controller diagram"
                    } else {
                        "Show controller diagram"
                    })
                    .clicked()
                {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(diagram_key, open));
                }
            }
            if show_diagram {
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(crate::theme::INK)
                    .stroke(Stroke::new(
                        1.0,
                        if rumbling {
                            crate::theme::SIGNAL.linear_multiply(0.85)
                        } else {
                            crate::theme::LINE
                        },
                    ))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.centered_and_justified(|ui| {
                            draw_controller_graphic(
                                ui,
                                &pad,
                                rumbling,
                                editor.game.active_rumble_motors,
                                bar_rgb,
                                dz,
                            );
                        });
                    });
            }
            ui.add_space(4.0);
            if conn && show_diagram {
                telemetry_row(ui, &pad, &editor.player_raw_pad(), dz);
            } else if !conn && !several {
                ui.label(
                    RichText::new(
                        "No controller connected. Use your phone or use your hands on the camera \
                         to play.",
                    )
                    .weak()
                    .small(),
                );
            }
            ui.add_space(4.0);
            if !several {
                super::pads_ui::section(ui, editor, actions);
                ui.add_space(4.0);
            }
            vibration_row(ui, editor);
            super::haptic_studio::section(ui, editor);
            ui.add_space(4.0);
            deadzone_row(ui, editor);
            sticks_row(ui, editor);
            if !several {
                ui.add_space(4.0);
                location_row(ui, editor, actions);
            }
        });
    super::controller_menu::card(&card.response, editor, actions);
}

/// The sticks as the game reads them (centred on their rest, after the deadzone), the
/// triggers and the touchpad, with the raw stick reading small and muted beside them.
fn telemetry_row(ui: &mut egui::Ui, pad: &GamepadState, raw: &GamepadState, dz: f32) {
    ui.horizontal_wrapped(|ui| {
        let mut tel = format!(
            "LX {:+.2} · LY {:+.2} · L2 {:>3}% · R2 {:>3}%",
            apply_deadzone(pad.left_x, dz),
            apply_deadzone(pad.left_y, dz),
            (u16::from(pad.lt) * 100) / 255,
            (u16::from(pad.rt) * 100) / 255
        );
        if let Some((tx, ty)) = pad.touch {
            use std::fmt::Write;
            let _ = write!(tel, " · TP ({tx:.2},{ty:.2})");
        }
        ui.label(RichText::new(tel).monospace().weak().small());
        ui.label(
            RichText::new(format!("raw {:+.2} {:+.2}", raw.left_x, raw.left_y))
                .monospace()
                .small()
                .color(crate::theme::MUTED),
        )
        .on_hover_text(
            "The left stick as the controller sends it, before its rest and the deadzone",
        );
    });
}

/// The label of the button that measures where the sticks rest.
pub const CENTRE_STICKS: &str = "Centre sticks";

/// "Centre sticks", with the drift line beside it when a stick rests off the middle, and what
/// the last centring came to.
fn sticks_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let conn = editor.game.gamepad_state.connected;
    let centring = editor.centring_sticks();
    ui.horizontal_wrapped(|ui| {
        if let Some(line) = editor.stick_drift_line() {
            ui.label(RichText::new(line).small().strong());
        }
        let clicked = ui
            .add_enabled(conn && !centring, egui::Button::new(CENTRE_STICKS).small())
            .on_hover_text(
                "Let go of the controller: lumap reads where the sticks rest for a second and \
                 takes that off from now on, on this computer",
            )
            .on_disabled_hover_text(if conn {
                "Centring now: hands off the controller."
            } else {
                "Connect a controller to centre its sticks."
            })
            .clicked();
        if clicked {
            editor.centre_sticks();
        }
    });
    if let Some(note) = &editor.game.sticks.note {
        ui.label(RichText::new(note.as_str()).small().weak());
    }
}

/// Shortens the slider that comes next to what is left of the row, its value included: too wide
/// a row pushes the whole card out of a narrow panel.
fn fit_slider(ui: &mut egui::Ui) {
    let value = ui.spacing().interact_size.x + 24.0;
    let left = ui.available_size_before_wrap().x - value;
    let spacing = ui.spacing_mut();
    spacing.slider_width = spacing.slider_width.min(left.max(40.0));
}

fn deadzone_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut dz = editor.project.game.stick_deadzone;
    ui.horizontal_wrapped(|ui| {
        let dz_lbl = ui.label(RichText::new("Stick deadzone").small());
        fit_slider(ui);
        let dz_r = ui
            .add(egui::Slider::new(&mut dz, 0..=MAX_DEADZONE_PERCENT).suffix("%"))
            .labelled_by(dz_lbl.id);
        if dz_r.changed() {
            editor.game_settings_live(false, |g| g.stick_deadzone = dz);
        }
        if dz_r.drag_stopped() || dz_r.lost_focus() {
            editor.commit();
        }
    });
}

fn location_row(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    super::locate_ui::row(
        ui,
        editor,
        actions,
        "Room Breaker and the Light Bridge use where it sits.",
    );
}

fn lightbar_blink_on(flash: (u8, u8), time_s: f64) -> bool {
    let (on, off) = flash;
    if on == 0 || off == 0 {
        return true;
    }
    let on_s = f64::from(on) * 0.01;
    let period_s = on_s + f64::from(off) * 0.01;
    (time_s.rem_euclid(period_s)) < on_s
}

fn vibration_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut vib = editor.project.game.vibration;
    let mut pct = editor.project.game.vibration_percent;
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut vib, "Vibration")
            .on_hover_text("Enable dual-motor controller rumble via DS4Windows / XInput")
            .changed()
        {
            editor.game_settings(|g| g.vibration = vib);
            if !vib {
                editor.trigger_rumble(RumblePulse::STOP);
            }
        }
        let lbl = ui.label(RichText::new("Strength").weak().small());
        fit_slider(ui);
        let slider = ui
            .add_enabled(vib, egui::Slider::new(&mut pct, 0..=100).suffix("%"))
            .labelled_by(lbl.id)
            .on_hover_text("Scales rumble strength for Room Breaker and /game/rumble")
            .on_disabled_hover_text("Tick Vibration to set its strength.");
        if slider.changed() {
            editor.game_settings_live(false, |g| g.vibration_percent = pct);
        }
        if slider.drag_stopped() || slider.lost_focus() {
            editor.commit();
        }
        if ui
            .add_enabled(
                vib && !editor.project.blackout,
                egui::Button::new("Test rumble"),
            )
            .on_hover_text("Fire full-power 500ms dual-motor vibration test")
            .on_disabled_hover_text(if vib {
                "Blackout is on: clear it to test the rumble."
            } else {
                "Tick Vibration to test it."
            })
            .clicked()
        {
            editor.trigger_rumble(RumblePulse::MAX);
        }
    });
    missing::vibration(ui, editor, "set its strength and test it");
    if editor.project.game.vibration {
        missing::blackout(ui, editor, "test the rumble");
    }
}

/// What Player 1's light bar shows: the room's light while one controller does everything,
/// its own once lamps do that.
fn player_light(editor: &Editor) -> [u8; 3] {
    let pads = &editor.game.pads;
    let player = pads.lookup.player1().and_then(|i| pads.pads.get(i));
    player
        .filter(|_| pads.room_is_separate())
        .and_then(|p| pads.live.get(&p.id)?.light)
        .map_or(editor.game.active_lightbar, |(rgb, _, _)| rgb)
}

/// The header's pills, right to left as they are drawn: the lamp owner first, the source last.
/// With `several` controllers, what is about one of them is on its own card instead.
fn header_pills(
    pad: &GamepadState,
    rumbling: bool,
    lamp_owner: &str,
    several: bool,
) -> Vec<(String, crate::theme::PillTone)> {
    use crate::theme::PillTone;
    let mut pills = vec![(
        lamp_owner.to_string(),
        if lamp_owner == "Game" || lamp_owner == "Ambient" {
            PillTone::Signal
        } else {
            PillTone::Neutral
        },
    )];
    if rumbling {
        pills.push(("Rumble".into(), PillTone::Signal));
    }
    if several {
        return pills;
    }
    if pad.hid_connected {
        pills.push(("HID".into(), PillTone::Neutral));
    }
    if let Some((words, tone)) = super::pad_card::battery_pill(pad) {
        pills.push((words.into(), tone));
    }
    let proto = match pad.source {
        GamepadSource::None => "Off",
        GamepadSource::XInput | GamepadSource::Ds4Udp | GamepadSource::SonyHid => {
            pad.source.label()
        }
    };
    pills.push((
        proto.to_string(),
        if pad.connected {
            PillTone::Signal
        } else {
            PillTone::Neutral
        },
    ));
    pills
}

/// Whether a controller is connected, or how many are.
fn header_words(editor: &Editor, several: bool) -> String {
    match editor.game.pads.pads.len() {
        n if several && n > 1 => format!("{n} controllers connected"),
        0 if !editor.game.gamepad_state.connected => "No controller detected".into(),
        _ => "Controller connected".into(),
    }
}

/// A generous guess at how wide the header needs to be to hold the words and every pill on one
/// line (small text, the pills' margins and the spacing between them).
#[must_use]
pub fn header_width(words: &str, pills: &[String]) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let text = |t: &str| t.chars().count() as f32 * 7.0;
    let pills: f32 = pills.iter().map(|p| text(p) + 16.0 + 8.0).sum();
    8.0 + 8.0 + text(words) + 16.0 + pills
}

/// The status dot, "Controller connected" and the pills. On one line when there is room; at the
/// card's narrow width the pills go on a line of their own under the words, so nothing is drawn
/// over anything.
fn header_row(
    ui: &mut egui::Ui,
    connected: bool,
    words: &str,
    pills: &[(String, crate::theme::PillTone)],
) {
    let names: Vec<String> = pills.iter().map(|(t, _)| t.clone()).collect();
    let one_line = ui.available_width() >= header_width(words, &names);
    ui.horizontal(|ui| {
        let dot_col = if connected {
            crate::theme::SIGNAL
        } else {
            crate::theme::MUTED
        };
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
        ui.painter().circle_filled(dot_rect.center(), 4.0, dot_col);
        ui.label(RichText::new(words).small().strong());
        if one_line {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (text, tone) in pills {
                    crate::theme::pill_tone(ui, text, *tone);
                }
            });
        }
    });
    if !one_line {
        ui.horizontal_wrapped(|ui| {
            for (text, tone) in pills.iter().rev() {
                crate::theme::pill_tone(ui, text, *tone);
            }
        });
    }
}

#[allow(clippy::too_many_lines)]
fn draw_controller_graphic(
    ui: &mut egui::Ui,
    pad: &GamepadState,
    rumbling: bool,
    motors: (f32, f32),
    bar_rgb: [u8; 3],
    dz: f32,
) {
    let avail_w = ui.available_width().clamp(180.0, 248.0);
    let height = (avail_w * 0.54).clamp(96.0, 134.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, height), Sense::hover());
    let left_lit = stick_lit(pad.left_x, pad.left_y, dz);
    let right_lit = stick_lit(pad.right_x, pad.right_y, dz);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Image,
            true,
            format!(
                "Controller diagram, left stick {}, right stick {}",
                if left_lit { "moved" } else { "at rest" },
                if right_lit { "moved" } else { "at rest" }
            ),
        )
    });
    let p = ui.painter();

    let ink = crate::theme::INK;
    let body = crate::theme::PANEL;
    let line = crate::theme::LINE;
    let text = crate::theme::TEXT;
    let muted = crate::theme::MUTED;
    let sig = crate::theme::SIGNAL;
    let conn_border = if rumbling || pad.connected {
        sig.linear_multiply(if rumbling { 0.95 } else { 0.7 })
    } else {
        line
    };

    // Helper mapping normalised (0..1, 0..1) inside `rect` to screen coordinates.
    let at = |nx: f32, ny: f32| {
        Pos2::new(
            rect.min.x + nx * rect.width(),
            rect.min.y + ny * rect.height(),
        )
    };
    let s = rect.width() / 228.0;

    if rumbling {
        draw_rumble_arcs(p, rect, sig, motors.0, motors.1);
    }

    // L2 / R2 analog trigger bars (top shoulders).
    draw_trigger_bar(
        p,
        Rect::from_min_max(at(0.16, 0.02), at(0.32, 0.08)),
        pad.lt,
        ink,
        sig,
        line,
    );
    draw_trigger_bar(
        p,
        Rect::from_min_max(at(0.68, 0.02), at(0.84, 0.08)),
        pad.rt,
        ink,
        sig,
        line,
    );

    // L1 / R1 bumpers.
    let l1_col = if pad.buttons.has(GamepadButtons::L1) {
        sig
    } else {
        body
    };
    let r1_col = if pad.buttons.has(GamepadButtons::R1) {
        sig
    } else {
        body
    };
    p.rect(
        Rect::from_min_max(at(0.14, 0.11), at(0.33, 0.19)),
        CornerRadius::same(4),
        l1_col,
        Stroke::new(1.0, conn_border),
        egui::StrokeKind::Middle,
    );
    p.rect(
        Rect::from_min_max(at(0.67, 0.11), at(0.86, 0.19)),
        CornerRadius::same(4),
        r1_col,
        Stroke::new(1.0, conn_border),
        egui::StrokeKind::Middle,
    );

    // DualShock 4 shell: angled grips + main body bridge.
    let left_grip = [
        at(0.08, 0.34),
        at(0.28, 0.24),
        at(0.30, 0.72),
        at(0.16, 0.94),
        at(0.05, 0.84),
    ];
    let right_grip = [
        at(0.92, 0.34),
        at(0.95, 0.84),
        at(0.84, 0.94),
        at(0.70, 0.72),
        at(0.72, 0.24),
    ];
    for grip in [&left_grip, &right_grip] {
        p.add(egui::Shape::convex_polygon(
            grip.to_vec(),
            body,
            Stroke::new(1.2, conn_border),
        ));
    }
    let bridge = Rect::from_min_max(at(0.14, 0.18), at(0.86, 0.68));
    p.rect(
        bridge,
        CornerRadius::same((16.0 * s).round() as u8),
        body,
        Stroke::new(1.2, conn_border),
        egui::StrokeKind::Middle,
    );
    // Left/right circular wing pods.
    p.circle(
        at(0.21, 0.42),
        29.0 * s,
        body,
        Stroke::new(1.2, conn_border),
    );
    p.circle(
        at(0.79, 0.42),
        29.0 * s,
        body,
        Stroke::new(1.2, conn_border),
    );

    // Top lightbar strip (renders live active lightbar RGB & flash state).
    let bar = Rect::from_min_max(at(0.37, 0.145), at(0.63, 0.195));
    let bar_lit = bar_rgb != [0, 0, 0];
    let bar_col = if bar_lit {
        Color32::from_rgb(bar_rgb[0], bar_rgb[1], bar_rgb[2])
    } else {
        ink
    };
    if bar_lit {
        p.rect_filled(
            bar.expand(2.0),
            CornerRadius::same(4),
            bar_col.linear_multiply(0.35),
        );
    }
    p.rect(
        bar,
        CornerRadius::same(2),
        bar_col,
        Stroke::new(1.0, if bar_lit { bar_col } else { line }),
        egui::StrokeKind::Middle,
    );

    // Central Touchpad.
    let tp_rect = Rect::from_min_max(at(0.36, 0.22), at(0.64, 0.50));
    let tp_stroke = if pad.touch.is_some() {
        Stroke::new(1.6, sig)
    } else {
        Stroke::new(1.0, line)
    };
    p.rect(
        tp_rect,
        CornerRadius::same(5),
        ink,
        tp_stroke,
        egui::StrokeKind::Middle,
    );
    if let Some((tx, ty)) = pad.touch {
        let dot = Pos2::new(
            tp_rect.min.x + tx.clamp(0.0, 1.0) * tp_rect.width(),
            tp_rect.min.y + ty.clamp(0.0, 1.0) * tp_rect.height(),
        );
        p.circle_filled(dot, 6.5 * s, sig.linear_multiply(0.35));
        p.circle_filled(dot, 3.2 * s, sig);
    }

    // Share & Options pills.
    draw_pill_btn(
        p,
        Rect::from_min_max(at(0.31, 0.25), at(0.34, 0.34)),
        pad.buttons.has(GamepadButtons::SHARE),
        ink,
        sig,
        line,
    );
    draw_pill_btn(
        p,
        Rect::from_min_max(at(0.66, 0.25), at(0.69, 0.34)),
        pad.buttons.has(GamepadButtons::OPTIONS),
        ink,
        sig,
        line,
    );

    // Left D-pad cross.
    let dc = at(0.21, 0.42);
    let arm = 8.5 * s;
    let thick = 6.5 * s;
    draw_dpad_arm(
        p,
        Rect::from_center_size(dc + Vec2::new(0.0, -arm), Vec2::new(thick, arm)),
        pad.buttons.has(GamepadButtons::DPAD_UP),
        ink,
        sig,
        line,
    );
    draw_dpad_arm(
        p,
        Rect::from_center_size(dc + Vec2::new(0.0, arm), Vec2::new(thick, arm)),
        pad.buttons.has(GamepadButtons::DPAD_DOWN),
        ink,
        sig,
        line,
    );
    draw_dpad_arm(
        p,
        Rect::from_center_size(dc + Vec2::new(-arm, 0.0), Vec2::new(arm, thick)),
        pad.buttons.has(GamepadButtons::DPAD_LEFT),
        ink,
        sig,
        line,
    );
    draw_dpad_arm(
        p,
        Rect::from_center_size(dc + Vec2::new(arm, 0.0), Vec2::new(arm, thick)),
        pad.buttons.has(GamepadButtons::DPAD_RIGHT),
        ink,
        sig,
        line,
    );
    p.rect_filled(Rect::from_center_size(dc, Vec2::splat(thick)), 0.0, ink);

    // Right face buttons (Triangle, Circle, Cross, Square).
    let fc = at(0.79, 0.42);
    let pal = PadPalette {
        ink,
        cap: body,
        sig,
        text,
        muted,
        line,
    };
    let fo = 11.5 * s;
    let fr = 5.2 * s;
    draw_face_btn(
        p,
        fc + Vec2::new(0.0, -fo),
        fr,
        pad.buttons.has(GamepadButtons::NORTH),
        FaceGlyph::Triangle,
        pal,
    );
    draw_face_btn(
        p,
        fc + Vec2::new(fo, 0.0),
        fr,
        pad.buttons.has(GamepadButtons::EAST),
        FaceGlyph::Circle,
        pal,
    );
    draw_face_btn(
        p,
        fc + Vec2::new(0.0, fo),
        fr,
        pad.buttons.has(GamepadButtons::SOUTH),
        FaceGlyph::Cross,
        pal,
    );
    draw_face_btn(
        p,
        fc + Vec2::new(-fo, 0.0),
        fr,
        pad.buttons.has(GamepadButtons::WEST),
        FaceGlyph::Square,
        pal,
    );

    // Left & Right Analog Thumbsticks.
    draw_stick(
        p,
        at(0.36, 0.66),
        12.5 * s,
        [pad.left_x, pad.left_y],
        pad.buttons.has(GamepadButtons::L3) || left_lit,
        pad.buttons.has(GamepadButtons::L3),
        pal,
    );
    draw_stick(
        p,
        at(0.64, 0.66),
        12.5 * s,
        [pad.right_x, pad.right_y],
        pad.buttons.has(GamepadButtons::R3) || right_lit,
        pad.buttons.has(GamepadButtons::R3),
        pal,
    );
}

fn draw_rumble_arcs(p: &egui::Painter, rect: Rect, sig: Color32, left: f32, right: f32) {
    let pt = |nx: f32, ny: f32| {
        Pos2::new(
            rect.min.x + nx * rect.width(),
            rect.min.y + ny * rect.height(),
        )
    };
    if left > 0.05 {
        let outer = Stroke::new(1.5, sig.linear_multiply(0.55 * left));
        let inner = Stroke::new(1.8, sig.linear_multiply(left.max(0.4)));
        p.line_segment([pt(0.035, 0.44), pt(0.015, 0.58)], inner);
        p.line_segment([pt(0.015, 0.58), pt(0.025, 0.72)], inner);
        p.line_segment([pt(0.015, 0.39), pt(0.002, 0.58)], outer);
        p.line_segment([pt(0.002, 0.58), pt(0.012, 0.76)], outer);
    }
    if right > 0.05 {
        let outer = Stroke::new(1.5, sig.linear_multiply(0.55 * right));
        let inner = Stroke::new(1.8, sig.linear_multiply(right.max(0.4)));
        p.line_segment([pt(0.965, 0.44), pt(0.985, 0.58)], inner);
        p.line_segment([pt(0.985, 0.58), pt(0.975, 0.72)], inner);
        p.line_segment([pt(0.985, 0.39), pt(0.998, 0.58)], outer);
        p.line_segment([pt(0.998, 0.58), pt(0.988, 0.76)], outer);
    }
}

fn draw_trigger_bar(
    p: &egui::Painter,
    rect: Rect,
    value: u8,
    bg: Color32,
    fill: Color32,
    line: Color32,
) {
    p.rect(
        rect,
        CornerRadius::same(2),
        bg,
        Stroke::new(1.0, line),
        egui::StrokeKind::Middle,
    );
    if value > 0 {
        let frac = f32::from(value) / 255.0;
        let filled = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.min.x + rect.width() * frac, rect.max.y),
        );
        p.rect_filled(filled, CornerRadius::same(2), fill);
    }
}

fn draw_pill_btn(
    p: &egui::Painter,
    rect: Rect,
    pressed: bool,
    bg: Color32,
    sig: Color32,
    line: Color32,
) {
    p.rect(
        rect,
        CornerRadius::same(3),
        if pressed { sig } else { bg },
        Stroke::new(1.0, if pressed { sig } else { line }),
        egui::StrokeKind::Middle,
    );
}

fn draw_dpad_arm(
    p: &egui::Painter,
    rect: Rect,
    pressed: bool,
    bg: Color32,
    sig: Color32,
    line: Color32,
) {
    p.rect(
        rect,
        CornerRadius::same(2),
        if pressed { sig } else { bg },
        Stroke::new(1.0, if pressed { sig } else { line }),
        egui::StrokeKind::Middle,
    );
}

#[derive(Clone, Copy)]
enum FaceGlyph {
    Triangle,
    Circle,
    Cross,
    Square,
}

#[derive(Clone, Copy)]
struct PadPalette {
    ink: Color32,
    cap: Color32,
    sig: Color32,
    text: Color32,
    muted: Color32,
    line: Color32,
}

fn draw_face_btn(
    p: &egui::Painter,
    center: Pos2,
    r: f32,
    pressed: bool,
    glyph: FaceGlyph,
    pal: PadPalette,
) {
    let PadPalette {
        ink,
        sig,
        text,
        muted,
        line,
        ..
    } = pal;
    p.circle(
        center,
        r,
        if pressed { sig } else { ink },
        Stroke::new(1.0, if pressed { sig } else { line }),
    );
    let gcol = if pressed {
        ink
    } else if text != Color32::TRANSPARENT {
        muted
    } else {
        line
    };
    let gr = r * 0.48;
    let stroke = Stroke::new(1.2, gcol);
    match glyph {
        FaceGlyph::Circle => {
            p.circle_stroke(center, gr, stroke);
        }
        FaceGlyph::Cross => {
            p.line_segment(
                [center + Vec2::new(-gr, -gr), center + Vec2::new(gr, gr)],
                stroke,
            );
            p.line_segment(
                [center + Vec2::new(gr, -gr), center + Vec2::new(-gr, gr)],
                stroke,
            );
        }
        FaceGlyph::Square => {
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::splat(gr * 1.8)),
                0.0,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        FaceGlyph::Triangle => {
            let pts = vec![
                center + Vec2::new(0.0, -gr),
                center + Vec2::new(gr, gr * 0.85),
                center + Vec2::new(-gr, gr * 0.85),
            ];
            p.add(egui::Shape::closed_line(pts, stroke));
        }
    }
}

/// True when a stick (centred on its rest) is out of the deadzone ring `dz`: the same test the
/// device cards draw their ring with.
#[must_use]
pub fn stick_lit(x: f32, y: f32, dz: f32) -> bool {
    x.hypot(y) > dz
}

fn draw_stick(
    p: &egui::Painter,
    center: Pos2,
    well_r: f32,
    axes: [f32; 2],
    active: bool,
    clicked: bool,
    pal: PadPalette,
) {
    let [x, y] = axes;
    let PadPalette {
        ink,
        cap,
        sig,
        line,
        ..
    } = pal;
    p.circle(center, well_r, ink, Stroke::new(1.0, line));
    let travel = well_r * 0.42;
    let pos = center + Vec2::new(x.clamp(-1.0, 1.0) * travel, -y.clamp(-1.0, 1.0) * travel);
    p.circle(
        pos,
        well_r * 0.62,
        if clicked { sig } else { cap },
        Stroke::new(
            if active { 1.6 } else { 1.0 },
            if active { sig } else { line },
        ),
    );
}
