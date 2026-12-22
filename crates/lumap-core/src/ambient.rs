//! When the ambient scene plays.
//!
//! The scene itself is in the project ([`crate::project::Ambient`]). This is the part that
//! decides, frame by frame, how much of it is on the wall: nothing while a show runs, all of it
//! once the room has been quiet for a while, and a fade between the two. It is a pure function
//! of what the app tells it each frame ([`Moment`]), so every rule is tested here without an
//! editor, a projector or a clock.
//!
//! The rules:
//! - By itself it plays only while live, switched on, with a piece to its name, no show running
//!   and the room quiet for `after` seconds.
//! - Between shows is black, never the last show. Once the wall is the scene's, having nothing to
//!   draw at this hour takes light away ([`Look::light`]); it does not give the wall back. The
//!   show is only seen while handing over from one or to one ([`Look::show`]).
//! - A GO takes it away at once (over `fade_out`), and the wait starts again when the show ends.
//! - A calibration overlay takes it away instantly.
//! - A scan, a check or a test pattern only borrows the wall ([`Moment::borrowed`]): the scene
//!   stands still behind it and is there again the moment the wall is given back.
//! - It can be shown now ([`Flow::show`]), sent away ([`Flow::dismiss`], it comes back after
//!   the wait) or held off until released ([`Flow::hold`]).

pub mod zones;

/// What the app knows this frame.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// The app's clock, in seconds.
    pub now: f64,
    /// The ambient scene is switched on in the show.
    pub enabled: bool,
    /// Show mode.
    pub live: bool,
    /// A show is running by itself, music is playing, or a cue is still fading.
    pub running: bool,
    /// The wall is needed for something else that shows the show: a calibration overlay.
    pub busy: bool,
    /// Something covers the whole wall for a while and gives it back: a scan's stripes, a
    /// position check's white and black, a test pattern. The scene waits behind it as it was, so
    /// nothing else comes up in between and nobody is told that it went.
    pub borrowed: bool,
    /// The scene has a piece on a projector that is switched on, whatever its hours and even
    /// hidden: without one it never takes the wall.
    pub pieces: bool,
    /// One of them is drawn at this hour. With none the wall goes dark; it does not go back to
    /// the show.
    pub drawable: bool,
    /// Quiet seconds before it comes back.
    pub after: f64,
    /// Seconds to fade in.
    pub fade_in: f64,
    /// Seconds to fade out.
    pub fade_out: f64,
}

/// Where the ambient scene stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Not showing and not about to.
    Off,
    /// Not showing yet: the room has to stay quiet a little longer.
    Waiting,
    /// On its way in.
    FadingIn,
    /// On the wall.
    On,
    /// On its way out.
    FadingOut,
}

impl Phase {
    /// The word used in the lab's state and the phone remote.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Waiting => "waiting",
            Self::FadingIn => "fading_in",
            Self::On => "on",
            Self::FadingOut => "fading_out",
        }
    }
}

/// What is on the wall: the scene, the show, or neither.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// How far the scene has come in, 0 to 1.
    pub mix: f64,
    /// How much of the show is still seen, 0 to 1. While one hands over to the other it is what
    /// `mix` leaves; a room that has just gone live starts from black instead.
    pub show: f64,
    /// How bright the scene is drawn, 0 to 1. Less than 1 is darker, never more of the show.
    pub light: f64,
}

impl Look {
    /// The show alone.
    pub const SHOW: Self = Self {
        mix: 0.0,
        show: 1.0,
        light: 1.0,
    };
    /// The ambient scene alone, at full.
    pub const SCENE: Self = Self {
        mix: 1.0,
        show: 0.0,
        light: 1.0,
    };

    /// The scene crossed in over the show by `mix`; anything but a number is the show.
    #[must_use]
    pub fn crossed(mix: f64) -> Self {
        let mix = unit(mix, 0.0);
        Self {
            mix,
            show: 1.0 - mix,
            light: 1.0,
        }
    }

    /// Every part from 0 to 1.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            mix: unit(self.mix, 0.0),
            show: unit(self.show, 1.0),
            light: unit(self.light, 1.0),
        }
    }

    /// True when the wall is not simply the show.
    #[must_use]
    pub fn changes_the_show(&self) -> bool {
        self.mix > 0.0 || self.show < 1.0
    }
}

