//! The room lamp's living-room effects, frame by frame: the music glow
//! ([`LampEffect::AudioPulse`]) follows the beat bus through a smoothing that lets nothing
//! faster than 3 Hz through; the paced breath ([`LampEffect::BreathSync`]) follows the Breath
//! pacer on the wall when there is one (its rhythm and its clock, so petal, lamp and rumble
//! turn together) and can nudge the controller as each breath turns; and a Status tile on the
//! wall turning to something that needs eyes flashes the lamp once.

use super::Editor;
use lumap_core::haptics::breath::{lamp_breath, BreathPace};
use lumap_core::haptics::{follow_audio_glow, LampEffect, RumblePulse};
use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind, MAX_TILES};
use lumap_sources::widget::productivity::{needs_eyes, split_tile};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The longest step between two frames the glow counts: a stall does not make it jump.
const LONGEST_FRAME_S: f64 = 0.25;
/// How long the lamp flashes when a Status tile turns to an alert.
pub const TILE_ALERT_FLASH: Duration = Duration::from_millis(900);
/// The shade it flashes.
pub const TILE_ALERT_RGB: [u8; 3] = [255, 255, 255];

/// What the lamp remembers between frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LampGlow {
    /// The music glow now, `0..=1`.
    pub glow: f32,
    /// The show time of the last frame.
    at: Option<f64>,
    /// Whether the last frame was a breath in, while the breath is felt.
    inhaling: Option<bool>,
    /// Which badges of each Status tiles widget on the wall needed eyes last frame, by source.
    tiles: HashMap<String, [bool; MAX_TILES]>,
}

impl LampGlow {
    /// One frame on at `time_s`, hearing `heard` (`0..=1`): the glow now.
    pub fn follow(&mut self, heard: f32, time_s: f64) -> f32 {
        let dt = match self.at {
            Some(at) if time_s.is_finite() => (time_s - at).clamp(0.0, LONGEST_FRAME_S),
            _ => 0.0,
        };
        if time_s.is_finite() {
            self.at = Some(time_s);
        }
        self.glow = follow_audio_glow(self.glow, heard, dt);
        self.glow
    }

    /// The nudge for a breath that turned since the last frame at `time_s`, in the rhythm of
    /// the pacer on the wall (`pace`) or the lamp's own: breathing in or out. Nothing on the
    /// first frame felt, or while the breath goes on.
    pub fn breath_turn(&mut self, time_s: f64, pace: Option<BreathPace>) -> Option<RumblePulse> {
        let (_, inhaling) = lamp_breath(pace, time_s);
        match self.inhaling.replace(inhaling) {
            Some(before) if before != inhaling => Some(if inhaling {
                RumblePulse::BREATH_IN
            } else {
                RumblePulse::BREATH_OUT
            }),
            _ => None,
        }
    }

    /// Stops feeling the breath: the next turn felt is the one after it starts again.
    pub fn rest_breath(&mut self) {
        self.inhaling = None;
    }

    /// Takes this frame's badges (`now`: by source, which need eyes) and says whether one
    /// turned to needing eyes since the last frame. A widget seen for the first time sets
    /// what is usual and flashes nothing; one gone from the wall is forgotten.
    pub fn tiles_turned_loud(&mut self, now: HashMap<String, [bool; MAX_TILES]>) -> bool {
        let rose = now.iter().any(|(id, loud)| {
            self.tiles
                .get(id)
                .is_some_and(|before| loud.iter().zip(before).any(|(now, was)| *now && !*was))
        });
        self.tiles = now;
        rose
    }
}

/// Which of a Status tiles widget's badges need eyes.
fn loud_tiles(cfg: &WidgetConfig) -> [bool; MAX_TILES] {
    std::array::from_fn(|i| {
        cfg.tile(i)
            .is_some_and(|line| needs_eyes(split_tile(line).1))
    })
}

impl Editor {
    /// The music glow this frame, from what the beat bus hears (half how loud it is now, half
    /// the body of the last bar).
    pub(super) fn lamp_glow(&mut self, time_s: f64) -> f32 {
        let p = self.sources.audio_pulse().clamped();
        self.game.glow.follow(0.5 * (p.env + p.bass), time_s)
    }

    /// True while the ambient scene is on the wall, or asked for and coming: only then do
    /// its pieces count as shown.
    fn ambient_on_wall(&self) -> bool {
        self.project.ambient.enabled && (self.ambient.showing() || self.ambient.asked_for())
    }

