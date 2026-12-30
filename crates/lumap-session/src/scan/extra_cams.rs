//! The extra cameras of a scan (`SecondView` and `AudienceView`): they watch the same stripes as
//! the main camera, each at its own lag.
//!
//! Every extra camera is opened before the stripes start (Pre-Flight warms it, and the scan keeps
//! it open from its first frame), never lazily after the main camera. Each one's lag is measured
//! on its own as the projector turns from black to white, and every pattern is photographed by
//! it only once that lag (and a settle) has passed since the pattern went up, as the median of
//! several fresh frames, like the main camera's. A pattern stays up until every extra camera
//! has its photo, so a slow camera paces the scan instead of photographing the pattern before.
//!
//! An extra camera never fails the scan. One that did not start in time, stopped, froze, never
//! showed the projector's light or fell behind is left out, the scan carries on with the main
//! camera and the others, and the sheet says which camera it lost and why. With no extra camera
//! nothing here runs, and the scan is exactly the single-camera scan.

use super::multicam::{lag_from, MultiCamCapture};
use crate::camera::{self, CameraHub};
use lumap_core::project::CameraSlot;
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// After an extra camera's lag has passed, how much longer before its frames count: a phone
/// fades a new picture in over a few frames.
pub const SETTLE: Duration = Duration::from_millis(200);
/// How long past its due time an extra camera may take to deliver a pattern's photo before it is
/// left out for falling behind.
pub const PATIENCE: Duration = Duration::from_secs(6);
/// An extra camera that sends no new picture for this long has frozen or dropped out.
pub const STALL: Duration = Duration::from_secs(8);
/// How long the white may take to show in an extra camera's picture before it is taken not to
/// see the projector at all.
pub const LIGHT_WAIT: Duration = Duration::from_secs(30);

/// How one extra camera stands, for the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraCam {
    /// Slot id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its measured lag, once measured.
    pub lag: Option<Duration>,
    /// Why it was left out, if it was.
    pub lost: Option<String>,
}

/// One extra camera during a scan.
struct Cam {
    slot: CameraSlot,
    /// What the hub opens it by.
    key: String,
    lost: Option<String>,
    lag: Option<Duration>,
    /// `(ms since the black before white went up, mean brightness)` for this projector's white.
    samples: Vec<(u64, f64)>,
    /// The white's lag has been measured for the projector being photographed.
    measured: bool,
    seen: u64,
    last_new: Option<Instant>,
    collected: Vec<Arc<Frame>>,
    /// The pattern whose photo is in.
    done_for: Option<usize>,
}

impl Cam {
    fn lose(&mut self, why: String, mc: Option<&mut MultiCamCapture>) {
        log::warn!(target: "lumap::scan", "{}: left out of the scan: {why}", self.slot.name);
        self.lost = Some(why);
        self.collected.clear();
        if let Some(mc) = mc {
            mc.drop_camera(&self.slot.id);
        }
    }
}

/// The extra cameras of one scan.
pub struct ExtraCams {
    cams: Vec<Cam>,
    /// The lead-in black the samples are timed from.
    led: Option<Instant>,
    /// The pattern up, and when it went up.
    up: Option<(usize, Instant)>,
    /// The first pattern of the scan has gone up: a camera with no picture by then is out.
    started: bool,
}

/// What the scan tells the extra cameras each frame.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    /// Now.
    pub now: Instant,
    /// When the black before this projector's white went up.
    pub led: Option<Instant>,
    /// The pattern up (its index in the code) and when it went up.
    pub up: Option<(usize, Instant)>,
    /// Fresh frames whose median makes one photo.
    pub frames: usize,
}

