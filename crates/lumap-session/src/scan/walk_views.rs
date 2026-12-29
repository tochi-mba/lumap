//! Worker-driven tag tracking while the user carries the camera into place
//! (`tags-while-you-carry-the-camera`).
//!
//! Reads up to four live frames a second on a background thread using
//! [`lumap_vision::tags::TagGrid`], filters and keeps up to eight widely spread viewpoints via
//! [`lumap_vision::carry_tags::CarrySession`], switches to larger tags when fewer than twelve
//! small tags read, caps projector brightness under [`CARRY_LIGHT_LEVEL`], and triggers the scan
//! automatically once the camera holds still for two seconds.

use super::data::ScanData;
use lumap_core::geom::Vec2;
use lumap_sources::Frame;
use lumap_vision::carry_tags::{
    recommended_grid, render_carry_wall, CarrySession, CarryView, TagGridChoice, CARRY_LIGHT_LEVEL,
    CARRY_WALL_LINE, HOLD_STILL_LINE, MIN_TAGS_PER_VIEW, ONE_PLACE_ONLY_LINE,
};
use lumap_vision::stereo_pose::{
    self, Eye, MultiPose, NotKnown, Seen, ViewInput, ViewMatch, MAX_MULTI_VIEW_POINTS,
};
use lumap_vision::tags::{Tag, TagGrid};
use lumap_vision::Gray;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Read cadence: four live camera pictures per second.
pub const READ_EVERY: Duration = Duration::from_millis(250);
/// Consecutive low-tag reads at the small grid before switching to large (160 px) tags.
const SMALL_MISS_LIMIT: u8 = 2;

/// Snapshot of the carry-the-camera walk for the aiming UI and screen readers.
#[derive(Debug, Clone, PartialEq)]
pub struct WalkStatus {
    /// True while the tag wall is active and listening for the camera.
    pub active: bool,
    /// Number of distinct sharp viewpoints retained so far (at most 8).
    pub kept_views: usize,
    /// Number of tags detected in the most recent read.
    pub tags_seen: usize,
    /// Active tag grid density (`Small` 100 px or `Large` 160 px).
    pub grid: TagGridChoice,
    /// Progress `0.0..=1.0` toward the 2-second hold-still automatic scan start.
    pub hold_still_progress: f32,
    /// Calm accessible sentence matching the wall picture.
    pub message: &'static str,
    /// True once a completed walk ended with zero or one viewpoint.
    pub one_place_only: bool,
}

/// Output from one [`WalkTracker::tick`] call.
#[derive(Default)]
pub struct WalkTick {
    /// New projector wall image when grid choice, brightness, or 1-second ring step changed.
    pub wall_redraw: Option<Frame>,
    /// True once the camera has held still for two seconds and the scan should begin.
    pub ready_to_start: bool,
}

struct WalkRead {
    grid: TagGridChoice,
    timestamp_s: f64,
    tags: Vec<Tag>,
}

/// Manages background tag reading, calm wall updates, and retained walk views for one scan.
pub struct WalkTracker {
    active: bool,
    started_at: Option<Instant>,
    projector_size: (u32, u32),
    light_level: u8,
    grid: TagGridChoice,
    small_misses: u8,
    tags_seen: usize,
    session: CarrySession,
    last_read_at: Option<Instant>,
    last_wall_step: Option<(TagGridChoice, u8, u8)>,
    in_flight: Option<Receiver<WalkRead>>,
    finished_views: Vec<CarryView>,
    one_place_only: bool,
    solved_pose: Option<MultiPose>,
}

impl Default for WalkTracker {
    fn default() -> Self {
        Self {
            active: false,
            started_at: None,
            projector_size: (1, 1),
            light_level: CARRY_LIGHT_LEVEL,
            grid: TagGridChoice::Small,
            small_misses: 0,
            tags_seen: 0,
            session: CarrySession::new(),
            last_read_at: None,
            last_wall_step: None,
            in_flight: None,
            finished_views: Vec::new(),
            one_place_only: false,
            solved_pose: None,
        }
    }
}

