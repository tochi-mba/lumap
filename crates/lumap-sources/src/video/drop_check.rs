//! Drop-time video probe summary, plain-English loss notices, safe `ffmpeg` convert command
//! builder, and `-progress pipe:1` parser.
//!
//! Runs before a dropped film is placed on the wall so the user hears immediately when a film
//! will lose its soundtrack, be downscaled to 1080p, or cannot be decoded as-is. Reuses
//! [`MAX_PIXELS`] and [`MAX_WIDTH`] from [`mod@super::probe`] (zero duplication), builds strictly
//! typed argv vectors with zero shell string concatenation, and uses zero em dashes in UI copy.

use super::probe::{MAX_PIXELS, MAX_WIDTH};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Plain notice when a dropped film contains an audio track that video playback strips.
pub const AUDIO_DROPPED_LINE: &str = "Plays without its sound - add it as a song?";
/// Plain notice when a dropped film exceeds 1080p and will be scaled down on decode.
pub const DOWNSCALED_1080P_LINE: &str = "Shown at 1080p";
/// Plain blocking notice when `ffprobe` / `ffmpeg` cannot decode the film directly.
pub const UNSUPPORTED_CODEC_LINE: &str = "lumap cannot play this kind of film. Convert it";
/// One-click action label that attaches the film's audio track as a synced soundtrack.
pub const ADD_AS_SONG_LABEL: &str = "Add it as a song";
/// Primary action label for converting an unreadable film with the bundled `ffmpeg`.
pub const CONVERT_LABEL: &str = "Convert it";
/// Secondary action label dismissing conversion cleanly.
pub const CANCEL_LABEL: &str = "Cancel";

/// Compact `ffprobe` summary gathered once when a film file is dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct DropProbe {
    /// Display width in pixels (`0` if unreadable).
    pub width: u32,
    /// Display height in pixels (`0` if unreadable).
    pub height: u32,
    /// True when the container carries at least one audio stream.
    pub has_audio: bool,
    /// Reported video codec name (for example `"h264"`, `"hevc"`, or `"unknown"`).
    pub video_codec: Option<String>,
    /// True when the configured `ffmpeg` can decode this stream.
    pub decoder_supported: bool,
    /// Duration in seconds, when reported by `ffprobe`.
    pub duration_secs: Option<f64>,
}

impl DropProbe {
    /// True when the film exceeds [`MAX_WIDTH`] or [`MAX_PIXELS`] and will be shrunk to 1080p.
    #[must_use]
    pub const fn is_downscaled(&self) -> bool {
        self.width > MAX_WIDTH
            || self.height > MAX_WIDTH
            || (self.width as u64).saturating_mul(self.height as u64) > MAX_PIXELS
    }

    /// True when the film has no readable video dimensions or uses an unsupported codec.
    #[must_use]
    pub const fn is_unreadable(&self) -> bool {
        self.width == 0 || self.height == 0 || !self.decoder_supported
    }
}

/// One kind of loss or incompatibility detected at drop time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropLoss {
    /// Soundtrack will be stripped during video decode.
    AudioDropped,
    /// Resolution exceeds 1080p and will be scaled down on decode.
    Downscaled1080p,
    /// Video stream cannot be decoded directly by lumap's `ffmpeg`.
    UnsupportedCodec,
}

/// Action metadata attached to a [`DropVerdict`] for the UI card to offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropAction {
    /// Offer one click to add the dropped film's audio as a synced song.
    AddAsSong {
        /// Label shown on the button.
        label: &'static str,
        /// Original film path carrying the audio stream.
        source_path: PathBuf,
    },
    /// Run the bundled `ffmpeg` to produce a lumap-friendly MP4 copy.
    Convert {
        /// Label shown on the button.
        label: &'static str,
        /// Original unreadable film path.
        input_path: PathBuf,
        /// Safe sibling output path to create.
        output_path: PathBuf,
    },
    /// Cancel and leave the wall unchanged.
    Cancel {
        /// Label shown on the button.
        label: &'static str,
    },
}

