//! The careful scan, for a room the daylight washes out (see `lumap_vision::careful`).
//!
//! It shows the same full-contrast stripes, minus the finest three pairs, and photographs each
//! one slowly: once the camera shows the pattern and holds still, it waits [`SETTLE`] more (a
//! phone's exposure keeps creeping for a second or two in a bright room) and takes the median
//! of [`FRAMES`] frames instead of three, which leaves the noise of a faint stripe and a stray
//! frame out. It is decoded with thresholds of a few levels, and readings of only the coarse
//! stripes are kept as lower-rank readings.
//!
//! A scan is careful when asked to be (the scan's checkbox, `{"careful": true}` on
//! `/lab/scan`), or by itself: once a projector's white and black are photographed, a room
//! where a fair share of what the projector lights is lit so brightly by the room that the
//! projector adds only a few levels (`lumap_vision::careful::judge`) is scanned carefully from
//! there on. A careful scan of a projector that already has a scan is laid over it: it fills
//! the camera pixels the earlier scan could not read.

use super::{Kind, ScanSession};
use crate::scan::ScanData;
use lumap_vision::graycode::{Decoder, Scan};
use std::time::{Duration, Instant};

/// Frames whose median makes one photo of a careful scan.
pub const FRAMES: usize = 7;
/// How long a careful scan waits after the camera shows a pattern before it photographs it.
pub const SETTLE: Duration = Duration::from_millis(1800);
/// How long one careful photo takes beyond the camera's lag, as a guess, until the scan's own
/// pace says: the settle, then seven frames from a camera sending about ten a second.
const EACH: Duration = Duration::from_millis(1800 + 700);
/// The most a careful scan's readings may differ from the earlier scan's, on average, in
/// projector pixels, for it to be laid over that one: further, and the projector or the camera
/// moved, and the earlier scan is replaced instead. A careful reading is the middle of a band
/// up to 32 pixels wide.
const SAME_PLACE: f64 = 12.0;
/// The least share of the projector the two scans must both see for that to be told.
const OVERLAP: f64 = 0.05;

/// When a scan is careful.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Care {
    /// When the room turns out bright.
    Auto,
    /// Always: it was asked for.
    Always,
}

impl ScanSession {
    /// Scans carefully whatever the room (a drift check never does).
    #[must_use]
    pub fn carefully(mut self, always: bool) -> Self {
        self.care = if always { Care::Always } else { Care::Auto };
        self
    }

    /// Starts out knowing how far behind the camera is, where a check has measured it.
    #[must_use]
    pub fn behind(mut self, delay: Option<Duration>) -> Self {
        self.lag = delay;
        self
    }

    /// Whether the scan was asked to be careful.
    pub fn care(&self) -> Care {
        self.care
    }

    /// Whether the projector being photographed is scanned carefully.
    pub fn careful(&self) -> bool {
        self.careful
    }

    /// What the white and black photos of this projector said of the room's light.
    pub fn light(&self) -> Option<&lumap_vision::careful::Light> {
        self.light.as_ref()
    }

    /// The projectors scanned carefully so far.
    pub fn carefully_scanned(&self) -> &[String] {
        &self.carefully
    }

    /// Fresh frames whose median makes one photo.
    pub(super) fn frames_per_pattern(&self) -> usize {
        if self.careful {
            FRAMES
        } else {
            super::FRAMES_PER_PATTERN
        }
    }

    /// True while a careful scan lets the camera settle on a pattern it already shows.
    pub(super) fn settling(&self, now: Instant) -> bool {
        self.careful
            && self.collected.is_empty()
            && self
                .changed_at
                .is_some_and(|t| now.saturating_duration_since(t) < SETTLE)
    }

    /// How long one photo takes, as a guess, before the scan's pace says.
    pub(super) fn careful_each(&self) -> Duration {
        self.lag.unwrap_or(Duration::from_secs(1)) + EACH
    }

