//! The yes that lets a game have the beat and loudness of what other programs play here.
//!
//! The show's `outside_music` switch, Game Mode and where a game's messages go can all come from
//! a show file, OSC, MIDI, a phone, a rule or an assistant. So none of them sends what is heard:
//! that takes a person's press on **Listen to other programs** in this run of lumap. The yes is
//! held here only. It is in no file and has no parameter address, it is for the one place the
//! game's messages went when it was given, and it is over when lumap stops listening, they go
//! somewhere else or another show is opened.

use super::private_here::plain_name;
use super::Editor;
use std::net::IpAddr;

impl Editor {
    /// Where the game's messages go: the computer and its port.
    fn game_place(&self) -> (String, u16) {
        let game = &self.project.game;
        (game.osc_host.trim().to_lowercase(), game.osc_port)
    }

    /// True while a game gets the beat and loudness of other programs: lumap listens to them,
    /// and a person here said yes to sending that to where the game's messages go now.
    #[must_use]
    pub fn sends_heard_music(&self) -> bool {
        self.project.outside_music && self.game.dev.heard_yes == Some(self.game_place())
    }

    /// The person's own press on **Listen to other programs**, and nothing else, calls this: it
    /// turns listening on when it is off, and lets the game have the beat and loudness of what
    /// is heard. False, with nothing changed, while the show is locked live.
    pub fn send_heard_music(&mut self) -> bool {
        if self.show_mode || !(self.project.outside_music || self.set_outside_music(true)) {
            return false;
        }
        self.game.dev.heard_yes = Some(self.game_place());
        true
    }

    /// Takes the yes of [`Editor::send_heard_music`] back, also while the show is live. lumap
    /// goes on listening for the show's own looks.
    pub fn stop_sending_heard_music(&mut self) {
        self.game.dev.heard_yes = None;
    }

    /// The other computer the game's messages go to, for a person to read; `None` when they stay
    /// on this one.
    #[must_use]
    pub fn game_on_another_computer(&self) -> Option<String> {
        let (host, port) = self.game_place();
        let here = host.is_empty()
            || host == "localhost"
            || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        (!here).then(|| format!("{}, port {port}", plain_name(&host)))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    use lumap_core::game::LiveAudioFeatures;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::{demo_project, Project};
    use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Instant;

    /// Another program plays at a steady level, and lumap has heard a frame of it.
    fn another_program_plays(e: &mut Editor) {
        let reader = Arc::new(FakeMedia::new(MediaReading {
            peak: 0.6,
            ..MediaReading::default()
        }));
        e.sources.listen_outside_with(Box::new(Direct::new(reader)));
        e.hear_music(Instant::now());
        assert_eq!(e.last_outside.level, Some(0.6), "lumap itself hears it");
    }

    /// A show whose file has both switches on.
    fn sent_show() -> Project {
        let mut p = demo_project();
        p.outside_music = true;
        p.game.enabled = true;
        p
    }

    fn open(path: &Path) -> Editor {
        let computer = path.with_extension("computer");
        let cameras = lumap_sources::live_input::camera::backend();
        Editor::open_in(path, cameras, Some(computer)).unwrap()
    }

    #[test]
    fn a_show_that_listens_gives_a_game_nothing_heard_until_a_person_says_yes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sent.lumap.toml");
        sent_show().save(&path).unwrap();
        let mut e = open(&path);
        assert!(e.project.outside_music && e.project.game.enabled);
        another_program_plays(&mut e);
        assert!(!e.sends_heard_music());
        assert_eq!(e.live_audio_features(), LiveAudioFeatures::default());

        assert!(e.send_heard_music());
        let heard = e.live_audio_features();
        assert!(heard.active && heard.heard, "{heard:?}");

        // The yes is in no file: the same show opened again asks for it again.
        e.save().unwrap();
        let mut next = open(&path);
        next.adopt_services(&mut e);
        another_program_plays(&mut next);
        assert!(!next.sends_heard_music());
        assert_eq!(next.live_audio_features(), LiveAudioFeatures::default());

        // Nor does one stay with an editor that has another show handed to it.
        assert!(next.send_heard_music());
        next.adopt_services(&mut Editor::new(demo_project(), None));
        assert!(!next.sends_heard_music());
    }

    #[test]
    fn a_draft_brought_back_needs_a_yes_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let draft = dir.path().join("draft.lumap.toml.autosave");
        sent_show().save(&draft).unwrap();
        let mut e = Editor::new(demo_project(), None);
        assert!(e.send_heard_music());
        assert!(e.sends_heard_music());
        e.recovery = Some(draft);
        assert!(e.recover());
        assert!(e.project.outside_music);
        assert!(!e.sends_heard_music());
    }

    #[test]
    fn no_controller_rule_or_assistant_can_send_what_is_heard() {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.enabled = true;
        let on = ParamPatch {
            address: ParamAddress::parse("/music/outside").unwrap(),
            value: ParamValue::Bool(true),
        };
        assert!(e.handle_control(&on, 0.0));
        assert!(e.project.outside_music, "it listens, for the looks");
        another_program_plays(&mut e);
        assert!(!e.sends_heard_music());
        assert_eq!(e.live_audio_features(), LiveAudioFeatures::default());

        for actor in [
            Actor::Osc,
            Actor::Midi,
            Actor::PhoneRemote,
            Actor::Rule,
            Actor::Mcp,
            Actor::Assistant,
            Actor::Lab,
        ] {
            for address in ["/music/outside", "/game/enabled", "/game/stream_vision"] {
                let command = Command::SetParam {
                    address: address.into(),
                    value: ParamValue::Bool(true),
                };
                // Some may not send some of these at all: either way there is no yes.
                let _ = e.dispatch(CommandEnvelope::new(actor, command), 1.0);
            }
            e.hear_music(Instant::now());
            assert!(!e.sends_heard_music(), "{actor:?}");
            assert!(!e.live_audio_features().heard, "{actor:?}");
        }
    }

    #[test]
    fn the_yes_ends_with_listening_and_counts_for_one_place_only() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.game_on_another_computer(), None);
        assert!(e.send_heard_music());
        another_program_plays(&mut e);
        assert!(e.live_audio_features().heard);

        // The show now names another computer: that is another yes.
        e.project.game.osc_host = "192.0.2.7".into();
        assert!(!e.sends_heard_music());
        assert!(!e.live_audio_features().heard);
        let place = e.game_on_another_computer().unwrap();
        assert!(place.contains("192.0.2.7"), "{place}");
        // Naming the first place again does not bring the first yes back.
        let elsewhere = e.project.game.osc_host.clone();
        e.hear_music(Instant::now());
        e.project.game.osc_host = lumap_core::game::DEFAULT_OSC_HOST.into();
        assert!(!e.sends_heard_music());
        e.project.game.osc_host = elsewhere;
        assert!(e.send_heard_music());
        assert!(e.sends_heard_music());

        // Listening goes off and is put on again from elsewhere: the yes is over.
        assert!(e.set_outside_music(false));
        e.hear_music(Instant::now());
        e.project.outside_music = true;
        assert!(!e.sends_heard_music());

        // It can be taken back while the show is live, but not given.
        assert!(e.send_heard_music());
        e.show_mode = true;
        e.stop_sending_heard_music();
        assert!(!e.sends_heard_music() && e.project.outside_music);
        assert!(!e.send_heard_music());
        assert!(!e.sends_heard_music());
    }
}
