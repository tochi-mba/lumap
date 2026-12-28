//! The controllers standing in the room as lamps, while the show runs: what each light bar
//! shows, where each lamp is, what is wrong with one, and what each feels.
//!
//! Any number of controllers can be lamps ([`lumap_core::game::LampPad`]). With none chosen,
//! the one controller that does everything is the only lamp, as it was before there could be
//! several. Everything that draws or lists lamps (the wall, the simulator, the lab, the cards)
//! asks [`Editor::room_lamps`], so a lamp has one name, one colour and one place everywhere.

use super::lamp_placing::Stands;
use super::pad_book::known_by_itself;
use super::pad_live::Light;
use super::pads::PadView;
use super::Editor;
use lumap_core::arcade::player_rgb;
use lumap_core::game::{ControllerLocation, LampPad, RumblePulse};
use lumap_core::haptics::{apply_power_dim, ControllerRole, LampEval};
use lumap_sources::live_input::gamepad::GamepadState;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// A light bar that is out.
pub const DARK: Light = ([0, 0, 0], 0, 0);
/// How brightly a player's seat colour shows: told apart, not lighting the room.
const SEAT_LEVEL: f32 = 0.3;

/// What the controllers' light bars are for at this moment.
#[derive(Debug, Clone, PartialEq)]
pub enum Lighting {
    /// Every one is out: a blackout, or the camera is looking at the wall.
    Dark,
    /// One is being located: it shows this, and every other is out.
    Only(String, Light),
    /// A scan is being revealed: each lamp shows the pulse meeting it, by controller id; the
    /// others are out.
    Reveal {
        /// What each lamp gives of the reveal.
        lamps: BTreeMap<String, [u8; 3]>,
        /// What they all go back to, as [`Lighting::Room`].
        room: Light,
        /// How much of the reveal is left, 1 until the show comes back and 0 at its end.
        left: f32,
    },
    /// The lamps show this, or their own colour, and each player the colour of their seat.
    Room(Light),
}

/// A lamp in the room as the wall, the simulator and the lab show it.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomLamp {
    /// The controller's id; empty for a place kept from a controller that is not here.
    pub id: String,
    /// Its number, from 1 (`/game/lamp/<number>/...`).
    pub number: usize,
    /// What it is called.
    pub name: String,
    /// Whether it is switched on and connected.
    pub here: bool,
    /// The place the show keeps for it, once it was located or placed by hand.
    pub place: Option<ControllerLocation>,
    /// What is known of where it stands.
    pub stands: Stands,
    /// Where it is taken to stand now, for everything drawn round it: its place, or where its
    /// controller points while it has none.
    pub at: Option<ControllerLocation>,
    /// What its light bar shows.
    pub rgb: [u8; 3],
}

