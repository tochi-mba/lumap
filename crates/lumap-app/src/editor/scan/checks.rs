//! What a scan checks about the photos it has just taken, so a camera that froze or ran late
//! cannot quietly spoil it: a stripe pair photographed late is taken again, a white or black
//! that was never on the wall is taken again, and a pattern that is sure to show in the
//! camera's picture is waited for instead of timed.

use super::super::detail;
use super::super::sync;
use super::ScanSession;
use lumap_vision::graycode::{Axis, PatternFrame};
use lumap_vision::Gray;

impl ScanSession {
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
    pub(super) fn late_pair(&mut self, id: &str, pattern: PatternFrame, inverse: &Gray) -> bool {
        let Some((axis, bit, contrast)) = self.pair(pattern, inverse) else {
            return false;
        };
        let coarser = &mut self.pair_contrast[usize::from(axis == Axis::Y)];
        log::debug!(target: "lumap::scan", "{id}: {axis:?} bit {bit} contrast {contrast:.2}");
        if !self.reshot && sync::collapsed(contrast, *coarser) {
            log::info!(
                target: "lumap::scan",
                "{id}: {axis:?} bit {bit} lost its contrast ({contrast:.2} after {:.2}): a late \
                 camera frame; photographing the pair again",
                coarser.unwrap_or(0.0)
            );
            self.reshot = true;
            self.tally.reshoots += 1;
            return true;
        }
        self.reshot = false;
        *coarser = Some(contrast);
        false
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

    /// A phone streamed as a webcam sends a paused screen instead of the room whenever its
    /// camera stops or the link drops. True while the scan should wait for the room: the
    /// pattern stays up and its wait starts again, so the first real picture is the one later
    /// frames are compared with.
    pub(super) fn waiting_out_blank(
        &mut self,
        editor: &mut crate::editor::Editor,
        fresh: &lumap_sources::Frame,
        pattern: PatternFrame,
        now: std::time::Instant,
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
        if waited >= super::BLANK_DROP {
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
}
