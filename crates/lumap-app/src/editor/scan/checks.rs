//! What a scan checks about the photos it has just taken, so a camera that froze or ran late
//! cannot quietly spoil it: a stripe pair photographed late is taken again, a white or black
//! that was never on the wall is taken again, and a pattern that is sure to show in the
//! camera's picture is waited for instead of timed.

use super::super::detail;
use super::super::sync;
use super::{ScanSession, CAMERA_START};
use crate::editor::camera::CameraHub;
use crate::editor::Editor;
use lumap_vision::graycode::{Axis, PatternFrame};
use lumap_vision::Gray;
use std::time::Instant;

/// What to check when a phone used as the camera does not start.
const PHONE: &str =
    "If it is a phone, check it is unlocked and still linked to this computer, then scan again.";

impl ScanSession {
    /// The camera is not running yet. It opens on a thread of its own, so the frame that
    /// starts a scan has no stream, and a camera that would not open is tried again every few
    /// seconds: wait for it, up to `CAMERA_START`, then stop the scan and say why.
    pub(super) fn await_camera(&mut self, editor: &mut Editor, hub: &CameraHub, now: Instant) {
        let since = *self.camera_wait.get_or_insert(now);
        self.camera_problem = hub.problem(&self.camera);
        // The wait for pictures begins when the camera has started.
        self.last_new_frame = now;
        if now.duration_since(since) < CAMERA_START {
            return;
        }
        let why = match self.camera_problem.take() {
            Some(why) => format!("The camera did not start ({why}). {PHONE}"),
            None => format!("The camera is taking too long to start. {PHONE}"),
        };
        self.camera_wait = None;
        self.fail(editor, &why);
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
        *coarser = Some(contrast);
        let reshot = std::mem::take(&mut self.reshot);
        self.story.pair(super::story::Pair {
            axis,
            bit,
            contrast,
            reshot,
        });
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
}
