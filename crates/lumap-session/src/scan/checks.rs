//! What a scan checks about the photos it has just taken, so a camera that froze or ran late
//! cannot quietly spoil it: a stripe pair photographed late is taken again, a white or black
//! that was never on the wall is taken again, and a pattern that is sure to show in the
//! camera's picture is waited for instead of timed.

use super::super::detail;
use super::super::sync::{self, thumbnail};
use super::{
    Phase, ScanSession, BLANK_DROP, CAMERA_SLOW, CAMERA_START, LEAD_IN, OVERDUE, WHITE_WAIT,
};
use crate::camera::CameraHub;
use crate::state::Editor;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::graycode::{Axis, GrayCode, PatternFrame};
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::verify;

/// How long after the camera's first frame a picture with nothing in it is still taken for a
/// phone's loading screen and waited out. After that it is a room too dark to tell.
const NO_PICTURE: Duration = Duration::from_secs(12);
/// How long after a sign black still counts as that sign.
const SIGN_TURN: Duration = Duration::from_secs(3);
/// How long the half-lit settle pattern must hold within 2% before white/black start.
const HALF_SETTLE_HOLD: Duration = Duration::from_secs(1);
/// Maximum time spent on the half-lit settle pattern before continuing with a note.
const HALF_SETTLE_MAX: Duration = Duration::from_secs(4);
/// Relative brightness tolerance (2%) during the half-lit settle lead-in.
const HALF_SETTLE_TOL: f64 = 0.02;

/// What to check when a phone used as the camera does not start.
const PHONE: &str =
    "If it is a phone, check it is unlocked and still linked to this computer, then scan again.";

impl ScanSession {
    /// The camera is not running yet. It opens on a thread of its own, so the frame that
    /// starts a scan has no stream, and a camera that would not open is tried again every few
    /// seconds: wait for it, up to `CAMERA_SLOW` while it is still starting and `CAMERA_START`
    /// once it has said why it will not, then stop the scan and say why.
    pub(super) fn await_camera(&mut self, editor: &mut Editor, hub: &CameraHub, now: Instant) {
        let since = *self.camera_wait.get_or_insert(now);
        self.camera_problem = hub.problem(&self.camera);
        // The wait for pictures begins when the camera has started.
        self.last_new_frame = now;
        let limit = match self.camera_problem {
            Some(_) => CAMERA_START,
            None => CAMERA_SLOW,
        };
        if now.duration_since(since) < limit {
            return;
        }
        let why = match self.camera_problem.take() {
            Some(why) => format!("The camera did not start ({why}). {PHONE}"),
            None => format!("The camera is taking too long to start. {PHONE}"),
        };
        self.camera_wait = None;
        self.fail(editor, &why);
    }

    /// The black a projector starts with, so that its white arrives as light coming on. True
    /// while it should stay up.
    ///
    /// It goes up as soon as the camera runs, and stays until the camera shows a picture to
    /// see white arrive in: a phone sends a loading screen for its first seconds, and that
    /// turning into the room looks like light coming on. Then it stays `LEAD_IN` longer, or
    /// less if the camera shows the light going out. After a white the camera never showed
    /// (`lead_sure`) it stays until the camera does show that: white was up longer than any
    /// camera runs behind, so the light going out is a change it cannot miss, and one that
    /// shows neither sees nothing of this projector.
    pub(super) fn leading(
        &mut self,
        editor: &mut Editor,
        stream: &dyn CameraStream,
        id: &str,
        (w, h): (u32, u32),
        now: Instant,
    ) -> bool {
        let Some(led) = self.led else {
            self.led = Some(now);
            self.reference = None;
            let black = Arc::new(Frame::solid(w, h, [0, 0, 0, 255]));
            editor.scan_pattern = Some((id.to_string(), black));
            return true;
        };
        let Some(fresh) = stream.latest() else {
            self.led = Some(now);
            return true;
        };
        if self.sign_up(editor, &fresh, now) {
            (self.led, self.reference, self.waiting_real) = (Some(now), None, true);
            return true;
        }
        let starting = self
            .live_since
            .is_none_or(|t| now.duration_since(t) < NO_PICTURE);
        if starting && lumap_core::feed::is_dead(fresh.width, fresh.height, &fresh.rgba) {
            (self.led, self.reference, self.waiting_real) = (Some(now), None, true);
            return true;
        }
        self.waiting_real = false;
        let small = thumbnail(&fresh);
        let before = self.reference.get_or_insert_with(|| small.clone());
        if sync::lit(before, &small) == Some(false) {
            // The camera shows the projector's light going out: black is in its picture.
            return false;
        }
        let waited = now.duration_since(led);
        if !self.lead_sure {
            return waited < LEAD_IN;
        }
        if waited >= WHITE_WAIT {
            self.blind(editor, id, &fresh);
        }
        true
    }