impl WalkTracker {
    /// Begins carrying the camera with the projector at `projector_size` and brightness capped at
    /// `dimming_level.min(CARRY_LIGHT_LEVEL)`. Returns the initial wall frame if tags fit.
    pub fn begin(
        &mut self,
        projector_size: (u32, u32),
        dimming_level: u8,
        now: Instant,
    ) -> Option<Frame> {
        let light = dimming_level.min(CARRY_LIGHT_LEVEL);
        self.active = true;
        self.started_at = Some(now);
        self.projector_size = projector_size;
        self.light_level = light;
        self.grid = TagGridChoice::Small;
        self.small_misses = 0;
        self.tags_seen = 0;
        self.session.reset();
        self.last_read_at = None;
        self.last_wall_step = None;
        self.in_flight = None;
        self.finished_views.clear();
        self.one_place_only = false;
        self.solved_pose = None;
        self.maybe_render_wall(0.0)
    }

    /// True while carry mode is actively running.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Stops carry mode and drops any in-flight worker without clearing already-finished views.
    pub fn stop(&mut self) {
        self.active = false;
        self.in_flight = None;
        self.last_wall_step = None;
    }

    /// Stops carry mode and freezes captured views so the full Gray-code scan can use them.
    pub fn finish(&mut self) -> Vec<CarryView> {
        self.finished_views = self.session.kept_views().to_vec();
        self.one_place_only = self.finished_views.len() <= 1;
        self.active = false;
        self.in_flight = None;
        self.last_wall_step = None;
        self.finished_views.clone()
    }

    /// Clears captured views and status (used on cancel/fail).
    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    /// Retained walk views captured before the scan began.
    #[must_use]
    pub fn finished_views(&self) -> &[CarryView] {
        &self.finished_views
    }

    /// Updates the stored solved multi-view pose after the final scan completes.
    pub fn set_solved_pose(&mut self, pose: MultiPose) {
        self.solved_pose = Some(pose);
    }

    /// Solved multi-view pose from this walk, if one succeeded.
    #[must_use]
    pub const fn solved_pose(&self) -> Option<&MultiPose> {
        self.solved_pose.as_ref()
    }

    /// Records whether the completed walk saw the room from one place only.
    pub fn mark_one_place_only(&mut self, one_place: bool) {
        self.one_place_only = one_place;
    }

