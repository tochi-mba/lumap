//! Where the keyboard is: a ring round whatever has the focus, the same on every widget
//! whatever its own colours are, and the menu key, which opens the focused widget's right-click
//! menu. Both are one egui plugin, so no widget has to remember them.
//!
//! Only the editor's own window has them: a projector's window never gets a ring.

use super::TEXT;
use eframe::egui::{self, Event, Key, PointerButton, Response, Stroke, StrokeKind, ViewportId};

/// Points between the widget and its ring. Without the gap a light ring on a signal-coloured
/// button would not stand out.
const GAP: f32 = 2.0;
/// The ring's own width, in points.
const WIDTH: f32 = 2.0;
/// How round the ring's corners are.
const ROUND: f32 = 6.0;

/// The plugin [`super::apply`] installs.
pub(super) struct Focus;

/// The widget that has the keyboard, where it was last drawn.
fn focused(ctx: &egui::Context) -> Option<Response> {
    let id = ctx.memory(egui::Memory::focused)?;
    ctx.read_response(id)
        .filter(|r| r.interact_rect.is_positive())
}

fn is_menu_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Menu,
            pressed: true,
            ..
        }
    )
}

impl egui::Plugin for Focus {
    fn debug_name(&self) -> &'static str {
        "lumap-focus"
    }

    /// The menu key is a right-click in the middle of the focused widget, so every menu that a
    /// right-click opens there opens with it too.
    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id != ViewportId::ROOT || !input.events.iter().any(is_menu_key) {
            return;
        }
        let Some(widget) = focused(ctx) else {
            return;
        };
        let pos = widget.interact_rect.center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        input.events.retain(|e| !is_menu_key(e));
        input
            .events
            .extend([Event::PointerMoved(pos), button(true), button(false)]);
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        // A text field shows the keyboard by its caret and its own edge.
        if ctx.viewport_id() != ViewportId::ROOT || ctx.text_edit_focused() {
            return;
        }
        let Some(widget) = focused(ctx) else {
            return;
        };
        // No further than the part of the widget that is in view: a ring round a row that is
        // scrolled half away does not lie over what is above the list.
        ctx.layer_painter(widget.layer_id)
            .with_clip_rect(widget.interact_rect.expand(GAP + WIDTH))
            .rect_stroke(
                widget.rect.expand(GAP),
                ROUND,
                Stroke::new(WIDTH, TEXT),
                StrokeKind::Outside,
            );
    }
}

/// Whether the last frame `h` drew has the focus ring round `widget`, for tests.
#[cfg(test)]
pub(crate) fn has_ring<S>(h: &egui_kittest::Harness<'_, S>, widget: egui::Rect) -> bool {
    h.output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            egui::Shape::Rect(r) if r.stroke == Stroke::new(WIDTH, TEXT) => {
                let inside = r.rect.shrink(GAP);
                inside.min.distance(widget.min) < 1.0 && inside.max.distance(widget.max) < 1.0
            }
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::super::{
        apply, choice, danger_button, danger_button_small, interactive_pill, primary_button,
        primary_button_enabled, primary_button_large, primary_button_wide, toggle, PillTone,
    };
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;

    #[derive(Default)]
    struct Seen {
        on: bool,
        text: String,
        copied: usize,
    }

    fn harness() -> Harness<'static, Seen> {
        Harness::builder()
            .with_size(egui::vec2(420.0, 520.0))
            .build_ui_state(
                |ui, seen: &mut Seen| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.button("Plain").context_menu(|ui| {
                        if ui.button("Copy it").clicked() {
                            seen.copied += 1;
                            ui.close();
                        }
                    });
                    primary_button(ui, "Primary");
                    primary_button_wide(ui, "Wide", 200.0);
                    primary_button_large(ui, "Large");
                    primary_button_enabled(ui, true, "Ready", "");
                    danger_button(ui, "Danger");
                    interactive_pill(ui, "Pill", PillTone::Live);
                    danger_button_small(ui, "Take away");
                    toggle(ui, &mut seen.on, "Switch");
                    choice(ui, true, "Choice");
                    let caption = ui.label("Words");
                    ui.text_edit_singleline(&mut seen.text)
                        .labelled_by(caption.id);
                },
                Seen::default(),
            )
    }

    /// The widgets that have the ring now, of `NAMES` and the text field.
    fn ringed(h: &Harness<'static, Seen>) -> Vec<&'static str> {
        let field = h.get_by_role_and_label(egui::Role::TextInput, "Words");
        NAMES
            .into_iter()
            .map(|name| (name, h.get_by_label(name).rect()))
            .chain([("Words", field.rect())])
            .filter(|(_, rect)| has_ring(h, *rect))
            .map(|(name, _)| name)
            .collect()
    }

    const NAMES: [&str; 10] = [
        "Plain",
        "Primary",
        "Wide",
        "Large",
        "Ready",
        "Danger",
        "Pill",
        "Take away",
        "Switch",
        "Choice",
    ];

    #[test]
    fn every_branded_widget_has_the_same_ring_while_it_has_the_keyboard() {
        let mut h = harness();
        h.run_steps(3);
        assert!(ringed(&h).is_empty(), "nothing has the keyboard");
        for name in NAMES {
            h.get_by_label(name).focus();
            h.run_steps(3);
            assert_eq!(ringed(&h), [name]);
        }
        h.get_by_role_and_label(egui::Role::TextInput, "Words")
            .focus();
        h.run_steps(3);
        assert!(ringed(&h).is_empty(), "a text field has its caret");
    }

    #[test]
    fn the_menu_key_opens_the_right_click_menu_of_what_has_the_keyboard() {
        let mut h = harness();
        h.run_steps(3);
        h.key_press(Key::Menu);
        h.run_steps(3);
        assert!(h.query_by_label("Copy it").is_none(), "nothing is focused");

        h.get_by_label("Danger").focus();
        h.run_steps(3);
        h.key_press(Key::Menu);
        h.run_steps(3);
        assert!(h.query_by_label("Copy it").is_none(), "it has no menu");

        h.get_by_label("Plain").focus();
        h.run_steps(3);
        h.key_press(Key::Menu);
        h.run_steps(3);
        h.get_by_label("Copy it").click();
        h.run_steps(3);
        assert_eq!(h.state().copied, 1);
    }
}
