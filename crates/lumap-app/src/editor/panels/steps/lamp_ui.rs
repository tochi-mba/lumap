//! Unified Room Lamp & Granular Controller Lab UI controls: one four-tile Controller Lamp
//! selector (Follow Show, Ambient Glow, Light Bridge, Lamp off) over the stored `LampMode` and
//! `AmbientLampMode`, brightness and effects, the shade chips, the Light Bridge's readiness, and
//! the motor, pulse-rate and flash lab.

use super::super::super::Editor;
use super::super::{missing, Actions};
use eframe::egui::{self, RichText};
use lumap_core::game::{
    day_cycle_rgb, eval_light_bridge, BridgeReadiness, LampEffect, RumblePulse, MAX_RATE_HZ,
    MAX_RUMBLE_MS,
};
use lumap_core::haptics::{chip_hidden, priority_text, GlowKind, LampChoice, LampTile};
use lumap_session::state::lamps::RoomLamp;
use lumap_session::state::pads::listed;

/// Why the rumble buttons are greyed out.
const VIBRATION_OFF: &str =
    "Tick Vibration in the controller's settings (and clear Blackout) to feel these.";

/// The Follow Show tile's checkbox: hold the shade chips' colour (stored as Manual).
pub const HOLD_SHADE: &str = "Hold my shade";

/// The Ambient Glow and Light Bridge checkbox: keep glowing through shows (stored as Ambient).
pub const THROUGH_SHOWS: &str = "Glow through shows";

/// The badge beside the tiles; its tooltip is the lamp's priority order.
pub const PRIORITY_BADGE: &str = "Priority";

/// What the shade chips say when picking one switches the lamp to holding it.
pub const CHIP_SWITCHES: &str =
    "Picking a shade switches the lamp to Follow Show, holding your shade, so you see it.";

/// The checkbox that lets a Status tile alert flash the lamp.
pub const TILE_ALERT: &str = "Flash on tile alerts";

/// What the Paced breath chip says it follows: the Breath pacer on the wall (and its rhythm)
/// or the lamp's own breath.
#[must_use]
pub fn breath_hint(pace: Option<lumap_core::haptics::breath::BreathPace>) -> String {
    match pace {
        Some(pace) => format!("Following the Breath pacer ({})", pace.mode()),
        None => format!(
            "Its own {} s breath",
            lumap_core::haptics::BREATH_PERIOD_S / 2.0
        ),
    }
}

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

/// Draws the unified Room Lamp card (active owner, the Controller Lamp tiles and what each
/// needs, brightness/effects, the shade chips, and the granular motor/flash lab).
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
    tiles(ui, editor);
    tile_details(ui, editor, actions);
    ui.add_space(4.0);
    ui.separator();
    brightness_row(ui, editor);
    ui.add_space(4.0);
    lightbar_row(ui, editor);
    ui.add_space(4.0);
    granular_lab(ui, editor);
}

/// Picks `choice` for the lamp (one undo step) when it differs from what is stored.
pub(super) fn choose(editor: &mut Editor, choice: LampChoice) {
    if LampChoice::from_config(&editor.project.game.lightbar) != choice {
        editor.game_settings(|g| choice.apply(&mut g.lightbar));
    }
}

/// What pressing `tile` gives. "Lamp off" pressed again lights the lamp the way it was before.
fn pressed(ui: &egui::Ui, now: LampChoice, tile: LampTile) -> LampChoice {
    let key = egui::Id::unique("lumap-lamp-before-off");
    if tile != LampTile::Off {
        return now.with_tile(tile);
    }
    if now.tile == LampTile::Off {
        let before = ui.data(|d| d.get_temp::<LampChoice>(key));
        return before.unwrap_or_else(|| now.with_tile(LampTile::FollowShow));
    }
    ui.data_mut(|d| d.insert_temp(key, now));
    now.with_tile(LampTile::Off)
}

/// The four Controller Lamp tiles and the priority badge.
fn tiles(ui: &mut egui::Ui, editor: &mut Editor) {
    let now = LampChoice::from_config(&editor.project.game.lightbar);
    ui.horizontal_wrapped(|ui| {
        super::super::term_rich_label(
            ui,
            RichText::new("Controller Lamp").strong(),
            "Controller Lamp",
        );
        crate::theme::pill_tone(ui, PRIORITY_BADGE, crate::theme::PillTone::Neutral)
            .on_hover_text(priority_text());
    });
    ui.horizontal_wrapped(|ui| {
        for tile in LampTile::ALL {
            let r = crate::theme::choice(ui, now.tile == tile, tile.label());
            let r = crate::editor::panels::with_term_description(r, tile.label());
            let r = if now.tile == tile && tile == LampTile::Off {
                r.on_hover_text(format!(
                    "{} Press again to light it as it was.",
                    tile.help()
                ))
            } else {
                r.on_hover_text(tile.help())
            };
            if r.clicked() {
                choose(editor, pressed(ui, now, tile));
            }
            super::lamp_menu::attach(&r, editor);
        }
    });
    ui.label(RichText::new(now.tile.help()).weak().small());
}

