//! Blackout's key, `B`, in every lumap window of a live show.
//!
//! On a lit wall it always darkens at once, a repeat of a held key too, but for the repeats of the
//! very press that brought the light back, and those only for [`LONG_PRESS`]. A `B` that would bring the light back is ignored for
//! [`HOLD`] after the wall went dark, so a key that bounces ends dark, and so is one whose key-up
//! never came: that is a held key which another lumap window goes on hearing. Only the key is held
//! back: the button, a phone, OSC, MIDI and a rule lift a blackout at once.

use super::shortcuts::consume_press;
use super::Editor;
use eframe::egui::{self, Event, Key, Modifiers};
use std::time::{Duration, Instant};

/// How long after the wall went dark `B` does not bring the light back. Real time: the show clock
/// stands still for seconds while a film or a song is waited for.
const HOLD: Duration = Duration::from_millis(300);

/// How long the press that brought the light back may be held before its repeats darken the wall
/// again. It is counted from the lift and never starts again, so a key-up that was lost cannot
/// keep `B` from darkening for longer than this, however fast the key is pressed.
const LONG_PRESS: Duration = Duration::from_millis(1500);

/// What is known of the key, shared by the windows.
#[derive(Clone, Copy, Default)]
struct Heard {
    /// It went down, and no window has heard it come up.
    down: bool,
    /// The wall was lit when it was last looked at.
    lit: bool,
    /// When the wall was seen to go dark.
    dark_since: Option<Instant>,
    /// Set while the key is still held from the press that brought the light back: when it
    /// lifted. Its repeats do not take the light away again for [`LONG_PRESS`].
    lifting: Option<Instant>,
}

impl Heard {
    fn look(&mut self, editor: &Editor, now: Instant) {
        let dark = editor.project.blackout;
        if dark && self.lit {
            self.dark_since = Some(now);
        }
        if dark {
            self.lifting = None;
        }
        self.lit = !dark;
    }
}