    /// With this projector's white and black photographed: judges the room's light, and when
    /// it is bright enough to wash the stripes out, goes on carefully. The photos taken so far
    /// are kept: the careful stripes begin with the same white and black.
    pub(super) fn judge_light(&mut self, now: Instant) {
        if self.kind == Kind::Drift {
            return;
        }
        let (Some(white), Some(black)) = (&self.white_gray, &self.black_gray) else {
            return;
        };
        let light = lumap_vision::careful::judge(white, black);
        let (w, h) = (white.width, white.height);
        let project = self
            .projectors
            .get(self.current)
            .map(|(id, pw, ph)| (id.clone(), *pw, *ph));
        self.light = Some(light);
        if self.careful || !light.needs_care() {
            return;
        }
        let Some((id, pw, ph)) = project else { return };
        log::info!(
            target: "lumap::scan",
            "{id}: the room is bright ({:.0} % of what the projector lights is washed out, \
             {} with the projector black, + {} with it white): scanning carefully",
            light.washed_share() * 100.0,
            light.ambient,
            light.gain
        );
        self.careful = true;
        let code = self.code_for(pw, ph);
        let mut decoder = Decoder::new(&code, w, h);
        if let (Some(white), Some(black)) = (&self.white_gray, &self.black_gray) {
            decoder.add(0, white);
            decoder.add(1, black);
        }
        self.decoder = Some(decoder);
        if let Some(mc) = &mut self.multicam {
            // The extra cameras turn careful with the main one, keeping their white and black.
            mc.recode(code.clone(), true);
        }
        self.code = Some(code);
        self.pace = Some((self.frame, now));
    }
}