    /// Shows a still half-lit grey frame after the black lead-in so camera auto-exposure settles
    /// before white and black are photographed. Returns `true` while still settling.
    pub(super) fn half_settling(
        &mut self,
        editor: &mut Editor,
        stream: &dyn CameraStream,
        id: &str,
        (w, h): (u32, u32),
        now: Instant,
    ) -> bool {
        if self.half_settle_done {
            return false;
        }
        let Some(started) = self.half_settle_started else {
            self.half_settle_started = Some(now);
            self.half_settle_anchor = None;
            self.half_settle_stable_since = None;
            let grey = Arc::new(Frame::solid(w, h, [128, 128, 128, 255]));
            editor.scan_pattern = Some((id.to_string(), grey));
            return true;
        };
        if let Some(fresh) = stream.latest() {
            let small = thumbnail(&fresh);
            let mean =
                small.iter().map(|&v| f64::from(v)).sum::<f64>() / (small.len().max(1) as f64);
            match self.half_settle_anchor {
                Some(anchor) if (mean - anchor).abs() <= (anchor * HALF_SETTLE_TOL).max(2.0) => {
                    let since = *self.half_settle_stable_since.get_or_insert(now);
                    if now.duration_since(since) >= HALF_SETTLE_HOLD {
                        self.half_settle_done = true;
                        return false;
                    }
                }
                _ => {
                    self.half_settle_anchor = Some(mean);
                    self.half_settle_stable_since = Some(now);
                }
            }
        }
        if now.duration_since(started) >= HALF_SETTLE_MAX {
            self.half_settle_done = true;
            self.half_settle_unstable = true;
            log::warn!(target: "lumap::scan", "{id}: {}", super::BRIGHTNESS_UNSTABLE_NOTE);
            return false;
        }
        true
    }

    /// A phone streamed as a webcam sends a sign on black in place of the room while it
    /// connects, while it is locked and while its camera is paused (see
    /// `lumap_vision::feed::is_sign`). True while one is up before a projector's first
    /// pattern: the scan waits for the room, with the sheet saying what to do, and carries on
    /// by itself when the room is back. A spinner turns, and is too thin to tell between
    /// turns, so black within `SIGN_TURN` of a sign is still the sign. After `BLANK_DROP` the
    /// scan stops and says why.
    fn sign_up(&mut self, editor: &mut Editor, fresh: &Frame, now: Instant) -> bool {
        let (w, h, picture) = (fresh.width, fresh.height, &fresh.rgba[..]);
        let dead = lumap_core::feed::is_dead(w, h, picture);
        if dead && lumap_vision::feed::is_sign(w, h, picture) {
            self.sign_at = Some(now);
        }
        let turning = |t: Instant| now.duration_since(t) < SIGN_TURN;
        if !dead || !self.sign_at.is_some_and(turning) {
            self.blank_since = None;
            return false;
        }
        if self.blank_since.is_none() {
            self.tally.blanks += 1;
            log::info!(target: "lumap::scan", "the camera shows a sign, not the room: waiting for the room");
        }
        if now.duration_since(*self.blank_since.get_or_insert(now)) >= BLANK_DROP {
            self.fail(
                editor,
                "The camera is showing a sign, not the room. A phone does that while it is \
                 locked, while it connects and while its camera is paused: unlock it, keep its \
                 camera open on screen, then scan again.",
            );
        }
        true
    }

