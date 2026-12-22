//! MIDI messages mapped onto parameter addresses.
//!
//! The mapping table is part of the project so a controller layout travels with the show.
//! Parsing and translation are pure; the port layer lives in `lumap-control`.

use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::Project;
use serde::{Deserialize, Serialize};

pub mod touch;

/// Which message a mapping listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MidiKey {
    /// Control change.
    Cc {
        /// Channel 0–15.
        channel: u8,
        /// Controller number.
        controller: u8,
    },
    /// Note on/off.
    Note {
        /// Channel 0–15.
        channel: u8,
        /// Note number.
        note: u8,
    },
    /// Pitch bend, which some desks send from their faders: 14 bits instead of 7.
    Bend {
        /// Channel 0–15.
        channel: u8,
    },
}

impl MidiKey {
    /// The value it sends all the way up.
    #[must_use]
    pub fn top(self) -> u16 {
        match self {
            Self::Bend { .. } => 0x3FFF,
            Self::Cc { .. } | Self::Note { .. } => 127,
        }
    }
}

/// A decoded MIDI message that mappings care about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiEvent {
    /// What arrived.
    pub key: MidiKey,
    /// Controller value or note velocity, 0 to [`MidiKey::top`] (`0` for note off).
    pub value: u16,
}

impl MidiEvent {
    /// Whether it is a press: a note struck, or a control past its middle.
    #[must_use]
    pub fn pressed(&self) -> bool {
        self.value > self.key.top() / 2
            || (matches!(self.key, MidiKey::Note { .. }) && self.value > 0)
    }
}

/// Decodes a MIDI message (one message per call; running status not supported).
pub fn parse(bytes: &[u8]) -> Option<MidiEvent> {
    let (&status, rest) = bytes.split_first()?;
    let channel = status & 0x0F;
    match status & 0xF0 {
        0xB0 => Some(MidiEvent {
            key: MidiKey::Cc {
                channel,
                controller: *rest.first()? & 0x7F,
            },
            value: u16::from(*rest.get(1)? & 0x7F),
        }),
        0x90 => Some(MidiEvent {
            key: MidiKey::Note {
                channel,
                note: *rest.first()? & 0x7F,
            },
            value: u16::from(*rest.get(1)? & 0x7F),
        }),
        // The low seven bits come first.
        0xE0 => Some(MidiEvent {
            key: MidiKey::Bend { channel },
            value: u16::from(*rest.first()? & 0x7F) | (u16::from(*rest.get(1)? & 0x7F) << 7),
        }),
        0x80 => Some(MidiEvent {
            key: MidiKey::Note {
                channel,
                note: *rest.first()? & 0x7F,
            },
            value: 0,
        }),
        _ => None,
    }
}

/// How a message turns into a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiMode {
    /// Scale 0–127 into `min..=max`.
    #[default]
    Fader,
    /// Send `true` on note on / value ≥ 64; nothing otherwise (cue GO, restart).
    Button,
    /// Send `true` on note on and `false` on note off / value < 64 (blackout, visibility).
    Switch,
}

/// How a mapped fader or knob ([`MidiMode::Fader`]) takes hold of its value. Nothing else has
/// a use for it: a pad's press is meant at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Follow {
    /// Does nothing until it has reached the value, so touching it makes nothing jump.
    #[default]
    Meet,
    /// The value goes to where the fader stands as soon as it moves.
    Jump,
    /// A knob that turns without end and says "one up" or "one down".
    Turn,
}

impl Follow {
    /// Whether it is what a file that says nothing means.
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde hands over a reference
    fn is_usual(&self) -> bool {
        *self == Self::Meet
    }
}

/// One mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiMapping {
    /// Message to listen for.
    pub key: MidiKey,
    /// Parameter to drive.
    pub address: String,
    /// Interpretation.
    #[serde(default)]
    pub mode: MidiMode,
    /// Fader range start.
    #[serde(default)]
    pub min: f64,
    /// Fader range end.
    #[serde(default = "one")]
    pub max: f64,
    /// How a fader takes hold of its value.
    #[serde(default, skip_serializing_if = "Follow::is_usual")]
    pub follow: Follow,
}

impl MidiMapping {
    /// What `event` sets, taken as it comes. `None` when it is another control's, a button let
    /// go, or its address cannot be read.
    fn patch(&self, event: &MidiEvent) -> Option<ParamPatch> {
        if self.key != event.key {
            return None;
        }
        let address = ParamAddress::parse(&self.address).ok()?;
        let pressed = event.pressed();
        let value = match self.mode {
            MidiMode::Fader => ParamValue::Number(self.value_at(event.value)),
            MidiMode::Button if !pressed => return None,
            MidiMode::Button => ParamValue::Bool(true),
            MidiMode::Switch => ParamValue::Bool(pressed),
        };
        Some(ParamPatch { address, value })
    }

