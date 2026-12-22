//! MIDI through [`Editor`]: the port, learning a control, its range, and what an event does.

use super::Editor;
use lumap_control::midi::MidiListener;
use lumap_core::midimap::touch::Meet;
use lumap_core::midimap::{MidiEvent, MidiMode};
use lumap_core::params::ParamValue;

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

    /// Arms learn mode: the next MIDI message maps to `address`, a fader over 0 to 1.
    pub fn arm_midi_learn(&mut self, address: &str, mode: MidiMode) {
        self.cancel_midi_learn();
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
        self.midi_learn_range = Some((min, max));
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

    /// What the fader of the MIDI mapping at `index` has to do before it raises its value, as a
    /// sentence, and that pulling it down dims at once where it does; `None` when it has hold of
    /// its value or has not been touched.
    #[must_use]
    pub fn midi_waits_for(&self, index: usize) -> Option<String> {
        let m = self.project.midi.mappings.get(index)?;
        let now = self.get_param(&m.address);
        let Meet {
            up,
            value,
            or_dim,
            out_of_reach,
        } = self.midi_touch.to_meet(m, now.as_ref())?;
        if out_of_reach {
            let (first, pull) = if up {
                ("up", "pull it down")
            } else {
                ("down", "push it up")
            };
            return Some(if or_dim {
                format!("To dim, {pull}: the value is above this fader's range")
            } else {
                format!("To dim, move the fader {first} a little, then {pull}")
            });
        }
        let (way, other) = if up {
            ("up", "pull it down")
        } else {
            ("down", "push it up")
        };
        let value = crate::plain_words::value(&ParamValue::Number(value));
        Some(if or_dim {
            format!("Move the fader {way} to meet {value}, or {other} to dim")
        } else {
            format!("Move the fader {way} to meet {value}")
        })
    }

    /// Handles one MIDI event: completes learn mode, or applies the mapped patches. The messages
    /// that learn a control move nothing, and neither does a fader that has not reached its
    /// value yet, unless it is pulled down below a level of light.
    pub fn handle_midi_event(&mut self, event: MidiEvent, now: f64) -> usize {
        self.last_midi = Some(event);
        // Learning left armed when the show went live: the show is locked, so nothing can be
        // learned, and the press does what it is mapped to instead of being eaten.
        let refused = self.show_mode && self.midi_learn.take().is_some();
        if refused {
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
        if self.midi_touch.ends_learning(&event) {
            return 0;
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
        if patches.is_empty() && !refused {
            self.say_a_fader_waits(&event);
        }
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

    /// Says, the first time a fader is moved and does nothing, what it waits for: whoever holds
    /// it is looking at the wall or at the show, not at its row.
    fn say_a_fader_waits(&mut self, event: &MidiEvent) {
        let waits = self
            .project
            .midi
            .mappings
            .iter()
            .enumerate()
            .filter(|(_, m)| m.key == event.key)
            .find_map(|(i, m)| Some((m.address.clone(), self.midi_waits_for(i)?)));
        if let Some((address, waits)) = waits {
            if self.midi_touch.waits_first_time() {
                let what = crate::plain_words::address(&address);
                self.status = format!("{what} did not move, so that it does not jump. {waits}.");
            }
        }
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
    use lumap_core::params::{ParamAddress, ParamPatch};
    use lumap_core::project::demo_project;

    /// Sends what a knob sends, read as the listener reads it.
    fn knob(e: &mut Editor, controller: u8, value: u8) {
        let event = parse(&[0xB0, controller, value]).unwrap();
        e.handle_midi_event(event, 0.0);
    }

    fn number(e: &Editor, address: &str) -> f64 {
        e.get_param(address).unwrap().as_f64().unwrap()
    }

    /// Master at `master`, on a fader that was learned standing at `at`.
    fn on_master(master: f64, at: u8) -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.project.master = master;
        e.arm_midi_learn("/show/master", MidiMode::Fader);
        knob(&mut e, 7, at);
        assert_eq!(e.project.master, master, "learning it moves nothing");
        e
    }

    #[test]
    fn a_fader_below_master_moving_down_dims_at_once() {
        let mut e = on_master(0.8, 50);
        assert_eq!(
            e.midi_waits_for(0).as_deref(),
            Some("Move the fader up to meet 80 %, or pull it down to dim")
        );
        knob(&mut e, 7, 49);
        assert_eq!(e.project.master, 0.8, "it may be a tremble");
        assert_eq!(
            e.status,
            "Master did not move, so that it does not jump. Move the fader up to meet 80 %, or \
             pull it down to dim."
        );
        e.status.clear();
        knob(&mut e, 7, 50);
        assert_eq!(e.status, "", "said once");
        knob(&mut e, 7, 47);
        assert_eq!(e.project.master, 47.0 / 127.0);
        assert_eq!(e.midi_waits_for(0), None);
        knob(&mut e, 7, 0);
        assert_eq!(e.project.master, 0.0);
    }

    #[test]
    fn a_fast_pull_reaches_black() {
        let mut e = on_master(1.0, 127);
        for (at, left) in [(90, 90.0 / 127.0), (40, 40.0 / 127.0), (0, 0.0)] {
            knob(&mut e, 7, at);
            assert_eq!(e.project.master, left, "{at}");
        }
        // The same from a fader that stood below a value something else had raised.
        e.project.master = 1.0;
        for at in [60, 30, 0] {
            knob(&mut e, 7, at);
        }
        assert_eq!(e.project.master, 0.0);
    }

    #[test]
    fn a_fader_above_master_moving_down_waits_until_it_meets_it() {
        let mut e = on_master(0.5, 120);
        knob(&mut e, 7, 100);
        assert_eq!(e.project.master, 0.5, "that would be brighter");
        assert_eq!(
            e.midi_waits_for(0).as_deref(),
            Some("Move the fader down to meet 50 %")
        );
        knob(&mut e, 7, 60);
        assert_eq!(e.project.master, 60.0 / 127.0);
        knob(&mut e, 7, 30);
        assert_eq!(e.project.master, 30.0 / 127.0);
    }

    #[test]
    fn a_fader_below_master_moving_up_waits_until_it_meets_it() {
        let mut e = on_master(0.5, 10);
        for at in [20, 40, 60] {
            knob(&mut e, 7, at);
            assert_eq!(e.project.master, 0.5, "{at}");
        }
        knob(&mut e, 7, 70);
        assert_eq!(e.project.master, 70.0 / 127.0);
    }

    #[test]
    fn a_fader_above_master_moving_up_never_raises_it() {
        let mut e = on_master(0.5, 80);
        for at in [90, 127] {
            knob(&mut e, 7, at);
            assert_eq!(e.project.master, 0.5, "{at}");
        }
    }

    #[test]
    fn a_knob_moved_to_be_learned_moves_nothing_not_even_what_it_did_before() {
        let mut e = on_master(1.0, 127);
        knob(&mut e, 7, 50);
        assert_eq!(e.project.master, 50.0 / 127.0, "it has hold of Master");
        let id = e.project.surfaces[0].id.clone();
        let opacity = format!("/surface/{id}/opacity");
        e.project.surfaces[0].opacity = 1.0;
        e.arm_midi_learn(&opacity, MidiMode::Fader);
        knob(&mut e, 7, 40);
        assert_eq!(e.project.master, 50.0 / 127.0, "Master stays");
        assert_eq!(number(&e, &opacity), 1.0, "no jump to where it stands");
        knob(&mut e, 7, 30);
        assert_eq!(number(&e, &opacity), 30.0 / 127.0, "opacity is light too");
        assert_eq!(e.project.master, 50.0 / 127.0, "Master is not on it now");
    }

    #[test]
    fn what_is_not_light_waits_from_both_sides() {
        let mut e = Editor::new(demo_project(), None);
        e.project.music_volume = 0.8;
        e.arm_midi_learn("/music/volume", MidiMode::Fader);
        knob(&mut e, 7, 50);
        knob(&mut e, 7, 40);
        assert_eq!(e.project.music_volume, 0.8);
        assert_eq!(
            e.midi_waits_for(0).as_deref(),
            Some("Move the fader up to meet 80 %")
        );
    }

    #[test]
    fn a_fader_waits_again_after_the_phone_moved_the_value() {
        let mut e = on_master(1.0, 127);
        knob(&mut e, 7, 30);
        assert!(e.handle_control(
            &ParamPatch {
                address: ParamAddress::parse("/show/master").unwrap(),
                value: ParamValue::Number(0.9),
            },
            0.0
        ));
        knob(&mut e, 7, 31);
        assert_eq!(e.project.master, 0.9, "up waits");
        knob(&mut e, 7, 28);
        assert_eq!(e.project.master, 28.0 / 127.0, "down does not");
    }

    #[test]
    fn a_waiting_fader_still_stops_a_timed_master_fade() {
        let mut e = on_master(1.0, 20);
        assert!(e.fade_master_to_black(0.0) && e.master_fading());
        knob(&mut e, 7, 21);
        assert_eq!(e.project.master, 1.0, "it does not have hold of Master");
        assert!(!e.master_fading(), "but the hand on it stops the fade");
    }

    #[test]
    fn a_button_can_be_given_the_recording() {
        let mut e = Editor::new(demo_project(), None);
        e.arm_midi_learn("/record/toggle", MidiMode::Button);
        knob(&mut e, 9, 127);
        assert_eq!(e.project.midi.mappings[0].address, "/record/toggle");
    }
}
