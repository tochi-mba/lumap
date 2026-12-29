//! How far each camera's pictures run behind the projectors: measured by every scan and by the
//! flash at the start of a recording, and kept from one day to the next. A film made the day
//! after the scan still gets its music in step.
//!
//! Kept beside the settings, by the key the camera hub opens the camera by: the delay belongs
//! to the camera and this computer, not to a show.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The file's name beside the settings.
pub const FILE: &str = "camera-times.json";
/// A delay older than this is said to be old: a phone's changes from day to day.
const FRESH: Duration = Duration::from_hours(12);

/// What measured a delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// A scan of the room.
    Scan,
    /// The projectors' flash at the start of a recording.
    Flash,
}

/// One camera's delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timing {
    lag_ms: u64,
    /// Seconds since 1970.
    at: u64,
    /// What measured it.
    pub how: How,
}

impl Timing {
    /// A delay measured at `now`.
    #[must_use]
    pub fn new(lag: Duration, how: How, now: SystemTime) -> Self {
        Self {
            lag_ms: u64::try_from(lag.as_millis()).unwrap_or(u64::MAX),
            at: seconds(now),
            how,
        }
    }

    /// The delay.
    #[must_use]
    pub const fn lag(&self) -> Duration {
        Duration::from_millis(self.lag_ms)
    }

    /// The delay in whole milliseconds.
    #[must_use]
    pub const fn as_ms(&self) -> u64 {
        self.lag_ms
    }

    /// The readout under a camera.
    #[must_use]
    pub fn words(&self, now: SystemTime) -> String {
        let by = match self.how {
            How::Scan => "the last scan",
            How::Flash => "the flash of a recording",
        };
        let old = Duration::from_secs(seconds(now).saturating_sub(self.at));
        let when = if old < FRESH {
            String::new()
        } else {
            match old.as_secs() / 86_400 {
                0 => ", some hours ago".into(),
                1 => ", a day ago".into(),
                n => format!(", {n} days ago"),
            }
        };
        format!(
            "Runs {} ms behind the projectors (measured by {by}{when}).",
            self.lag_ms
        )
    }
}

fn seconds(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Every camera's delay, by the key the hub opens it by.
#[derive(Debug, Default)]
pub struct CameraTimes {
    by: BTreeMap<String, Timing>,
    file: Option<PathBuf>,
}

impl CameraTimes {
    /// The delays kept in `file`, which every new one is written to from now on. A file that
    /// cannot be read is an empty one.
    #[must_use]
    pub fn open(file: &Path) -> Self {
        let by = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            by,
            file: Some(file.to_path_buf()),
        }
    }

    /// `camera`'s delay, when it was ever measured.
    #[must_use]
    pub fn get(&self, camera: &str) -> Option<&Timing> {
        self.by.get(camera)
    }

    /// `camera`'s measured delay in milliseconds, or `0` when not yet measured.
    #[must_use]
    pub fn lag_ms(&self, camera: &str) -> u64 {
        self.by.get(camera).map_or(0, Timing::as_ms)
    }

    /// Keeps `camera`'s delay.
    pub fn note(&mut self, camera: &str, timing: Timing) {
        self.by.insert(camera.to_string(), timing);
        if let Some(file) = &self.file {
            if let Err(e) = write(file, &self.by) {
                log::warn!("cannot keep the cameras' delays in {}: {e}", file.display());
            }
        }
    }
}

/// Written beside the file and put in its place, so it is never found half written.
fn write(file: &Path, by: &BTreeMap<String, Timing>) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec_pretty(by)?)?;
    std::fs::rename(&temp, file)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_delay_is_found_again_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("new folder").join(FILE);
        let now = SystemTime::now();
        let mut times = CameraTimes::open(&file);
        assert_eq!(times.get("Phone"), None);
        times.note(
            "Phone",
            Timing::new(Duration::from_millis(1180), How::Scan, now),
        );
        times.note(
            "Sofa",
            Timing::new(Duration::from_millis(240), How::Flash, now),
        );
        let again = CameraTimes::open(&file);
        assert_eq!(
            again.get("Phone").map(Timing::lag),
            Some(Duration::from_millis(1180))
        );
        assert_eq!(again.get("Sofa"), times.get("Sofa"));
        std::fs::write(&file, "not a list").unwrap();
        assert_eq!(CameraTimes::open(&file).get("Phone"), None);
    }

    #[test]
    fn the_words_say_what_measured_it_and_when_it_is_old() {
        let now = SystemTime::now();
        let timing = Timing::new(Duration::from_millis(640), How::Scan, now);
        assert_eq!(
            timing.words(now),
            "Runs 640 ms behind the projectors (measured by the last scan)."
        );
        let later = |hours| timing.words(now + Duration::from_hours(hours));
        assert!(later(13).contains("the last scan, some hours ago"));
        assert!(later(30).contains(", a day ago"));
        assert!(later(60).contains(", 2 days ago"));
        let flash = Timing::new(Duration::ZERO, How::Flash, now);
        assert!(flash.words(now).contains("the flash of a recording"));
    }
}