/// Drop-time verdict deciding what words appear before the film reaches the wall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropVerdict {
    /// Clean film (<= 1080p, no audio track, supported codec): no warning needed.
    Clean,
    /// Film can play now, with one or more plain notices about what was lost or shrunk.
    Notice {
        /// Highest-precedence issue detected.
        primary: DropLoss,
        /// All issues detected in precedence order.
        losses: Vec<DropLoss>,
        /// Single plain line displayed before placing on the wall.
        line: String,
        /// Available one-click follow-up actions.
        actions: Vec<DropAction>,
    },
    /// Film cannot play as-is; block placement and offer Convert / Cancel.
    Blocked {
        /// Blocking plain message matching [`UNSUPPORTED_CODEC_LINE`].
        line: &'static str,
        /// Optional short codec detail for hover/diagnostics.
        codec_detail: Option<String>,
        /// Convert and Cancel actions.
        actions: Vec<DropAction>,
    },
}

impl DropVerdict {
    /// True when the film must not be placed on the wall yet.
    #[must_use]
    pub const fn blocks_wall(&self) -> bool {
        matches!(self, Self::Blocked { .. })
    }

    /// Plain warning line shown to the user, or `None` for a clean film.
    #[must_use]
    pub fn warning_line(&self) -> Option<&str> {
        match self {
            Self::Clean => None,
            Self::Notice { line, .. } => Some(line.as_str()),
            Self::Blocked { line, .. } => Some(*line),
        }
    }

    /// True if `loss` is reported by this verdict.
    #[must_use]
    pub fn has_loss(&self, loss: DropLoss) -> bool {
        match self {
            Self::Clean => false,
            Self::Notice { losses, .. } => losses.contains(&loss),
            Self::Blocked { .. } => loss == DropLoss::UnsupportedCodec,
        }
    }
}

/// Computes the drop-time verdict before placing `path` on the wall.
///
/// Precedence: unreadable/unsupported codec blocks first; otherwise audio drop is listed before
/// 1080p downscale so the one-click soundtrack action always stays prominent.
#[must_use]
pub fn evaluate_drop(path: &Path, probe: &DropProbe) -> DropVerdict {
    if probe.is_unreadable() {
        let mut actions = Vec::new();
        if let Some(output_path) = converted_output_path(path) {
            actions.push(DropAction::Convert {
                label: CONVERT_LABEL,
                input_path: path.to_path_buf(),
                output_path,
            });
        }
        actions.push(DropAction::Cancel {
            label: CANCEL_LABEL,
        });
        let codec_detail = probe
            .video_codec
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|c| format!("Codec: {c}"));
        return DropVerdict::Blocked {
            line: UNSUPPORTED_CODEC_LINE,
            codec_detail,
            actions,
        };
    }

    let mut losses = Vec::new();
    let mut parts = Vec::new();
    let mut actions = Vec::new();

    if probe.has_audio {
        losses.push(DropLoss::AudioDropped);
        parts.push(AUDIO_DROPPED_LINE);
        actions.push(DropAction::AddAsSong {
            label: ADD_AS_SONG_LABEL,
            source_path: path.to_path_buf(),
        });
    }
    if probe.is_downscaled() {
        losses.push(DropLoss::Downscaled1080p);
        parts.push(DOWNSCALED_1080P_LINE);
    }

    if losses.is_empty() {
        return DropVerdict::Clean;
    }
    DropVerdict::Notice {
        primary: losses[0],
        losses,
        line: parts.join(" "),
        actions,
    }
}

/// Builds a safe sibling output path (`<stem>.lumap-ready.mp4`) for conversion.
#[must_use]
pub fn converted_output_path(input: &Path) -> Option<PathBuf> {
    if !is_safe_path(input) {
        return None;
    }
    let stem = input.file_stem()?.to_string_lossy();
    if stem.trim().is_empty() {
        return None;
    }
    let name = format!("{stem}.lumap-ready.mp4");
    match input.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => Some(dir.join(name)),
        _ => Some(PathBuf::from(name)),
    }
}

/// Errors returned by [`build_convert_command`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    /// Executable, input, or output path was empty or contained invalid characters.
    InvalidPath,
    /// Output path matched the input path (refuses in-place overwrite).
    SameInputAndOutput,
}

/// Typed `ffmpeg` invocation with zero shell string concatenation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertCommand {
    /// Path to the bundled/configured `ffmpeg` binary.
    pub program: PathBuf,
    /// Strictly typed argument vector passed directly to `std::process::Command::args`.
    pub args: Vec<OsString>,
}