impl Default for Look {
    fn default() -> Self {
        Self::SHOW
    }
}

/// `v` kept to 0 to 1, or `otherwise` when it is not a number.
fn unit(v: f64, otherwise: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        otherwise
    }
}

/// What somebody asked for, over the automatic behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Asked {
    /// Nothing: it comes and goes by itself.
    #[default]
    Nothing,
    /// Show it now, until a GO or until it is sent away.
    Show,
    /// Keep it off until released.
    Hold,
}

/// The ambient scene's place between shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flow {
    look: Look,
    /// The room has only just gone live: if the scene comes now, it comes out of black.
    arrived: bool,
    /// A fade is under way.
    moving: bool,
    /// Since when the room has been quiet; `None` while a show runs or before the first frame.
    quiet_since: Option<f64>,
    asked: Asked,
    last: Option<f64>,
    phase: Option<Phase>,
    wait_left: Option<f64>,
    presence: crate::presence::PresenceFlow,
    presence_out: crate::presence::PresenceOutput,
}

impl Flow {
    /// Nothing showing, nothing asked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How far the wall has gone over to the ambient scene, 0 to 1. The wall is the scene's
    /// even when it has nothing to draw: then it is dark.
    #[must_use]
    pub fn mix(&self) -> f64 {
        self.look.mix
    }

    /// What is on the wall, as of the last [`Flow::tick`].
    #[must_use]
    pub fn look(&self) -> Look {
        self.look
    }

