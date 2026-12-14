//! A timed Master fade: Master down to black over a few seconds, and back up to where it was.
//! Ticked on the show clock with the cues; live in show mode the way a controller is; a hand
//! on the Master fader (the slider, MIDI, OSC, the remote) stops it where it is.

use super::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

/// How long a menu's Master fade takes, in seconds.
pub const MASTER_FADE_SECONDS: f64 = 3.0;

/// The Master address the fade drives.
const MASTER: &str = "/show/master";

/// One ramp of Master from `from` to `to`, starting at `start` on the show clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterFade {
    /// Master when the fade began.
    pub from: f64,
    /// Master when it ends.
    pub to: f64,
    /// When it began, on the show clock.
    pub start: f64,
    /// How long it takes.
    pub seconds: f64,
}

impl MasterFade {
    /// How far through the fade `now` is, 0 to 1 (a clock that went back counts as the start).
    #[must_use]
    pub fn progress(&self, now: f64) -> f64 {
        if self.seconds <= 0.0 {
            return 1.0;
        }
        ((now - self.start) / self.seconds).clamp(0.0, 1.0)
    }

    /// Master at `now`: a straight line from `from` to `to`.
    #[must_use]
    pub fn value_at(&self, now: f64) -> f64 {
        self.from + (self.to - self.from) * self.progress(now)
    }

    /// Whether the fade has reached `to` by `now`.
    #[must_use]
    pub fn done_at(&self, now: f64) -> bool {
        self.progress(now) >= 1.0
    }
}

/// The running fade, if any, and the Master a fade to black left from.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MasterRamp {
    /// The fade under way.
    pub fade: Option<MasterFade>,
    /// Master before the last fade to black: what "Fade master back" goes back to.
    pub restore: Option<f64>,
}