impl ExtraCams {
    /// The extra cameras `slots`, each set upright as its slot says.
    pub fn new(slots: Vec<CameraSlot>) -> Self {
        let cams = slots
            .into_iter()
            .map(|slot| {
                let key = slot.hub_key();
                lumap_sources::live_input::camera::set_view(&key, slot.view);
                Cam {
                    slot,
                    key,
                    lost: None,
                    lag: None,
                    samples: Vec::new(),
                    measured: false,
                    seen: 0,
                    last_new: None,
                    collected: Vec::new(),
                    done_for: None,
                }
            })
            .collect();
        Self {
            cams,
            led: None,
            up: None,
            started: false,
        }
    }

    /// True with no extra camera at all: the single-camera scan.
    pub fn is_empty(&self) -> bool {
        self.cams.is_empty()
    }

    /// The cameras still taking part, each with its lag in milliseconds (0 until measured), for a
    /// projector's capture.
    pub fn pairs(&self) -> Vec<(CameraSlot, u64)> {
        self.cams
            .iter()
            .filter(|c| c.lost.is_none())
            .map(|c| {
                let lag = c.lag.map_or(0, |l| l.as_millis() as u64);
                (c.slot.clone(), lag)
            })
            .collect()
    }

    /// How every extra camera stands.
    pub fn status(&self) -> Vec<ExtraCam> {
        self.cams
            .iter()
            .map(|c| ExtraCam {
                id: c.slot.id.clone(),
                name: c.slot.name.clone(),
                lag: c.lag,
                lost: c.lost.clone(),
            })
            .collect()
    }

    /// Each camera's measured lag, by the key the hub opens it by.
    pub fn lags(&self) -> Vec<(String, Duration)> {
        self.cams
            .iter()
            .filter_map(|c| Some((c.key.clone(), c.lag?)))
            .collect()
    }

    /// The cameras left out, in words.
    pub fn lost(&self) -> Vec<String> {
        self.cams
            .iter()
            .filter_map(|c| {
                let why = c.lost.as_ref()?;
                Some(format!(
                    "{} was left out of the scan: {why} The scan went on without it.",
                    c.slot.name
                ))
            })
            .collect()
    }

    /// Keeps every camera still taking part open: called every frame of the scan, from its
    /// first, so the cameras are running before the stripes.
    pub fn keep_open(&mut self, hub: &mut CameraHub, now: Instant) {
        for cam in self.cams.iter_mut().filter(|c| c.lost.is_none()) {
            let _ = hub.ensure_through_black(&cam.key, now);
        }
    }

    /// True when every camera still taking part has photographed pattern `idx`.
    pub fn done(&self, idx: usize) -> bool {
        self.cams
            .iter()
            .all(|c| c.lost.is_some() || c.done_for == Some(idx))
    }

    /// A new projector: its white's lag is measured afresh.
    pub fn next_projector(&mut self) {
        self.led = None;
        self.up = None;
        for c in &mut self.cams {
            c.samples.clear();
            c.measured = false;
            c.collected.clear();
            c.done_for = None;
        }
    }

    /// Reads every camera's newest picture: times the white for its lag, photographs the
    /// pattern up once it is due, and leaves out a camera that stopped, froze or fell behind.
    pub fn tick(&mut self, hub: &CameraHub, at: Moment, mut mc: Option<&mut MultiCamCapture>) {
        if self.led != at.led {
            self.led = at.led;
            for c in &mut self.cams {
                c.samples.clear();
                c.measured = false;
            }
        }
        if self.up != at.up {
            self.up = at.up;
            for c in &mut self.cams {
                c.collected.clear();
                c.done_for = None;
            }
            if at.up.is_some() && !self.started {
                self.started = true;
                for c in self.cams.iter_mut().filter(|c| c.lost.is_none()) {
                    if c.seen == 0 {
                        c.lose(
                            "it had not started when the stripes began.".into(),
                            mc.as_deref_mut(),
                        );
                    }
                }
            }
        }
        for c in self.cams.iter_mut().filter(|c| c.lost.is_none()) {
            Self::tick_one(c, hub, at, self.led, mc.as_deref_mut());
        }
    }