    /// Honest note for the finish sheet when only zero or one view was retained.
    #[must_use]
    pub fn one_place_only_line(&self) -> Option<&'static str> {
        self.one_place_only.then_some(ONE_PLACE_ONLY_LINE)
    }

    /// Current status snapshot for the UI and screen readers.
    #[must_use]
    pub fn status(&self, now: Instant) -> WalkStatus {
        let now_s = self.elapsed_s(now);
        let progress = if self.active {
            self.session.hold_still_progress(now_s)
        } else {
            0.0
        };
        let message = if progress > 0.0 {
            HOLD_STILL_LINE
        } else {
            CARRY_WALL_LINE
        };
        let kept_views = if self.active {
            self.session.kept_views().len()
        } else {
            self.finished_views.len()
        };
        WalkStatus {
            active: self.active,
            kept_views,
            tags_seen: self.tags_seen,
            grid: self.grid,
            hold_still_progress: progress,
            message,
            one_place_only: self.one_place_only,
        }
    }

    /// Advances carry mode: collects finished worker results, spawns at most 4 tag reads/s,
    /// switches to large tags when too few small tags read, and emits a calm wall redraw at most
    /// once per second.
    pub fn tick(&mut self, photo: Option<&Frame>, dimming_level: u8, now: Instant) -> WalkTick {
        if !self.active {
            return WalkTick::default();
        }
        self.light_level = dimming_level.min(CARRY_LIGHT_LEVEL);
        self.collect_worker();
        let due = self
            .last_read_at
            .is_none_or(|t| now.saturating_duration_since(t) >= READ_EVERY);
        if due && self.in_flight.is_none() {
            if let Some(frame) = photo {
                self.spawn_read(frame, now);
            }
        }
        let now_s = self.elapsed_s(now);
        let progress = self.session.hold_still_progress(now_s);
        let ready = self.session.ready_to_start(now_s);
        let wall_redraw = self.maybe_render_wall(progress);
        WalkTick {
            wall_redraw,
            ready_to_start: ready,
        }
    }

    /// Feeds pre-detected tags directly for deterministic unit/UI tests without thread timing.
    #[doc(hidden)]
    pub fn feed_tags_for_test(&mut self, tags: &[Tag], now: Instant) -> WalkTick {
        if !self.active {
            return WalkTick::default();
        }
        let now_s = self.elapsed_s(now);
        self.ingest_read(self.grid, now_s, tags);
        let progress = self.session.hold_still_progress(now_s);
        WalkTick {
            wall_redraw: self.maybe_render_wall(progress),
            ready_to_start: self.session.ready_to_start(now_s),
        }
    }

    fn elapsed_s(&self, now: Instant) -> f64 {
        self.started_at
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64())
    }

    fn collect_worker(&mut self) {
        let Some(rx) = self.in_flight.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(read) => self.ingest_read(read.grid, read.timestamp_s, &read.tags),
            Err(TryRecvError::Empty) => self.in_flight = Some(rx),
            Err(TryRecvError::Disconnected) => {}
        }
    }

    fn ingest_read(&mut self, grid: TagGridChoice, timestamp_s: f64, tags: &[Tag]) {
        if grid != self.grid {
            return;
        }
        self.tags_seen = tags.len();
        if self.grid == TagGridChoice::Small && recommended_grid(tags.len()) == TagGridChoice::Large
        {
            self.small_misses = self.small_misses.saturating_add(1);
            if self.small_misses >= SMALL_MISS_LIMIT && tags.len() < MIN_TAGS_PER_VIEW {
                self.grid = TagGridChoice::Large;
                self.small_misses = 0;
                self.session.reset();
                self.last_wall_step = None;
                return;
            }
        } else {
            self.small_misses = 0;
        }
        let _ = self.session.feed_frame(timestamp_s, tags);
    }

    fn spawn_read(&mut self, frame: &Frame, now: Instant) {
        let pixels = (frame.width as usize).saturating_mul(frame.height as usize);
        if frame.width == 0 || frame.height == 0 || frame.rgba.len() < pixels.saturating_mul(4) {
            return;
        }
        let Some(tag_grid) = TagGrid::new(self.projector_size, self.grid.dot()) else {
            return;
        };
        let grid = self.grid;
        let timestamp_s = self.elapsed_s(now);
        let gray = Gray::from_fn(frame.width, frame.height, |x, y| {
            let idx = (y as usize * frame.width as usize + x as usize) * 4;
            let r = u16::from(frame.rgba[idx]);
            let g = u16::from(frame.rgba[idx + 1]);
            let b = u16::from(frame.rgba[idx + 2]);
            ((r * 77 + g * 150 + b * 29) >> 8) as u8
        });
        let (tx, rx) = channel();
        self.last_read_at = Some(now);
        self.in_flight = Some(rx);
        let started = std::thread::Builder::new()
            .name("lumap-walk-tags".into())
            .spawn(move || {
                let tags = tag_grid.read(&gray);
                let _ = tx.send(WalkRead {
                    grid,
                    timestamp_s,
                    tags,
                });
            });
        if started.is_err() {
            self.in_flight = None;
        }
    }

    fn maybe_render_wall(&mut self, progress: f32) -> Option<Frame> {
        // Quantize countdown ring updates to whole seconds so nothing changes faster than 1 Hz.
        let step = if progress >= 1.0 {
            2
        } else if progress >= 0.5 {
            1
        } else if progress > 0.0 {
            // Show the initial "Hold still... starting" banner once when holding begins.
            3
        } else {
            0
        };
        let key = (self.grid, self.light_level, step);
        if self.last_wall_step == Some(key) {
            return None;
        }
        let tag_grid = TagGrid::new(self.projector_size, self.grid.dot())?;
        let display_progress = match step {
            2 => 1.0,
            1 => 0.5,
            3 => 0.12,
            _ => 0.0,
        };
        let rgba = render_carry_wall(&tag_grid, self.light_level, display_progress);
        self.last_wall_step = Some(key);
        Some(Frame {
            width: rgba.width,
            height: rgba.height,
            rgba: rgba.data,
        })
    }
}