    /// The value the fader gives standing at `at`.
    fn value_at(&self, at: u16) -> f64 {
        self.min + (self.max - self.min) * f64::from(at) / f64::from(self.key.top())
    }
}

fn one() -> f64 {
    1.0
}

/// The project's MIDI table.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MidiMap {
    /// Mappings in order; the first match for a key wins.
    #[serde(default)]
    pub mappings: Vec<MidiMapping>,
}

impl MidiMap {
    /// Adds or replaces the mapping for `key`, a fader running over `0..=1`.
    pub fn learn(&mut self, key: MidiKey, address: &str, mode: MidiMode) {
        self.learn_ranged(key, address, mode, 0.0, 1.0);
    }

    /// Adds or replaces the mapping for `key`; a fader runs from `min` (controller at 0) to
    /// `max` (controller at 127). A `min` above `max` turns the fader upside down. A bound
    /// that is not a number falls back to `0..=1`.
    pub fn learn_ranged(
        &mut self,
        key: MidiKey,
        address: &str,
        mode: MidiMode,
        min: f64,
        max: f64,
    ) {
        let (min, max) = if min.is_finite() && max.is_finite() {
            (min, max)
        } else {
            (0.0, 1.0)
        };
        self.mappings.retain(|m| m.key != key);
        self.mappings.push(MidiMapping {
            key,
            address: address.to_string(),
            mode,
            min,
            max,
            follow: Follow::default(),
        });
    }

    /// Sets how the fader of the mapping at `index` takes hold of its value. False when there
    /// is no such mapping.
    pub fn set_follow(&mut self, index: usize, follow: Follow) -> bool {
        self.mappings
            .get_mut(index)
            .map(|m| m.follow = follow)
            .is_some()
    }

    /// Removes every mapping for an address.
    pub fn forget(&mut self, address: &str) {
        self.mappings.retain(|m| m.address != address);
    }

    /// Removes the mapping at `index` and returns it: one control of several on the same
    /// address goes, the others stay. `None` when there is no such mapping.
    pub fn forget_index(&mut self, index: usize) -> Option<MidiMapping> {
        (index < self.mappings.len()).then(|| self.mappings.remove(index))
    }

    /// Sets the fader range of the mapping at `index`. False when there is no such mapping or
    /// a bound is not a number.
    pub fn set_range(&mut self, index: usize, min: f64, max: f64) -> bool {
        if !(min.is_finite() && max.is_finite()) {
            return false;
        }
        match self.mappings.get_mut(index) {
            Some(m) => {
                m.min = min;
                m.max = max;
                true
            }
            None => false,
        }
    }

    /// Patches for an event, each value as it comes. Buttons produce nothing on release. What
    /// a controller is allowed to move is [`touch::Touch::patches`].
    pub fn translate(&self, event: &MidiEvent) -> Vec<ParamPatch> {
        self.mappings
            .iter()
            .filter_map(|m| m.patch(event))
            .collect()
    }
}

/// A ready-made thing to learn a control for: an address with the mode and range that suit it.
#[derive(Debug, Clone, PartialEq)]
pub struct LearnPreset {
    /// What it is, in words.
    pub label: String,
    /// The address it drives.
    pub address: String,
    /// The mode that suits it.
    pub mode: MidiMode,
    /// Fader range start.
    pub min: f64,
    /// Fader range end.
    pub max: f64,
}

impl LearnPreset {
    fn new(label: impl Into<String>, address: impl Into<String>, mode: MidiMode) -> Self {
        Self {
            label: label.into(),
            address: address.into(),
            mode,
            min: 0.0,
            max: 1.0,
        }
    }
}