/// The colour of player seat `seat` (from 1) on a light bar: the player's colour on the wall,
/// dimmer, so that it outshines no lamp.
#[must_use]
pub fn seat_rgb(seat: u8) -> [u8; 3] {
    player_rgb(seat).map(|c| level(c, SEAT_LEVEL))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn level(c: u8, share: f32) -> u8 {
    (f32::from(c) * share.clamp(0.0, 1.0)).round() as u8
}

impl Editor {
    /// The lamps in the room, in the order of their numbers, here or away. With none chosen,
    /// the controller that does everything, if it is here or was located.
    #[must_use]
    pub fn room_lamps(&self) -> Vec<RoomLamp> {
        let game = &self.project.game;
        let pads = &self.game.pads;
        if game.has_lamps() {
            return game
                .active_lamps()
                .map(|(number, lamp)| {
                    let (stands, at) = self.lamp_stands(&lamp.id, lamp.location.as_ref());
                    RoomLamp {
                        id: lamp.id.clone(),
                        number,
                        name: self.pad_name(&lamp.id),
                        here: pads.find(&lamp.id).is_some(),
                        place: lamp.location.clone(),
                        stands,
                        at,
                        rgb: self.lamp_rgb(lamp),
                    }
                })
                .collect();
        }
        let pad = pads.lookup.player1().and_then(|i| pads.pads.get(i));
        if pad.is_none() && game.controller_location.is_none() {
            return Vec::new();
        }
        let id = pad.map(|p| p.id.clone()).unwrap_or_default();
        let (stands, at) = self.lamp_stands(&id, game.controller_location.as_ref());
        vec![RoomLamp {
            id,
            number: 1,
            name: pad.map_or_else(|| "Controller".into(), |p| p.label.clone()),
            here: pad.is_some(),
            place: game.controller_location.clone(),
            stands,
            at,
            rgb: self.game.active_lightbar,
        }]
    }

    /// What the lamp `lamp`'s light bar shows, worked out from the room's colour for one whose
    /// bar has not been told anything yet or that is away.
    fn lamp_rgb(&self, lamp: &LampPad) -> [u8; 3] {
        let live = self.game.pads.live.get(&lamp.id).filter(|l| l.here);
        live.and_then(|l| l.light)
            .map_or_else(|| self.lamp_shade(lamp), |(rgb, _, _)| rgb)
    }

    /// The colour `lamp` takes from the room as it is now.
    fn lamp_shade(&self, lamp: &LampPad) -> [u8; 3] {
        let out = self.project.blackout || matches!(self.game.lamp_owner, "Off" | "Blackout");
        lamp.light(self.game.active_lightbar, out)
    }

    /// The light bar lumap reaches the controller `id` by: its own, or, for the only lamp with
    /// none it knows, the one bar nobody else claims.
    #[must_use]
    pub fn light_link(&self, id: &str) -> Option<u8> {
        let pads = &self.game.pads;
        let pad = pads.find(id)?;
        pad.light.or_else(|| {
            let spare = pads.spare_light?;
            let mut unlit = pads
                .pads
                .iter()
                .filter(|p| p.light.is_none() && self.lights_the_room(p));
            (unlit.next()?.id == id && unlit.next().is_none()).then_some(spare)
        })
    }

    /// Whether `pad` is a lamp, or the controller that does everything while there is none.
    fn lights_the_room(&self, pad: &PadView) -> bool {
        if self.game.pads.room_is_separate() {
            pad.role == ControllerRole::RoomLamp
        } else {
            pad.role == ControllerRole::Player1
        }
    }

    /// What each controller's light bar is to show now, as `(link, light)` for those that are
    /// to be told: nothing for one that shows it already. `urgent` changes go out at once.
    pub fn pad_lights(
        &mut self,
        lighting: &Lighting,
        urgent: bool,
        now: Instant,
    ) -> Vec<(u8, Light)> {
        let identifying = match &self.game.pads.identifying {
            Some((id, until)) if now < *until => Some(id.clone()),
            _ => {
                self.game.pads.identifying = None;
                None
            }
        };
        let wanted: Vec<(String, Option<u8>, Light)> = self
            .game
            .pads
            .pads
            .iter()
            .map(|p| {
                let light = self.pad_light(p, lighting, identifying.as_deref());
                (p.id.clone(), self.light_link(&p.id), light)
            })
            .collect();
        let pads = &mut self.game.pads;
        let mut out = Vec::new();
        let mut spare = pads.spare_light;
        for (id, link, light) in wanted {
            let Some(live) = pads.live.get_mut(&id) else {
                continue;
            };
            live.light = Some(light);
            let Some(link) = link else {
                continue;
            };
            if Some(link) == spare {
                spare = None;
            }
            if live.teller.tell(link, light, urgent, now) {
                out.push((link, light));
            }
        }
        // A light bar that is nobody's as far as lumap can tell must not spoil a scan either,
        // and otherwise lights the room.
        if let Some(link) = spare {
            let light = match lighting {
                Lighting::Room(light) if identifying.is_none() => *light,
                // The one located is a controller lumap reaches only by this bar.
                Lighting::Only(id, light) if id.is_empty() => *light,
                _ => DARK,
            };
            if pads.spare_told.tell(link, light, urgent, now) {
                out.push((link, light));
            }
        }
        out
    }

    /// What `pad`'s light bar is to show.
    fn pad_light(&self, pad: &PadView, lighting: &Lighting, identifying: Option<&str>) -> Light {
        let room = match lighting {
            Lighting::Dark => return DARK,
            Lighting::Only(id, light) => return if *id == pad.id { *light } else { DARK },
            Lighting::Reveal { lamps, room, left } => {
                let lit = lamps.get(&pad.id).copied().unwrap_or_default();
                if *left >= 1.0 {
                    return (lit, 0, 0);
                }
                // On its way back to exactly what it shows without a reveal.
                let (rgb, _, _) = self.pad_light(pad, &Lighting::Room(*room), identifying);
                let mixed =
                    std::array::from_fn(|c| lit[c].saturating_add(level(rgb[c], 1.0 - left)));
                return (mixed, 0, 0);
            }
            Lighting::Room(light) => *light,
        };
        match identifying {
            Some(id) if id == pad.id => return ([255, 255, 255], 14, 14),
            Some(_) => return DARK,
            None => {}
        }
        // The lamp being placed shows whose turn it is, in the colour of its ring.
        let placing = self.game.pads.placing.as_ref().map(|p| p.id.as_str());
        if let Some(id) = placing.filter(|id| self.light_link(id).is_some()) {
            return if id == pad.id {
                (self.placing_rgb(id), 0, 0)
            } else {
                DARK
            };
        }
        if !self.lights_the_room(pad) {
            if pad.role == ControllerRole::Player1 && self.game.lamp_owner == "Game" {
                // What the game tells its player is for the hand that holds this one.
                return self.saved(pad, room, false);
            }
            let rgb = match pad.role {
                ControllerRole::Player(seat) => {
                    let place = self.place_in_game(&pad.id);
                    if let Some(rgb) = place.and_then(|n| self.told_player(&pad.id, n)) {
                        return self.saved(pad, (rgb, 0, 0), true);
                    }
                    seat_rgb(place.unwrap_or(seat))
                }
                ControllerRole::ShowRemote => [level(255, SEAT_LEVEL * 0.5); 3],
                ControllerRole::RoomLamp | ControllerRole::Off => [0, 0, 0],
            };
            return self.saved(pad, (rgb, 0, 0), true);
        }
        if !self.game.pads.room_is_separate() {
            return room;
        }
        let Some(lamp) = self.project.game.lamp(&pad.id) else {
            return self.saved(pad, room, false);
        };
        // A lamp's own colour holds still through the room's blinking, except for a notice,
        // which every lamp gives.
        let notice = self.game.lamp_owner == "Notification";
        if lamp.rgb.is_some() && !notice {
            return self.saved(pad, (self.lamp_shade(lamp), 0, 0), true);
        }
        let follows = LampPad {
            rgb: None,
            ..lamp.clone()
        };
        let (_, on, off) = room;
        self.saved(pad, (follows.light(room.0, false), on, off), false)
    }

    /// What the running game says on the light of the controller `id`, which is in `place`: the
    /// heat under Player 2, or one after. Player 1's light is the game's own.
    fn told_player(&self, id: &str, place: u8) -> Option<[u8; 3]> {
        let lightbar = &self.project.game.lightbar;
        let players = &self.game.players;
        if !lightbar.reactive || !players.plays(id) {
            return None;
        }
        let at = usize::from(place).checked_sub(2)?;
        let rgb = (*players.lights.get(at)?)?;
        Some(rgb.map(|c| level(c, f32::from(lightbar.brightness) / 100.0)))
    }

    /// `light` dimmed to save power: for the pad's own battery, and, for a colour that is not
    /// the room's (`own`; the room's is dimmed already), for the computer's.
    fn saved(&self, pad: &PadView, light: Light, own: bool) -> Light {
        let dim = if own || !self.power.dims_all_pads {
            self.power.for_pad(&pad.state).0
        } else {
            None
        };
        let eval = LampEval {
            rgb: light.0,
            flash_on: light.1,
            flash_off: light.2,
            owner: "Manual",
        };
        let out = apply_power_dim(eval, dim);
        (out.rgb, out.flash_on, out.flash_off)
    }

    /// Taps every lamp an arc struck (bit `n` of `strikes` is the lamp numbered `n + 1`).
    pub fn feel_strikes(&mut self, strikes: u32, tap: RumblePulse) {
        if !self.game.pads.room_is_separate() {
            if strikes != 0 {
                self.trigger_rumble(tap);
            }
            return;
        }
        let struck: Vec<String> = self
            .project
            .game
            .active_lamps()
            .filter(|(number, lamp)| {
                lamp.rumble
                    && number
                        .checked_sub(1)
                        .is_some_and(|n| n < 32 && strikes >> n & 1 == 1)
            })
            .map(|(_, lamp)| lamp.id.clone())
            .collect();
        for id in struck {
            self.trigger_pad_rumble(&id, tap);
        }
    }

    /// The controller here that `asked` means: its name in any case, its id, or the number of
    /// its lamp.
    #[must_use]
    pub fn find_pad(&self, asked: &str) -> Option<String> {
        let asked = asked.trim();
        let pads = &self.game.pads.pads;
        let by_name = || pads.iter().find(|p| p.label.eq_ignore_ascii_case(asked));
        if let Some(p) = pads.iter().find(|p| p.id == asked).or_else(by_name) {
            return Some(p.id.clone());
        }
        let number: usize = asked.parse().ok()?;
        self.room_lamps()
            .into_iter()
            .find(|l| l.number == number && l.here)
            .map(|l| l.id)
    }

    /// The lamps the camera can look for now, by id: every lamp that is here, or the
    /// controller that does everything. One with an empty id is a controller lumap reaches
    /// only by its light bar.
    #[must_use]
    pub fn lamps_to_locate(&self) -> Vec<String> {
        if self.project.game.has_lamps() {
            return self.game.pads.lamps().map(|p| p.id.clone()).collect();
        }
        let first = self.game.pads.lookup.player1();
        let pad = first.and_then(|i| self.game.pads.pads.get(i));
        vec![pad.map(|p| p.id.clone()).unwrap_or_default()]
    }

    /// Whether there is a lamp to locate: one that is here, or the controller that does
    /// everything.
    #[must_use]
    pub fn lamps_to_look_for(&self) -> bool {
        self.room_pad().connected
    }

    /// Puts the lamp `id` at `place` (found by the camera, or by hand), in one undoable edit.
    pub fn place_lamp(&mut self, id: &str, place: ControllerLocation) -> bool {
        let left = self.place_left(id).filter(|left| *left != place);
        let done = self.edit_named("Place a lamp", |p| p.game.set_place(id, Some(place)));
        if done {
            self.settle_lamp(id, left);
        }
        done
    }

    /// The place the lamp `id` was moved from, if it was.
    fn place_left(&self, id: &str) -> Option<ControllerLocation> {
        let moved = self.lamp_moved(id);
        let place = self.project.game.place_of(id);
        moved.then(|| place.cloned()).flatten()
    }

    /// The lamp `id` stands where the show says from now on, and no longer at `left`, which
    /// Undo may bring back.
    fn settle_lamp(&mut self, id: &str, left: Option<ControllerLocation>) {
        if let Some(live) = self.game.pads.live.get_mut(id) {
            live.settle();
            live.left = left;
        }
    }

    /// Forgets where the lamp `id` stands.
    pub fn unplace_lamp(&mut self, id: &str) -> bool {
        let left = self.place_left(id);
        let done = self.edit_named("Clear a lamp's place", |p| p.game.set_place(id, None));
        if done {
            self.settle_lamp(id, left);
        }
        done
    }

    /// Forgets everything the show and this computer keep about a controller that is not here.
    pub fn forget_pad(&mut self, id: &str) -> bool {
        let name = self.pad_name(id);
        if !self.game_settings(|g| g.forget_pad(id)) {
            return false;
        }
        // Its name stays on this computer: Undo brings back the lamp, and it is still "Shelf".
        self.status = format!("{name} is forgotten. Undo brings it back.");
        true
    }

    /// Whether the show has a part for the controller `id` but nobody can tell that this is
    /// the one: Windows only says which place it took, and that changes with the order they
    /// are switched on.
    #[must_use]
    pub fn pad_in_doubt(&self, id: &str) -> bool {
        let pads = &self.game.pads;
        !known_by_itself(id)
            && pads.find(id).is_some()
            && !pads.vouched.contains(id)
            && self
                .project
                .game
                .controller_roles
                .iter()
                .any(|b| b.id == id)
    }

    /// Somebody looked: the controller `id` is the one the show means.
    pub fn vouch_for_pad(&mut self, id: &str) {
        self.game.pads.vouched.insert(id.to_string());
        let name = self.pad_name(id);
        self.status = format!("Good: {name} keeps its part.");
    }

    /// The controllers `a` and `b` are each other: the show's parts, places and names for them
    /// change hands.
    pub fn swap_pads(&mut self, a: &str, b: &str) -> bool {
        if !self.game_settings(|g| g.swap_pads(a, b)) {
            if self.show_mode {
                self.problem("Controllers keep their parts while the show runs.");
            }
            return false;
        }
        let pads = &mut self.game.pads;
        pads.book.swap(a, b);
        pads.vouched.insert(a.to_string());
        pads.vouched.insert(b.to_string());
        self.status = format!(
            "{} and {} changed places.",
            self.pad_name(a),
            self.pad_name(b)
        );
        true
    }

    /// Notes the controllers that came and went since the last frame, and says so for one the
    /// show has a part for, unless the game they play in says it.
    pub(super) fn note_pads_moving(&mut self, came: &[String], went: &[String]) {
        for id in came {
            self.game.pads.vouched.remove(id);
            if !self.game.pads.away.remove(id) || self.game_tells_of(id) {
                continue;
            }
            let name = self.pad_name(id);
            let role = self.game.pads.find(id).map(|p| p.role);
            if self.project.game.is_lamp(id) {
                self.status = format!("{name} is back as a lamp.");
            } else if let Some(role) = role.filter(|r| r.player().is_some()) {
                self.status = format!("{name} is back as {}.", role.label());
            }
        }
        for id in went {
            self.game.pads.vouched.remove(id);
            self.game.pads.away.insert(id.clone());
            if self.game_tells_of(id) {
                continue;
            }
            let name = self.pad_name(id);
            let flat = self.game.pads.live.get(id).is_some_and(|l| l.low);
            self.status = if !self.project.game.is_lamp(id) {
                if flat {
                    format!("{name} went out: its battery was low. Charge it and switch it on.")
                } else {
                    format!("{name} went away. Switch it on and it is back where it was.")
                }
            } else if flat {
                format!("{name} went out: its battery was low. Charge it; its place is kept.")
            } else {
                format!("{name} (a lamp) went away. Its place is kept.")
            };
        }
        let still_away: BTreeSet<String> = self.pads_away().into_iter().map(|(id, _)| id).collect();
        self.game.pads.away.retain(|id| still_away.contains(id));
    }

    /// The controllers that are not here but have a part to come back to: those the show has
    /// one for, then the players whose seat is kept for them.
    #[must_use]
    pub fn pads_away(&self) -> Vec<(String, ControllerRole)> {
        let chosen = self.project.game.controller_roles.iter();
        let chosen = chosen.filter(|b| self.game.pads.find(&b.id).is_none());
        let mut out: Vec<_> = chosen.map(|b| (b.id.clone(), b.role)).collect();
        for (id, seat) in self.game.pads.kept_seats() {
            if out.iter().all(|(other, _)| *other != id) {
                out.push((id, ControllerRole::Player(seat)));
            }
        }
        out
    }

    /// Whether the show has a part for the controller `id`, here or not.
    #[must_use]
    pub fn has_chosen_part(&self, id: &str) -> bool {
        let roles = &self.project.game.controller_roles;
        roles.iter().any(|b| b.id == id)
    }

    /// Whether the lamp `id` was moved from the place the show keeps for it. Never for one with
    /// no place.
    #[must_use]
    pub fn lamp_moved(&self, id: &str) -> bool {
        let place = self.project.game.place_of(id);
        let live = self.game.pads.live.get(id);
        place
            .zip(live)
            .is_some_and(|(place, live)| live.moved || live.left.as_ref() == Some(place))
    }

    /// How far the trigger of the lamp `id` is pulled now, `0..=1`. Something leaning on a
    /// lamp's trigger for long is not a hand.
    #[must_use]
    pub fn lamp_trigger(&self, id: &str, now: Instant) -> f32 {
        if !self.game.pads.room_is_separate() {
            let pad = self.room_pad();
            let pulled = if pad.connected { pad.lt.max(pad.rt) } else { 0 };
            return f32::from(pulled) / 255.0;
        }
        let live = self.game.pads.live.get(id);
        live.map_or(0.0, |l| l.trigger(now))
    }

    /// What the room is dimmed by to save power: with lamps of its own, the computer's battery
    /// counts and each lamp sees to its own; with one controller doing everything, that one's.
    pub(super) fn room_dim(&self) -> Option<lumap_core::haptics::PowerDimConfig> {
        if self.game.pads.room_is_separate() {
            self.power.for_pad(&GamepadState::default()).0
        } else {
            self.power.controller_dim
        }
    }
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
mod tests;
