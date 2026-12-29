//! Persistence and end-of-scan six-photo capture for [`PackedWallReturn`]
//! (`what-the-wall-gives-back`).
//!
//! At the end of a full room scan or re-alignment, the projector shows six plain pictures in
//! order (red, green, blue, white, half grey, black), each held for at least a third of a second
//! and never repeated, with white capped at the scan's own dimming level. The resulting 3x3
//! colour-return matrix per projector pixel is packed to 10 bytes per pixel in `wall_return.bin`.
//! Scans saved without it continue to load with `gives_back: None`.

use crate::state::Editor;
use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::Frame;
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::room_fields::wall_return::{
    build_unlit_mask, PackedWallReturn, DEFAULT_UNLIT_MAX_LIFT,
};
use lumap_vision::room_fields::{ColourPhotos, GivesBack};
use lumap_vision::{Gray, Rgba};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Compact binary file stored beside `scan.toml` holding the measured wall colour return.
pub const WALL_RETURN_FILE: &str = "wall_return.bin";
/// Plain-English progress line shown while taking the six colour photos.
pub const MEASURING_COLOUR_LINE: &str = "Measuring the colours of your room";
/// Re-exported prompt shown by features that need wall colour return on an older scan.
pub use lumap_vision::room_fields::wall_return::RESCAN_FOR_COLOUR_MSG;

/// Number of plain pictures taken to measure wall colour return (R, G, B, white, grey, black).
pub const COLOUR_SHOTS: usize = 6;
/// Minimum hold per colour picture (just over a third of a second: under 3 changes per second).
pub const COLOUR_HOLD: Duration = Duration::from_millis(340);
/// Extra settle margin added on top of camera lag when estimating capture duration.
const LAG_MARGIN: Duration = Duration::from_millis(120);

/// State machine driving the six plain colour photos at the end of one projector's scan.
#[derive(Debug, Default)]
pub(super) struct ColourProbe {
    /// Active shot index (`0..COLOUR_SHOTS`) while capturing, or `None` when idle.
    step: Option<usize>,
    /// True once all six shots completed for the current projector (or skipped).
    done: bool,
    /// When the current shot's frame was placed on the projector.
    shown_at: Option<Instant>,
    /// `frames_seen` when the current shot went up, so only a fresh frame is accepted.
    seen_at_show: u64,
    /// Captured photos in `[red, green, blue, white, grey, black]` order.
    photos: [Option<Rgba>; COLOUR_SHOTS],
}

impl ColourProbe {
    /// True while the current projector still needs its six colour shots after the stripes.
    pub(super) fn should_run(&self) -> bool {
        !self.done && self.step.is_none()
    }

    /// True while one of the six colour shots is currently being captured.
    pub(super) fn is_active(&self) -> bool {
        self.step.is_some()
    }

    /// Begins the six-photo sequence for the current projector.
    pub(super) fn begin(&mut self) {
        self.step = Some(0);
        self.done = false;
        self.shown_at = None;
        self.seen_at_show = 0;
        self.photos = std::array::from_fn(|_| None);
    }

    /// Resets the probe for the next projector.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Takes the finished six photos once complete, clearing internal storage.
    pub(super) fn take_photos(&mut self) -> Option<[Rgba; COLOUR_SHOTS]> {
        if self.photos.iter().all(Option::is_some) {
            let taken = std::array::from_fn(|i| self.photos[i].take());
            let mut out = Vec::with_capacity(COLOUR_SHOTS);
            for photo in taken.into_iter().flatten() {
                out.push(photo);
            }
            out.try_into().ok()
        } else {
            None
        }
    }

    /// Advances the six-photo capture by one frame. Returns `true` when all six shots finished
    /// and the caller should finish the projector.
    pub(super) fn tick(
        &mut self,
        editor: &mut Editor,
        stream: &dyn CameraStream,
        id: &str,
        (w, h): (u32, u32),
        dim: u8,
        lag: Duration,
        now: Instant,
    ) -> bool {
        let Some(step) = self.step else {
            return false;
        };
        if self.shown_at.is_none() {
            let frame = colour_frame(step, w, h, dim);
            editor.scan_pattern = Some((id.to_string(), Arc::new(frame)));
            self.shown_at = Some(now);
            self.seen_at_show = stream.frames_seen();
            return false;
        }
        let Some(shown_at) = self.shown_at else {
            return false;
        };
        let hold = COLOUR_HOLD.max(lag.saturating_add(LAG_MARGIN));
        if now.duration_since(shown_at) < hold || stream.frames_seen() <= self.seen_at_show {
            return false;
        }
        let Some(fresh) = stream.latest() else {
            return false;
        };
        let rgba = Rgba {
            width: fresh.width,
            height: fresh.height,
            data: fresh.rgba.clone(),
        };
        if let Some(slot) = self.photos.get_mut(step) {
            *slot = Some(rgba);
        }
        self.shown_at = None;
        let next = step + 1;
        if next >= COLOUR_SHOTS {
            self.step = None;
            self.done = true;
            return true;
        }
        self.step = Some(next);
        false
    }
}

