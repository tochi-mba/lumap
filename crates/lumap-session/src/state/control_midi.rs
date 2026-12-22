//! MIDI through [`Editor`]: the port, learning a control, its range, and what an event does.

use super::Editor;
use lumap_control::midi::MidiListener;
use lumap_core::midimap::touch::{Learned, Meet};
use lumap_core::midimap::{Follow, MidiEvent, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

/// Why learning a control for a recording is refused.
pub const NO_RECORDING: &str = "A controller cannot be given the recording: a person starts it \
                                with Record now in Perform, with R, or on the phone remote.";

/// Whether a press at `address` could start a recording through the camera.
fn could_record(address: &str) -> bool {
    ParamAddress::parse(address).is_ok_and(|address| {
        super::control::starts_a_recording(&ParamPatch {
            address,
            value: ParamValue::Bool(true),
        })
    })
}

impl Editor {
    /// Opens (or closes, with an empty name) the MIDI input port.
    pub fn set_midi_port(&mut self, name: Option<&str>) -> Result<(), String> {
        self.midi = None;
        self.midi_error = None;
        // Where the faders of another controller stand is not known.
        self.midi_touch = lumap_core::midimap::touch::Touch::default();
        let Some(name) = name else { return Ok(()) };
        match MidiListener::open(name) {
            Ok(l) => {
                self.status = format!("MIDI: {}", l.name());
                self.midi = Some(l);
                Ok(())
            }
            Err(e) => {
                self.status = e.to_string();
                self.midi_error = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Arms learn mode: the next MIDI message maps to `address`, a fader over 0 to 1. What could
    /// start a recording is refused, and the status line says why.
    pub fn arm_midi_learn(&mut self, address: &str, mode: MidiMode) {
        self.cancel_midi_learn();
        if could_record(address) {
            NO_RECORDING.clone_into(&mut self.status);
            return;
        }
        self.midi_learn = Some((address.to_string(), mode));
        let what = crate::plain_words::address(address);
        self.status = if mode == MidiMode::Fader {
            format!(
                "Move a knob or slider on your controller: it will move {what}. Escape stops \
                 waiting."
            )
        } else {
            format!("Press a pad or button on your controller: it will do {what}. Escape stops waiting.")
        };
    }

    /// Arms learn mode with a fader range: the control at its lowest gives `min`, at its
    /// highest `max` (`min` above `max` turns it upside down).
    pub fn arm_midi_learn_ranged(&mut self, address: &str, mode: MidiMode, min: f64, max: f64) {
        self.arm_midi_learn(address, mode);
        self.midi_learn_range = self.midi_learn.is_some().then_some((min, max));
    }

    /// Stops waiting for a control to learn.
    pub fn cancel_midi_learn(&mut self) {
        self.midi_learn = None;
        self.midi_learn_range = None;
        self.midi_touch.stop_learning();
    }

    /// Forgets the MIDI mapping at `index` in the list, and only that one: another control
    /// on the same address stays mapped.
    pub fn forget_midi(&mut self, index: usize) -> bool {
        let Some(mapping) = self.project.midi.mappings.get(index).cloned() else {
            return false;
        };
        let done = self.edit_named("Forget MIDI control", move |p| {
            p.midi.forget_index(index);
        });
        if done {
            self.status = format!(
                "{} is no longer on that control. Undo brings it back.",
                crate::plain_words::address(&mapping.address)
            );
        }
        done
    }

    /// Sets the fader range of the MIDI mapping at `index` in the list.
    pub fn set_midi_range(&mut self, index: usize, min: f64, max: f64) -> bool {
        if index >= self.project.midi.mappings.len() || !(min.is_finite() && max.is_finite()) {
            return false;
        }
        self.edit_named("Change MIDI range", move |p| {
            p.midi.set_range(index, min, max);
        })
    }

    /// Sets how the fader of the MIDI mapping at `index` takes hold of its value.
    pub fn set_midi_follow(&mut self, index: usize, follow: Follow) -> bool {
        if index >= self.project.midi.mappings.len() {
            return false;
        }
        self.edit_named("Change how a fader follows", move |p| {
            p.midi.set_follow(index, follow);
        })
    }

    /// What the fader of the MIDI mapping at `index` has to do before it moves anything, as a
    /// sentence; `None` when it has hold of its value or has not been touched.
    #[must_use]
    pub fn midi_waits_for(&self, index: usize) -> Option<String> {
        let m = self.project.midi.mappings.get(index)?;
        let now = self.get_param(&m.address);
        let Meet { up, value } = self.midi_touch.to_meet(m, now.as_ref())?;
        let way = if up { "up" } else { "down" };
        let value = crate::plain_words::value(&ParamValue::Number(value));
        Some(format!("Move the fader {way} to meet {value}"))
    }

    /// The knob just learned turns without end: its mapping follows its clicks.
    fn learned_an_endless_knob(&mut self, event: &MidiEvent) {
        let at = self
            .project
            .midi
            .mappings
            .iter()
            .position(|m| m.key == event.key);
        if at.is_some_and(|index| self.set_midi_follow(index, Follow::Turn)) {
            self.status =
                "That knob turns without end: each click moves the value a little.".into();
        }
    }

    /// Handles one MIDI event: completes learn mode, or applies the mapped patches. The messages
    /// that learn a control move nothing, and neither does a fader that has not reached its
    /// value yet.
    pub fn handle_midi_event(&mut self, event: MidiEvent, now: f64) -> usize {
        self.last_midi = Some(event);
        // Learning left armed when the show went live: the show is locked, so nothing can be
        // learned, and the press does what it is mapped to instead of being eaten.
        if self.show_mode && self.midi_learn.take().is_some() {
            self.cancel_midi_learn();
            self.status = "not mapped: the show is locked while it is live".into();
        }
        if let Some((address, mode)) = self.midi_learn.take() {
            let key = event.key;
            let (min, max) = self.midi_learn_range.take().unwrap_or((0.0, 1.0));
            self.midi_touch.learned(&event, &address, mode);
            let learned = self.edit(move |p| p.midi.learn_ranged(key, &address, mode, min, max));
            self.status = if learned {
                "mapped".into()
            } else {
                "not mapped: the show is locked while it is live".into()
            };
            return 0;
        }
        // A live show learns nothing more: what a control does is settled.
        if self.show_mode {
            self.midi_touch.stop_learning();
        }
        match self.midi_touch.after_learning(&event) {
            Learned::Ordinary => {}
            Learned::Swallowed => return 0,
            Learned::Endless => {
                self.learned_an_endless_knob(&event);
                return 0;
            }
        }
        // A hand on the Master fader stops a timed Master fade, also while the fader waits.
        let mapped = &self.project.midi.mappings;
        if mapped
            .iter()
            .any(|m| m.key == event.key && m.address == "/show/master")
        {
            self.cancel_master_fade();
        }
        let patches = self
            .midi_touch
            .patches(&self.project.midi, &event, |a| self.project.get_param(a));
        patches
            .iter()
            .filter(|p| {
                let cmd = lumap_core::command::Command::SetParam {
                    address: p.address.to_string(),
                    value: p.value.clone(),
                };
                let set = self
                    .dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Midi,
                            cmd,
                        ),
                        now,
                    )
                    .is_ok_and(|o| o.changed);
                if set {
                    let now = self.project.get_param(&p.address);
                    self.midi_touch.landed(event.key, &p.address, now.as_ref());
                }
                set
            })
            .count()
    }

    /// Drains the MIDI port.
    pub fn poll_midi(&mut self, now: f64) -> usize {
        let events = match &self.midi {
            Some(m) => m.drain(),
            None => return 0,
        };
        events
            .into_iter()
            .map(|e| self.handle_midi_event(e, now))
            .sum()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::midimap::parse;
    use lumap_core::project::demo_project;

    /// Sends what a knob sends, read as the listener reads it.
    fn knob(e: &mut Editor, controller: u8, value: u8) {
        let event = parse(&[0xB0, controller, value]).unwrap();
        e.handle_midi_event(event, 0.0);
    }

    fn number(e: &Editor, address: &str) -> f64 {
        e.get_param(address).unwrap().as_f64().unwrap()
    }

    #[test]
    fn a_knob_moved_to_be_learned_moves_nothing_not_even_what_it_did_before() {
        let mut e = Editor::new(demo_project(), None);
        e.arm_midi_learn("/show/master", MidiMode::Fader);
        knob(&mut e, 7, 127);
        knob(&mut e, 7, 50);
        assert_eq!(e.project.master, 50.0 / 127.0, "it has hold of Master");
        let id = e.project.surfaces[0].id.clone();
        let opacity = format!("/surface/{id}/opacity");
        e.project.surfaces[0].opacity = 1.0;
        e.arm_midi_learn(&opacity, MidiMode::Fader);
        knob(&mut e, 7, 40);
        knob(&mut e, 7, 30);
        assert_eq!(e.project.master, 50.0 / 127.0, "Master stays");
        assert_eq!(number(&e, &opacity), 1.0, "no jump to where it stands");
        assert_eq!(
            e.midi_waits_for(0).as_deref(),
            Some("Move the fader up to meet 100 %")
        );
        knob(&mut e, 7, 127);
        knob(&mut e, 7, 64);
        assert_eq!(number(&e, &opacity), 64.0 / 127.0);
        assert_eq!(e.midi_waits_for(0), None);
    }

    #[test]
    fn a_fader_waits_again_after_the_phone_moved_the_value_unless_it_may_jump() {
        let mut e = Editor::new(demo_project(), None);
        e.arm_midi_learn("/show/master", MidiMode::Fader);
        knob(&mut e, 7, 127);
        knob(&mut e, 7, 30);
        assert!(e.handle_control(
            &ParamPatch {
                address: ParamAddress::parse("/show/master").unwrap(),
                value: ParamValue::Number(0.9),
            },
            0.0
        ));
        knob(&mut e, 7, 31);
        assert_eq!(e.project.master, 0.9);
        assert!(e.set_midi_follow(0, Follow::Jump));
        assert!(!e.set_midi_follow(1, Follow::Jump), "no such control");
        assert_eq!(e.midi_waits_for(0), None);
        knob(&mut e, 7, 32);
        assert_eq!(e.project.master, 32.0 / 127.0);
    }

    #[test]
    fn a_waiting_fader_still_stops_a_timed_master_fade() {
        let mut e = Editor::new(demo_project(), None);
        e.arm_midi_learn("/show/master", MidiMode::Fader);
        knob(&mut e, 7, 20);
        assert!(e.fade_master_to_black(0.0) && e.master_fading());
        knob(&mut e, 7, 21);
        assert_eq!(e.project.master, 1.0, "it does not have hold of Master");
        assert!(!e.master_fading(), "but the hand on it stops the fade");
    }

    #[test]
    fn an_endless_knob_is_recognised_and_never_throws_the_value_to_an_end() {
        let mut e = Editor::new(demo_project(), None);
        e.project.master = 0.5;
        e.arm_midi_learn("/show/master", MidiMode::Fader);
        for _ in 0..3 {
            knob(&mut e, 7, 127);
        }
        assert_eq!(e.project.midi.mappings[0].follow, Follow::Turn);
        assert_eq!(e.project.master, 0.5, "learning it moved nothing");
        knob(&mut e, 7, 127);
        assert!((e.project.master - 0.49).abs() < 1e-9);
        knob(&mut e, 7, 1);
        assert!((e.project.master - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_new_control_is_never_given_the_recording() {
        for address in ["/record/toggle", "/record/start", "/record/active"] {
            let mut e = Editor::new(demo_project(), None);
            e.arm_midi_learn_ranged(address, MidiMode::Button, 0.0, 1.0);
            assert_eq!((e.midi_learn.clone(), e.midi_learn_range), (None, None));
            assert_eq!(e.status, NO_RECORDING);
            knob(&mut e, 7, 127);
            assert!(e.project.midi.mappings.is_empty(), "{address}");
        }
        let mut e = Editor::new(demo_project(), None);
        e.arm_midi_learn("/record/stop", MidiMode::Button);
        assert!(e.midi_learn.is_some(), "stopping one is always fine");
    }
}
