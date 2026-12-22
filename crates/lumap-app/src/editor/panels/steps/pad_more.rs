//! What opens under More on a controller's card: its name, its role in full, what a lamp keeps
//! (its own colour, brightness, buzz and place), how it is connected, and its sticks.

use super::super::super::Editor;
use super::super::draft_field;
use super::pad_card::{
    clear_label, clear_place, lamp_button, named_button, named_danger, offers_place, place_button,
    show_runs, CLEAR_PLACE,
};
use super::pads_ui::SHOW_RUNS;
use crate::theme::{LINE, MUTED, SIGNAL};
use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::haptics::ControllerRole;
use lumap_session::state::pad_book::MAX_PAD_NAME;
use lumap_session::state::pads::PadView;
use lumap_sources::live_input::gamepad::GamepadSource;

/// Said on the card of a pad with no motion sensors.
pub const NO_MOTION: &str = "No motion sensors (XInput): it cannot be shaken or tilted.";
/// On the card of a controller that cannot rumble.
pub const NO_RUMBLE: &str = "It cannot buzz: Windows has four places for controllers of this \
     kind, and lumap has no line of its own to this one.";
/// Lets a lamp follow the room's colour.
pub const FOLLOW: &str = "Glow with the room's colour";
/// Lets a lamp buzz.
pub const MAY_BUZZ: &str = "Buzz when an arc strikes it";
/// The colour a lamp takes when it stops following a room that is dark.
const OWN_COLOUR: [u8; 3] = [255, 160, 72];

/// The role menu's name for one pad.
#[must_use]
pub fn role_label(name: &str) -> String {
    format!("Role of {name}")
}

/// The name of the field that takes a name for the controller now called `name`.
#[must_use]
pub fn name_label(name: &str) -> String {
    format!("Name of {name}")
}

/// The name of the slider that sets how bright the lamp `name` is.
#[must_use]
pub fn brightness_label(name: &str) -> String {
    format!("Brightness of {name}")
}

/// The name of the tick that lets the lamp `name` follow the room's colour.
#[must_use]
pub fn follow_label(name: &str) -> String {
    format!("{FOLLOW}: {name}")
}

/// The name of the tick that lets the lamp `name` buzz.
#[must_use]
pub fn buzz_label(name: &str) -> String {
    format!("{MAY_BUZZ}: {name}")
}

/// The button that measures where one pad's sticks rest.
#[must_use]
pub fn centre_label(name: &str) -> String {
    format!("Centre {name}")
}

/// The button that drops one pad's measured rest.
#[must_use]
pub fn forget_label(name: &str) -> String {
    format!("Forget centre of {name}")
}

/// A measured rest as the card shows it, muted: `rest LX +0.00 LY +0.15 RX +0.00 RY +0.00`.
#[must_use]
pub fn rest_line(rest: [f32; 4]) -> String {
    format!(
        "rest LX {:+.2} LY {:+.2} RX {:+.2} RY {:+.2}",
        rest[0], rest[1], rest[2], rest[3]
    )
}

/// How full a battery is, from what the controller calls it.
#[must_use]
pub fn battery_line(level: &str) -> String {
    let words = match level {
        "Dying" => "nearly flat".to_string(),
        other => other.to_lowercase(),
    };
    format!("Battery: {words}")
}

/// Whose name field takes the keyboard next.
fn focus_key() -> egui::Id {
    egui::Id::unique("lumap-pad-name-focus")
}

/// Puts the keyboard in the name field of the controller `id` once it is drawn.
pub(super) fn ask_for_name(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.insert_temp(focus_key(), id.to_string()));
}

/// Draws the rest of the card of `pad`; `alone` while it is the only controller.
pub(super) fn show(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView, alone: bool) {
    ui.separator();
    name_row(ui, editor, pad);
    role_row(ui, editor, pad, alone);
    if pad.role == ControllerRole::RoomLamp {
        lamp_settings(ui, editor, pad);
    }
    let light = if editor.light_link(&pad.id).is_some() {
        "lumap can light it"
    } else {
        "lumap has no light on it to reach"
    };
    ui.label(
        RichText::new(format!("Connected by {}: {light}.", pad.via))
            .small()
            .color(MUTED),
    );
    if let Some(battery) = pad.state.battery {
        let words = battery_line(battery);
        ui.label(RichText::new(words).small().color(MUTED));
    }
    if pad.rumble_slot.is_none() {
        ui.label(RichText::new(NO_RUMBLE).small().color(MUTED));
    }
    if pad.state.source == GamepadSource::XInput {
        ui.label(RichText::new(NO_MOTION).small().color(MUTED));
    }
    centre_row(ui, editor, pad);
    let dz = f32::from(editor.project.game.stick_deadzone) / 100.0;
    live_view(ui, pad, dz);
}