/// Builds a safe H.264/AAC MP4 conversion command capped at 1080p with progress output.
pub fn build_convert_command(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
) -> Result<ConvertCommand, ConvertError> {
    if !is_safe_path(ffmpeg) || !is_safe_path(input) || !is_safe_path(output) {
        return Err(ConvertError::InvalidPath);
    }
    if input == output {
        return Err(ConvertError::SameInputAndOutput);
    }
    let mut args: Vec<OsString> = Vec::with_capacity(22);
    for flag in [
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-progress",
        "pipe:1",
        "-y",
        "-i",
    ] {
        args.push(OsString::from(flag));
    }
    args.push(input.as_os_str().to_os_string());
    for flag in [
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-vf",
        "scale='min(1920,iw)':'min(1080,ih)':force_original_aspect_ratio=decrease",
        "-c:a",
        "aac",
        "-movflags",
        "+faststart",
    ] {
        args.push(OsString::from(flag));
    }
    args.push(output.as_os_str().to_os_string());
    Ok(ConvertCommand {
        program: ffmpeg.to_path_buf(),
        args,
    })
}

/// Progress update parsed from `ffmpeg -progress pipe:1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConvertProgress {
    /// Fractional progress in `0.0..=1.0`.
    Fraction(f32),
    /// Conversion finished (`progress=end`).
    Done,
}

/// Parses a single line of `ffmpeg -progress pipe:1` output against `duration_secs`.
#[must_use]
pub fn parse_ffmpeg_progress_line(
    line: &str,
    duration_secs: Option<f64>,
) -> Option<ConvertProgress> {
    let trimmed = line.trim();
    if trimmed == "progress=end" {
        return Some(ConvertProgress::Done);
    }
    let raw_us = trimmed
        .strip_prefix("out_time_us=")
        .or_else(|| trimmed.strip_prefix("out_time_ms="))?;
    let micros = raw_us.trim().parse::<f64>().ok()?;
    let dur = duration_secs?;
    if !micros.is_finite() || !dur.is_finite() || dur <= 1e-6 || micros < 0.0 {
        return None;
    }
    let frac = ((micros / 1_000_000.0) / dur).clamp(0.0, 1.0) as f32;
    Some(ConvertProgress::Fraction(frac))
}