    /// The widgets on the wall, by source id: the ambient scene's pieces shown at this hour
    /// (with today's sun) and their layers while the scene is on the wall, then what the
    /// show's visible surfaces show.
    fn wall_widgets(&self) -> impl Iterator<Item = (&str, &WidgetConfig)> {
        let p = &self.project;
        let pieces = if self.ambient_on_wall() {
            p.ambient_pieces_at_with_sun(self.ambient_time, self.today_sun())
        } else {
            Vec::new()
        };
        let scene = pieces
            .into_iter()
            .map(|(piece, _)| piece)
            .flat_map(|piece| {
                let layers = piece.layers.iter().filter(|l| l.visible);
                std::iter::once(piece.source.as_str()).chain(layers.map(|l| l.source.as_str()))
            });
        let shows = p
            .surfaces
            .iter()
            .filter(|s| s.visible)
            .map(|s| s.source.as_str());
        scene
            .chain(shows)
            .filter_map(move |id| match &p.source(id)?.kind {
                SourceKind::Widget(cfg) => Some((id, cfg)),
                _ => None,
            })
    }

    /// The rhythm of the first Breath pacer really on the wall (an ambient piece counts only
    /// while the scene is up and within its hours), which the lamp's paced breath and the
    /// breath rumble follow; `None` when there is none.
    #[must_use]
    pub fn wall_breath_pace(&self) -> Option<BreathPace> {
        self.wall_widgets()
            .find(|(_, cfg)| cfg.kind == WidgetKind::BreathPacer)
            .map(|(_, cfg)| BreathPace::from_mode(cfg.mode_name()))
    }

    /// Nudges the controller as a paced breath turns, while the lamp breathes for the ambient
    /// scene (`owner` is who has the lamp this frame) and the breath rumble is on.
    pub(super) fn breathe_with_lamp(&mut self, time_s: f64, owner: &str) {
        let lamp = &self.project.game.lightbar;
        if !(lamp.breath_rumble && lamp.effect == LampEffect::BreathSync && owner == "Ambient") {
            self.game.glow.rest_breath();
            return;
        }
        let pace = self.wall_breath_pace();
        if let Some(pulse) = self.game.glow.breath_turn(time_s, pace) {
            self.trigger_rumble(pulse);
        }
    }

