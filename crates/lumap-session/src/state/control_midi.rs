//! MIDI through [`Editor`]: the port, learning a control, its range, and what an event does.

use super::Editor;
use lumap_control::midi::MidiListener;
use lumap_core::midimap::{MidiEvent, MidiMode};

impl Editor {
    /// Opens (or closes, with `None`) the MIDI input port. Clearing with `None` also clears the
    /// wanted port so a disconnected controller stays disconnected.
    pub fn set_midi_port(&mut self, name: Option<&str>) -> Result<(), String> {
        self.midi = None;
        self.midi_error = None;
        let Some(name) = name else {
            self.bus.osc_waiting.midi_wanted = None;
            self.bus.osc_waiting.midi_notice = None;
            return Ok(());
        };
        let wanted = name.trim();
        self.bus.osc_waiting.midi_wanted = (!wanted.is_empty()).then(|| wanted.to_string());
        match MidiListener::open(name) {
            Ok(l) => {
                self.status = format!("MIDI: {}", l.name());
                self.bus.osc_waiting.midi_wanted = Some(l.name().to_string());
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

    /// The MIDI port name the user wants open (survives unplugging until disconnected).
    #[must_use]
    pub fn midi_wanted(&self) -> Option<&str> {
        self.bus.osc_waiting.midi_wanted.as_deref()
    }

    /// Sets the MIDI port name the user wants open without immediately failing if unplugged.
    pub fn set_midi_wanted(&mut self, name: Option<String>) {
        self.bus.osc_waiting.midi_wanted = name.filter(|n| !n.trim().is_empty());
    }

    /// Status sentence shown on the MIDI card when a controller is unplugged or comes back.
    #[must_use]
    pub fn midi_notice(&self) -> Option<&str> {
        self.bus.osc_waiting.midi_notice.as_deref()
    }

    /// Updates the MIDI card's unplug/replug notice sentence.
    pub fn set_midi_notice(&mut self, notice: Option<String>) {
        self.bus.osc_waiting.midi_notice = notice;
    }

    /// Arms learn mode: the next MIDI message maps to `address`, a fader over 0 to 1.
    pub fn arm_midi_learn(&mut self, address: &str, mode: MidiMode) {
        self.midi_learn = Some((address.to_string(), mode));
        self.midi_learn_range = None;
        self.status = format!(
            "Move a slider or press a button on your controller: it will do {}.",
            crate::plain_words::address(address)
        );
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

    /// Handles one MIDI event: completes learn mode, or applies the mapped patches.
    pub fn handle_midi_event(&mut self, event: MidiEvent, now: f64) -> usize {
        self.last_midi = Some(event);
        // Learning left armed when the show went live: the show is locked, so nothing can be
        // learned, and the press does what it is mapped to instead of being eaten.
        if self.show_mode && self.midi_learn.take().is_some() {
            self.midi_learn_range = None;
            self.status = "not mapped: the show is locked while it is live".into();
        }
        if let Some((address, mode)) = self.midi_learn.take() {
            let key = event.key;
            let (min, max) = self.midi_learn_range.take().unwrap_or((0.0, 1.0));
            let learned = self.edit(move |p| p.midi.learn_ranged(key, &address, mode, min, max));
            self.status = if learned {
                "mapped".into()
            } else {
                "not mapped: the show is locked while it is live".into()
            };
            return 0;
        }
        let patches = self.project.midi.translate(&event);
        patches
            .iter()
            .filter(|p| {
                let cmd = lumap_core::command::Command::SetParam {
                    address: p.address.to_string(),
                    value: p.value.clone(),
                };
                self.dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::Midi,
                        cmd,
                    ),
                    now,
                )
                .is_ok_and(|o| o.changed)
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