fn is_safe_path(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    !raw.trim().is_empty() && !raw.contains('\0') && !raw.starts_with('-')
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn clean_probe() -> DropProbe {
        DropProbe {
            width: 1920,
            height: 1080,
            has_audio: false,
            video_codec: Some("h264".into()),
            decoder_supported: true,
            duration_secs: Some(60.0),
        }
    }

    #[test]
    fn clean_film_has_no_warning_and_does_not_block() {
        let verdict = evaluate_drop(Path::new("loops/sky.mp4"), &clean_probe());
        assert_eq!(verdict, DropVerdict::Clean);
        assert!(!verdict.blocks_wall());
        assert_eq!(verdict.warning_line(), None);
    }

    #[test]
    fn film_with_sound_reports_add_as_song_action() {
        let mut p = clean_probe();
        p.has_audio = true;
        let verdict = evaluate_drop(Path::new("clips/band.mp4"), &p);
        assert!(!verdict.blocks_wall());
        assert_eq!(verdict.warning_line(), Some(AUDIO_DROPPED_LINE));
        assert!(verdict.has_loss(DropLoss::AudioDropped));
        let DropVerdict::Notice { actions, .. } = verdict else {
            panic!("expected Notice");
        };
        assert_eq!(actions.len(), 1);
        assert!(matches!(
            actions[0],
            DropAction::AddAsSong {
                label: ADD_AS_SONG_LABEL,
                ..
            }
        ));
    }

    #[test]
    fn four_k_film_reports_shown_at_1080p() {
        let mut p = clean_probe();
        p.width = 3840;
        p.height = 2160;
        let verdict = evaluate_drop(Path::new("clips/city4k.mp4"), &p);
        assert!(!verdict.blocks_wall());
        assert_eq!(verdict.warning_line(), Some(DOWNSCALED_1080P_LINE));
        assert!(verdict.has_loss(DropLoss::Downscaled1080p));
        assert!(!verdict.has_loss(DropLoss::AudioDropped));
    }

    #[test]
    fn combined_audio_and_4k_keeps_audio_first_and_lists_both() {
        let mut p = clean_probe();
        p.width = 3840;
        p.height = 2160;
        p.has_audio = true;
        let DropVerdict::Notice {
            primary,
            losses,
            line,
            actions,
        } = evaluate_drop(Path::new("clips/concert.mp4"), &p)
        else {
            panic!("expected Notice");
        };
        assert_eq!(primary, DropLoss::AudioDropped);
        assert_eq!(
            losses,
            vec![DropLoss::AudioDropped, DropLoss::Downscaled1080p]
        );
        assert!(line.contains(AUDIO_DROPPED_LINE));
        assert!(line.contains(DOWNSCALED_1080P_LINE));
        assert_eq!(actions.len(), 1);
    }

    #[test]
    fn broken_or_unsupported_codec_blocks_wall_with_convert_and_cancel() {
        let bad = DropProbe {
            width: 0,
            height: 0,
            has_audio: true,
            video_codec: Some("exotic_v9".into()),
            decoder_supported: false,
            duration_secs: None,
        };
        let verdict = evaluate_drop(Path::new("clips/broken.mkv"), &bad);
        assert!(verdict.blocks_wall());
        assert_eq!(verdict.warning_line(), Some(UNSUPPORTED_CODEC_LINE));
        assert!(verdict.has_loss(DropLoss::UnsupportedCodec));
        let DropVerdict::Blocked {
            actions,
            codec_detail,
            ..
        } = verdict
        else {
            panic!("expected Blocked");
        };
        assert_eq!(codec_detail.as_deref(), Some("Codec: exotic_v9"));
        assert_eq!(actions.len(), 2);
        assert!(matches!(actions[0], DropAction::Convert { .. }));
        assert!(matches!(actions[1], DropAction::Cancel { .. }));
    }

    #[test]
    fn convert_command_uses_typed_argv_and_rejects_bad_paths() {
        let input = Path::new("clips/my movie;rm.mkv");
        let output =
            converted_output_path(input).unwrap_or_else(|| panic!("expected sibling output"));
        assert_eq!(output, PathBuf::from("clips/my movie;rm.lumap-ready.mp4"));
        let cmd = build_convert_command(Path::new("ffmpeg"), input, &output)
            .unwrap_or_else(|e| panic!("expected command: {e:?}"));
        assert_eq!(cmd.program, PathBuf::from("ffmpeg"));
        // Input stays one single OsString argument, never shell-expanded.
        assert!(cmd.args.iter().any(|a| a == input.as_os_str()));
        assert!(cmd.args.iter().any(|a| a == output.as_os_str()));
        assert_eq!(
            build_convert_command(Path::new("ffmpeg"), input, input),
            Err(ConvertError::SameInputAndOutput)
        );
        assert_eq!(
            build_convert_command(Path::new("ffmpeg"), Path::new("-flag.mp4"), &output),
            Err(ConvertError::InvalidPath)
        );
    }

    #[test]
    fn progress_parser_and_no_em_dashes_in_copy() {
        assert_eq!(
            parse_ffmpeg_progress_line("out_time_us=15000000", Some(60.0)),
            Some(ConvertProgress::Fraction(0.25))
        );
        assert_eq!(
            parse_ffmpeg_progress_line("out_time_ms=90000000", Some(60.0)),
            Some(ConvertProgress::Fraction(1.0))
        );
        assert_eq!(
            parse_ffmpeg_progress_line("progress=end", Some(60.0)),
            Some(ConvertProgress::Done)
        );
        assert_eq!(
            parse_ffmpeg_progress_line("out_time_us=-5", Some(60.0)),
            None
        );
        assert_eq!(parse_ffmpeg_progress_line("out_time_us=10", None), None);
        for text in [
            AUDIO_DROPPED_LINE,
            DOWNSCALED_1080P_LINE,
            UNSUPPORTED_CODEC_LINE,
            ADD_AS_SONG_LABEL,
            CONVERT_LABEL,
            CANCEL_LABEL,
        ] {
            assert!(!text.contains('\u{2014}'));
        }
    }
}