    /// Flashes the lamp once, briefly, when a Status tile on the wall turns to something that
    /// needs eyes (a door open, a leak): once per change, never every frame, never in a
    /// blackout, never over a notification already flashing, and not at all while the lamp's
    /// `tile_alert` switch is off (the badges are still watched, so switching it back on
    /// flashes only for a change that comes after).
    pub(super) fn flash_on_tile_alert(&mut self) {
        let now: HashMap<String, [bool; MAX_TILES]> = self
            .wall_widgets()
            .filter(|(_, cfg)| cfg.kind == WidgetKind::StatusTiles)
            .map(|(id, cfg)| (id.to_string(), loud_tiles(cfg)))
            .collect();
        let turned = self.game.glow.tiles_turned_loud(now);
        if !turned || self.project.blackout || !self.project.game.lightbar.tile_alert {
            return;
        }
        let at = Instant::now();
        if self
            .rules
            .notice_lightbar
            .is_some_and(|(_, _, until)| at < until)
        {
            return;
        }
        let (rgb, blink) = self.lamp_flash_allowed(TILE_ALERT_RGB, true, false);
        self.rules.notice_lightbar = Some((rgb, blink, at + TILE_ALERT_FLASH));
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::haptics::BREATH_PERIOD_S;

    #[test]
    fn the_glow_counts_real_frames_only() {
        let mut g = LampGlow::default();
        // The first frame has no step to count: nothing moves.
        assert_eq!(g.follow(1.0, 10.0), 0.0);
        let one = g.follow(1.0, 10.0 + 1.0 / 60.0);
        assert!(one > 0.2 && one < 0.3, "{one}");
        // Time going back (a show started again) and a stall count as no step and a short one.
        assert_eq!(g.follow(1.0, 2.0), one);
        let after_stall = g.follow(0.0, 1_000.0);
        assert!(after_stall < one && after_stall > 0.0, "{after_stall}");
        // A time that is not a number moves nothing and is not kept.
        assert_eq!(g.follow(1.0, f64::NAN), after_stall);
    }

    #[test]
    fn each_turn_of_the_breath_is_felt_once() {
        let mut g = LampGlow::default();
        assert_eq!(
            g.breath_turn(0.1, None),
            None,
            "the first frame is not a turn"
        );
        assert_eq!(g.breath_turn(1.0, None), None);
        assert_eq!(
            g.breath_turn(BREATH_PERIOD_S / 2.0 + 0.1, None),
            Some(RumblePulse::BREATH_OUT)
        );
        assert_eq!(g.breath_turn(BREATH_PERIOD_S / 2.0 + 0.2, None), None);
        assert_eq!(
            g.breath_turn(BREATH_PERIOD_S + 0.1, None),
            Some(RumblePulse::BREATH_IN)
        );
        g.rest_breath();
        assert_eq!(g.breath_turn(BREATH_PERIOD_S * 1.5 + 0.1, None), None);
    }

    #[test]
    fn the_breath_rumbles_only_when_asked_and_the_ambient_lamp_breathes() {
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        e.project.game.vibration = true;
        e.project.game.lightbar.effect = LampEffect::BreathSync;
        e.breathe_with_lamp(0.1, "Ambient");
        e.breathe_with_lamp(5.6, "Ambient");
        assert_eq!(e.game.pending_rumble, None, "the breath rumble is off");

        e.project.game.lightbar.breath_rumble = true;
        e.breathe_with_lamp(0.1, "Show Cue");
        e.breathe_with_lamp(5.6, "Show Cue");
        assert_eq!(e.game.pending_rumble, None, "a show has the lamp");

        e.breathe_with_lamp(0.1, "Ambient");
        e.breathe_with_lamp(5.6, "Ambient");
        assert!(e.game.pending_rumble.is_some(), "the breath turned to out");
    }

    /// The demo show with its first surface showing a `kind` widget drawn in `mode`.
    fn wall_with(kind: WidgetKind, mode: &str, text: Option<&str>) -> Editor {
        let mut p = lumap_core::project::demo_project();
        p.ambient.pieces.clear();
        let mut cfg = WidgetConfig::preset(kind);
        cfg.mode = mode.to_string();
        if let Some(text) = text {
            cfg.text = text.to_string();
        }
        p.sources.push(lumap_core::project::Source {
            id: "wall-widget".into(),
            kind: SourceKind::Widget(cfg),
        });
        p.surfaces[0].source = "wall-widget".into();
        Editor::new(p, None)
    }

    fn set_tiles(e: &mut Editor, text: &str) {
        if let Some(SourceKind::Widget(cfg)) = e
            .project
            .sources
            .iter_mut()
            .find(|s| s.id == "wall-widget")
            .map(|s| &mut s.kind)
        {
            cfg.text = text.to_string();
        }
    }

    #[test]
    fn the_lamp_follows_the_breath_pacer_on_the_wall() {
        assert_eq!(
            Editor::new(lumap_core::project::demo_project(), None).wall_breath_pace(),
            None
        );
        for (mode, pace) in [
            ("box", BreathPace::Box),
            ("478", BreathPace::FourSevenEight),
            ("coherent", BreathPace::Coherent),
        ] {
            let e = wall_with(WidgetKind::BreathPacer, mode, None);
            assert_eq!(e.wall_breath_pace(), Some(pace), "{mode}");
        }
        // A box pacer: the lamp is full through the hold and dim through the rest, where its
        // own breath would be most of the way up.
        let mut e = wall_with(WidgetKind::BreathPacer, "box", None);
        let lamp = &mut e.project.game.lightbar;
        lamp.lamp_mode = lumap_core::haptics::LampMode::Manual;
        lamp.rgb = [200, 100, 50];
        lamp.brightness = 100;
        lamp.effect = LampEffect::BreathSync;
        assert_eq!(e.eval_lamp(6.0).0, [200, 100, 50]);
        let rest = e.eval_lamp(14.0).0;
        assert!(rest[0] < 50, "{rest:?}");
        // Taken off the wall, the lamp keeps its own 5.5 s breath again.
        e.project.surfaces[0].visible = false;
        assert_eq!(e.wall_breath_pace(), None);
        let own = e.eval_lamp(14.0).0;
        assert!(own[0] > 100, "{own:?}");
    }

    #[test]
    fn an_evening_pacer_sets_the_lamp_s_breath_only_in_the_evening_and_while_the_scene_is_up() {
        let mut p = lumap_core::project::demo_project();
        p.ambient.pieces.clear();
        let mut cfg = WidgetConfig::preset(WidgetKind::BreathPacer);
        cfg.mode = "coherent".into();
        p.sources.push(lumap_core::project::Source {
            id: "evening-pacer".into(),
            kind: SourceKind::Widget(cfg),
        });
        let surface = p.surfaces[0].id.clone();
        let mut piece = lumap_core::project::Piece::new("pacer", &surface, "evening-pacer");
        piece.hours = Some(lumap_core::project::Hours {
            from: 18.0,
            until: 23.0,
        });
        p.ambient.pieces.push(piece);
        p.ambient.enabled = true;
        let mut e = Editor::new(p, None);
        e.ambient.show();
        e.ambient_time = Some(12.0);
        assert_eq!(
            e.wall_breath_pace(),
            None,
            "kept for the evening: not at noon"
        );
        e.ambient_time = Some(20.0);
        assert_eq!(e.wall_breath_pace(), Some(BreathPace::Coherent));
        // Sent away, the scene is not on the wall: its pacer sets nothing.
        e.ambient.dismiss(0.0);
        assert_eq!(e.wall_breath_pace(), None, "the scene is away");
    }

    #[test]
    fn the_breath_rumble_turns_with_the_pacer() {
        let mut e = wall_with(WidgetKind::BreathPacer, "478", None);
        e.project.game.vibration = true;
        e.project.game.lightbar.effect = LampEffect::BreathSync;
        e.project.game.lightbar.breath_rumble = true;
        e.breathe_with_lamp(0.1, "Ambient");
        // Ten seconds in, 4-7-8 is still holding (the lamp's own breath would be out).
        e.breathe_with_lamp(10.0, "Ambient");
        assert_eq!(e.game.pending_rumble, None, "still holding the breath in");
        e.breathe_with_lamp(12.0, "Ambient");
        assert!(e.game.pending_rumble.is_some(), "breathing out at 11 s");
    }

    #[test]
    fn a_badge_turning_loud_is_noticed_once() {
        let quiet = |a: bool| {
            let mut t = [false; MAX_TILES];
            t[0] = a;
            HashMap::from([("tiles".to_string(), t)])
        };
        let mut g = LampGlow::default();
        assert!(
            !g.tiles_turned_loud(quiet(true)),
            "first sight is what is usual"
        );
        assert!(
            !g.tiles_turned_loud(quiet(false)),
            "going quiet is no alert"
        );
        assert!(g.tiles_turned_loud(quiet(true)));
        assert!(!g.tiles_turned_loud(quiet(true)), "once per change");
        assert!(!g.tiles_turned_loud(HashMap::new()));
        assert!(
            !g.tiles_turned_loud(quiet(true)),
            "back on the wall: seen afresh"
        );
    }

    #[test]
    fn a_status_tile_alert_flashes_the_lamp_once_and_never_in_a_blackout() {
        let calm = "Front door: Locked\nWasher: Done";
        let mut e = wall_with(WidgetKind::StatusTiles, "", Some(calm));
        e.eval_lamp(0.0);
        assert_eq!(e.rules.notice_lightbar, None, "nothing changed yet");
        set_tiles(&mut e, "Front door: Open\nWasher: Done");
        e.eval_lamp(0.1);
        assert_eq!(e.game.lamp_owner, "Notification");
        assert!(e
            .rules
            .notice_lightbar
            .is_some_and(|(rgb, ..)| rgb == TILE_ALERT_RGB));
        // The flash is over; the door is still open: nothing more.
        e.rules.notice_lightbar = None;
        e.eval_lamp(0.2);
        assert_eq!(e.rules.notice_lightbar, None);
        // In a blackout a new alert stays dark, and is not kept for later.
        e.project.blackout = true;
        set_tiles(&mut e, "Front door: Open\nWasher: Leak");
        e.eval_lamp(0.3);
        assert_eq!(e.rules.notice_lightbar, None);
        e.project.blackout = false;
        e.eval_lamp(0.4);
        assert_eq!(e.rules.notice_lightbar, None);
        // Switched off, a new alert flashes nothing, and switching it back on does not flash
        // for it later.
        set_tiles(&mut e, "Front door: Locked\nWasher: Done");
        e.eval_lamp(0.5);
        e.project.game.lightbar.tile_alert = false;
        set_tiles(&mut e, "Front door: Open\nWasher: Done");
        e.eval_lamp(0.6);
        assert_eq!(e.rules.notice_lightbar, None, "the switch is off");
        e.project.game.lightbar.tile_alert = true;
        e.eval_lamp(0.7);
        assert_eq!(e.rules.notice_lightbar, None, "that alert was already seen");
        // On again, the next change flashes as before.
        set_tiles(&mut e, "Front door: Open\nWasher: Leak");
        e.eval_lamp(0.8);
        assert!(e
            .rules
            .notice_lightbar
            .is_some_and(|(rgb, ..)| rgb == TILE_ALERT_RGB));
    }
}
