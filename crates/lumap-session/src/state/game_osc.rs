//! What a game in an engine hears from lumap beside the raw camera: the hand and the light where
//! they are **on the stage**, everybody who holds a controller by their seat, and a hello it can
//! answer; and [`Editor::check_my_game`], which says what of all that works.

use super::game_dev::OscDir;
use super::Editor;
use lumap_core::arcade::player_rgb;
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadButtons};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// An OSC message: its address and its numbers.
pub type Message = (String, Vec<f32>);

/// How often lumap says hello to the game.
const HELLO_EVERY: Duration = Duration::from_secs(1);
/// A game that has said nothing for this long does not hear lumap.
const HEARD_FOR: Duration = Duration::from_secs(5);
/// A stick that moved less than this has not moved.
const STICK_STILL: f32 = 0.01;

/// Whether a stick is let go of.
fn at_rest(stick: [f32; 2]) -> bool {
    stick.iter().all(|v| v.abs() < 1e-6)
}

/// What the game was last told about a player.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Told {
    stick: [f32; 2],
    press: bool,
}

/// What the game was last told.
#[derive(Debug, Default)]
pub struct GameOsc {
    point: bool,
    hand: bool,
    players: BTreeMap<u8, Told>,
    next_hello: Option<Instant>,
    /// When the game last sent lumap something.
    heard: Option<Instant>,
}

/// One line of "Check my game".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameCheck {
    /// What is checked.
    pub label: &'static str,
    /// Whether it works now.
    pub ok: bool,
    /// What to do about it when it does not.
    pub hint: String,
}

impl Editor {
    /// Where the light (and how bright it is) and the hand (and whether it pinches) are on the
    /// stage, as messages: `seen` is 1 with each place, and 0 once when it is gone.
    pub fn stage_osc(
        &mut self,
        light: Option<([f32; 2], f32)>,
        hand: Option<([f32; 2], bool)>,
    ) -> Vec<Message> {
        let told = &mut self.game.osc_told;
        let mut out = Vec::new();
        let mut say = |address: &str, now: Option<([f32; 2], f32)>, before: &mut bool| {
            if let Some(([x, y], extra)) = now {
                out.push((address.to_string(), vec![x, y, extra, 1.0]));
            } else if *before {
                out.push((address.to_string(), vec![0.0; 4]));
            }
            *before = now.is_some();
        };
        say("/lumap/stage/point/0", light, &mut told.point);
        let hand = hand.map(|(at, pinches)| (at, f32::from(u8::from(pinches))));
        say("/lumap/stage/hand/0", hand, &mut told.hand);
        out
    }

    /// A frame's news for the game, put with what is to be sent: every controller in a seat
    /// (`/lumap/player/<seat>/here`, `colour`, `move`, `press`, each when it changes) and a hello
    /// once a second. Nothing while no game of an engine is on.
    pub fn tell_game(&mut self, now: Instant) {
        if !self.project.game.enabled || self.builtin_game_active() {
            self.game.osc_told = GameOsc::default();
            return;
        }
        let dead = f32::from(self.project.game.stick_deadzone) / 100.0;
        let is: BTreeMap<u8, Told> = self
            .game
            .pads
            .pads
            .iter()
            .filter(|p| p.state.connected)
            .filter_map(|p| {
                let stick = [p.state.left_x, p.state.left_y].map(|v| apply_deadzone(v, dead));
                let press = p.state.buttons.has(GamepadButtons::SOUTH);
                Some((p.role.player()?, Told { stick, press }))
            })
            .collect();
        let told = &mut self.game.osc_told;
        let mut out: Vec<Message> = Vec::new();
        for seat in told.players.keys().filter(|s| !is.contains_key(s)) {
            out.push((format!("/lumap/player/{seat}/here"), vec![0.0]));
        }
        told.players.retain(|s, _| is.contains_key(s));
        for (seat, new) in is {
            let say = |what: &str| format!("/lumap/player/{seat}/{what}");
            let old = told.players.get(&seat).copied();
            if old.is_none() {
                let colour = player_rgb(seat).map(|c| f32::from(c) / 255.0);
                out.push((say("here"), vec![1.0]));
                out.push((say("colour"), colour.to_vec()));
            }
            let moved = old.is_none_or(|o| {
                let far = |i: usize| (o.stick[i] - new.stick[i]).abs() > STICK_STILL;
                // Letting go is always said, however little it was.
                far(0) || far(1) || (at_rest(new.stick) && !at_rest(o.stick))
            });
            if moved {
                out.push((say("move"), new.stick.to_vec()));
            }
            if old.is_some_and(|o| o.press) != new.press {
                out.push((say("press"), vec![f32::from(u8::from(new.press))]));
            }
            let stick = if moved {
                new.stick
            } else {
                old.map_or(new.stick, |o| o.stick)
            };
            let press = new.press;
            told.players.insert(seat, Told { stick, press });
        }
        if told.next_hello.is_none_or(|at| now >= at) {
            told.next_hello = Some(now + HELLO_EVERY);
            out.push(("/lumap/hello".to_string(), vec![1.0]));
        }
        self.game.pending_game_osc.extend(out);
    }

