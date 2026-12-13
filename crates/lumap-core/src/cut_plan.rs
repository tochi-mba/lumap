//! Plan beat-aligned multi-camera edits without re-rendering video frames.
//!
//! Reads per-bar musical energy and switches angles on bar lines—holding a wide shot on quiet
//! passages, stepping through available angles on energetic bars, and emitting stream-copy
//! `ffmpeg` arguments (`-c copy`) plus a concat manifest targeting `<show> - take NN - cut.mp4`.

use std::path::{Path, PathBuf};

/// Recorded camera angle available for cutting into a final edit.
#[derive(Debug, Clone, PartialEq)]
pub struct AngleSource {
    /// Camera label (`main`, `aux-1`, etc.).
    pub label: String,
    /// Path to this camera's MP4 file.
    pub path: PathBuf,
    /// Whether this camera frames the full wide room (held during quiet bars).
    pub is_wide: bool,
    /// Offset in seconds where the projector sync flash appears inside this file.
    pub sync_offset_secs: f64,
}

/// Musical bar window and normalized intensity score from the show's autoshow track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarEnergy {
    /// Show-timeline start timestamp in seconds.
    pub start_secs: f64,
    /// Show-timeline end timestamp in seconds.
    pub end_secs: f64,
    /// Normalized loudness/activity energy in `0.0..=1.0`.
    pub energy: f32,
}

/// One trimmed source piece inside a planned `ffmpeg` concat edit.
#[derive(Debug, Clone, PartialEq)]
pub struct CutSegment {
    /// Index of the selected [`AngleSource`].
    pub angle_index: usize,
    /// Path of the selected angle MP4.
    pub path: PathBuf,
    /// Trim start inside `path` in seconds (`timeline_start + sync_offset_secs`).
    pub in_secs: f64,
    /// Trim end inside `path` in seconds (`timeline_end + sync_offset_secs`).
    pub out_secs: f64,
}

fn sanitize_part(raw: &str) -> String {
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
    if cleaned.is_empty() {
        "show".to_string()
    } else {
        cleaned
    }
}

/// Build the cut-edit output filename: `<show> - take NN - cut.mp4`.
pub fn cut_filename(show_name: &str, take_number: u32) -> String {
    let show = sanitize_part(show_name);
    format!("{show} - take {take_number:02} - cut.mp4")
}

/// Plan bar-aligned cuts across recorded camera angles.
///
/// - Cuts occur strictly on bar boundaries (`start_secs..end_secs`).
/// - Quiet bars (`energy < quiet_threshold`) hold the widest camera angle (`is_wide == true`,
///   falling back to index `0`).
/// - Energetic bars step round-robin through the angle list so the cut does not stay stuck on a
///   single camera.
/// - Adjacent bars that pick the same angle are coalesced into one uninterrupted trim segment.
pub fn plan_beat_cuts(
    angles: &[AngleSource],
    bars: &[BarEnergy],
    quiet_threshold: f32,
) -> Vec<CutSegment> {
    if angles.is_empty() || bars.is_empty() {
        return Vec::new();
    }

    let wide_idx = angles.iter().position(|a| a.is_wide).unwrap_or(0);
    let mut out: Vec<CutSegment> = Vec::new();
    let mut hot_step = 0usize;

    for bar in bars {
        if !bar.start_secs.is_finite()
            || !bar.end_secs.is_finite()
            || bar.end_secs <= bar.start_secs
        {
            continue;
        }
        let chosen_idx = if bar.energy < quiet_threshold {
            wide_idx
        } else {
            let idx = (wide_idx + 1 + hot_step) % angles.len();
            hot_step = hot_step.wrapping_add(1);
            idx
        };

        let offset = if angles[chosen_idx].sync_offset_secs.is_finite() {
            angles[chosen_idx].sync_offset_secs.max(0.0)
        } else {
            0.0
        };
        let in_secs = (bar.start_secs + offset).max(0.0);
        let out_secs = (bar.end_secs + offset).max(in_secs);

        if let Some(prev) = out.last_mut() {
            if prev.angle_index == chosen_idx && (prev.out_secs - in_secs).abs() < 1e-6 {
                prev.out_secs = out_secs;
                continue;
            }
        }

        out.push(CutSegment {
            angle_index: chosen_idx,
            path: angles[chosen_idx].path.clone(),
            in_secs,
            out_secs,
        });
    }

    out
}