/// The addresses a controller is usually learned for, most used first: the show's own (master,
/// blackout, GO, stop, music, ambient), then one GO per cue, the opacity of every surface and the
/// brightness of every projector of `project`. Never a recording: a person starts that on this
/// computer or on their own phone.
pub fn learn_presets(project: &Project) -> Vec<LearnPreset> {
    use MidiMode::{Button, Fader, Switch};
    let mut out = vec![
        LearnPreset::new("Master", "/show/master", Fader),
        LearnPreset::new("Blackout", "/show/blackout", Switch),
        LearnPreset::new("GO the next cue", "/cue/go", Button),
        LearnPreset::new("Stop the show", "/cue/stop", Button),
        LearnPreset::new("Music level", "/music/volume", Fader),
        LearnPreset::new("Ambient brightness", "/ambient/level", Fader),
        LearnPreset::new("Ambient sound level", "/ambient/sound_level", Fader),
        LearnPreset::new("Ambient on or away", "/ambient/toggle", Button),
        LearnPreset::new("Big moment now", "/show/moment", Button),
    ];
    for cue in &project.cues {
        let title = if cue.name.is_empty() {
            &cue.id
        } else {
            &cue.name
        };
        out.push(LearnPreset::new(
            format!("GO cue {title}"),
            format!("/cue/{}/go", cue.id),
            Button,
        ));
    }
    for s in &project.surfaces {
        out.push(LearnPreset::new(
            format!("Opacity of {}", s.id),
            format!("/surface/{}/opacity", s.id),
            Fader,
        ));
    }
    for o in &project.outputs {
        out.push(LearnPreset::new(
            format!("Brightness of {}", o.id),
            format!("/output/{}/brightness", o.id),
            Fader,
        ));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(
            parse(&[0xB3, 7, 100]),
            Some(MidiEvent {
                key: MidiKey::Cc {
                    channel: 3,
                    controller: 7
                },
                value: 100
            })
        );
        assert_eq!(
            parse(&[0x90, 60, 127]),
            Some(MidiEvent {
                key: MidiKey::Note {
                    channel: 0,
                    note: 60
                },
                value: 127
            })
        );
        assert_eq!(
            parse(&[0x80, 60, 40]),
            Some(MidiEvent {
                key: MidiKey::Note {
                    channel: 0,
                    note: 60
                },
                value: 0
            })
        );
        assert_eq!(
            parse(&[0xB0, 0xFF, 0xFF]).unwrap().value,
            127,
            "data bytes are masked"
        );
        let bend = parse(&[0xE2, 0x7F, 0x7F]).unwrap();
        assert_eq!(bend.key, MidiKey::Bend { channel: 2 });
        assert_eq!(bend.value, 16_383, "all the way up");
        assert_eq!(parse(&[0xE2, 0, 64]).unwrap().value, 8192, "the middle");
        assert_eq!(parse(&[0xE2, 1, 0]).unwrap().value, 1, "the low bits first");
        assert_eq!(parse(&[0xE2, 1]), None, "truncated");
        assert_eq!(parse(&[0xF8]), None, "clock is ignored");
        assert_eq!(parse(&[0xB0, 7]), None, "truncated");
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn translation_modes() {
        let mut map = MidiMap::default();
        map.learn(
            MidiKey::Cc {
                channel: 0,
                controller: 1,
            },
            "/show/master",
            MidiMode::Fader,
        );
        map.learn(
            MidiKey::Note {
                channel: 0,
                note: 36,
            },
            "/cue/go",
            MidiMode::Button,
        );
        map.learn(
            MidiKey::Note {
                channel: 0,
                note: 37,
            },
            "/show/blackout",
            MidiMode::Switch,
        );
        map.learn(
            MidiKey::Cc {
                channel: 0,
                controller: 2,
            },
            "bad address",
            MidiMode::Fader,
        );
        let fader = map.translate(&parse(&[0xB0, 1, 127]).unwrap());
        assert_eq!(fader.len(), 1);
        assert_eq!(fader[0].value, ParamValue::Number(1.0));
        assert_eq!(
            map.translate(&parse(&[0xB0, 1, 0]).unwrap())[0].value,
            ParamValue::Number(0.0)
        );
        assert!(
            map.translate(&parse(&[0xB0, 2, 10]).unwrap()).is_empty(),
            "unparseable address is dropped"
        );
        assert_eq!(
            map.translate(&parse(&[0x90, 36, 100]).unwrap())[0].value,
            ParamValue::Bool(true)
        );
        assert!(
            map.translate(&parse(&[0x80, 36, 0]).unwrap()).is_empty(),
            "button release sends nothing"
        );
        assert_eq!(
            map.translate(&parse(&[0x90, 37, 1]).unwrap())[0].value,
            ParamValue::Bool(true)
        );
        assert_eq!(
            map.translate(&parse(&[0x80, 37, 0]).unwrap())[0].value,
            ParamValue::Bool(false)
        );
        assert!(
            map.translate(&parse(&[0xB1, 1, 127]).unwrap()).is_empty(),
            "other channel"
        );
        // Re-learning a key replaces it; forgetting an address removes it.
        map.learn(
            MidiKey::Cc {
                channel: 0,
                controller: 1,
            },
            "/surface/logo/opacity",
            MidiMode::Fader,
        );
        assert_eq!(
            map.mappings
                .iter()
                .filter(|m| matches!(m.key, MidiKey::Cc { controller: 1, .. }))
                .count(),
            1
        );
        map.forget("/cue/go");
        assert!(!map.mappings.iter().any(|m| m.address == "/cue/go"));
        // Custom range.
        let i = map
            .mappings
            .iter()
            .position(|m| m.address == "/surface/logo/opacity")
            .unwrap();
        map.mappings[i].min = 2.0;
        map.mappings[i].max = 4.0;
        let key = map.mappings[i].key;
        let ev = MidiEvent { key, value: 127 };
        assert_eq!(map.translate(&ev)[0].value, ParamValue::Number(4.0));
        // Serde round trip with defaults.
        let text = toml::to_string(&map).unwrap();
        let back: MidiMap = toml::from_str(&text).unwrap();
        assert_eq!(back, map);
        let minimal: MidiMapping =
            toml::from_str("address = \"/x\"\n[key]\nkind = \"cc\"\nchannel = 0\ncontroller = 5\n")
                .unwrap();
        assert_eq!(minimal.mode, MidiMode::Fader);
        assert_eq!((minimal.min, minimal.max), (0.0, 1.0));
    }

    #[test]
    fn a_fader_that_sends_pitch_bend_runs_over_its_whole_range() {
        let mut map = MidiMap::default();
        let key = MidiKey::Bend { channel: 0 };
        map.learn_ranged(key, "/show/master", MidiMode::Fader, 0.0, 2.0);
        let at = |value| map.translate(&MidiEvent { key, value })[0].value.clone();
        assert_eq!(at(0), ParamValue::Number(0.0));
        assert_eq!(at(16_383), ParamValue::Number(2.0));
        assert_ne!(at(8000), at(8001), "finer than the 128 steps of a knob");
        let other = MidiKey::Bend { channel: 1 };
        assert!(map
            .translate(&MidiEvent {
                key: other,
                value: 9
            })
            .is_empty());
    }

    #[test]
    fn how_a_fader_takes_hold_is_kept_and_an_old_file_says_nothing() {
        let mut map = MidiMap::default();
        map.learn(cc(1), "/show/master", MidiMode::Fader);
        map.learn(
            MidiKey::Bend { channel: 3 },
            "/music/volume",
            MidiMode::Fader,
        );
        assert!(!toml::to_string(&map).unwrap().contains("follow"));
        assert!(map.set_follow(0, Follow::Turn));
        assert!(map.set_follow(1, Follow::Jump));
        assert!(!map.set_follow(2, Follow::Jump));
        let back: MidiMap = toml::from_str(&toml::to_string(&map).unwrap()).unwrap();
        assert_eq!(back, map);
    }

    fn cc(controller: u8) -> MidiKey {
        MidiKey::Cc {
            channel: 0,
            controller,
        }
    }

    #[test]
    fn a_learned_range_scales_the_fader_and_may_run_backwards() {
        let mut map = MidiMap::default();
        map.learn_ranged(cc(1), "/show/master", MidiMode::Fader, 0.25, 0.75);
        let at =
            |map: &MidiMap, key, value| map.translate(&MidiEvent { key, value })[0].value.clone();
        assert_eq!(at(&map, cc(1), 0), ParamValue::Number(0.25));
        assert_eq!(at(&map, cc(1), 127), ParamValue::Number(0.75));
        // Upside down: the control at the top gives the low end.
        map.learn_ranged(cc(2), "/show/master", MidiMode::Fader, 1.0, 0.0);
        assert_eq!(at(&map, cc(2), 127), ParamValue::Number(0.0));
        assert_eq!(at(&map, cc(2), 0), ParamValue::Number(1.0));
        // A bound that is not a number falls back to the whole range.
        map.learn_ranged(cc(3), "/show/master", MidiMode::Fader, f64::NAN, 2.0);
        assert_eq!((map.mappings[2].min, map.mappings[2].max), (0.0, 1.0));
        map.learn_ranged(cc(3), "/show/master", MidiMode::Fader, 0.0, f64::INFINITY);
        assert_eq!(map.mappings.len(), 3, "the same key is replaced");
        assert_eq!((map.mappings[2].min, map.mappings[2].max), (0.0, 1.0));
        // The range of a mapping that is there can be changed; nothing else can.
        assert!(map.set_range(0, 0.1, 0.9));
        assert_eq!((map.mappings[0].min, map.mappings[0].max), (0.1, 0.9));
        assert!(!map.set_range(9, 0.0, 1.0));
        assert!(!map.set_range(0, f64::NAN, 1.0));
        assert!(!map.set_range(0, 0.0, f64::NEG_INFINITY));
        assert_eq!((map.mappings[0].min, map.mappings[0].max), (0.1, 0.9));
    }

    #[test]
    fn forgetting_by_index_leaves_the_other_controls_of_the_address() {
        let mut map = MidiMap::default();
        map.learn(cc(1), "/show/master", MidiMode::Fader);
        map.learn(cc(2), "/show/master", MidiMode::Fader);
        map.learn(cc(3), "/show/blackout", MidiMode::Switch);
        let gone = map.forget_index(0).unwrap();
        assert_eq!(gone.key, cc(1));
        assert_eq!(
            map.mappings.iter().map(|m| m.key).collect::<Vec<_>>(),
            [cc(2), cc(3)],
            "the second control on the master is still mapped"
        );
        assert_eq!(map.forget_index(2), None);
        assert_eq!(map.mappings.len(), 2);
        // Forgetting by address still takes every control of it.
        map.learn(cc(4), "/show/master", MidiMode::Fader);
        map.forget("/show/master");
        assert_eq!(map.mappings.len(), 1);
        assert_eq!(map.mappings[0].address, "/show/blackout");
    }

    #[test]
    fn a_binding_from_an_older_file_still_loads_and_plays_the_whole_range() {
        let old = "[[mappings]]\naddress = \"/show/master\"\n\n[mappings.key]\nkind = \"cc\"\n\
                   channel = 0\ncontroller = 7\n\n[[mappings]]\naddress = \"/cue/go\"\n\
                   mode = \"button\"\n\n[mappings.key]\nkind = \"note\"\nchannel = 9\nnote = 36\n";
        let map: MidiMap = toml::from_str(old).unwrap();
        assert_eq!(map.mappings.len(), 2);
        assert_eq!(map.mappings[0].mode, MidiMode::Fader);
        assert_eq!((map.mappings[0].min, map.mappings[0].max), (0.0, 1.0));
        assert_eq!(map.mappings[1].mode, MidiMode::Button);
        assert_eq!(
            map.translate(&parse(&[0xB0, 7, 127]).unwrap())[0].value,
            ParamValue::Number(1.0)
        );
    }

    #[test]
    fn presets_cover_the_show_and_what_this_project_has() {
        let project = crate::project::demo_project();
        let presets = learn_presets(&project);
        let find = |address: &str| presets.iter().find(|p| p.address == address);
        let master = find("/show/master").unwrap();
        assert_eq!(
            (master.label.as_str(), master.mode, master.min, master.max),
            ("Master", MidiMode::Fader, 0.0, 1.0)
        );
        assert_eq!(find("/show/blackout").unwrap().mode, MidiMode::Switch);
        assert_eq!(find("/cue/go").unwrap().mode, MidiMode::Button);
        assert_eq!(find("/music/volume").unwrap().mode, MidiMode::Fader);
        for s in &project.surfaces {
            let p = find(&format!("/surface/{}/opacity", s.id)).unwrap();
            assert_eq!(p.label, format!("Opacity of {}", s.id));
        }
        for o in &project.outputs {
            assert!(find(&format!("/output/{}/brightness", o.id)).is_some());
        }
        // A recording is a person's to start: no controller is offered it.
        assert!(!presets.iter().any(|p| p.address.starts_with("/record/")));
        // Every preset is an address that parses, and no label is there twice.
        for p in &presets {
            assert!(ParamAddress::parse(&p.address).is_ok(), "{}", p.address);
        }
        let mut labels: Vec<&str> = presets.iter().map(|p| p.label.as_str()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), presets.len());

        // A cue is offered by its name, or by its id when it has none.
        let mut project = project;
        let cue = |id: &str, name: &str| crate::cues::Cue {
            role: None,
            wait_for_go: false,
            id: id.into(),
            name: name.into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            values: std::collections::BTreeMap::new(),
        };
        project.cues = vec![cue("c1", "opening"), cue("c2", "")];
        let presets = learn_presets(&project);
        let label = |address: &str| {
            presets
                .iter()
                .find(|p| p.address == address)
                .map(|p| p.label.clone())
        };
        assert_eq!(label("/cue/c1/go").as_deref(), Some("GO cue opening"));
        assert_eq!(label("/cue/c2/go").as_deref(), Some("GO cue c2"));
    }
}