impl Editor {
    fn master_now(&self) -> f64 {
        ParamAddress::parse(MASTER)
            .ok()
            .and_then(|a| self.project.get_param(&a))
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0)
    }

    /// Starts Master down to black over [`MASTER_FADE_SECONDS`], remembering where it was so
    /// [`Editor::fade_master_back`] can bring it back. False when Master is black already.
    pub fn fade_master_to_black(&mut self, now: f64) -> bool {
        let from = self.master_now();
        if from <= 1e-9 {
            self.master_fade.fade = None;
            return false;
        }
        // A second press during a fade to black keeps the level the first one left from.
        let fading_down = self.master_fade.fade.is_some_and(|f| f.to <= 1e-9);
        if !fading_down {
            self.master_fade.restore = Some(from);
        }
        self.start_master_fade(MasterFade {
            from,
            to: 0.0,
            start: now,
            seconds: MASTER_FADE_SECONDS,
        });
        self.status = "Master fading to black".into();
        true
    }

    /// Starts Master back up over [`MASTER_FADE_SECONDS`] to where the last fade to black left
    /// it (full if none did). False when it is there already.
    pub fn fade_master_back(&mut self, now: f64) -> bool {
        let from = self.master_now();
        let to = self.master_fade.restore.unwrap_or(1.0);
        if (to - from).abs() <= 1e-9 {
            self.master_fade.fade = None;
            return false;
        }
        self.start_master_fade(MasterFade {
            from,
            to,
            start: now,
            seconds: MASTER_FADE_SECONDS,
        });
        self.status = "Master fading back".into();
        true
    }

    fn start_master_fade(&mut self, fade: MasterFade) {
        // Its own undo step, apart from a Master drag that is still open.
        if !self.show_mode {
            self.commit();
        }
        self.master_fade.fade = Some(fade);
    }

    /// Stops a Master fade where it is: a hand moved the fader.
    pub fn cancel_master_fade(&mut self) {
        self.master_fade.fade = None;
    }

    /// Whether a Master fade is under way.
    #[must_use]
    pub fn master_fading(&self) -> bool {
        self.master_fade.fade.is_some()
    }

    /// Moves a Master fade to `now`. True when Master changed. In the editor the whole fade is
    /// one undo step; in show mode it goes live like a controller.
    pub fn tick_master_fade(&mut self, now: f64) -> bool {
        // Taken out while it is applied, so the patch's own cancel-on-touch leaves it be.
        let Some(fade) = self.master_fade.fade.take() else {
            return false;
        };
        let before = self.master_now();
        let value = fade.value_at(now);
        if self.show_mode {
            if let Ok(address) = ParamAddress::parse(MASTER) {
                self.handle_control(
                    &ParamPatch {
                        address,
                        value: ParamValue::Number(value),
                    },
                    now,
                );
            }
        } else {
            self.set_param(MASTER, ParamValue::Number(value));
        }
        if fade.done_at(now) {
            if !self.show_mode {
                self.commit();
            }
            self.status = if fade.to <= 1e-9 {
                "Master is black".into()
            } else {
                "Master is back".into()
            };
        } else {
            self.master_fade.fade = Some(fade);
        }
        (self.master_now() - before).abs() > 0.0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn master(e: &Editor) -> f64 {
        e.master_now()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn the_ramp_is_a_straight_line_that_holds_at_both_ends() {
        let f = MasterFade {
            from: 0.8,
            to: 0.0,
            start: 10.0,
            seconds: 4.0,
        };
        assert!(near(f.value_at(9.0), 0.8));
        assert!(near(f.value_at(10.0), 0.8));
        assert!(near(f.value_at(11.0), 0.6));
        assert!(near(f.value_at(12.0), 0.4));
        assert!(near(f.value_at(14.0), 0.0));
        assert!(near(f.value_at(99.0), 0.0));
        assert!(!f.done_at(13.9));
        assert!(f.done_at(14.0));
        let instant = MasterFade { seconds: 0.0, ..f };
        assert!(near(instant.value_at(10.0), 0.0));
        assert!(instant.done_at(0.0));
    }

    #[test]
    fn a_fade_to_black_runs_on_the_show_clock_and_fades_back_to_where_it_was() {
        let mut e = Editor::new(demo_project(), None);
        e.set_param(MASTER, ParamValue::Number(0.6));
        e.commit();
        let steps = e.history.undo_len();
        assert!(e.fade_master_to_black(100.0));
        assert!(e.master_fading());
        assert!(!e.tick_master_fade(100.0), "nothing moves at the start");
        assert!(e.tick_master_fade(100.0 + MASTER_FADE_SECONDS / 2.0));
        assert!(near(master(&e), 0.3));
        e.tick_show(100.0 + MASTER_FADE_SECONDS);
        assert!(near(master(&e), 0.0));
        assert!(!e.master_fading());
        // The whole fade is one undo step.
        assert_eq!(e.history.undo_len(), steps + 1);
        assert!(!e.fade_master_to_black(200.0), "black already");
        assert!(e.fade_master_back(200.0));
        e.tick_master_fade(200.0 + MASTER_FADE_SECONDS + 1.0);
        assert!(near(master(&e), 0.6));
        assert!(!e.fade_master_back(300.0), "back already");
        assert!(e.undo());
        assert!(near(master(&e), 0.0));
    }

    #[test]
    fn touching_the_fader_stops_the_fade_where_it_is() {
        let mut e = Editor::new(demo_project(), None);
        assert!(e.fade_master_to_black(0.0));
        e.tick_master_fade(1.0);
        e.set_param(MASTER, ParamValue::Number(0.9));
        assert!(!e.master_fading());
        assert!(!e.tick_master_fade(2.0));
        assert!(near(master(&e), 0.9));
        // Live, a controller's move stops it too.
        e.show_mode = true;
        assert!(e.fade_master_to_black(10.0));
        assert!(e.tick_master_fade(11.0));
        let patch = ParamPatch {
            address: ParamAddress::parse(MASTER).unwrap(),
            value: ParamValue::Number(0.5),
        };
        assert!(e.handle_control(&patch, 11.5));
        assert!(!e.master_fading());
        e.tick_master_fade(20.0);
        assert!(near(master(&e), 0.5));
    }

    #[test]
    fn in_show_mode_the_fade_goes_live_and_a_second_press_keeps_the_level_to_go_back_to() {
        let mut e = Editor::new(demo_project(), None);
        e.show_mode = true;
        assert!(e.fade_master_to_black(0.0));
        e.tick_master_fade(1.0);
        let part = master(&e);
        assert!(part < 1.0 && part > 0.0);
        assert!(e.fade_master_to_black(1.0));
        e.tick_master_fade(1.0 + MASTER_FADE_SECONDS);
        assert!(near(master(&e), 0.0));
        assert!(near(e.master_fade.restore.unwrap(), 1.0));
        e.cancel_master_fade();
        assert!(e.fade_master_back(10.0));
        e.cancel_master_fade();
        assert!(!e.master_fading());
    }
}