/// What the chosen tile needs: Follow Show's hold, Ambient Glow's shade or sun, the Light
/// Bridge's readiness and locate row.
fn tile_details(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let now = LampChoice::from_config(&editor.project.game.lightbar);
    match now.tile {
        LampTile::FollowShow => {
            let mut hold = now.hold_shade;
            if super::super::with_term_description(ui.checkbox(&mut hold, HOLD_SHADE), HOLD_SHADE)
                .changed()
            {
                choose(
                    editor,
                    LampChoice {
                        hold_shade: hold,
                        ..now
                    },
                );
            }
        }
        LampTile::AmbientGlow => {
            glow_row(ui, editor, now);
            through_shows(ui, editor, now);
        }
        LampTile::LightBridge => {
            bridge_rows(ui, editor, actions);
            through_shows(ui, editor, now);
        }
        LampTile::Off => {}
    }
}

fn through_shows(ui: &mut egui::Ui, editor: &mut Editor, now: LampChoice) {
    let mut through = now.through_shows;
    if super::super::with_term_description(ui.checkbox(&mut through, THROUGH_SHOWS), THROUGH_SHOWS)
        .changed()
    {
        choose(
            editor,
            LampChoice {
                through_shows: through,
                ..now
            },
        );
    }
}

fn swatch(ui: &mut egui::Ui, rgb: [u8; 3]) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(
        r.center(),
        5.5,
        egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
    );
}

/// Ambient Glow's sub-toggle (Fixed shade / Solar Sun) and its shade or today's sun.
fn glow_row(ui: &mut egui::Ui, editor: &mut Editor, now: LampChoice) {
    ui.horizontal_wrapped(|ui| {
        for kind in GlowKind::ALL {
            let txt = RichText::new(kind.label()).small();
            let btn = if now.glow == kind {
                egui::Button::new(txt.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(txt)
            };
            if super::super::with_term_description(ui.add(btn), kind.label()).clicked() {
                choose(editor, LampChoice { glow: kind, ..now });
            }
        }
        match now.glow {
            GlowKind::Fixed => {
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
            GlowKind::SolarSun => {
                swatch(ui, day_cycle_rgb(editor.lamp_hour()));
                ui.label(RichText::new("Now").weak().small());
            }
        }
    });
    if now.glow == GlowKind::SolarSun {
        let note = match editor.today_sun() {
            Some(sun) => format!(
                "Follows today's sun: sunrise {}, sunset {}.",
                lumap_core::sun::format_hour(sun.sunrise),
                lumap_core::sun::format_hour(sun.sunset)
            ),
            None => "Walks through the day on fixed hours. Set the Ambient schedule to Follow \
                     real sun to follow today's sunrise and sunset."
                .to_string(),
        };
        ui.label(RichText::new(note).weak().small());
    }
}

/// Which of the lamps that were chosen the Light Bridge reaches; `None` with no lamp chosen,
/// or none reached yet.
#[must_use]
pub fn linked_lamps(editor: &Editor) -> Option<String> {
    if !editor.project.game.has_lamps() {
        return None;
    }
    let lamps = editor.room_lamps();
    let reached = |l: &&RoomLamp| l.here && BridgeReadiness::of(true, l.at.as_ref()).is_ready();
    let (linked, others): (Vec<&RoomLamp>, Vec<&RoomLamp>) = lamps.iter().partition(reached);
    let names = |lamps: &[&RoomLamp]| -> String {
        listed(&lamps.iter().map(|l| l.name.as_str()).collect::<Vec<_>>())
    };
    if linked.is_empty() {
        return None;
    }
    let mut words = format!(
        "Linked to {}: light flows between the ambient pieces (or the surfaces) and the lamps.",
        names(&linked)
    );
    if !others.is_empty() {
        use std::fmt::Write as _;
        let _ = write!(
            words,
            " Not linked: {}. Each needs to be switched on and located in a projector's light.",
            names(&others)
        );
    }
    Some(words)
}

/// The Light Bridge's readiness banner, its live phase once ready, and the locate row.
fn bridge_rows(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    let readiness = editor.light_bridge_readiness();
    ui.horizontal_wrapped(|ui| {
        let tone = if readiness.is_ready() {
            crate::theme::PillTone::Signal
        } else {
            crate::theme::PillTone::Neutral
        };
        crate::theme::pill_tone(ui, &readiness.banner(), tone);
        if readiness.is_ready() {
            let bridge = eval_light_bridge(editor.sources.time(), [0.5, 0.5], &[]);
            swatch(ui, bridge.lamp_rgb);
            ui.label(RichText::new(bridge.phase.label()).weak().small());
        }
    });
    let note = linked_lamps(editor).unwrap_or_else(|| match &readiness {
        BridgeReadiness::Ready { projector } => format!(
            "Linked to the controller on {projector}: light flows between the ambient pieces \
             (or the surfaces) and the controller."
        ),
        BridgeReadiness::OutsideBeam => "The controller was found outside every projector's \
             light: move it into one and locate it again. Until then the lamp glows the \
             steady ambient shade."
            .to_string(),
        BridgeReadiness::NotLocated | BridgeReadiness::ControllerOff => "Locate the controller \
             with the camera, or place it yourself, so projector light can enter and leave it. \
             Until then the lamp glows the steady ambient shade."
            .to_string(),
    });
    ui.label(RichText::new(note).weak().small());
    super::locate_ui::row(
        ui,
        editor,
        actions,
        "The Light Bridge passes light between it and the wall.",
    );
}

fn brightness_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let cur_eff = editor.project.game.lightbar.effect;
    let mut bri = editor.project.game.lightbar.brightness;
    ui.horizontal_wrapped(|ui| {
        let blbl = ui.label(RichText::new("Lamp glow").weak().small());
        let bri_r = ui
            .add(egui::Slider::new(&mut bri, 0..=100).suffix("%"))
            .labelled_by(blbl.id)
            .on_hover_text("Master brightness for the show, the ambient glow and your shade");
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
            if super::super::with_term_description(ui.add(btn), eff.label()).clicked() {
                editor.game_settings(|g| g.lightbar.effect = eff);
            }
        }
        if cur_eff == LampEffect::BreathSync {
            let mut felt = editor.project.game.lightbar.breath_rumble;
            if super::super::with_term_extra(
                ui.checkbox(&mut felt, "Feel each breath"),
                "Feel each breath",
                "A faint swell of the controller as each breath turns, while the ambient scene \
                 has the lamp.",
            )
            .changed()
            {
                editor.game_settings(|g| g.lightbar.breath_rumble = felt);
            }
        }
        let mut alert = editor.project.game.lightbar.tile_alert;
        if ui
            .checkbox(&mut alert, TILE_ALERT)
            .on_hover_text(
                "Flash the lamp once when a Status tile on the wall turns to something that \
                 needs eyes (a door open, a leak). A tile that reads On flashes it too.",
            )
            .changed()
        {
            editor.game_settings(|g| g.lightbar.tile_alert = alert);
        }
    });
    if cur_eff == LampEffect::BreathSync {
        ui.label(
            RichText::new(breath_hint(editor.wall_breath_pace()))
                .weak()
                .small(),
        )
        .on_hover_text(
            "The lamp breathes with a Breath pacer shown on the wall right now (an ambient \
             piece counts within its hours), else at its own steady pace.",
        );
    }
}