fn role_row(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView, alone: bool) {
    ui.horizontal_wrapped(|ui| {
        let mut role = pad.role;
        let pads = editor.game.pads.pads.len();
        let text = ui.label(RichText::new("Role").small());
        let r = ui
            .add_enabled_ui(!editor.show_mode, |ui| {
                egui::ComboBox::from_id_salt(("lumap-pad-role", &pad.id))
                    .selected_text(role.label())
                    .show_ui(ui, |ui| {
                        for r in ControllerRole::menu(pads) {
                            ui.selectable_value(&mut role, r, r.label());
                        }
                    })
                    .response
            })
            .inner
            .on_disabled_hover_text(SHOW_RUNS)
            .labelled_by(text.id);
        let name = role_label(&pad.label);
        let shown = pad.role.label();
        r.widget_info(|| {
            let mut info =
                egui::WidgetInfo::labeled(egui::Role::ComboBox, !editor.show_mode, &name);
            info.current_text_value = Some(shown.clone());
            info
        });
        if role != pad.role {
            editor.bind_pad_role(&pad.id, role);
        }
        if pad.auto && !alone {
            ui.label(RichText::new("(free seat)").weak().small());
        }
        if alone && pad.role != ControllerRole::RoomLamp {
            lamp_button(ui, editor, pad);
        }
    });
}

fn name_row(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let key = egui::Id::unique("lumap-pad-name-draft");
    let mut draft: Option<(String, String)> = ui
        .data_mut(|d| d.remove_temp::<Option<(String, String)>>(key))
        .flatten();
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(RichText::new("Name").small());
        let book = &editor.game.pads.book;
        let given = book.given_name(&pad.id).unwrap_or("").to_string();
        let (r, done) = draft_field(ui, &mut draft, &pad.id, &given, 130.0, &pad.label);
        let r = r.labelled_by(label.id);
        let called = name_label(&pad.label);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &called));
        let wanted = ui
            .data(|d| d.get_temp::<String>(focus_key()))
            .is_some_and(|id| id == pad.id);
        if wanted {
            r.request_focus();
            ui.data_mut(|d| d.remove::<String>(focus_key()));
        }
        if let Some(name) = done {
            editor.rename_pad(&pad.id, &name);
        }
    });
    if let Some((id, name)) = draft {
        let name: String = name.chars().take(MAX_PAD_NAME).collect();
        ui.data_mut(|d| d.insert_temp(key, Some((id, name))));
    }
}

/// A tick with the same words on every card and a name of its own.
fn named_tick(ui: &mut egui::Ui, on: &mut bool, text: &str, label: &str) -> egui::Response {
    let r = ui.checkbox(on, text);
    let now = *on;
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, now, label));
    r
}

