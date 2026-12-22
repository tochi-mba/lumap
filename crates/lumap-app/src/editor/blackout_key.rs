//! Blackout's key, `B`, in every lumap window of a live show.
//!
//! It always darkens at once. A `B` that would bring the light back is ignored for [`HOLD`]
//! after the wall went dark, so a key that bounces ends dark, and so is one whose key-up never
//! came: that is a held key which another lumap window goes on hearing. Only the key is held
//! back: the button, a phone, OSC, MIDI and a rule lift a blackout at once.

use super::shortcuts::consume_press;
use super::Editor;
use eframe::egui::{self, Event, Key, Modifiers};

/// Seconds of the show clock after the wall went dark in which `B` does not bring the light back.
const HOLD: f64 = 0.3;

/// What is known of the key, shared by the windows.
#[derive(Clone, Copy)]
struct Heard {
    /// It went down, and no window has heard it come up.
    down: bool,
    /// The wall was lit when it was last looked at.
    lit: bool,
    /// When the wall went dark.
    dark_at: f64,
}

impl Heard {
    fn look(&mut self, editor: &Editor) {
        let dark = editor.project.blackout;
        if dark && self.lit {
            self.dark_at = editor.sources.time();
        }
        self.lit = !dark;
    }
}

/// Reads `B` in the window that is being drawn, and acts on it. Every frame of a live show calls
/// this for the editor's window, which is how it knows when something else darkened the wall.
pub(super) fn heed(ctx: &egui::Context, editor: &mut Editor) {
    let id = egui::Id::unique("lumap-blackout-key");
    let mut heard = ctx.data(|d| d.get_temp::<Heard>(id)).unwrap_or(Heard {
        down: false,
        lit: false,
        dark_at: f64::NEG_INFINITY,
    });
    let live = editor.show_mode;
    let (pressed, held_on) = ctx.input_mut(|i| {
        // A window that loses the focus is sent a key-up for a key that is still down.
        let left = i.events.contains(&Event::WindowFocused(false));
        let mut held_on = heard.down;
        for event in &i.events {
            if let Event::Key {
                key: Key::B,
                pressed,
                ..
            } = event
            {
                if *pressed {
                    heard.down = true;
                } else if !left {
                    heard.down = false;
                    held_on = false;
                }
            }
        }
        if live {
            // The boxes a live show has take numbers: the letter is not typed.
            i.events
                .retain(|e| !matches!(e, Event::Text(t) if t.eq_ignore_ascii_case("b")));
        }
        (consume_press(i, Modifiers::NONE, Key::B), held_on)
    });
    heard.look(editor);
    let now = editor.sources.time();
    let just_dark = now >= heard.dark_at && now - heard.dark_at < HOLD;
    let stays_dark = live && editor.project.blackout && (held_on || just_dark);
    if pressed && !stays_dark {
        editor.toggle_blackout(now);
        heard.look(editor);
    }
    ctx.data_mut(|d| d.insert_temp(id, heard));
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::demo_project;

    /// A live show and the windows that hear its keys, at times the test makes up.
    struct Room {
        ctx: egui::Context,
        editor: Editor,
    }

    fn key(pressed: bool) -> Event {
        Event::Key {
            key: Key::B,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    impl Room {
        fn live() -> Self {
            let mut editor = Editor::new(demo_project(), None);
            editor.show_mode = true;
            let mut room = Self {
                ctx: egui::Context::default(),
                editor,
            };
            room.at(0.0, egui::ViewportId::ROOT, Vec::new());
            room
        }

        /// One frame of `window` at `time`; true when the wall is dark after it.
        fn at(&mut self, time: f64, window: egui::ViewportId, events: Vec<Event>) -> bool {
            self.editor.sources.set_time(time);
            let mut input = egui::RawInput {
                viewport_id: window,
                events,
                ..Default::default()
            };
            input.viewports.entry(window).or_default();
            let mut output = self
                .ctx
                .run_ui(input, |ui| heed(ui.ctx(), &mut self.editor));
            output.textures_delta.clear();
            self.editor.project.blackout
        }

        /// One frame of the editor's own window.
        fn editor_at(&mut self, time: f64, events: Vec<Event>) -> bool {
            self.at(time, egui::ViewportId::ROOT, events)
        }

        /// `/show/blackout` as a phone, OSC or MIDI sends it.
        fn sent(&mut self, on: bool, time: f64) {
            let address = ParamAddress::parse("/show/blackout").unwrap();
            let value = ParamValue::Bool(on);
            self.editor
                .handle_control(&ParamPatch { address, value }, time);
        }
    }

    #[test]
    fn a_key_that_bounces_ends_dark_from_light_and_from_dark() {
        let mut room = Room::live();
        assert!(room.editor_at(1.0, vec![key(true)]));
        assert!(room.editor_at(1.01, vec![key(false)]));
        assert!(room.editor_at(1.02, vec![key(true)]), "the bounce");
        assert!(room.editor_at(1.1, vec![key(false)]));
        // Bringing the light back, a bounce darkens: that side is never held.
        assert!(!room.editor_at(5.0, vec![key(true)]));
        assert!(!room.editor_at(5.01, vec![key(false)]));
        assert!(room.editor_at(5.02, vec![key(true)]));
        assert!(room.editor_at(5.1, vec![key(false)]));
        // All of it in one slow frame is one press.
        assert!(!room.editor_at(9.0, vec![key(true), key(false)]));
        assert!(room.editor_at(9.5, vec![key(true), key(false), key(true)]));
    }

    #[test]
    fn a_second_press_brings_the_light_back_after_the_hold_and_a_third_darkens_at_once() {
        let mut room = Room::live();
        assert!(room.editor_at(1.0, vec![key(true), key(false)]));
        assert!(
            room.editor_at(1.25, vec![key(true), key(false)]),
            "too soon"
        );
        assert!(!room.editor_at(1.35, vec![key(true), key(false)]));
        assert!(room.editor_at(1.36, vec![key(true), key(false)]));
    }

    #[test]
    fn a_key_held_while_another_window_takes_the_focus_ends_dark() {
        let mut room = Room::live();
        let projector = egui::ViewportId::from_hash_of("a projector window");
        assert!(room.editor_at(1.0, vec![key(true)]));
        // Long after the hold, the editor loses the focus with the key still down.
        assert!(room.editor_at(3.0, vec![key(false), Event::WindowFocused(false)]));
        assert!(
            room.at(3.03, projector, vec![key(true)]),
            "its first repeat"
        );
        assert!(room.at(3.06, projector, vec![key(true)]));
        assert!(room.at(3.1, projector, vec![key(false)]));
        // Let go and pressed again, it is a press like any other.
        assert!(!room.at(3.2, projector, vec![key(true)]));
    }

    #[test]
    fn only_the_key_is_held_back() {
        let mut room = Room::live();
        assert!(room.editor_at(1.0, vec![key(true), key(false)]));
        room.sent(false, 1.05);
        assert!(
            !room.editor_at(1.05, Vec::new()),
            "a phone lifts it at once"
        );
        assert!(room.editor_at(1.1, vec![key(true), key(false)]));
        // The button on the screen.
        room.editor.toggle_blackout(1.15);
        assert!(!room.editor_at(1.15, Vec::new()));
        // Darkened from a phone, the key waits as after its own press.
        room.sent(true, 2.0);
        assert!(room.editor_at(2.0, Vec::new()));
        assert!(room.editor_at(2.1, vec![key(true), key(false)]));
        assert!(!room.editor_at(2.5, vec![key(true), key(false)]));
    }
}
