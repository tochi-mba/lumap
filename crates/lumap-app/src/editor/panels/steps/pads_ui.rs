//! The controller card's device list: one small card per connected controller with its role,
//! an Identify button, its sticks inside the deadzone ring and its trigger fills, plus the
//! hub's hints about the `DS4Windows` setup.

use super::super::super::Editor;
use eframe::egui::{self, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::haptics::ControllerRole;
use lumap_session::state::pads::PadView;

/// The section's heading.
pub const CONTROLLERS: &str = "Controllers and roles";
/// Shown with no controller in the list.
pub const NO_CONTROLLERS: &str = "No controller connected.";
/// Why Identify is greyed out.
pub const IDENTIFY_BLACKOUT: &str = "Blackout is on: clear it to buzz a controller.";

/// The role menu's label for one pad.
#[must_use]
pub fn role_label(pad: &PadView) -> String {
    format!("Role of {}", pad.label)
}

/// The Identify button's label for one pad.
#[must_use]
pub fn identify_label(pad: &PadView) -> String {
    format!("Identify {}", pad.label)
}

/// Draws the device cards and the setup hints.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, CONTROLLERS);
    let pads = editor.game.pads.pads.clone();
    if pads.is_empty() && !editor.game.gamepad_state.connected {
        ui.label(RichText::new(NO_CONTROLLERS).weak().small());
    }
    let dz = f32::from(editor.project.game.stick_deadzone) / 100.0;
    for pad in &pads {
        device_card(ui, editor, pad, dz);
    }
    if pads.len() > 1 {
        ui.label(
            RichText::new(
                "Player 1 plays the games. The room lamp pad (else Player 1) pulses the room \
                 effects, holds the light bar and is the one to locate. The show remote (else \
                 Player 1) fires the controller rules.",
            )
            .weak()
            .small(),
        );
    }
    for hint in editor.game.pads.hints.clone() {
        ui.label(RichText::new(hint).weak().small());
    }
}

fn device_card(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView, dz: f32) {
    let card = egui::Frame::new()
        .fill(crate::theme::PANEL)
        .stroke(Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&pad.label).small().strong());
                if let Some(bat) = pad.state.battery {
                    crate::theme::pill_tone(
                        ui,
                        &format!("{} battery {bat}", pad.label),
                        crate::theme::PillTone::Neutral,
                    );
                }
                if pad.auto {
                    ui.label(RichText::new("(free seat)").weak().small());
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut role = pad.role;
                egui::ComboBox::from_label(role_label(pad))
                    .selected_text(role.label())
                    .show_ui(ui, |ui| {
                        for r in ControllerRole::ALL {
                            ui.selectable_value(&mut role, r, r.label());
                        }
                    });
                if role != pad.role {
                    editor.bind_pad_role(&pad.id, role);
                }
                let blackout = editor.project.blackout;
                if ui
                    .add_enabled(!blackout, egui::Button::new(identify_label(pad)))
                    .on_hover_text(
                        "Buzzes this controller so you can tell it apart; the light bar \
                         flashes on the controller holding the light link.",
                    )
                    .on_disabled_hover_text(IDENTIFY_BLACKOUT)
                    .clicked()
                {
                    editor.identify_pad(&pad.id);
                }
            });
            live_view(ui, pad, dz);
        });
    super::controller_menu::remember_pad_card(ui.ctx(), &pad.id, card.response.rect);
}

/// Both sticks inside their deadzone ring and both trigger fills, drawn small.
fn live_view(ui: &mut egui::Ui, pad: &PadView, dz: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(176.0, 40.0), Sense::hover());
    let p = ui.painter();
    let s = &pad.state;
    let stick = |c: Pos2, x: f32, y: f32| {
        let r = 16.0;
        p.circle(
            c,
            r,
            crate::theme::INK,
            Stroke::new(1.0, crate::theme::LINE),
        );
        p.circle_stroke(
            c,
            r * dz.clamp(0.0, 1.0),
            Stroke::new(1.0, crate::theme::MUTED),
        );
        let outside = x.hypot(y) > dz;
        let dot = c + Vec2::new(x.clamp(-1.0, 1.0) * r, -y.clamp(-1.0, 1.0) * r);
        let col = if outside {
            crate::theme::SIGNAL
        } else {
            crate::theme::MUTED
        };
        p.circle_filled(dot, 3.0, col);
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
            Stroke::new(1.0, crate::theme::LINE),
            egui::StrokeKind::Middle,
        );
        let fill = Rect::from_min_size(
            bar.min,
            Vec2::new(bar.width() * f32::from(v) / 255.0, bar.height()),
        );
        p.rect_filled(fill, CornerRadius::same(2), crate::theme::SIGNAL);
    }
}