/// Solves a shared camera lens and multi-view poses combining the final scan map with retained
/// carry-the-camera tag views (at most 500 points per view).
pub fn solve_with_scan(scan: &ScanData, views: &[CarryView]) -> Result<MultiPose, NotKnown> {
    if views.is_empty() {
        return Err(NotKnown::TooFew);
    }
    let proj_size = (scan.corr.proj_w, scan.corr.proj_h);
    let mut all_proj: Vec<Vec2> = Vec::new();
    for view in views {
        for tag in &view.tags {
            for corner in tag.projector {
                if !all_proj.iter().any(|p| p.distance(corner) < 0.5) {
                    all_proj.push(corner);
                }
            }
        }
    }
    let seen = Seen {
        corr: &scan.corr,
        map: &scan.map,
        lens: scan.lens(),
    };
    let mut inputs: Vec<ViewInput> = Vec::with_capacity(views.len() + 1);
    let scan_view = stereo_pose::view_from_scan_at(&seen, &all_proj);
    if !scan_view.matches.is_empty() {
        inputs.push(scan_view);
    }
    for view in views {
        let mut matches = Vec::with_capacity(view.tags.len() * 4);
        for tag in &view.tags {
            for i in 0..4 {
                matches.push(ViewMatch {
                    p: tag.projector[i],
                    c: tag.camera[i],
                });
            }
        }
        if matches.len() > MAX_MULTI_VIEW_POINTS {
            let step = matches.len() as f64 / MAX_MULTI_VIEW_POINTS as f64;
            matches = (0..MAX_MULTI_VIEW_POINTS)
                .map(|i| matches[(i as f64 * step).floor() as usize])
                .collect();
        }
        inputs.push(ViewInput {
            size: (scan.corr.cam_w, scan.corr.cam_h),
            matches,
        });
    }
    if inputs.len() < 2 {
        return Err(NotKnown::TooFew);
    }
    let eye = Eye::of(&scan.corr, scan.lens());
    stereo_pose::solve_many(&eye, proj_size, &inputs)
}

impl super::session::ScanSession {
    /// Starts the calm carry-the-camera tag walk on the wall during aiming.
    pub fn start_walk(&mut self, editor: &mut crate::state::Editor, now: Instant) {
        if editor.show_mode || editor.project.blackout {
            return;
        }
        let Some((id, w, h)) = self.projectors.get(self.current).cloned() else {
            return;
        };
        if !editor.open_outputs.contains(&id) {
            editor.open_outputs.push(id.clone());
        }
        if let Some(frame) = self.walk.begin((w, h), self.dimming.level(), now) {
            editor.scan_pattern = Some((id, std::sync::Arc::new(frame)));
        }
        if !matches!(self.phase, super::session::Phase::Adjust(_)) {
            self.phase = super::session::Phase::Adjust(Vec::new());
        }
    }

    /// Stops the carry-the-camera tag walk without discarding an existing scan.
    pub fn stop_walk(&mut self, editor: &mut crate::state::Editor) {
        self.walk.stop();
        if matches!(self.phase, super::session::Phase::Adjust(_)) {
            editor.scan_pattern = None;
        }
    }

    /// Live status snapshot of the carry-the-camera tag walk, when active.
    #[must_use]
    pub fn walk_status(&self, now: Instant) -> Option<WalkStatus> {
        self.walk.is_active().then(|| self.walk.status(now))
    }

