//! Exponential retry backoff and handover deduplication for failing secondary cameras
//! (`camera-second-one-that-fails-is-left-to-rest`).
//!
//! Kept separately from any hub's active stream map so releasing a failed backup camera never
//! erases its rest timer:
//! - Opening/dropping failures rest for `2 s`, doubling to `4 s`, capped at `8 s`.
//! - Auth failures (wrong password on a network camera) rest much longer ([`AUTH_REST_SECS`])
//!   to avoid locking the camera account until the user changes credentials or retries.
//! - Working backup cameras are still selected immediately while a failing one rests.
//! - The handover status line is emitted **once** per backup handover, never repeated when a
//!   flapping backup opens and drops again.
//!
//! Pure, deterministic, no internal clock, no I/O.

use std::collections::BTreeMap;

/// First rest duration after a secondary camera fails to open or drops (seconds).
pub const INITIAL_BACKOFF_SECS: f64 = 2.0;

/// Maximum doubling rest duration for ordinary open/drop failures (seconds).
pub const MAX_BACKOFF_SECS: f64 = 8.0;

/// Long rest duration when a network camera rejects credentials (seconds).
///
/// Prevents repeated retries from locking out the camera account.
pub const AUTH_REST_SECS: f64 = 60.0;

/// Why a secondary camera failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureKind {
    /// Failed to open, went quiet, or dropped after opening.
    OpenOrDrop,
    /// Rejected login credentials (wrong password on a network camera).
    AuthRejected,
}

/// Stored rest state for one failing secondary camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraRestEntry {
    /// Consecutive failed attempts recorded since last success or manual reset.
    pub attempts: u32,
    /// Timestamp (caller seconds) before which this camera should not be retried.
    pub retry_at_secs: f64,
    /// Most recent failure kind.
    pub last_kind: FailureKind,
}

/// Tracks backoff timers independently from active camera stream lifetimes.
#[derive(Debug, Clone, Default)]
pub struct CameraBackoffBook {
    entries: BTreeMap<String, CameraRestEntry>,
    handover_announced: Option<String>,
}

impl CameraBackoffBook {
    /// Creates an empty backoff book.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes the wait duration for the `attempt`-th failure (1-based).
    #[must_use]
    pub fn wait_for_attempt(attempt: u32, kind: FailureKind) -> f64 {
        if matches!(kind, FailureKind::AuthRejected) {
            return AUTH_REST_SECS;
        }
        let shift = attempt.saturating_sub(1).min(8);
        let raw = INITIAL_BACKOFF_SECS * f64::from(1_u32 << shift);
        raw.min(MAX_BACKOFF_SECS)
    }

    /// Records a failure for `camera_id` at explicit caller time `now_secs`.
    ///
    /// Returns the rest duration (seconds) before the next attempt is allowed.
    pub fn record_failure(&mut self, camera_id: &str, now_secs: f64, kind: FailureKind) -> f64 {
        let now = clean_time(now_secs);
        let prev_attempts = self.entries.get(camera_id).map_or(0, |e| e.attempts);
        let attempts = prev_attempts.saturating_add(1);
        let wait = Self::wait_for_attempt(attempts, kind);
        self.entries.insert(
            camera_id.to_owned(),
            CameraRestEntry {
                attempts,
                retry_at_secs: now + wait,
                last_kind: kind,
            },
        );
        wait
    }

    /// Clears backoff after `camera_id` opens cleanly and delivers frames.
    pub fn record_success(&mut self, camera_id: &str) {
        self.entries.remove(camera_id);
    }

    /// Manually resets backoff for `camera_id` (for example after editing its password).
    pub fn reset_camera(&mut self, camera_id: &str) {
        self.entries.remove(camera_id);
    }

    /// True while `camera_id` must be left resting at `now_secs`.
    #[must_use]
    pub fn is_resting(&self, camera_id: &str, now_secs: f64) -> bool {
        let now = clean_time(now_secs);
        self.entries
            .get(camera_id)
            .is_some_and(|e| now < e.retry_at_secs)
    }

