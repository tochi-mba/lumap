//! The controllers that stand in the room as lamps, kept with the show (`[[game.lamps]]`).
//!
//! Any number of controllers can be lamps. Which ones are is a role like any other
//! ([`ControllerRole::RoomLamp`] in `controller_roles`); what a lamp keeps is here, under the
//! controller's id: its place in the room, its own colour and brightness if it has them, and
//! whether it may buzz (a prop on a shelf walks off it). The record stays when the lamp is
//! picked up to play with, so putting it back puts it back where it was.
//!
//! A lamp's number (`/game/lamp/2/...`, `lamps[1]` in `stage.json`) is its place in this list,
//! so it stays the same while another lamp is being played with.
//!
//! With no lamp chosen, the one controller that does everything keeps its place in
//! `controller_location`, as every show did before there were several.

use super::{ControllerLocation, ControllerRole, GameConfig, LightbarConfig, StageController};
use crate::haptics::bind_role;
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// What a controller keeps as a lamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LampPad {
    /// The controller's stable id, as in [`super::RoleBinding`].
    pub id: String,
    /// Its own colour; `None` follows the room's lamp colour (`/lightbar/...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgb: Option<[u8; 3]>,
    /// Its own brightness, `0..=100` percent of the room's.
    #[serde(default = "full", skip_serializing_if = "is_full")]
    pub brightness: u8,
    /// Whether it buzzes when an arc strikes it or a clip plays on the lamps.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    pub rumble: bool,
    /// Where it stands; `None` until it has been located or placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<ControllerLocation>,
}

const fn full() -> u8 {
    100
}

const fn on() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_full(v: &u8) -> bool {
    *v >= 100
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_on(v: &bool) -> bool {
    *v
}

impl LampPad {
    /// A lamp as it starts: the room's colour, full brightness, buzzing, not located.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            rgb: None,
            brightness: full(),
            rumble: on(),
            location: None,
        }
    }

    /// What its light bar shows while the room's lamp shows `room`: that, or its own colour,
    /// at its own brightness. `dark` (a blackout, the lamp switched off) wins over a colour of
    /// its own.
    #[must_use]
    pub fn light(&self, room: [u8; 3], dark: bool) -> [u8; 3] {
        if dark {
            return [0, 0, 0];
        }
        let gain = u16::from(self.brightness.min(100));
        self.rgb
            .unwrap_or(room)
            .map(|c| u8::try_from(u16::from(c) * gain / 100).unwrap_or(u8::MAX))
    }

    /// Reads `/game/lamp/<n>/...`.
    fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["follow"] => Some(ParamValue::Bool(self.rgb.is_none())),
            ["rgb"] => Some(ParamValue::Text(self.rgb.map_or_else(
                || "room".into(),
                |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"),
            ))),
            ["brightness"] => Some(ParamValue::Number(f64::from(self.brightness) / 100.0)),
            ["rumble"] => Some(ParamValue::Bool(self.rumble)),
            _ => None,
        }
    }

    /// Writes `/game/lamp/<n>/...`. `None`: unknown address. `Some(false)`: a wrong value.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn apply(&mut self, rest: &[&str], value: &ParamValue, room: [u8; 3]) -> Option<bool> {
        match rest {
            ["follow"] => Some(
                value
                    .as_bool()
                    .map(|follow| {
                        self.rgb = if follow {
                            None
                        } else {
                            self.rgb.or(Some(room))
                        }
                    })
                    .is_some(),
            ),
            ["rgb"] => Some(match value {
                ParamValue::Text(t) if t.trim().eq_ignore_ascii_case("room") => {
                    self.rgb = None;
                    true
                }
                ParamValue::Text(t) => LightbarConfig::parse_spec(t)
                    .map(|(rgb, _, _)| self.rgb = Some(rgb))
                    .is_some(),
                _ => false,
            }),
            ["brightness"] => Some(
                value
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(|v| self.brightness = (v.clamp(0.0, 1.0) * 100.0).round() as u8)
                    .is_some(),
            ),
            ["rumble"] => Some(value.as_bool().map(|v| self.rumble = v).is_some()),
            _ => None,
        }
    }
}