    /// Honest finish-sheet line when the walk saw the room from one place only.
    #[must_use]
    pub fn walk_one_place_line(&self) -> Option<&'static str> {
        self.walk.one_place_only_line()
    }

    /// Solved multi-view pose from the carry-the-camera walk, if one succeeded.
    #[must_use]
    pub const fn walk_pose(&self) -> Option<&MultiPose> {
        self.walk.solved_pose()
    }

    /// Feeds pre-detected tags directly into the active walk for headless UI/session tests.
    #[doc(hidden)]
    pub fn feed_walk_tags_for_test(
        &mut self,
        editor: &mut crate::state::Editor,
        tags: &[Tag],
        now: Instant,
    ) {
        let tick = self.walk.feed_tags_for_test(tags, now);
        if let Some(frame) = tick.wall_redraw {
            if let Some((id, _, _)) = self.projectors.get(self.current) {
                editor.scan_pattern = Some((id.clone(), std::sync::Arc::new(frame)));
            }
        }
        if tick.ready_to_start {
            self.accept_from_walk();
        }
    }

    /// Marks the walk finished with one viewpoint only for headless finish-sheet UI tests.
    #[doc(hidden)]
    pub fn set_walk_one_place_for_test(&mut self, one_place: bool) {
        self.walk.mark_one_place_only(one_place);
    }

    /// Freezes retained walk views and starts the full Gray-code scan immediately.
    pub(super) fn accept_from_walk(&mut self) {
        let _ = self.walk.finish();
        self.accept_framing = true;
        self.phase = super::session::Phase::Showing;
        self.shown = false;
        self.led = None;
        self.half_settle_started = None;
        self.half_settle_anchor = None;
        self.half_settle_stable_since = None;
        self.half_settle_done = false;
        self.half_settle_unstable = false;
    }

    /// Advances active carry-the-camera tag tracking while in `Phase::Adjust`.
    pub(super) fn tick_walk(
        &mut self,
        editor: &mut crate::state::Editor,
        hub: &mut crate::camera::CameraHub,
        now: Instant,
    ) {
        let latest = hub
            .ensure(&self.camera, now)
            .and_then(|s| self.watched(s).latest());
        let tick = self.walk.tick(latest.as_deref(), self.dimming.level(), now);
        if let Some(frame) = tick.wall_redraw {
            if let Some((id, _, _)) = self.projectors.get(self.current) {
                editor.scan_pattern = Some((id.clone(), std::sync::Arc::new(frame)));
            }
        }
        if tick.ready_to_start {
            self.accept_from_walk();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn synthetic_tags(shift_x: f64, shift_y: f64) -> Vec<Tag> {
        let mut out = Vec::with_capacity(16);
        for row in 0..4u32 {
            for col in 0..4u32 {
                let id = row * 4 + col;
                let px = f64::from(col) * 100.0 + 50.0;
                let py = f64::from(row) * 100.0 + 50.0;
                let cx = px + shift_x;
                let cy = py + shift_y;
                out.push(Tag {
                    number: id,
                    projector: [
                        Vec2::new(px, py),
                        Vec2::new(px + 40.0, py),
                        Vec2::new(px + 40.0, py + 40.0),
                        Vec2::new(px, py + 40.0),
                    ],
                    camera: [
                        Vec2::new(cx, cy),
                        Vec2::new(cx + 40.0, cy),
                        Vec2::new(cx + 40.0, cy + 40.0),
                        Vec2::new(cx, cy + 40.0),
                    ],
                });
            }
        }
        out
    }

    #[test]
    fn switches_to_large_tags_when_few_small_tags_read() {
        let t0 = Instant::now();
        let mut tracker = WalkTracker::default();
        let initial = tracker.begin((1920, 1080), 255, t0).unwrap();
        assert_eq!(initial.width, 1920);
        // Capped under full brightness.
        assert!(initial.rgba[0] <= CARRY_LIGHT_LEVEL);

        let few: Vec<Tag> = synthetic_tags(0.0, 0.0).into_iter().take(4).collect();
        let _ = tracker.feed_tags_for_test(&few, t0 + Duration::from_millis(250));
        assert_eq!(tracker.status(t0).grid, TagGridChoice::Small);
        let tick = tracker.feed_tags_for_test(&few, t0 + Duration::from_millis(500));
        assert_eq!(tracker.status(t0).grid, TagGridChoice::Large);
        assert!(tick.wall_redraw.is_some(), "wall redraws for large tags");
    }

    #[test]
    fn moving_then_holding_still_starts_automatically_and_still_only_flags_one_place() {
        let t0 = Instant::now();
        let mut tracker = WalkTracker::default();
        let _ = tracker.begin((1920, 1080), 200, t0);
        let v0 = synthetic_tags(0.0, 0.0);
        assert_eq!(tracker.status(t0).message, CARRY_WALL_LINE);
        let _ = tracker.feed_tags_for_test(&v0, t0);
        assert_eq!(tracker.status(t0).kept_views, 1);

        // Hold still for 1 s -> banner switches to HOLD_STILL_LINE, not ready yet.
        let t1 = t0 + Duration::from_secs(1);
        let tick1 = tracker.feed_tags_for_test(&v0, t1);
        assert!(!tick1.ready_to_start);
        assert_eq!(tracker.status(t1).message, HOLD_STILL_LINE);

        // Hold still for 2 s -> ready to start with no click.
        let t2 = t0 + Duration::from_secs(2);
        let tick2 = tracker.feed_tags_for_test(&v0, t2);
        assert!(tick2.ready_to_start);

        let views = tracker.finish();
        assert_eq!(views.len(), 1);
        assert_eq!(tracker.one_place_only_line(), Some(ONE_PLACE_ONLY_LINE));
    }

    #[test]
    fn second_distinct_view_clears_one_place_only_note() {
        let t0 = Instant::now();
        let mut tracker = WalkTracker::default();
        let _ = tracker.begin((1920, 1080), 200, t0);
        let _ = tracker.feed_tags_for_test(&synthetic_tags(0.0, 0.0), t0);
        // Jump to second viewpoint, then settle still.
        let v1 = synthetic_tags(120.0, 0.0);
        let _ = tracker.feed_tags_for_test(&v1, t0 + Duration::from_millis(500));
        let _ = tracker.feed_tags_for_test(&v1, t0 + Duration::from_millis(750));
        let views = tracker.finish();
        assert_eq!(views.len(), 2);
        assert_eq!(tracker.one_place_only_line(), None);
    }
}