    /// The camera showed neither this projector's light come on nor go out: say so, and go on
    /// to the next projector.
    pub(super) fn blind(&mut self, editor: &mut Editor, id: &str, fresh: &Frame) {
        let blank = lumap_vision::feed::is_blank(fresh.width, fresh.height, &fresh.rgba);
        log::warn!(target: "lumap::scan", "{id}: the camera never showed the projector's light change (camera picture blank: {blank})");
        self.problems.push(if blank {
            format!(
                "The camera is sending a blank picture, so lumap could not see {id}'s light. \
                 If it is a phone, unlock it and keep its camera open on screen; otherwise \
                 check that nothing covers the lens. The previous calibration is unchanged."
            )
        } else {
            format!(
                "The camera did not see {id}'s light go on and off. Check that {id}'s window \
                 is on its projector, that the camera shows the wall it lights, and that its \
                 picture has not frozen. The previous calibration is unchanged."
            )
        });
        self.next_projector(editor);
    }

    /// True while the wall has been white for a while and the camera has yet to show it.
    pub fn light_overdue(&self, now: Instant) -> bool {
        let waiting = self.frame == 0 && self.shown && self.changed_at.is_none();
        waiting && self.phase == Phase::Showing && now.duration_since(self.shown_at) >= OVERDUE
    }

    /// A phone streamed as a webcam sends a paused screen instead of the room whenever its
    /// camera stops or the link drops. True while the scan should wait for the room: the
    /// pattern stays up and its wait starts again, so the first real picture is the one later
    /// frames are compared with.
    pub(super) fn waiting_out_blank(
        &mut self,
        editor: &mut Editor,
        fresh: &Frame,
        pattern: PatternFrame,
        now: Instant,
    ) -> bool {
        let judged = match pattern {
            // With the projector black, a dark room looks no different from a placeholder, and
            // until white shows the camera is still looking at that black. A camera that never
            // shows white is caught by white's own wait.
            PatternFrame::White | PatternFrame::Black => false,
            PatternFrame::Bit { .. } => self.white_lively,
        };
        if !judged || !lumap_vision::feed::is_blank(fresh.width, fresh.height, &fresh.rgba) {
            self.blank_since = None;
            return false;
        }
        if self.blank_since.is_none() {
            self.tally.blanks += 1;
        }
        let waited = now.duration_since(*self.blank_since.get_or_insert(now));
        if waited >= BLANK_DROP {
            self.fail(
                editor,
                "The camera's picture went blank during the scan and did not come back. If it \
                 is a phone, unlock it and keep its camera open on screen, then scan again.",
            );
            return true;
        }
        self.shown_at = now;
        self.reference = None;
        self.after_blank = true;
        if let Some(d) = &mut self.detail {
            d.pattern_up(None);
        }
        self.previous = None;
        self.changed_at = None;
        self.still = 0;
        self.collected.clear();
        true
    }

    /// The contrast of a stripe pair once its inverse is photographed (see
    /// `sync::pair_contrast`), with the axis it belongs to and its bit.
    fn pair(&self, pattern: PatternFrame, inverse: &Gray) -> Option<(Axis, u32, f64)> {
        let PatternFrame::Bit {
            axis,
            bit,
            inverted: true,
        } = pattern
        else {
            return None;
        };
        let (p, w, b, f) = (
            self.last_pattern.as_ref()?,
            self.white_gray.as_ref()?,
            self.black_gray.as_ref()?,
            self.framing.as_ref()?,
        );
        let contrast = sync::pair_contrast(p, inverse, w, b, &f.footprint)?;
        Some((axis, bit, contrast))
    }

    /// True when a stripe pair differs by far more than white and black did. The white or the
    /// black photo was then taken before the camera showed it (a frozen or late picture), and
    /// every stripe would be read against the wrong levels.
    pub(super) fn baseline_broken(&self, pattern: PatternFrame, inverse: &Gray) -> bool {
        self.pair(pattern, inverse)
            .is_some_and(|(_, _, contrast)| sync::overshot(contrast))
    }

    /// True when this inverse and its pattern show the same picture although the camera saw
    /// the coarser stripes before them clearly: one photo was taken before a late frame
    /// arrived, so the pair is photographed again (once).
    #[cfg(test)]
    pub(super) fn late_pair(&mut self, id: &str, pattern: PatternFrame, inverse: &Gray) -> bool {
        matches!(
            self.verify_pair_with_limit(id, pattern, inverse, 1),
            verify::Outcome::Repeat { .. }
        )
    }