    /// Notes that the game sent lumap something, when `address` is one only a game sends.
    pub(super) fn heard_game(&mut self, dir: OscDir, address: &str, now: Instant) {
        let games = ["/game/hello", "/game/rumble", "/game/lightbar"];
        if dir == OscDir::In && games.contains(&address) {
            self.game.osc_told.heard = Some(now);
        }
    }

    /// Whether each part of a game of one's own works, in the order to look at them. `senders`
    /// are the Spout senders found on this computer.
    #[must_use]
    pub fn check_my_game(&self, senders: &[String], now: Instant) -> Vec<GameCheck> {
        let game = &self.project.game;
        let kit = lumap_core::game::build_stage_kit(&self.project);
        let feed = self.game_feed(now);
        let check = |label, ok, hint: String| GameCheck { label, ok, hint };
        let name = &game.spout_sender;
        let arriving = feed.is_some_and(|f| f.fps > 0.0);
        let (w, h) = (kit.canvas_width, kit.canvas_height);
        let size = match feed {
            Some(f) => format!("It is {}x{}: make it {w}x{h}.", f.width, f.height),
            None => format!("Make the game's picture {w}x{h}."),
        };
        let heard = self.game.osc_told.heard;
        let hears = heard.is_some_and(|at| now.saturating_duration_since(at) < HEARD_FOR);
        let hearing = if self.osc.is_none() {
            "Press Start listening under Control from other apps (OSC), so the game can answer."
                .to_string()
        } else {
            format!(
                "Put the kit's OSC script in the scene. It listens on port {}.",
                game.osc_port
            )
        };
        let reached = self.game.osc_told.players.keys().next().is_some();
        vec![
            check(
                "Right name",
                arriving || senders.contains(name),
                format!("Call the game's Spout sender \"{name}\"."),
            ),
            check(
                "Picture arriving",
                arriving,
                "Press Play in the engine, with a Spout sender on the game's camera.".to_string(),
            ),
            check(
                "Right size",
                feed.is_some_and(|f| (f.width, f.height) == (w, h)),
                size,
            ),
            check("Game hears lumap", hears, hearing),
            check(
                "Controller reached",
                reached,
                "Switch on a controller and give it a player's seat.".to_string(),
            ),
        ]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };

