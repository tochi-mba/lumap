//! Multi-angle camera recording with projector flash-code alignment (`multicam-record-angles`).

use lumap_sources::live_input::camera::CameraStream;
use lumap_sources::record::{Encoders, PART_SUFFIX};
use lumap_sources::Frame;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Leading 6-bit projector flash sync code (`on, off, on, on, off, on`) shown at the start of a
/// multi-camera take so streams with independent clocks align cleanly.
pub const SYNC_FLASH_CODE: [bool; 6] = [true, false, true, true, false, true];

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

fn clean_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['.', ' ']);
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Formats `<show> - take NN - <camera>.mp4` cleanly for all chosen angles.
#[must_use]
pub fn angle_filename(show_name: &str, take: u32, camera_label: &str) -> String {
    let show = clean_segment(show_name, "Show");
    let cam = clean_segment(camera_label, "Camera");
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

    struct OpenAngle<'a> {
        label: &'a str,
        stream: Arc<dyn CameraStream>,
        part: PathBuf,
        done: PathBuf,
        sink: Box<dyn lumap_sources::record::Sink>,
        last_seen: u64,
        written: usize,
        lumas: Vec<f64>,
    }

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
    use lumap_sources::live_input::camera::{
        CameraBackend, CameraInfo, CaptureSettings, FakeCamera,
    };
    use lumap_sources::record::FakeEncoders;

    #[test]
    fn two_camera_recording_writes_both_takes_and_aligns_by_flash_code() {
        let cam_main = FakeCamera::stepped(
            vec![CameraInfo::new("Main", "main")],
            Arc::new(|n| {
                // Flash pulse starts at frame index 2.
                let v = if (2..=4).contains(&n) { 235 } else { 20 };
                Frame::solid(32, 24, [v, v, v, 255])
            }),
        );
        let cam_side = FakeCamera::stepped(
            vec![CameraInfo::new("Side", "side")],
            Arc::new(|n| {
                // Independent clock lags by 3 frames: flash starts at frame index 5.
                let v = if (5..=7).contains(&n) { 235 } else { 20 };
                Frame::solid(32, 24, [v, v, v, 255])
            }),
        );

        let s_main = cam_main.open("main", &CaptureSettings::default()).unwrap();
        let s_side = cam_side.open("side", &CaptureSettings::default()).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let encoders = FakeEncoders::default();

        let takes = std::thread::scope(|scope| {
            let feeder = scope.spawn(|| {
                // Give encoders.start() time to register frame 0 on both streams before advancing
                // on busy macOS CI runners, and keep steps wide so both cameras advance together.
                std::thread::sleep(Duration::from_millis(35));
                for _ in 0..12 {
                    cam_main.advance();
                    cam_side.advance();
                    std::thread::sleep(Duration::from_millis(45));
                }
            });
            let res = record_multi_angle_take(
                dir.path(),
                "Studio Show",
                1,
                "Studio Show",
                &[("Main", s_main), ("Side", s_side)],
                &encoders,
                10,
            );
            let _ = feeder.join();
            res
        })
        .unwrap();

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