/// One lamp in `stage.json`: its number and place, flat for readers like Unity's `JsonUtility`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageLamp {
    /// Its number, from 1: the same one as in `/game/lamp/<number>/...`.
    pub number: u32,
    /// True once it has been located in the room.
    pub located: bool,
    /// Its place on the stage canvas, `0..=1`.
    pub stage_x: f32,
    /// Its place on the stage canvas, `0..=1`.
    pub stage_y: f32,
    /// The surface it stands on (`""` for none).
    pub surface_id: String,
    /// How sure the location is, `0..=1`.
    pub confidence: f32,
}

impl GameConfig {
    /// Whether the controller `id` was made a lamp.
    #[must_use]
    pub fn is_lamp(&self, id: &str) -> bool {
        self.controller_roles
            .iter()
            .any(|b| b.id == id && b.role == ControllerRole::RoomLamp)
    }

    /// Whether any controller was made a lamp (connected or not).
    #[must_use]
    pub fn has_lamps(&self) -> bool {
        self.controller_roles
            .iter()
            .any(|b| b.role == ControllerRole::RoomLamp)
    }

    /// What the controller `id` keeps as a lamp, whatever it is doing now.
    #[must_use]
    pub fn lamp(&self, id: &str) -> Option<&LampPad> {
        self.lamps.iter().find(|l| l.id == id)
    }

    /// [`Self::lamp`] to change, making a fresh record for a controller that has none.
    pub fn lamp_mut(&mut self, id: &str) -> &mut LampPad {
        let at = self.lamps.iter().position(|l| l.id == id);
        let at = at.unwrap_or_else(|| {
            self.lamps.push(LampPad::new(id));
            self.lamps.len() - 1
        });
        &mut self.lamps[at]
    }

    /// The number of the lamp `id`, from 1.
    #[must_use]
    pub fn lamp_number(&self, id: &str) -> Option<usize> {
        self.lamps.iter().position(|l| l.id == id).map(|i| i + 1)
    }

    /// Every controller that is a lamp now, with its number from 1.
    pub fn active_lamps(&self) -> impl Iterator<Item = (usize, &LampPad)> {
        self.lamps
            .iter()
            .enumerate()
            .filter(|(_, l)| self.is_lamp(&l.id))
            .map(|(i, l)| (i + 1, l))
    }

