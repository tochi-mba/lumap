//! The *Tell the companion* box in the AI Companion card: what the person types is published on
//! the companion's event feed as a `user_message` event (see `state::companion_tell`); the card
//! says whether a connected AI or the Co-Pilot will answer.

use super::super::super::Editor;
use eframe::egui::{self, RichText};

/// The box's section title.
pub const TELL_HEADER: &str = "Tell the companion";
/// The message field's accessible label.
pub const TELL_FIELD: &str = "Message to the companion";
/// The send button.
pub const TELL_BUTTON: &str = "Tell it";

/// Where a typed message goes, shown on hover over the box and its button.
pub const TELL_PRIVACY: &str = "Your message goes on the companion's event feed \
     (/api/companion/events, the lab and MCP) for the AI connected to it. When the Co-Pilot \
     answers instead, it is also sent to the Anthropic API under the key you set up for the \
     Co-Pilot, the same as the Co-Pilot's own box. Messages are never written to disk.";

/// The box, its send button, and who will answer.
pub fn tell_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, TELL_HEADER);
    let who = editor.companion_listener();
    ui.label(RichText::new(who.says()).weak().small());
    let mut send = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(TELL_FIELD);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut editor.companion.tell.draft)
                    .hint_text("put a globe on the shelf")
                    .desired_width(240.0),
            )
            .labelled_by(label.id)
            .on_hover_text(TELL_PRIVACY);
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            send = true;
        }
        let has_text = !editor.companion.tell.draft.trim().is_empty();
        if ui
            .add_enabled(has_text, egui::Button::new(TELL_BUTTON))
            .on_hover_text(TELL_PRIVACY)
            .on_disabled_hover_text("Type a message for the companion first.")
            .clicked()
        {
            send = true;
        }
    });
    if send {
        editor.send_companion_draft();
    }
}