/// Returns the solid RGB colour for shot `step`, capped at `dim` so white is never brighter
/// than the scan's own white photo.
#[must_use]
pub fn colour_for_shot(step: usize, dim: u8) -> [u8; 3] {
    let half = dim / 2;
    match step {
        0 => [dim, 0, 0],
        1 => [0, dim, 0],
        2 => [0, 0, dim],
        3 => [dim, dim, dim],
        4 => [half, half, half],
        _ => [0, 0, 0],
    }
}

fn colour_frame(step: usize, w: u32, h: u32, dim: u8) -> Frame {
    let [r, g, b] = colour_for_shot(step, dim);
    Frame::solid(w, h, [r, g, b, 255])
}

/// Computes and packs the 3x3 wall colour-return matrix from the six photos and scan map.
/// Tries locked-exposure measurement first, falling back to unlit-border scaling if needed.
#[must_use]
pub fn measure(
    photos: &[Rgba; COLOUR_SHOTS],
    white: &Gray,
    black: &Gray,
    map: &ProjectorMap,
) -> Option<PackedWallReturn> {
    let cp = ColourPhotos {
        red: &photos[0],
        green: &photos[1],
        blue: &photos[2],
        white: &photos[3],
        grey: &photos[4],
        black: &photos[5],
    };
    if let Some(gb) = GivesBack::measure(&cp, None, map) {
        return Some(PackedWallReturn::pack(&gb));
    }
    let unlit = build_unlit_mask(white, black, DEFAULT_UNLIT_MAX_LIFT);
    GivesBack::measure(&cp, Some(&unlit), map).map(|gb| PackedWallReturn::pack(&gb))
}

/// Atomically writes `wall` to `<folder>/wall_return.bin`.
pub fn save(folder: &Path, wall: &PackedWallReturn) -> Result<(), String> {
    let target = folder.join(WALL_RETURN_FILE);
    let tmp = folder.join(format!(".{WALL_RETURN_FILE}.tmp"));
    let bytes = wall.to_bytes();
    if let Err(err) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.to_string());
    }
    if let Err(err) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.to_string());
    }
    Ok(())
}

/// Loads `<folder>/wall_return.bin` when present and valid. Missing files return `None` so older
/// scans continue to open normally.
#[must_use]
pub fn load(folder: &Path) -> Option<PackedWallReturn> {
    let path = folder.join(WALL_RETURN_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(err) => {
            log::warn!(target: "lumap::scan", "failed to read {}: {err}", path.display());
            return None;
        }
    };
    match PackedWallReturn::from_bytes(&bytes) {
        Ok(wall) => Some(wall),
        Err(err) => {
            log::warn!(target: "lumap::scan", "ignoring invalid {}: {err}", path.display());
            None
        }
    }
}