/// Build `ffmpeg` CLI arguments that trim one segment with stream-copy (`-c copy`, no re-render).
pub fn build_ffmpeg_trim_args(segment: &CutSegment, out_piece: &Path) -> Vec<String> {
    let duration = (segment.out_secs - segment.in_secs).max(0.0);
    vec![
        "-y".to_string(),
        "-ss".to_string(),
        format!("{:.3}", segment.in_secs),
        "-t".to_string(),
        format!("{duration:.3}"),
        "-i".to_string(),
        segment.path.display().to_string(),
        "-c".to_string(),
        "copy".to_string(),
        "-avoid_negative_ts".to_string(),
        "make_zero".to_string(),
        out_piece.display().to_string(),
    ]
}

/// Build an `ffmpeg` concat demuxer playlist referencing each cut piece with zero re-encoding.
pub fn build_ffmpeg_concat_manifest(piece_paths: &[PathBuf]) -> String {
    let mut lines = Vec::with_capacity(piece_paths.len());
    for path in piece_paths {
        let escaped = path.display().to_string().replace('\'', "'\\''");
        lines.push(format!("file '{escaped}'"));
    }
    lines.join("\n")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn cuts_on_bars_holds_wide_in_quiet_passages_and_copies_streams() {
        assert_eq!(
            cut_filename("Room Show", 3),
            "Room Show - take 03 - cut.mp4"
        );

        let angles = vec![
            AngleSource {
                label: "closeup".into(),
                path: PathBuf::from("take03-closeup.mp4"),
                is_wide: false,
                sync_offset_secs: 0.25,
            },
            AngleSource {
                label: "wide".into(),
                path: PathBuf::from("take03-wide.mp4"),
                is_wide: true,
                sync_offset_secs: 0.10,
            },
            AngleSource {
                label: "side".into(),
                path: PathBuf::from("take03-side.mp4"),
                is_wide: false,
                sync_offset_secs: 0.50,
            },
        ];

        let bars = vec![
            BarEnergy {
                start_secs: 0.0,
                end_secs: 2.0,
                energy: 0.15,
            },
            BarEnergy {
                start_secs: 2.0,
                end_secs: 4.0,
                energy: 0.20,
            },
            BarEnergy {
                start_secs: 4.0,
                end_secs: 6.0,
                energy: 0.85,
            },
            BarEnergy {
                start_secs: 6.0,
                end_secs: 8.0,
                energy: 0.90,
            },
        ];

        let segs = plan_beat_cuts(&angles, &bars, 0.35);
        // First two quiet bars merge onto wide (index 1), then bars 3 & 4 switch onto side & closeup.
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[0].angle_index, 1);
        assert!((segs[0].in_secs - 0.10).abs() < 1e-6);
        assert!((segs[0].out_secs - 4.10).abs() < 1e-6);

        assert_eq!(segs[1].angle_index, 2);
        assert!((segs[1].in_secs - 4.50).abs() < 1e-6);
        assert!((segs[1].out_secs - 6.50).abs() < 1e-6);

        assert_eq!(segs[2].angle_index, 0);

        let args = build_ffmpeg_trim_args(&segs[0], Path::new("piece_00.mp4"));
        let copy_pos = args.iter().position(|a| a == "-c").unwrap();
        assert_eq!(args[copy_pos + 1], "copy");

        let manifest = build_ffmpeg_concat_manifest(&[
            PathBuf::from("piece_00.mp4"),
            PathBuf::from("piece_01.mp4"),
        ]);
        assert_eq!(manifest, "file 'piece_00.mp4'\nfile 'piece_01.mp4'");
    }
}