    fn tick_one(
        c: &mut Cam,
        hub: &CameraHub,
        at: Moment,
        led: Option<Instant>,
        mut mc: Option<&mut MultiCamCapture>,
    ) {
        let Some(stream) = hub.stream(&c.key) else {
            if c.seen > 0 {
                c.lose("its picture stopped.".into(), mc);
            }
            return;
        };
        // As it was set upright when the scan began, whatever the show does with it meanwhile.
        let stream = lumap_sources::live_input::camera::held_as(stream, &c.key, c.slot.view);
        if let Some(e) = stream.error() {
            c.lose(format!("it stopped ({e})."), mc);
            return;
        }
        let seen = stream.frames_seen();
        let fresh = if seen > c.seen {
            c.seen = seen;
            c.last_new = Some(at.now);
            stream.latest()
        } else {
            None
        };
        if c.last_new
            .is_some_and(|t| at.now.saturating_duration_since(t) >= STALL)
        {
            c.lose("its picture froze.".into(), mc);
            return;
        }
        // The white's lag: from the lead-in black until the white is seen, for each projector.
        if let (Some(led), false) = (led, c.measured) {
            let white_up = at.up.filter(|(idx, _)| *idx == 0).map(|(_, t)| t);
            if at.up.is_none() || white_up.is_some() {
                if let Some(f) = &fresh {
                    let t = at.now.saturating_duration_since(led).as_millis() as u64;
                    c.samples.push((t, mean_brightness(f)));
                }
                if let Some(shown) = white_up {
                    let black_ms = shown.saturating_duration_since(led).as_millis() as u64;
                    if let Some(lag) = lag_from(&c.samples, black_ms) {
                        let lag = Duration::from_millis(lag);
                        log::info!(target: "lumap::scan", "{}: {} ms behind the projector", c.slot.name, lag.as_millis());
                        c.lag = Some(lag);
                        c.measured = true;
                        if let Some(mc) = mc.as_deref_mut() {
                            mc.set_lag(&c.slot.id, lag.as_millis() as u64);
                        }
                    } else if c.lag.is_none()
                        && at.now.saturating_duration_since(shown) >= LIGHT_WAIT
                    {
                        c.lose("it never showed the projector's light.".into(), mc);
                        return;
                    }
                }
            }
        }
        let Some((idx, shown)) = at.up else { return };
        if c.done_for == Some(idx) {
            return;
        }
        let Some(lag) = c.lag else { return };
        let due = shown + lag + SETTLE;
        if at.now < due {
            return;
        }
        if at.now.saturating_duration_since(due) >= PATIENCE {
            c.lose("it fell behind the stripes.".into(), mc);
            return;
        }
        let Some(frame) = fresh else { return };
        c.collected.push(frame);
        if c.collected.len() < at.frames.max(1) {
            return;
        }
        let photo_and_noise = camera::median_with_noise(&c.collected);
        c.collected.clear();
        if let (Some((photo, noise)), Some(mc)) = (photo_and_noise, mc) {
            let gray = lumap_vision::Gray {
                width: photo.width,
                height: photo.height,
                data: photo.data.chunks_exact(4).map(|px| px[1]).collect(),
            };
            mc.add_frame_with_noise(&c.slot.id, idx, &gray, Some(&noise));
        }
        c.done_for = Some(idx);
    }
}

/// The mean brightness of a frame, from every fourth pixel of every fourth row.
fn mean_brightness(frame: &Frame) -> f64 {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (mut sum, mut n) = (0u64, 0u64);
    for y in (0..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let i = (y * w + x) * 4;
            if let Some(px) = frame.rgba.get(i..i + 3) {
                sum +=
                    (u64::from(px[0]) * 54 + u64::from(px[1]) * 183 + u64::from(px[2]) * 19) >> 8;
                n += 1;
            }
        }
    }
    if n == 0 {
        0.0
    } else {
        sum as f64 / n as f64
    }
}

#[cfg(test)]
#[path = "extra_cams_tests.rs"]
mod tests;