    /// What a cue keeps of every lamp, by address: its colour (`room` while it follows the
    /// room's) and its brightness. One that is being played with keeps its record, so it is here
    /// too. Where a lamp stands, which controller it is and whether it buzzes are no part of a look.
    pub(crate) fn lamp_looks(&self) -> impl Iterator<Item = (String, ParamValue)> + '_ {
        self.lamps.iter().enumerate().flat_map(|(i, lamp)| {
            ["rgb", "brightness"].into_iter().filter_map(move |what| {
                let value = lamp.param(&[what])?;
                Some((format!("/game/lamp/{}/{what}", i + 1), value))
            })
        })
    }

    /// Gives the controller `id` a role. `room_pad` is the controller feeding the room now: the
    /// first time a lamp is chosen, the place kept for "the controller" becomes that lamp's if
    /// it is the same one.
    pub fn set_pad_role(&mut self, id: &str, role: ControllerRole, room_pad: Option<&str>) {
        let had_lamps = self.has_lamps();
        bind_role(&mut self.controller_roles, id, role);
        if role != ControllerRole::RoomLamp {
            return;
        }
        let everything_pad = !had_lamps && room_pad.is_none_or(|p| p == id);
        let place = everything_pad
            .then(|| self.controller_location.take())
            .flatten();
        let lamp = self.lamp_mut(id);
        if place.is_some() {
            lamp.location = place;
        }
    }

    /// Forgets everything the show keeps about the controller `id`: its role, and its place,
    /// colour and buzz as a lamp. Returns the number of the lamp that went: those after it have
    /// moved up one, so call [`crate::project::Project::forget_pad`], which tells the cues.
    pub(crate) fn forget_pad(&mut self, id: &str) -> Option<usize> {
        let gone = self.lamp_number(id);
        self.controller_roles.retain(|b| b.id != id);
        self.lamps.retain(|l| l.id != id);
        gone
    }

    /// Two controllers turned out to be each other (Windows gave them each other's places):
    /// what the show keeps about them changes hands.
    pub fn swap_pads(&mut self, a: &str, b: &str) {
        let ids = self
            .controller_roles
            .iter_mut()
            .map(|r| &mut r.id)
            .chain(self.lamps.iter_mut().map(|l| &mut l.id));
        for id in ids {
            if id == a {
                b.clone_into(id);
            } else if id == b {
                a.clone_into(id);
            }
        }
    }

    /// The controller known as `old` until now is `new`: its part and its place in the room are
    /// that one's, unless `new` has a part of its own already. Returns the number of a lamp that
    /// went, as [`Self::forget_pad`] does.
    pub(crate) fn same_pad(&mut self, old: &str, new: &str) -> Option<usize> {
        if self.controller_roles.iter().any(|r| r.id == new) {
            return self.forget_pad(old);
        }
        let gone = self.forget_pad(new);
        self.swap_pads(old, new);
        gone
    }

    /// Where the controller `id` stands in the room: a lamp's own place, or, while no lamp is
    /// chosen, the place kept for the controller that does everything.
    #[must_use]
    pub fn place_of(&self, id: &str) -> Option<&ControllerLocation> {
        if self.is_lamp(id) {
            self.lamp(id)?.location.as_ref()
        } else if self.has_lamps() {
            None
        } else {
            self.controller_location.as_ref()
        }
    }

    /// Sets or clears the place [`Self::place_of`] reads for `id`.
    pub fn set_place(&mut self, id: &str, place: Option<ControllerLocation>) {
        if self.is_lamp(id) {
            self.lamp_mut(id).location = place;
        } else {
            self.controller_location = place;
        }
    }

    /// Forgets where everything stands: the lamps now, and the controller that does everything.
    pub fn clear_places(&mut self) {
        self.controller_location = None;
        let lamps: Vec<String> = self.active_lamps().map(|(_, l)| l.id.clone()).collect();
        for id in lamps {
            self.lamp_mut(&id).location = None;
        }
    }

    /// The first lamp's place, or the place of the one controller that does everything: what
    /// readers that know of one controller are given.
    #[must_use]
    pub fn first_place(&self) -> Option<&ControllerLocation> {
        if self.has_lamps() {
            self.active_lamps().find_map(|(_, l)| l.location.as_ref())
        } else {
            self.controller_location.as_ref()
        }
    }

    /// Every place the show keeps, to change (a surface was renamed, the room scanned again).
    pub fn places_mut(&mut self) -> impl Iterator<Item = &mut ControllerLocation> {
        self.controller_location
            .iter_mut()
            .chain(self.lamps.iter_mut().filter_map(|l| l.location.as_mut()))
    }

    /// Brings a show from before there were several lamps up to date: its one lamp gets a
    /// record, and the place the show kept for "the controller" is that lamp's.
    pub(crate) fn adopt_lamps(&mut self) {
        let lamps: Vec<String> = self
            .controller_roles
            .iter()
            .filter(|b| b.role == ControllerRole::RoomLamp)
            .map(|b| b.id.clone())
            .collect();
        if self.lamps.is_empty() {
            if let Some(first) = lamps.first() {
                self.lamp_mut(first).location = self.controller_location.take();
            }
        }
        for id in lamps {
            self.lamp_mut(&id);
        }
    }

    /// Reads `/game/lamp/<n>/...`.
    pub(super) fn lamp_param(&self, number: &str, rest: &[&str]) -> Option<ParamValue> {
        let at = number.parse::<usize>().ok()?.checked_sub(1)?;
        self.lamps.get(at)?.param(rest)
    }

    /// Writes `/game/lamp/<n>/...`.
    pub(super) fn lamp_apply(
        &mut self,
        number: &str,
        rest: &[&str],
        value: &ParamValue,
    ) -> Option<bool> {
        let at = number.parse::<usize>().ok()?.checked_sub(1)?;
        let room = self.lightbar.rgb;
        self.lamps.get_mut(at)?.apply(rest, value, room)
    }

    /// The lamps as `stage.json` lists them.
    pub(super) fn stage_lamps(&self) -> Vec<StageLamp> {
        self.active_lamps()
            .map(|(number, lamp)| {
                let place = StageController::of(lamp.location.as_ref());
                StageLamp {
                    number: u32::try_from(number).unwrap_or(u32::MAX),
                    located: place.located,
                    stage_x: place.stage_x,
                    stage_y: place.stage_y,
                    surface_id: place.surface_id,
                    confidence: place.confidence,
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