/// Estimated time added by the six plain colour shots for a camera running `behind` the
/// projector.
#[must_use]
pub fn estimate_duration(behind: Duration) -> Duration {
    let per_shot = COLOUR_HOLD.max(behind.saturating_add(LAG_MARGIN));
    per_shot.mul_f64(COLOUR_SHOTS as f64)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_sources::live_input::camera::CameraStream;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct MockStream {
        seen: AtomicU64,
        frame: std::sync::Mutex<Arc<Frame>>,
    }

    impl MockStream {
        fn new(w: u32, h: u32) -> Self {
            Self {
                seen: AtomicU64::new(0),
                frame: std::sync::Mutex::new(Arc::new(Frame::solid(w, h, [10, 10, 10, 255]))),
            }
        }

        fn push(&self, rgb: [u8; 3]) {
            let f = Arc::new(Frame::solid(8, 6, [rgb[0], rgb[1], rgb[2], 255]));
            *self.frame.lock().unwrap() = f;
            self.seen.fetch_add(1, Ordering::Relaxed);
        }
    }

    impl CameraStream for MockStream {
        fn size(&self) -> (u32, u32) {
            (8, 6)
        }
        fn frames_seen(&self) -> u64 {
            self.seen.load(Ordering::Relaxed)
        }
        fn latest(&self) -> Option<Arc<Frame>> {
            Some(Arc::clone(&self.frame.lock().unwrap()))
        }
        fn name(&self) -> &str {
            "mock"
        }
        fn error(&self) -> Option<String> {
            None
        }
        fn stop(&self, _: &str) {}
    }

    fn sample_gives_back() -> PackedWallReturn {
        let mut cam = vec![[f32::NAN; 2]; 8];
        cam[0] = [1.5, 1.0];
        let map = ProjectorMap {
            proj_w: 4,
            proj_h: 2,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let solid = |r: u8, g: u8, b: u8| Rgba {
            width: 4,
            height: 2,
            data: [r, g, b, 255].repeat(8),
        };
        let photos = [
            solid(200, 10, 10),
            solid(10, 180, 10),
            solid(10, 10, 170),
            solid(210, 190, 180),
            solid(145, 130, 125),
            solid(8, 8, 8),
        ];
        let white = Gray::from_fn(4, 2, |_, _| 200);
        let black = Gray::from_fn(4, 2, |_, _| 8);
        measure(&photos, &white, &black, &map).unwrap()
    }

    #[test]
    fn packed_wall_return_saves_loads_and_preserves_unknown_spots() {
        let dir = tempfile::tempdir().unwrap();
        let mut scan = crate::scan::leaning_scan("left");
        scan.folder = dir.path().to_path_buf();
        let packed = sample_gives_back();
        assert!(packed.get(0, 0).is_some());
        assert!(packed.get(2, 1).is_none());
        scan.gives_back = Some(packed.clone());
        scan.save(&Rgba::from_gray(&scan.white)).unwrap();
        assert!(dir.path().join(WALL_RETURN_FILE).is_file());

        let loaded = crate::scan::ScanData::load("left", dir.path()).unwrap();
        assert_eq!(loaded.gives_back, Some(packed));
        assert!(loaded.gives_back.as_ref().unwrap().get(2, 1).is_none());
    }

    #[test]
    fn old_scan_without_wall_return_file_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let mut scan = crate::scan::leaning_scan("left");
        scan.folder = dir.path().to_path_buf();
        scan.gives_back = None;
        scan.save(&Rgba::from_gray(&scan.white)).unwrap();
        assert!(!dir.path().join(WALL_RETURN_FILE).exists());

        let loaded = crate::scan::ScanData::load("left", dir.path()).unwrap();
        assert!(loaded.gives_back.is_none());
    }

    #[test]
    fn colour_probe_runs_six_distinct_shots_and_holds_third_second() {
        let mut editor = Editor::new(lumap_core::project::Project::default(), None);
        let stream = MockStream::new(8, 6);
        let mut probe = ColourProbe::default();
        probe.begin();
        assert!(probe.is_active());
        let mut now = Instant::now();
        let mut shown = Vec::new();
        let mut finished = false;
        for step in 0..COLOUR_SHOTS {
            assert!(!probe.tick(
                &mut editor,
                &stream,
                "p",
                (8, 6),
                200,
                Duration::ZERO,
                now
            ));
            let f = editor.scan_pattern.as_ref().unwrap().1.clone();
            shown.push(f.pixel(0, 0));
            // Too soon (100 ms): must still wait.
            stream.push([step as u8 * 30, 20, 30]);
            assert!(!probe.tick(
                &mut editor,
                &stream,
                "p",
                (8, 6),
                200,
                Duration::ZERO,
                now + Duration::from_millis(100),
            ));
            // After COLOUR_HOLD with a fresh frame: captures and advances.
            now += COLOUR_HOLD;
            finished = probe.tick(&mut editor, &stream, "p", (8, 6), 200, Duration::ZERO, now);
        }
        assert!(finished);
        assert!(!probe.is_active());
        assert_eq!(shown.len(), COLOUR_SHOTS);
        assert_eq!(shown[0], [200, 0, 0, 255]);
        assert_eq!(shown[3], [200, 200, 200, 255], "white capped at scan dim");
        assert_eq!(shown[4], [100, 100, 100, 255], "half grey");
        assert_eq!(shown[5], [0, 0, 0, 255]);
        let photos = probe.take_photos().unwrap();
        assert_eq!(photos.len(), COLOUR_SHOTS);
        assert_eq!(MEASURING_COLOUR_LINE, "Measuring the colours of your room");
    }
}