    /// Checks a completed stripe pair against the sum rule (`P/g + Q/h = W/g_w + B/g_b`),
    /// returning what the session should do next. Subsumes the old `late_pair` contrast collapse
    /// check as its `RepeatReason::Late` case.
    pub(super) fn verify_pair(
        &mut self,
        id: &str,
        pattern: PatternFrame,
        inverse: &Gray,
    ) -> verify::Outcome {
        self.verify_pair_with_limit(id, pattern, inverse, verify::MAX_REPEATS_PER_PAIR)
    }

    fn verify_pair_with_limit(
        &mut self,
        id: &str,
        pattern: PatternFrame,
        inverse: &Gray,
        max_pair_repeats: u8,
    ) -> verify::Outcome {
        let PatternFrame::Bit {
            axis,
            bit,
            inverted: true,
        } = pattern
        else {
            return verify::Outcome::Accept;
        };
        let (Some(p), Some(w), Some(b), Some(f)) = (
            self.last_pattern.as_ref(),
            self.white_gray.as_ref(),
            self.black_gray.as_ref(),
            self.framing.as_ref(),
        ) else {
            return verify::Outcome::Accept;
        };
        let Some(contrast) = sync::pair_contrast(p, inverse, w, b, &f.footprint) else {
            return verify::Outcome::Accept;
        };
        let coarser = self.pair_contrast[usize::from(axis == Axis::Y)];
        log::debug!(target: "lumap::scan", "{id}: {axis:?} bit {bit} contrast {contrast:.2}");
        let balanced = pair_is_balanced(self.code.as_ref(), axis, bit);
        let resume_frame = self.frame.saturating_sub(1);
        let can_restart = self.visibility_retries < 2;
        let outcome = self.story.verify.check_pair(&verify::PairCheck {
            id,
            axis,
            bit,
            balanced,
            resume_frame,
            contrast,
            coarser,
            pattern: p,
            inverse,
            white: w,
            black: b,
            footprint: &f.footprint,
            can_restart,
            max_pair_repeats,
        });
        self.story.retake = outcome.reason();
        match outcome {
            verify::Outcome::Accept => {
                self.pair_contrast[usize::from(axis == Axis::Y)] = Some(contrast);
                let reshot =
                    std::mem::take(&mut self.reshot) || self.story.verify.current_pair_repeats > 0;
                let repeat_reason = self.story.verify.current_pair_reason;
                self.story.pair(super::story::Pair {
                    axis,
                    bit,
                    contrast,
                    reshot,
                    repeat_reason,
                });
            }
            verify::Outcome::Repeat { .. }
            | verify::Outcome::RepeatShifted { .. }
            | verify::Outcome::RetakeWhiteBlack { .. } => {
                self.reshot = true;
                self.tally.reshoots += 1;
            }
            verify::Outcome::RestartStripes { .. } => {
                self.reshot = false;
            }
        }
        outcome
    }

    /// Compares the closing white and black photos against the first white and black photos.
    pub(super) fn check_closing_wb(&mut self, id: &str, closing_white: &Gray) {
        self.compare_whites(closing_white);
        if let Some(closing_black) = self.story.verify.closing_black.clone() {
            let floor = lumap_vision::trouble::mean_brightness(&closing_black);
            if floor > lumap_vision::trouble::MAX_AMBIENT_MEAN {
                log::warn!(
                    target: "lumap::scan",
                    "{id}: high ambient light during black frame ({floor:.1} > {:.0})",
                    lumap_vision::trouble::MAX_AMBIENT_MEAN
                );
            }
            self.story
                .verify
                .check_closing(id, closing_white, &closing_black);
        }
    }
    /// True when the camera is sure to show this pattern arrive, so the scan waits to see it
    /// and does not go by the clock. Proved wrong twice for one projector (a picture that has
    /// stopped for good), it goes back to the clock.
    pub(super) fn sure_to_show(&self, pattern: PatternFrame) -> bool {
        let PatternFrame::Bit { axis, inverted, .. } = pattern else {
            return false;
        };
        self.detail.is_some()
            && self.tally.missed < 2
            && detail::sure_to_show(inverted, self.pair_contrast[usize::from(axis == Axis::Y)])
    }
}

fn pair_is_balanced(code: Option<&GrayCode>, axis: Axis, bit: u32) -> bool {
    let Some(code) = code else { return true };
    code.is_pair_balanced(axis, bit)
}

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;