    /// Seconds left before `camera_id` may be retried (`0.0` when ready).
    #[must_use]
    pub fn remaining_rest_secs(&self, camera_id: &str, now_secs: f64) -> f64 {
        let now = clean_time(now_secs);
        self.entries
            .get(camera_id)
            .map_or(0.0, |e| (e.retry_at_secs - now).max(0.0))
    }

    /// Stored rest entry for diagnostics, if any.
    #[must_use]
    pub fn entry(&self, camera_id: &str) -> Option<&CameraRestEntry> {
        self.entries.get(camera_id)
    }

    /// Picks the first backup camera candidate not currently resting at `now_secs`.
    #[must_use]
    pub fn pick_backup<'a>(&self, candidates: &'a [String], now_secs: f64) -> Option<&'a str> {
        candidates
            .iter()
            .map(String::as_str)
            .find(|id| !self.is_resting(id, now_secs))
    }

    /// Returns the handover status line **once** when switching to `backup_camera` during an
    /// active main-camera outage; returns `None` if already announced for that camera.
    pub fn announce_handover_once(&mut self, backup_camera: &str) -> Option<String> {
        if self.handover_announced.as_deref() == Some(backup_camera) {
            return None;
        }
        self.handover_announced = Some(backup_camera.to_owned());
        Some(format!(
            "Switched to {backup_camera} while the main camera recovers."
        ))
    }

    /// Clears the handover announcement once the main camera recovers.
    pub fn clear_outage(&mut self) {
        self.handover_announced = None;
    }
}

#[inline]
fn clean_time(t: f64) -> f64 {
    if t.is_finite() && t > 0.0 {
        t
    } else {
        0.0
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn failing_second_camera_rests_and_only_tries_a_few_times_in_ten_seconds() {
        let mut book = CameraBackoffBook::new();
        let candidates = vec!["cam-b".to_owned()];
        let mut attempts = 0_u32;

        // Simulate polling every 0.5 s over 10 s of made-up time.
        for step in 0..=20 {
            let now = f64::from(step) * 0.5;
            if let Some(cam) = book.pick_backup(&candidates, now).map(str::to_owned) {
                attempts += 1;
                let _ = book.record_failure(&cam, now, FailureKind::OpenOrDrop);
            }
        }
        // Attempts occur at t = 0 s (wait 2 s), t = 2 s (wait 4 s), t = 6 s (wait 8 s).
        assert_eq!(attempts, 3);
        assert!(book.is_resting("cam-b", 10.0));
        assert_eq!(book.remaining_rest_secs("cam-b", 10.0), 4.0);
    }

    #[test]
    fn working_third_camera_is_chosen_while_second_camera_rests() {
        let mut book = CameraBackoffBook::new();
        let candidates = vec!["cam-b".to_owned(), "cam-c".to_owned()];
        let wait = book.record_failure("cam-b", 0.0, FailureKind::OpenOrDrop);
        assert_eq!(wait, 2.0);
        assert_eq!(book.pick_backup(&candidates, 0.5), Some("cam-c"));
        // After cam-b rests past 2 s it is eligible again.
        assert_eq!(book.pick_backup(&candidates, 2.0), Some("cam-b"));
    }

    #[test]
    fn auth_failure_rests_long_enough_to_avoid_lockout_and_handover_speaks_once() {
        let mut book = CameraBackoffBook::new();
        let wait = book.record_failure("rtsp-cam", 10.0, FailureKind::AuthRejected);
        assert_eq!(wait, AUTH_REST_SECS);
        assert!(book.is_resting("rtsp-cam", 50.0));

        // Resetting credentials makes it immediately eligible again.
        book.reset_camera("rtsp-cam");
        assert!(!book.is_resting("rtsp-cam", 50.0));

        // Flapping backup camera announces handover only once per outage.
        let first = book.announce_handover_once("cam-b");
        assert!(first.is_some());
        assert_eq!(book.announce_handover_once("cam-b"), None);
        book.clear_outage();
        assert!(book.announce_handover_once("cam-b").is_some());
    }
}
