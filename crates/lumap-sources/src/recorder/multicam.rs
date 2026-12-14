//! Multi-angle camera recording with projector flash-code alignment (`multicam-record-angles`).

use super::files;
use crate::live_input::camera::CameraStream;
use crate::record::{Encoders, PART_SUFFIX};
use crate::Frame;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Leading 6-bit projector flash sync code (`on, off, on, on, off, on`) shown at the start of a
/// multi-camera take so streams with independent clocks align cleanly.
pub const SYNC_FLASH_CODE: [bool; 6] = [true, false, true, true, false, true];

/// Whether the projectors are lit `since` the sync flash began: the bits of
/// [`SYNC_FLASH_CODE`] one after another over [`super::angles::FLASH`]; `None` once it is over.
#[must_use]
pub fn flash_lit(since: Duration) -> Option<bool> {
    let whole = super::angles::FLASH.as_micros();
    let at = since.as_micros();
    if at >= whole {
        return None;
    }
    let bit = usize::try_from(at * SYNC_FLASH_CODE.len() as u128 / whole).ok()?;
    SYNC_FLASH_CODE.get(bit).copied()
}

/// Summary of one camera angle written during a multi-camera recording take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AngleTakeResult {
    /// Human/device camera label.
    pub camera: String,
    /// Final `.mp4` path (`<show> - take NN - <camera>.mp4`).
    pub path: PathBuf,
    /// Total video frames written to this angle's encoder.
    pub frames_written: usize,
    /// Index of the detected leading flash pulse in this stream (`None` if no flash seen).
    pub flash_frame: Option<usize>,
    /// Frame offset relative to camera 0 (`self.flash_frame - cam0.flash_frame`).
    pub sync_offset_frames: i64,
}

/// Formats `<show> - take NN - <camera>.mp4` cleanly for all chosen angles: the show's name
/// as the show's own camera's take is named ([`files::clean_name`]), so the takes browser
/// groups them, and the camera's by the same rules (no control character, nothing Windows
/// refuses, no device name).
#[must_use]
pub fn angle_filename(show_name: &str, take: u32, camera_label: &str) -> String {
    let show = files::clean_name(show_name);
    let cam = files::clean_segment(camera_label, "camera");
    format!("{show} - take {take:02} - {cam}.mp4")
}

/// Computes mean 8-bit luminance (`0..255`) for flash-code detection.
#[must_use]
pub fn frame_mean_luma(frame: &Frame) -> f64 {
    let mut sum = 0u64;
    let mut count = 0u64;
    for px in frame.rgba.chunks_exact(4) {
        sum += u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2]);
        count += 3;
    }
    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}

/// Finds the leading flash-code rising edge frame index from a per-frame luminance series.
#[must_use]
pub fn detect_flash_start_frame(luma_means: &[f64]) -> Option<usize> {
    if luma_means.len() < 2 {
        return None;
    }
    let min_l = luma_means.iter().copied().fold(f64::INFINITY, f64::min);
    let max_l = luma_means.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max_l - min_l) < 18.0 {
        return None;
    }
    let threshold = min_l + (max_l - min_l) * 0.55;
    (1..luma_means.len()).find(|&i| luma_means[i] >= threshold && luma_means[i - 1] < threshold)
}

struct OpenAngle<'a> {
    label: &'a str,
    stream: Arc<dyn CameraStream>,
    part: PathBuf,
    done: PathBuf,
    sink: Box<dyn crate::record::Sink>,
    last_seen: u64,
    written: usize,
    lumas: Vec<f64>,
}