/// Its own colour and brightness, whether it may buzz, and its place by hand.
fn lamp_settings(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let id = pad.id.as_str();
    let Some(lamp) = editor.project.game.lamp(id).cloned() else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        let mut follow = lamp.rgb.is_none();
        if named_tick(ui, &mut follow, FOLLOW, &follow_label(&pad.label))
            .on_hover_text("Untick it for a colour of its own through the whole show")
            .changed()
        {
            let room = editor.game.active_lightbar;
            let own = if room == [0, 0, 0] { OWN_COLOUR } else { room };
            editor.game_settings(|g| g.lamp_mut(id).rgb = (!follow).then_some(own));
        }
        if let Some(mut rgb) = lamp.rgb {
            let r = ui.color_edit_button_srgb(&mut rgb);
            let called = format!("Colour of {}", pad.label);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &called));
            if r.changed() {
                editor.game_settings(|g| g.lamp_mut(id).rgb = Some(rgb));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut brightness = lamp.brightness;
        let text = ui.label(RichText::new("Brightness").small());
        let r = ui
            .add(egui::Slider::new(&mut brightness, 5..=100).suffix("%"))
            .labelled_by(text.id);
        let called = brightness_label(&pad.label);
        r.widget_info(|| egui::WidgetInfo::slider(true, f64::from(brightness), &called));
        if r.changed() {
            editor.game_settings_live(false, |g| g.lamp_mut(id).brightness = brightness);
        }
        if r.drag_stopped() || r.lost_focus() {
            editor.commit();
        }
    });
    let mut buzz = lamp.rumble;
    if named_tick(ui, &mut buzz, MAY_BUZZ, &buzz_label(&pad.label))
        .on_hover_text("Untick it for one that could shake itself off its shelf")
        .changed()
    {
        editor.game_settings(|g| g.lamp_mut(id).rumble = buzz);
    }
    ui.horizontal_wrapped(|ui| {
        if !offers_place(editor, id) {
            place_button(ui, editor, id, &pad.label);
        }
        let clear = clear_label(&pad.label);
        if lamp.location.is_some()
            && named_danger(ui, show_runs(editor), CLEAR_PLACE, &clear).clicked()
        {
            clear_place(editor, id, &pad.label);
        }
    });
    if let Some(number) = editor.project.game.lamp_number(id) {
        ui.label(
            RichText::new(format!(
                "Other apps reach it at /game/lamp/{number}/rgb, /brightness and /rumble (OSC)"
            ))
            .small()
            .color(MUTED),
        );
    }
}

/// "Centre its sticks", the pad's stored rest (muted) and "Forget centre".
fn centre_row(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    let centring = editor.centring_pad().map(str::to_owned);
    let rest = editor.stick_rest_of(&pad.id);
    ui.horizontal_wrapped(|ui| {
        let busy = centring.as_deref().map(|id| {
            if id == pad.id {
                "Centring: hands off this controller."
            } else {
                "Centring another controller."
            }
        });
        if named_button(ui, busy, "Centre its sticks", &centre_label(&pad.label))
            .on_hover_text(
                "Let go of this controller: lumap reads where its sticks rest for a second and \
                 takes that off from now on, on this computer",
            )
            .clicked()
        {
            editor.centre_pad(&pad.id);
        }
        if let Some(rest) = rest {
            ui.label(RichText::new(rest_line(rest)).small().color(MUTED));
            if named_danger(ui, busy, "Forget centre", &forget_label(&pad.label))
                .on_hover_text(
                    "Reads this controller's sticks raw again: for a bad centre, or another \
                     controller that took over its slot",
                )
                .clicked()
            {
                editor.forget_stick_rest(&pad.id, &pad.label);
            }
        }
    });
}

/// Both sticks inside their deadzone ring and both trigger fills, drawn small.
fn live_view(ui: &mut egui::Ui, pad: &PadView, dz: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(176.0, 40.0), Sense::hover());
    let p = ui.painter();
    let s = &pad.state;
    let stick = |c: Pos2, x: f32, y: f32| {
        let r = 16.0;
        p.circle(c, r, crate::theme::INK, Stroke::new(1.0, LINE));
        p.circle_stroke(c, r * dz.clamp(0.0, 1.0), Stroke::new(1.0, MUTED));
        let outside = x.hypot(y) > dz;
        let dot = c + Vec2::new(x.clamp(-1.0, 1.0) * r, -y.clamp(-1.0, 1.0) * r);
        p.circle_filled(dot, 3.0, if outside { SIGNAL } else { MUTED });
    };
    stick(rect.min + Vec2::new(20.0, 20.0), s.left_x, s.left_y);
    stick(rect.min + Vec2::new(60.0, 20.0), s.right_x, s.right_y);
    for (i, v) in [s.lt, s.rt].into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let x0 = rect.min.x + 90.0 + i as f32 * 44.0;
        let bar = Rect::from_min_size(Pos2::new(x0, rect.min.y + 14.0), Vec2::new(38.0, 12.0));
        p.rect(
            bar,
            CornerRadius::same(2),
            crate::theme::INK,
            Stroke::new(1.0, LINE),
            egui::StrokeKind::Middle,
        );
        let fill = Rect::from_min_size(
            bar.min,
            Vec2::new(bar.width() * f32::from(v) / 255.0, bar.height()),
        );
        p.rect_filled(fill, CornerRadius::same(2), SIGNAL);
    }
}