    /// True while something fades, so every frame is needed.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Where it stands, as of the last [`Flow::tick`].
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase.unwrap_or(Phase::Off)
    }

    /// Last known wait duration, if waiting.
    #[must_use]
    pub fn presence_output(&self) -> crate::presence::PresenceOutput {
        self.presence_out
    }

    /// Last detected person coordinates in normalised room space.
    #[must_use]
    pub fn presence_pos(&self) -> Option<[f64; 2]> {
        self.presence.last_pos()
    }

    /// Seconds since the camera last saw somebody in the room.
    #[must_use]
    pub fn presence_quiet_for(&self, now: f64) -> f64 {
        self.presence.quiet_for(now)
    }

    /// Advances the room-presence state machine from a cheap camera motion magnitude.
    pub fn tick_presence(
        &mut self,
        now: f64,
        motion: f64,
        pos: Option<[f64; 2]>,
        cfg: &crate::presence::PresenceConfig,
    ) -> crate::presence::PresenceOutput {
        self.presence_out = self.presence.tick(now, motion, pos, cfg);
        self.presence_out
    }

    /// Room presence begins again: `dark` until somebody is seen
    /// ([`crate::presence::PresenceFlow::starting_dark`]), or as in any room that starts.
    pub fn restart_presence(&mut self, dark: bool) {
        self.presence = crate::presence::PresenceFlow::default();
        self.presence_out = crate::presence::PresenceOutput::default();
        if dark {
            self.presence = crate::presence::PresenceFlow::starting_dark();
            self.presence_out.state = crate::presence::PresenceState::Dark;
            self.presence_out.level_scale = 0.0;
        }
    }

    /// True while a room that started dark ([`Self::restart_presence`]) has seen nobody yet.
    #[must_use]
    pub fn presence_starts_dark(&self) -> bool {
        self.presence.is_dark_until_seen()
    }

    /// The camera is busy with something else: presence holds still ([`crate::presence::PresenceFlow::pause`]).
    pub fn pause_presence(&mut self, now: f64) {
        self.presence.pause(now);
    }

    /// Seconds until it starts to come back, while it is waiting.
    #[must_use]
    pub fn next_in(&self) -> Option<f64> {
        self.wait_left
    }

    /// True while the wall is the scene's, all or in part.
    #[must_use]
    pub fn showing(&self) -> bool {
        self.look.mix > 0.0
    }

    /// True while it is held off.
    #[must_use]
    pub fn held(&self) -> bool {
        self.asked == Asked::Hold
    }

    /// True while it is shown because somebody asked, not by itself.
    #[must_use]
    pub fn asked_for(&self) -> bool {
        self.asked == Asked::Show
    }

    /// Show it now, live or not, waiting or not. It stays until a GO, [`Flow::dismiss`] or
    /// [`Flow::hold`].
    pub fn show(&mut self) {
        self.asked = Asked::Show;
    }

    /// Send it away. By itself it comes back after the usual wait, counted from `now`.
    pub fn dismiss(&mut self, now: f64) {
        self.asked = Asked::Nothing;
        self.quiet_since = Some(now);
    }

    /// Hold it off (`true`) until released (`false`). Releasing starts the usual wait.
    pub fn hold(&mut self, on: bool, now: f64) {
        if on {
            self.asked = Asked::Hold;
        } else if self.asked == Asked::Hold {
            self.dismiss(now);
        }
    }

    /// The press of a single button: away if it is showing or was asked for, here now if not.
    /// Returns true when it now shows.
    pub fn toggle(&mut self, now: f64) -> bool {
        if self.showing() || self.asked == Asked::Show {
            self.dismiss(now);
            false
        } else {
            self.show();
            true
        }
    }

    /// Somebody did something: a GO, a controller moved a value. The wait starts again, and a
    /// GO also ends a scene that was shown on request.
    pub fn activity(&mut self, now: f64, go: bool) {
        self.quiet_since = Some(now);
        if go && self.asked == Asked::Show {
            self.asked = Asked::Nothing;
        }
    }

    /// Show mode was just entered: the room is quiet already, so the scene need not wait, and it
    /// comes up out of black, not out of a show nobody has started.
    pub fn arrive(&mut self, now: f64, after: f64) {
        self.quiet_since = Some(now - after.max(0.0));
        self.arrived = true;
    }

    /// Moves to this frame and returns how much of the scene is on the wall.
    pub fn tick(&mut self, m: &Moment) -> f64 {
        let dt = self
            .last
            .map_or(0.0, |last| (m.now - last).max(0.0))
            .min(1.0);
        self.last = Some(m.now);
        if m.borrowed {
            return self.look.mix;
        }
        if m.running {
            self.quiet_since = None;
        } else if self.quiet_since.is_none() {
            self.quiet_since = Some(m.now);
        }
        let quiet_for = self.quiet_since.map_or(0.0, |since| m.now - since);
        let by_itself = m.enabled && m.live && !m.running;
        let free = m.pieces && !m.busy;
        let wanted = free
            && match self.asked {
                Asked::Show => true,
                Asked::Hold => false,
                Asked::Nothing => by_itself && quiet_for >= m.after,
            };
        self.light(m, dt);
        if m.busy {
            // The overlay is drawn over the show: the scene is gone at once, no fade.
            self.look.mix = 0.0;
            self.look.show = 1.0;
        } else if wanted {
            if self.arrived {
                self.look.show = 0.0;
            }
            self.look.mix = step(self.look.mix, 1.0, dt, m.fade_in);
            self.look.show = step(self.look.show, 0.0, dt, m.fade_in);
        } else {
            self.look.mix = step(self.look.mix, 0.0, dt, m.fade_out);
            self.look.show = step(self.look.show, 1.0, dt, m.fade_out);
        }
        self.arrived = false;
        let settled = if wanted {
            self.look.mix >= 1.0 && self.look.show <= 0.0
        } else {
            self.look.mix <= 0.0 && self.look.show >= 1.0
        };
        self.moving = !settled || (self.look.mix > 0.0 && (self.look.light - lit(m)).abs() > 0.0);
        let waiting = free && self.asked == Asked::Nothing && by_itself && !wanted;
        self.wait_left = waiting.then(|| (m.after - quiet_for).max(0.0));
        self.phase = Some(match (wanted, self.look.mix) {
            (true, mix) if mix >= 1.0 => Phase::On,
            (true, _) => Phase::FadingIn,
            (false, mix) if mix > 0.0 => Phase::FadingOut,
            (false, _) if waiting => Phase::Waiting,
            (false, _) => Phase::Off,
        });
        self.look.mix
    }

    /// Fades the scene's light down when nothing of it is drawn at this hour, and up again when
    /// something is. While none of it is on the wall there is nothing to fade.
    fn light(&mut self, m: &Moment, dt: f64) {
        self.look.light = if self.look.mix <= 0.0 {
            lit(m)
        } else if m.drawable {
            step(self.look.light, 1.0, dt, m.fade_in)
        } else {
            step(self.look.light, 0.0, dt, m.fade_out)
        };
    }
}