/// Reads `B` in the window that is being drawn, and acts on it. Every frame of a live show calls
/// this for the editor's window, which is how it knows when something else darkened the wall.
///
/// On a lit wall a fresh press always darkens, whatever is remembered. So does what egui takes for
/// a repeat, unless the key is still held from the press that brought the light back, and that
/// only for [`LONG_PRESS`] after the lift.
pub(super) fn heed(ctx: &egui::Context, editor: &mut Editor, now: Instant) {
    let id = egui::Id::unique("lumap-blackout-key");
    let mut heard = ctx.data(|d| d.get_temp::<Heard>(id)).unwrap_or_default();
    let live = editor.show_mode;
    let (presses, repeated, held_on, left) = ctx.input_mut(|i| {
        // A window that loses the focus is sent a key-up for a key that is still down.
        let left = i.events.contains(&Event::WindowFocused(false));
        let mut presses = 0_usize;
        // A repeat that is not one of the press that brought the light back.
        let mut repeated = false;
        // Whether the key was still down from before when the first press came.
        let mut held_on = false;
        for event in &i.events {
            match event {
                Event::Key {
                    key: Key::B,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    if modifiers.matches_logically(Modifiers::NONE) {
                        if *repeat {
                            let lifted = heard
                                .lifting
                                .is_some_and(|at| now.saturating_duration_since(at) < LONG_PRESS);
                            // After a press in the same frame it is that press, held.
                            repeated |= presses == 0 && !lifted;
                        } else {
                            if presses == 0 {
                                held_on = heard.down;
                            }
                            presses += 1;
                            heard.lifting = None;
                        }
                    }
                    heard.down = true;
                }
                Event::Key {
                    key: Key::B,
                    pressed: false,
                    ..
                } => {
                    heard.lifting = None;
                    if !left {
                        heard.down = false;
                    }
                }
                Event::WindowFocused(_) => heard.lifting = None,
                _ => {}
            }
        }
        if live {
            // The boxes a live show has take numbers: the letter is not typed.
            i.events
                .retain(|e| !matches!(e, Event::Text(t) if t.eq_ignore_ascii_case("b")));
        }
        consume_press(i, Modifiers::NONE, Key::B);
        (presses, repeated, held_on, left)
    });
    heard.look(editor, now);
    let just_dark = heard
        .dark_since
        .is_some_and(|since| now.saturating_duration_since(since) < HOLD);
    let dark = editor.project.blackout;
    let acts = if !live {
        presses > 0
    } else if dark {
        // Of two presses in one slow frame the first lifts and the second darkens: it stays dark.
        presses == 1 && !held_on && !just_dark
    } else {
        presses > 0 || repeated
    };
    if acts {
        let clock = editor.sources.time();
        editor.toggle_blackout(clock);
        heard.look(editor, now);
        if dark && heard.down && !left {
            heard.lifting = Some(now);
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, heard));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::demo_project;

    /// A live show and the windows that hear its keys, at times the test makes up.
    struct Room {
        ctx: egui::Context,
        editor: Editor,
        start: Instant,
        /// The show clock waits for a film or a song, as real time goes on.
        clock_stands: bool,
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
                start: Instant::now(),
                clock_stands: false,
            };
            room.at(0.0, egui::ViewportId::ROOT, Vec::new());
            room
        }

        /// One frame of `window` at `time`; true when the wall is dark after it.
        fn at(&mut self, time: f64, window: egui::ViewportId, events: Vec<Event>) -> bool {
            if !self.clock_stands {
                self.editor.sources.set_time(time);
            }
            let now = self.start + Duration::from_secs_f64(time);
            let mut input = egui::RawInput {
                viewport_id: window,
                events,
                ..Default::default()
            };
            input.viewports.entry(window).or_default();
            let mut output = self
                .ctx
                .run_ui(input, |ui| heed(ui.ctx(), &mut self.editor, now));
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
        assert!(room.editor_at(9.5, vec![key(true), key(false), key(true), key(false)]));
        // From dark the first press lifts and the second darkens, in one frame as in two.
        assert!(room.editor_at(13.0, vec![key(true), key(false), key(true), key(false)]));
        assert!(!room.editor_at(14.0, vec![key(true), key(false)]));
    }

    #[test]
    fn a_show_clock_that_waits_for_a_film_does_not_keep_the_wall_dark() {
        let mut room = Room::live();
        assert!(!room.editor_at(1.0, Vec::new()));
        room.clock_stands = true;
        assert!(room.editor_at(2.0, vec![key(true), key(false)]));
        assert!(room.editor_at(2.1, vec![key(true), key(false)]), "a bounce");
        assert!(!room.editor_at(2.5, vec![key(true), key(false)]));
        assert!(room.editor_at(2.51, vec![key(true), key(false)]));
    }

    #[test]
    fn a_key_up_that_is_never_heard_delays_no_darkening_and_costs_one_press_to_lift() {
        let mut room = Room::live();
        // Down here, let go in another program.
        assert!(room.editor_at(1.0, vec![key(true)]));
        assert!(room.editor_at(1.5, vec![key(false), Event::WindowFocused(false)]));
        assert!(
            room.editor_at(9.0, vec![key(true), key(false)]),
            "taken for the held key, also when it comes and goes in one frame"
        );
        assert!(!room.editor_at(9.1, vec![key(true), key(false)]));
        // Lost again, and the light brought back by the button: the next B darkens at once.
        assert!(room.editor_at(10.0, vec![key(true)]));
        assert!(room.editor_at(10.5, vec![key(false), Event::WindowFocused(false)]));
        room.editor.toggle_blackout(10.6);
        assert!(!room.editor_at(10.6, Vec::new()));
        assert!(room.editor_at(10.61, vec![key(true)]));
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
    fn a_tool_that_sends_only_key_downs_darkens_a_wall_the_button_lit() {
        // egui writes the repeat flag itself, from the keys it has not heard come up.
        for repeat in [false, true] {
            let mut room = Room::live();
            let down = || {
                let mut event = key(true);
                if let Event::Key { repeat: flag, .. } = &mut event {
                    *flag = repeat;
                }
                vec![event]
            };
            assert!(room.editor_at(1.0, down()));
            assert!(room.editor_at(5.0, down()), "it never lifts");
            room.editor.toggle_blackout(6.0);
            assert!(!room.editor_at(6.0, Vec::new()), "End blackout");
            assert!(room.editor_at(9.0, down()), "and darkens every time");
        }
    }

    #[test]
    fn a_held_key_never_lifts_and_darkens_again_what_the_button_lit() {
        let mut room = Room::live();
        assert!(room.editor_at(1.0, vec![key(true)]));
        for repeat in 0..60 {
            let time = 1.5 + f64::from(repeat) / 30.0;
            assert!(room.editor_at(time, vec![key(true)]), "at {time}");
        }
        room.editor.toggle_blackout(4.0);
        assert!(!room.editor_at(4.0, Vec::new()), "End blackout");
        assert!(room.editor_at(4.03, vec![key(true)]), "its next repeat");
        assert!(room.editor_at(4.5, vec![key(true)]));
        assert!(room.editor_at(4.6, vec![key(false)]));
        // Let go and pressed once, it lifts.
        assert!(!room.editor_at(4.7, vec![key(true)]));
        assert!(!room.editor_at(4.8, vec![key(false)]));
    }

    /// A live show that is dark, and `B` pressed at 2 s to lift that, and not let go.
    fn lifting() -> Room {
        let mut room = Room::live();
        assert!(room.editor_at(1.0, vec![key(true), key(false)]));
        assert!(!room.editor_at(2.0, vec![key(true)]));
        room
    }

    #[test]
    fn a_long_press_that_lifts_stays_lit_and_the_next_press_darkens_at_once() {
        let mut room = lifting();
        for repeat in 0..10 {
            let time = 3.0 + f64::from(repeat) / 30.0;
            assert!(!room.editor_at(time, vec![key(true)]), "at {time}");
        }
        assert!(!room.editor_at(3.4, vec![key(false)]));
        assert!(room.editor_at(3.41, vec![key(true)]));
        assert!(room.editor_at(3.5, vec![key(false)]));
        // The press and its first repeat in one slow frame are one long press.
        assert!(!room.editor_at(5.0, vec![key(true), key(true)]));
        assert!(!room.editor_at(5.1, vec![key(true)]));
    }

    #[test]
    fn a_key_up_that_was_lost_cannot_keep_the_key_from_darkening_however_fast_it_is_pressed() {
        // The light came back at 2.0 and the key-up was lost with the focus kept, so egui takes
        // every press after it for a repeat. Presses faster than any silence could tell apart:
        let mut room = lifting();
        for press in 1..=3 {
            let time = 2.0 + 0.4 * f64::from(press);
            assert!(!room.editor_at(time, vec![key(true)]), "at {time}");
        }
        // A second and a half after the lift the next one darkens, and it stays dark.
        assert!(room.editor_at(3.6, vec![key(true)]));
        assert!(room.editor_at(3.7, vec![key(true)]));
    }

    #[test]
    fn the_press_that_lifted_is_forgotten_and_never_stops_a_darkening_for_good() {
        // The focus leaves and comes back with the key held: egui takes it for a fresh press.
        let mut room = lifting();
        assert!(!room.editor_at(2.5, vec![key(false), Event::WindowFocused(false)]));
        assert!(room.editor_at(3.0, vec![Event::WindowFocused(true), key(true)]));

        // Another lumap window takes the focus.
        let mut room = lifting();
        assert!(!room.editor_at(2.5, vec![key(false), Event::WindowFocused(false)]));
        let projector = egui::ViewportId::from_hash_of("a projector window");
        assert!(room.at(2.53, projector, vec![key(true)]));

        // Its key-up was lost and the focus kept: a second and a half after the lift it darkens.
        let mut room = lifting();
        assert!(room.editor_at(4.5, vec![key(true)]));

        // Something else darkened the wall and lit it again: that light is not this press's.
        let mut room = lifting();
        room.sent(true, 2.1);
        assert!(room.editor_at(2.1, Vec::new()));
        room.sent(false, 2.2);
        assert!(!room.editor_at(2.2, Vec::new()));
        assert!(room.editor_at(2.3, vec![key(true)]));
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