    fn pad(mac: u8, left_x: f32, buttons: u16) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
            slot: mac,
            rumble_slot: None,
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::Ds4Udp,
                left_x,
                buttons: GamepadButtons(buttons),
                ..GamepadState::default()
            },
        }
    }

    fn told(e: &mut Editor, now: Instant) -> Vec<Message> {
        e.tell_game(now);
        std::mem::take(&mut e.game.pending_game_osc)
    }

    fn find<'a>(all: &'a [Message], address: &str) -> Option<&'a [f32]> {
        let one = all.iter().find(|(a, _)| a == address)?;
        Some(&one.1)
    }

    #[test]
    fn a_place_on_the_stage_is_said_and_once_that_it_is_gone() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.stage_osc(None, None).is_empty(), "nothing was there");
        let seen = e.stage_osc(Some(([0.25, 0.5], 0.9)), Some(([0.75, 0.1], true)));
        assert_eq!(
            find(&seen, "/lumap/stage/point/0").unwrap(),
            [0.25, 0.5, 0.9, 1.0]
        );
        assert_eq!(
            find(&seen, "/lumap/stage/hand/0").unwrap(),
            [0.75, 0.1, 1.0, 1.0]
        );
        let gone = e.stage_osc(None, Some(([0.75, 0.1], false)));
        assert_eq!(find(&gone, "/lumap/stage/point/0").unwrap(), [0.0; 4]);
        assert_eq!(gone.len(), 2);
        assert_eq!(e.stage_osc(None, None).len(), 1);
        assert!(e.stage_osc(None, None).is_empty(), "said once");
    }

    #[test]
    fn the_game_hears_every_seat_when_something_changes() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        e.set_pads(&[pad(1, 0.0, 0), pad(2, 0.0, 0)]);
        assert!(told(&mut e, t0).is_empty(), "no game is on");
        e.project.game.enabled = true;
        let first = told(&mut e, t0);
        assert_eq!(find(&first, "/lumap/player/1/here").unwrap(), [1.0]);
        assert_eq!(find(&first, "/lumap/player/2/colour").unwrap().len(), 3);
        assert_eq!(find(&first, "/lumap/hello").unwrap(), [1.0]);
        assert!(told(&mut e, t0).is_empty(), "nothing changed");

        e.set_pads(&[pad(1, 0.0, 0), pad(2, 1.0, GamepadButtons::SOUTH)]);
        let news = told(&mut e, t0);
        assert_eq!(news.len(), 2);
        assert!(find(&news, "/lumap/player/2/move").unwrap()[0] > 0.9);
        assert_eq!(find(&news, "/lumap/player/2/press").unwrap(), [1.0]);

        // Let go of: the stick's rest is said too.
        e.set_pads(&[pad(1, 0.0, 0), pad(2, 0.0, 0)]);
        let rest = told(&mut e, t0);
        assert_eq!(find(&rest, "/lumap/player/2/move").unwrap(), [0.0, 0.0]);
        assert_eq!(find(&rest, "/lumap/player/2/press").unwrap(), [0.0]);

        e.game.pads.pads.retain(|p| p.role.player() != Some(2));
        let gone = told(&mut e, t0);
        assert_eq!(find(&gone, "/lumap/player/2/here").unwrap(), [0.0]);
        let later = told(&mut e, t0 + HELLO_EVERY);
        assert_eq!(later.len(), 1, "hello again: {later:?}");
    }

    #[test]
    fn the_checks_say_what_to_do_until_they_are_met() {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.enabled = true;
        let t0 = Instant::now();
        let checks = e.check_my_game(&[], t0);
        assert_eq!(checks.len(), 5);
        assert!(checks.iter().all(|c| !c.ok && !c.hint.is_empty()));
        assert!(
            checks[3].hint.contains("Start listening"),
            "{}",
            checks[3].hint
        );

        let sender = e.project.game.spout_sender.clone();
        e.heard_game(OscDir::Out, "/game/hello", t0);
        assert!(!e.check_my_game(&[], t0)[3].ok, "lumap's own word");
        e.heard_game(OscDir::In, "/game/hello", t0);
        e.set_pads(&[pad(1, 0.0, 0)]);
        e.tell_game(t0);
        let checks = e.check_my_game(&[sender], t0);
        let ok: Vec<bool> = checks.iter().map(|c| c.ok).collect();
        assert_eq!(ok, [true, false, false, true, true]);
        assert!(!e.check_my_game(&[], t0 + HEARD_FOR)[3].ok, "long ago");
    }
}