/// The light the scene is heading for.
fn lit(m: &Moment) -> f64 {
    if m.drawable {
        1.0
    } else {
        0.0
    }
}

/// `from` moved towards `to` by `dt` seconds of a fade that takes `seconds` in all.
fn step(from: f64, to: f64, dt: f64, seconds: f64) -> f64 {
    if seconds.is_nan() || seconds <= 0.0 {
        return to;
    }
    let d = dt / seconds;
    if to > from {
        (from + d).min(to)
    } else {
        (from - d).max(to)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn quiet(now: f64) -> Moment {
        Moment {
            now,
            enabled: true,
            live: true,
            running: false,
            busy: false,
            borrowed: false,
            pieces: true,
            drawable: true,
            after: 20.0,
            fade_in: 2.0,
            fade_out: 1.0,
        }
    }

    /// Ticks every tenth of a second from `from` to `to` with `set` applied to each moment.
    fn run(flow: &mut Flow, from: f64, to: f64, set: impl Fn(&mut Moment)) -> f64 {
        let mut mix = flow.mix();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = ((to - from) * 10.0).round() as u32;
        for i in 0..=steps {
            let mut m = quiet(from + f64::from(i) / 10.0);
            set(&mut m);
            mix = flow.tick(&m);
        }
        mix
    }

    #[test]
    fn it_comes_in_after_the_wait_and_fades() {
        let mut f = Flow::new();
        assert_eq!(f.phase(), Phase::Off);
        assert_eq!(f.tick(&quiet(0.0)), 0.0);
        assert_eq!(f.phase(), Phase::Waiting);
        assert_eq!(f.next_in(), Some(20.0));
        assert_eq!(run(&mut f, 0.1, 19.9, |_| {}), 0.0);
        assert!((f.next_in().unwrap() - 0.1).abs() < 1e-9);
        f.tick(&quiet(20.0));
        assert_eq!(f.phase(), Phase::FadingIn);
        assert_eq!(f.next_in(), None);
        let part = run(&mut f, 20.1, 21.0, |_| {});
        assert!(
            (part - 0.55).abs() < 1e-9,
            "eleven tenths of a second into two: {part}"
        );
        assert!(f.showing());
        assert_eq!(run(&mut f, 21.1, 23.0, |_| {}), 1.0);
        assert_eq!(f.phase(), Phase::On);
        assert_eq!(run(&mut f, 23.1, 500.0, |_| {}), 1.0, "and it stays");
    }

    #[test]
    fn a_show_takes_it_away_fast_and_it_waits_again_afterwards() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        assert_eq!(f.phase(), Phase::On);
        // GO: the app reports activity and the show runs
        f.activity(30.0, true);
        let mix = run(&mut f, 30.1, 30.5, |m| m.running = true);
        assert!((mix - 0.5).abs() < 1e-9, "{mix}");
        assert_eq!(f.phase(), Phase::FadingOut);
        assert_eq!(run(&mut f, 30.6, 31.2, |m| m.running = true), 0.0);
        assert_eq!(f.phase(), Phase::Off, "not waiting while the show runs");
        assert_eq!(f.next_in(), None);
        run(&mut f, 31.3, 130.0, |m| m.running = true);
        assert!(!f.showing());
        // the show ends at 130: the wait is counted from there
        f.tick(&quiet(130.1));
        assert_eq!(f.phase(), Phase::Waiting);
        assert!((f.next_in().unwrap() - 20.0).abs() < 1e-9);
        assert_eq!(run(&mut f, 130.2, 150.0, |_| {}), 0.0);
        assert_eq!(run(&mut f, 150.1, 153.0, |_| {}), 1.0);
    }

    #[test]
    fn a_go_or_a_moved_control_during_the_wait_starts_it_again() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 15.0, |_| {});
        f.activity(15.0, false);
        run(&mut f, 15.1, 34.9, |_| {});
        assert!(!f.showing(), "20 s from the touch, not from the start");
        assert!(run(&mut f, 35.0, 35.2, |_| {}) > 0.0);
        // a manual cue list: each GO fades briefly and pushes the scene back
        let mut f = Flow::new();
        run(&mut f, 0.0, 5.0, |_| {});
        f.activity(5.0, true);
        run(&mut f, 5.1, 6.0, |m| m.running = true); // the cue's fade
        run(&mut f, 6.1, 25.9, |_| {});
        assert!(!f.showing());
        assert!(run(&mut f, 26.0, 26.3, |_| {}) > 0.0);
    }

    #[test]
    fn a_go_while_it_fades_in_turns_it_round() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 21.0, |_| {});
        let before = f.mix();
        assert!(before > 0.4 && before < 0.6);
        f.activity(21.0, true);
        let after = run(&mut f, 21.1, 21.2, |m| m.running = true);
        assert!(after < before);
        assert_eq!(f.phase(), Phase::FadingOut);
        assert_eq!(run(&mut f, 21.3, 22.0, |m| m.running = true), 0.0);
    }

    #[test]
    fn by_itself_it_needs_live_enabled_and_something_to_draw() {
        for (name, set) in [
            (
                "not live",
                (|m: &mut Moment| m.live = false) as fn(&mut Moment),
            ),
            ("switched off", |m| m.enabled = false),
            ("no pieces", |m| m.pieces = false),
            ("a show that never ends", |m| m.running = true),
        ] {
            let mut f = Flow::new();
            assert_eq!(run(&mut f, 0.0, 100.0, set), 0.0, "{name}");
            assert_eq!(f.phase(), Phase::Off, "{name}");
            assert_eq!(f.next_in(), None, "{name}");
            assert_eq!(f.look(), Look::SHOW, "{name}: the show as it is");
            assert!(!f.moving(), "{name}");
        }
    }

    #[test]
    fn nothing_to_draw_at_this_hour_is_dark_and_never_the_show() {
        // A scene made for Evening only: at 23:00 it ends.
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        assert_eq!(f.look(), Look::SCENE);
        let dark = |m: &mut Moment| m.drawable = false;
        run(&mut f, 30.1, 30.5, dark);
        let half = f.look();
        assert!((half.light - 0.5).abs() < 1e-9, "it fades: {half:?}");
        assert!(half.show == 0.0 && half.mix == 1.0 && f.moving());
        for i in 0..100 {
            run(&mut f, 30.6 + f64::from(i), 31.5 + f64::from(i), dark);
            assert_eq!(f.look().show, 0.0, "the last show never comes back");
        }
        assert_eq!(f.look().light, 0.0);
        assert!(f.showing() && f.phase() == Phase::On && !f.moving());
        // In the evening it comes up out of the dark.
        run(&mut f, 200.0, 200.5, |_| {});
        assert!(f.look().light > 0.0 && f.look().light < 1.0 && f.moving());
        run(&mut f, 200.6, 203.0, |_| {});
        assert_eq!(f.look(), Look::SCENE);
        // GO in the dark: the show comes up, and the scene's light does not flash.
        run(&mut f, 210.0, 212.0, dark);
        f.activity(212.0, true);
        run(&mut f, 212.1, 214.0, |m| {
            m.drawable = false;
            m.running = true;
        });
        assert_eq!((f.look().mix, f.look().show), (0.0, 1.0));
    }

    #[test]
    fn a_room_that_has_just_gone_live_comes_up_out_of_black() {
        let mut f = Flow::new();
        f.arrive(0.0, 20.0);
        f.show();
        let mut seen = Vec::new();
        for i in 0..30 {
            f.tick(&quiet(f64::from(i) / 10.0));
            seen.push(f.look());
        }
        assert!(seen.iter().all(|l| l.show == 0.0), "no flash of the show");
        assert!(seen[5].mix > 0.0 && seen[5].mix < 1.0, "it still fades in");
        assert_eq!(f.look(), Look::SCENE);
        // At night with nothing for this hour it stays dark from the first frame.
        let mut f = Flow::new();
        f.arrive(0.0, 20.0);
        for i in 0..30 {
            let mut m = quiet(f64::from(i) / 10.0);
            m.drawable = false;
            f.tick(&m);
            assert_eq!((f.look().show, f.look().light), (0.0, 0.0));
        }
        // With no scene, or one held off, going live shows the show at once.
        let mut f = Flow::new();
        f.arrive(0.0, 20.0);
        let mut m = quiet(0.0);
        m.pieces = false;
        f.tick(&m);
        assert_eq!(f.look(), Look::SHOW);
        // A show that has had the room hands it over: the two cross, as they always did.
        let mut f = Flow::new();
        run(&mut f, 0.0, 10.0, |m| m.running = true);
        run(&mut f, 10.1, 31.1, |_| {});
        let l = f.look();
        assert!(l.mix > 0.0 && l.mix < 1.0);
        assert!((l.mix + l.show - 1.0).abs() < 1e-9, "{l:?}");
    }

    #[test]
    fn a_look_is_kept_to_what_can_be_drawn() {
        assert_eq!(Look::crossed(0.0), Look::SHOW);
        assert_eq!(Look::crossed(9.0), Look::SCENE);
        assert_eq!(Look::crossed(f64::NAN), Look::SHOW);
        let wild = Look {
            mix: f64::NAN,
            show: f64::INFINITY,
            light: -2.0,
        };
        assert_eq!(
            wild.clamped(),
            Look {
                light: 0.0,
                ..Look::SHOW
            }
        );
        assert!(!Look::default().changes_the_show());
        let black = Look {
            mix: 0.0,
            show: 0.0,
            light: 1.0,
        };
        assert!(black.changes_the_show(), "black is not the show");
    }

    #[test]
    fn switching_it_off_or_leaving_live_fades_it_out() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        let mix = run(&mut f, 30.1, 30.5, |m| m.enabled = false);
        assert!(mix > 0.0 && mix < 1.0);
        assert_eq!(run(&mut f, 30.6, 31.5, |m| m.enabled = false), 0.0);
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        assert_eq!(run(&mut f, 30.1, 31.5, |m| m.live = false), 0.0);
    }

    #[test]
    fn whatever_needs_the_wall_gets_it_at_once_and_gives_it_back() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        let mut m = quiet(30.1);
        m.busy = true;
        assert_eq!(f.tick(&m), 0.0, "no fade: the overlay is over the show");
        assert_eq!(f.phase(), Phase::Off);
        run(&mut f, 30.2, 40.0, |m| m.busy = true);
        // the room was quiet all along, so it fades straight back in
        assert!(run(&mut f, 40.1, 40.2, |_| {}) > 0.0);
        assert_eq!(f.phase(), Phase::FadingIn);
        assert!((f.look().mix + f.look().show - 1.0).abs() < 1e-9);
        // The last piece is deleted while it is on: the room is the show's again, over the
        // fade and not in one frame.
        run(&mut f, 40.3, 45.0, |_| {});
        let left = run(&mut f, 45.1, 45.5, |m| m.pieces = false);
        assert!(left > 0.0 && left < 1.0, "{left}");
        assert_eq!(f.phase(), Phase::FadingOut);
        assert_eq!(run(&mut f, 45.6, 46.5, |m| m.pieces = false), 0.0);
        assert_eq!(f.phase(), Phase::Off);
    }

    #[test]
    fn a_borrowed_wall_comes_back_as_it_was() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        assert_eq!(f.phase(), Phase::On);
        // A position check: white, then black, for a few seconds.
        for i in 0..40 {
            let mut m = quiet(30.1 + f64::from(i) / 10.0);
            m.borrowed = true;
            assert_eq!(f.tick(&m), 1.0, "nothing fades behind it");
            assert!(
                f.showing() && f.phase() == Phase::On,
                "nobody is told it went"
            );
        }
        assert_eq!(f.tick(&quiet(34.1)), 1.0, "and it is there at once");
        // One that was still on its way in goes on from where it was.
        let mut f = Flow::new();
        run(&mut f, 0.0, 21.0, |_| {});
        let part = f.mix();
        assert!(part > 0.0 && part < 1.0);
        assert_eq!(run(&mut f, 21.1, 40.0, |m| m.borrowed = true), part);
        assert!(run(&mut f, 40.1, 40.2, |_| {}) > part);
        assert_eq!(f.phase(), Phase::FadingIn);
    }

    #[test]
    fn it_can_be_shown_now_live_or_not() {
        let mut f = Flow::new();
        f.show();
        assert!(f.asked_for());
        let mix = run(&mut f, 0.0, 1.0, |m| {
            m.live = false;
            m.enabled = false;
        });
        assert!((mix - 0.5).abs() < 1e-9, "a preview in the editor");
        run(&mut f, 1.1, 5.0, |m| m.live = false);
        assert_eq!(f.phase(), Phase::On);
        // even over a running show, until the next GO
        assert_eq!(run(&mut f, 5.1, 9.0, |m| m.running = true), 1.0);
        f.activity(9.0, true);
        assert!(!f.asked_for());
        assert_eq!(run(&mut f, 9.1, 10.2, |m| m.running = true), 0.0);
        // but never over a scan or without a piece
        f.show();
        assert_eq!(run(&mut f, 11.0, 12.0, |m| m.busy = true), 0.0);
        assert_eq!(run(&mut f, 12.1, 13.0, |m| m.pieces = false), 0.0);
        // a moved control is not a GO: it stays
        f.activity(13.0, false);
        assert!(f.asked_for());
    }

    #[test]
    fn sent_away_it_comes_back_after_the_wait() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        f.dismiss(30.0);
        assert_eq!(run(&mut f, 30.1, 31.2, |_| {}), 0.0);
        assert_eq!(f.phase(), Phase::Waiting);
        assert_eq!(run(&mut f, 31.3, 49.9, |_| {}), 0.0);
        assert!(run(&mut f, 50.0, 50.2, |_| {}) > 0.0);
    }

    #[test]
    fn held_off_it_stays_away_until_released() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 30.0, |_| {});
        f.hold(true, 30.0);
        assert!(f.held());
        assert_eq!(run(&mut f, 30.1, 300.0, |_| {}), 0.0);
        assert_eq!(f.phase(), Phase::Off);
        assert_eq!(f.next_in(), None);
        f.hold(false, 300.0);
        assert!(!f.held());
        f.tick(&quiet(300.1));
        assert_eq!(f.phase(), Phase::Waiting);
        assert!(run(&mut f, 300.2, 320.3, |_| {}) > 0.0);
        // releasing what was never held changes nothing
        let mut g = Flow::new();
        g.show();
        g.hold(false, 0.0);
        assert!(g.asked_for());
        // holding beats a request to show
        g.hold(true, 0.0);
        assert_eq!(run(&mut g, 0.0, 5.0, |_| {}), 0.0);
    }

    #[test]
    fn one_button_toggles_it() {
        let mut f = Flow::new();
        assert!(f.toggle(0.0), "not showing: show it");
        assert!(f.asked_for());
        assert!(!f.toggle(0.0), "asked for but not yet up: take it back");
        run(&mut f, 0.0, 30.0, |_| {});
        assert!(f.showing());
        assert!(!f.toggle(30.0), "showing by itself: send it away");
        assert_eq!(run(&mut f, 30.1, 31.5, |_| {}), 0.0);
        assert!(f.toggle(31.5));
        assert_eq!(run(&mut f, 31.6, 34.0, |_| {}), 1.0);
    }

    #[test]
    fn going_live_finds_the_room_already_quiet() {
        let mut f = Flow::new();
        run(&mut f, 0.0, 5.0, |m| m.live = false);
        f.arrive(5.0, 20.0);
        assert!(run(&mut f, 5.1, 5.2, |_| {}) > 0.0, "no wait");
        // a negative wait is no wait
        let mut f = Flow::new();
        f.arrive(0.0, -5.0);
        let mut m = quiet(0.0);
        m.after = 0.0;
        f.tick(&m);
        assert_eq!(f.phase(), Phase::FadingIn);
    }

    #[test]
    fn fades_of_no_length_jump_and_time_never_runs_backwards() {
        let mut f = Flow::new();
        f.show();
        let mut m = quiet(0.0);
        m.fade_in = 0.0;
        m.fade_out = f64::NAN;
        assert_eq!(f.tick(&m), 1.0);
        f.dismiss(0.0);
        m.now = 0.01;
        assert_eq!(f.tick(&m), 0.0);
        // a clock that jumps back or far ahead moves the fade by at most a second
        let mut f = Flow::new();
        f.show();
        f.tick(&quiet(100.0));
        assert_eq!(f.tick(&quiet(50.0)), 0.0);
        let mut slow = quiet(5000.0);
        slow.fade_in = 10.0;
        assert!((f.tick(&slow) - 0.1).abs() < 1e-9);
    }

    #[test]
    fn phases_have_names() {
        let names: Vec<&str> = [
            Phase::Off,
            Phase::Waiting,
            Phase::FadingIn,
            Phase::On,
            Phase::FadingOut,
        ]
        .map(Phase::name)
        .to_vec();
        assert_eq!(names, ["off", "waiting", "fading_in", "on", "fading_out"]);
    }
}