/// Lays a careful scan over the projector's earlier scan, when the two see it in the same
/// place: the careful readings fill where the earlier scan had none. True when it did.
pub(super) fn lay_over(earlier: &ScanData, scan: &mut Scan, id: &str) -> bool {
    let drift = lumap_vision::realign::drift(&earlier.map, &scan.correspondence);
    if drift.valid_fraction < OVERLAP || drift.mean > SAME_PLACE {
        log::info!(
            target: "lumap::scan",
            "{id}: the careful scan replaces the earlier one ({:.1} px apart over {:.0} % of it)",
            drift.mean,
            drift.valid_fraction * 100.0
        );
        return false;
    }
    let Some((merged, kept)) = lumap_vision::careful::merge(&earlier.corr, &scan.correspondence)
    else {
        return false;
    };
    let read = merged.proj.iter().filter(|p| p[0].is_finite()).count();
    scan.stats.valid_fraction = read as f64 / merged.proj.len().max(1) as f64;
    scan.correspondence = merged;
    log::info!(
        target: "lumap::scan",
        "{id}: the careful scan is laid over the earlier one, which adds {kept} readings"
    );
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::tests::{editor_with, CH, CW, PH, PW};
    use super::*;
    use crate::camera::median;
    use lumap_sources::Frame;
    use lumap_vision::graycode::{DecodeSettings, GrayCode};
    use lumap_vision::Gray;
    use std::sync::Arc;

    /// A camera frame of a grey photo.
    fn frame(g: &Gray) -> Arc<Frame> {
        Arc::new(Frame {
            width: g.width,
            height: g.height,
            rgba: g.data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        })
    }

    #[test]
    fn the_median_of_seven_frames_leaves_a_stray_frame_out() {
        // Pale paint at 180 in daylight, a projector adding 8 levels, and a camera noisy by a
        // level or two. One of the seven frames of each photo is a late one, showing the
        // pattern before (the inverse): a phone hands one over now and then.
        let code = lumap_vision::careful::code(128, 32);
        let photo = |i: usize, f: usize, inverse: bool| {
            let p = code.render(&code.frames()[i]);
            Gray::from_fn(128, 32, |x, y| {
                let on = (p.get(x, y) > 0) ^ inverse;
                let noise = ((x * 3 + y * 5 + f as u32 * 7) % 5) as i32 - 2;
                (180 + if on { 8 } else { 0 } + noise) as u8
            })
        };
        let mut one = Decoder::new(&code, 128, 32);
        let mut seven = Decoder::new(&code, 128, 32);
        for i in 0..code.frames().len() {
            let stray = i >= 2 && i % 2 == 1;
            let frames: Vec<Arc<Frame>> = (0..FRAMES)
                .map(|f| frame(&photo(i, f, stray && f == 3)))
                .collect();
            // A scan that took the stray frame alone, against one that took the median.
            one.add(i, &Gray::from_rgba(&median(&frames[3..4]).unwrap()));
            seven.add(i, &Gray::from_rgba(&median(&frames).unwrap()));
        }
        let settings = lumap_vision::careful::settings();
        let careful = seven.finish(&settings).stats.valid_fraction;
        assert!(careful > 0.9, "{careful}");
        assert!(one.finish(&settings).stats.valid_fraction < 0.1);
        // The normal thresholds read none of it, median or not.
        assert!(
            seven
                .finish(&DecodeSettings::default())
                .stats
                .valid_fraction
                < 0.01
        );
        assert_eq!(GrayCode::new(128, 32).frames().len(), code.frames().len());
    }

    /// A scan of projector `p` that has photographed its white and black, `ambient` with the
    /// projector black and `gain` more with it white.
    fn after_black(kind: Kind, ambient: u8, gain: u8, now: Instant) -> ScanSession {
        let dir = std::env::temp_dir().join("lumap-careful-scan-test");
        let mut s = ScanSession::start(kind, &editor_with("p"), &["p".into()], "cam", dir, now);
        let code = s.code_for(PW, PH);
        s.decoder = Some(Decoder::new(&code, CW, CH));
        s.code = Some(code);
        s.frame = 2;
        s.white_gray = Some(Gray::from_fn(CW, CH, |_, _| ambient + gain));
        s.black_gray = Some(Gray::from_fn(CW, CH, |_, _| ambient));
        s
    }

    #[test]
    fn a_bright_room_turns_the_scan_careful_once_its_white_and_black_are_in() {
        let t0 = Instant::now();
        let mut s = after_black(Kind::Full, 180, 8, t0);
        assert_eq!((s.care(), s.careful()), (Care::Auto, false));
        assert_eq!(s.frames_per_pattern(), super::super::FRAMES_PER_PATTERN);
        s.judge_light(t0);
        assert!(s.careful(), "{:?}", s.light());
        assert!(s
            .light()
            .is_some_and(|l| l.needs_care() && l.ambient == 180));
        assert_eq!(s.frames_per_pattern(), FRAMES);
        assert_eq!(s.pace, Some((2, t0)));
        assert!(s.progress().careful);
        // The new decoder starts with the white and black already taken.
        let code = s.code.clone().unwrap();
        assert_eq!(
            code.frames().len(),
            lumap_vision::careful::code(PW, PH).frames().len()
        );
        // Once the camera shows a pattern, it settles before the first frame counts.
        s.changed_at = Some(t0);
        assert!(s.settling(t0 + Duration::from_secs(1)));
        assert!(!s.settling(t0 + SETTLE));
        // The time left is a guess at the careful pace until three careful photos are in.
        s.phase = super::super::Phase::Showing;
        let left = s.time_left(t0).unwrap();
        assert_eq!(left, s.careful_each() * (code.frames().len() as u32 - 2));
    }

    #[test]
    fn a_dark_room_or_a_drift_check_is_not_scanned_carefully() {
        let t0 = Instant::now();
        let mut s = after_black(Kind::Full, 20, 120, t0);
        s.judge_light(t0);
        assert!(!s.careful());
        assert!(s.light().is_some_and(|l| !l.needs_care()));
        assert!(s.time_left(t0).is_none(), "no pace yet, and not careful");
        let mut drift = after_black(Kind::Drift, 180, 8, t0);
        drift.judge_light(t0);
        assert!(!drift.careful());
        // Asked for, a scan is careful whatever the room.
        let s = after_black(Kind::Full, 20, 120, t0).carefully(true);
        assert_eq!(s.care(), Care::Always);
    }
}