/// Records simultaneous takes from every stream in `streams` (lifting any single-camera limit),
/// detects each camera's leading projector flash frame, and computes inter-angle sync offsets.
pub fn record_multi_angle_take(
    dir: &Path,
    show_name: &str,
    take: u32,
    title: &str,
    streams: &[(&str, Arc<dyn CameraStream>)],
    encoders: &dyn Encoders,
    max_frames: usize,
) -> Result<Vec<AngleTakeResult>, String> {
    if streams.is_empty() {
        return Err("No camera streams selected for multi-angle recording.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create recordings folder: {e}"))?;

    let mut open = Vec::with_capacity(streams.len());
    for (label, stream) in streams {
        let done_name = angle_filename(show_name, take, label);
        let done = dir.join(&done_name);
        let part_name = done_name.strip_suffix(".mp4").map_or_else(
            || format!("{done_name}{PART_SUFFIX}"),
            |s| format!("{s}{PART_SUFFIX}"),
        );
        let part = dir.join(part_name);
        let size = stream.size();
        let sink = encoders.start(size, title, &part)?;
        open.push(OpenAngle {
            label,
            stream: Arc::clone(stream),
            part,
            done,
            sink,
            last_seen: 0,
            written: 0,
            lumas: Vec::new(),
        });
    }

    let deadline = Instant::now() + Duration::from_secs(4);
    while open.iter().any(|a| a.written < max_frames) && Instant::now() < deadline {
        let mut progressed = false;
        for angle in &mut open {
            if angle.written >= max_frames {
                continue;
            }
            let seen = angle.stream.frames_seen();
            if seen > angle.last_seen {
                angle.last_seen = seen;
                if let Some(frame) = angle.stream.latest() {
                    angle.lumas.push(frame_mean_luma(&frame));
                    angle.sink.write(&frame)?;
                    angle.written += 1;
                    progressed = true;
                }
            }
        }
        if !progressed {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    let mut raw_results = Vec::with_capacity(open.len());
    for angle in open {
        angle.sink.finish(Duration::from_secs(5))?;
        encoders.tidy(&angle.part, &angle.done)?;
        let flash_frame = detect_flash_start_frame(&angle.lumas);
        raw_results.push((
            angle.label.to_string(),
            angle.done,
            angle.written,
            flash_frame,
        ));
    }

    let base_flash = raw_results.first().and_then(|r| r.3);
    let results = raw_results
        .into_iter()
        .map(|(camera, path, frames_written, flash_frame)| {
            let sync_offset_frames = match (flash_frame, base_flash) {
                (Some(f), Some(b)) => f as i64 - b as i64,
                _ => 0,
            };
            AngleTakeResult {
                camera,
                path,
                frames_written,
                flash_frame,
                sync_offset_frames,
            }
        })
        .collect();
    Ok(results)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::record::FakeEncoders;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A camera whose every look shows a new frame: frame `n` is `paint(n)`, and asking how many
    /// frames it has seen moves it on by one. The recorder polls, so it gets every frame in
    /// order with no thread and no clock (a feeder thread stepping on a sleep let a loaded
    /// runner's recorder miss a frame of one camera and shift its flash).
    struct Scripted {
        name: String,
        seen: AtomicU64,
        paint: fn(u64) -> u8,
    }

    impl CameraStream for Scripted {
        fn latest(&self) -> Option<Arc<Frame>> {
            let n = self.seen.load(Ordering::SeqCst).checked_sub(1)?;
            let v = (self.paint)(n);
            Some(Arc::new(Frame::solid(32, 24, [v, v, v, 255])))
        }
        fn frames_seen(&self) -> u64 {
            self.seen.fetch_add(1, Ordering::SeqCst) + 1
        }
        fn size(&self) -> (u32, u32) {
            (32, 24)
        }
        fn name(&self) -> &str {
            &self.name
        }
        fn error(&self) -> Option<String> {
            None
        }
        fn stop(&self, _why: &str) {}
    }

    fn scripted(name: &str, paint: fn(u64) -> u8) -> Arc<dyn CameraStream> {
        Arc::new(Scripted {
            name: name.into(),
            seen: AtomicU64::new(0),
            paint,
        })
    }

    #[test]
    fn the_sync_flash_shows_its_code_bit_by_bit_for_half_a_second() {
        let lit: Vec<Option<bool>> = (0..7)
            .map(|i| flash_lit(Duration::from_micros(i * 500_000 / 6 + 1000)))
            .collect();
        let code: Vec<Option<bool>> = SYNC_FLASH_CODE.iter().copied().map(Some).collect();
        assert_eq!(&lit[..6], code.as_slice());
        assert_eq!(lit[6], None);
        assert_eq!(flash_lit(Duration::ZERO), Some(true));
        assert_eq!(flash_lit(Duration::from_millis(500)), None);
        assert_eq!(flash_lit(Duration::from_secs(9)), None);
    }

    #[test]
    fn an_angles_file_name_has_no_control_character_and_no_device_name() {
        assert_eq!(
            angle_filename("Dream", 3, "cam\tA"),
            "Dream - take 03 - cam A.mp4"
        );
        assert_eq!(
            angle_filename("Dream", 3, "CON"),
            "Dream - take 03 - CON camera.mp4"
        );
        assert_eq!(
            angle_filename("CON", 1, "com1"),
            "CON show - take 01 - com1 camera.mp4"
        );
        assert_eq!(
            angle_filename("Dre\nam\u{7}", 12, "\u{1b}Side: <left>\r\n"),
            "Dre am - take 12 - Side left.mp4"
        );
        assert_eq!(angle_filename("  ", 1, "\t"), "show - take 01 - camera.mp4");
        for name in [
            angle_filename("a\u{0}b", 1, "c\u{7f}d"),
            angle_filename("NUL", 2, "aux"),
            angle_filename("LPT9", 3, "PRN"),
        ] {
            assert!(!name.chars().any(char::is_control), "{name:?}");
            let stems: Vec<&str> = name.trim_end_matches(".mp4").split(" - ").collect();
            for stem in [stems[0], stems[2]] {
                let upper = stem.to_uppercase();
                assert!(
                    !["CON", "PRN", "AUX", "NUL", "COM1", "LPT9"].contains(&upper.as_str()),
                    "{name:?}"
                );
            }
        }
    }

    #[test]
    fn two_camera_recording_writes_both_takes_and_aligns_by_flash_code() {
        // Flash pulse starts at frame index 2.
        let s_main = scripted("Main", |n| if (2..=4).contains(&n) { 235 } else { 20 });
        // Independent clock lags by 3 frames: flash starts at frame index 5.
        let s_side = scripted("Side", |n| if (5..=7).contains(&n) { 235 } else { 20 });
        let dir = tempfile::tempdir().unwrap();
        let encoders = FakeEncoders::default();

        let takes = record_multi_angle_take(
            dir.path(),
            "Studio Show",
            1,
            "Studio Show",
            &[("Main", s_main), ("Side", s_side)],
            &encoders,
            10,
        )
        .unwrap();

        assert_eq!(takes[0].frames_written, 10);
        assert_eq!(takes[1].frames_written, 10);
        assert_eq!(takes.len(), 2);
        assert!(takes[0]
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("Studio Show - take 01 - Main.mp4"));
        assert!(takes[1]
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("Studio Show - take 01 - Side.mp4"));
        assert!(takes[0].path.is_file());
        assert!(takes[1].path.is_file());
        assert!(takes[0].flash_frame.is_some());
        assert!(takes[1].flash_frame.is_some());
        assert_eq!(takes[0].sync_offset_frames, 0);
        // Side camera flash occurred 3 frames later than Main camera's flash.
        assert_eq!(takes[1].sync_offset_frames, 3);
    }
}