/// Sets the show shade to `rgb`; when another owner would cover it (lamp off, an ambient glow
/// all the time or between shows), also switches to Follow Show holding the shade, in the same
/// undo step, so the colour is seen at once instead of being overwritten next frame.
fn pick_shade(editor: &mut Editor, rgb: [u8; 3]) {
    #[allow(clippy::cast_possible_truncation)]
    let hidden = chip_hidden(&editor.project.game.lightbar, editor.ambient_mix() as f32);
    editor.game_settings(|g| {
        g.lightbar.rgb = rgb;
        if hidden {
            LampChoice {
                tile: LampTile::FollowShow,
                hold_shade: true,
                ..LampChoice::from_config(&g.lightbar)
            }
            .apply(&mut g.lightbar);
        }
    });
    let (on, off) = (
        editor.project.game.lightbar.flash_on,
        editor.project.game.lightbar.flash_off,
    );
    editor.set_lightbar(rgb, on, off);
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
    ];
    let mut rgb = editor.project.game.lightbar.rgb;
    #[allow(clippy::cast_possible_truncation)]
    let hidden = chip_hidden(&editor.project.game.lightbar, editor.ambient_mix() as f32);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Shade").weak().small());
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            pick_shade(editor, rgb);
        }
        for &(name, col) in CHIPS {
            let active = rgb == col;
            let text = RichText::new(name).small();
            let btn = if active {
                egui::Button::new(text.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(text)
            };
            let mut r = ui.add(btn);
            crate::theme::says_on(&r, active);
            if hidden {
                r = r.on_hover_text(CHIP_SWITCHES);
            }
            if r.clicked() {
                pick_shade(editor, col);
            }
        }
    });
    if hidden {
        ui.label(RichText::new(CHIP_SWITCHES).weak().small());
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
    egui::CollapsingHeader::new("Fine tuning")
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
                    .add_enabled(vib, egui::Button::new("Feel it"))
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
            if editor.project.game.vibration {
                missing::blackout(ui, editor, "feel these");
            } else {
                missing::vibration(ui, editor, "feel these");
            }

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
