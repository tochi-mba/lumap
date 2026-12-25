//! Making an ambient sound ready to loop: one `ffmpeg` run that cuts a sound file to the
//! film's loop length and folds a short fade at the seam so it repeats without clicking. Spatial
//! placement, loudness, and distance filtering happen live in the mixer.

use super::Tools;
use std::path::Path;
use std::process::Stdio;

/// One sound to cut and seam-fold into a clean loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Bake<'a> {
    /// The sound file.
    pub input: &'a Path,
    /// Where the made file goes (a `.wav`).
    pub output: &'a Path,
    /// The loop's length in seconds; the file's own length when `None`.
    pub length: Option<f64>,
}

/// Each loop starts and ends with this short a fade, so the seam never clicks.
pub const SEAM: f64 = 0.03;

/// The longest making one sound ready may take before ffmpeg is stopped.
pub const BAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(2);

/// The arguments `ffmpeg` gets, run from the made file's folder.
#[must_use]
pub fn arguments(bake: &Bake<'_>) -> Vec<String> {
    let mut out: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y"]
        .iter()
        .map(ToString::to_string)
        .collect();
    let length = bake.length.filter(|l| l.is_finite() && *l > 0.0);
    if length.is_some() {
        out.extend(["-stream_loop".into(), "-1".into()]);
    }
    out.extend(crate::local_path::ONLY_FILES.map(String::from));
    out.extend(["-i".into(), bake.input.to_string_lossy().into_owned()]);
    let mut chain = vec![
        "aformat=channel_layouts=stereo".to_string(),
        format!("afade=t=in:st=0:d={SEAM}"),
    ];
    if let Some(l) = length {
        chain.push(format!(
            "afade=t=out:st={:.3}:d={SEAM}",
            (l - SEAM).max(0.0)
        ));
        out.extend(["-t".into(), format!("{l:.3}")]);
    }
    out.extend([
        "-af".into(),
        chain.join(","),
        "-ar".into(),
        "48000".into(),
        "-c:a".into(),
        "pcm_s16le".into(),
    ]);
    out.push(
        bake.output
            .file_name()
            .map_or_else(|| "sound.wav".into(), |n| n.to_string_lossy().into_owned()),
    );
    out
}

/// Cuts and seam-folds the sound via `ffmpeg`.
///
/// # Errors
/// What went wrong, in words for the person running the show.
pub fn bake(tools: &Tools, bake: &Bake<'_>) -> Result<(), String> {
    let folder = bake
        .output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::local_path::check_file(bake.input)?;
    std::fs::create_dir_all(folder).map_err(|e| {
        format!(
            "The ambient sound has nowhere to go ({}): {e}",
            folder.display()
        )
    })?;
    let mut command = crate::live_input::background(&tools.ffmpeg);
    command
        .args(arguments(bake))
        .current_dir(folder)
        .stdin(Stdio::null());
    let made = super::run_limited(&mut command, BAKE_TIMEOUT, bake.input, &tools.ffmpeg)
        .map_err(|e| format!("ffmpeg could not make the ambient sound ready: {e}"))?;
    if made.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&made.stderr);
        Err(format!(
            "The ambient sound {} could not be made ready: {}",
            bake.input.display(),
            why.lines().last().unwrap_or("ffmpeg failed").trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_is_cut_to_length_and_faded_at_the_seam() {
        let args = arguments(&Bake {
            input: Path::new("C:/sounds/birds.ogg"),
            output: Path::new("C:/cache/ab12.wav"),
            length: Some(48.0),
        })
        .join(" ");
        assert_eq!(
            args.replace(&crate::local_path::ONLY_FILES.join(" "), "ONLY_FILES"),
            "-hide_banner -loglevel error -y -stream_loop -1 ONLY_FILES \
             -i C:/sounds/birds.ogg -t 48.000 \
             -af aformat=channel_layouts=stereo,afade=t=in:st=0:d=0.03,\
             afade=t=out:st=47.970:d=0.03 -ar 48000 -c:a pcm_s16le ab12.wav"
        );
    }

    #[test]
    fn unlooped_and_odd_lengths_fold_the_entry_seam_safely() {
        let once = arguments(&Bake {
            input: Path::new("steps.wav"),
            output: Path::new("cache/ff00.wav"),
            length: None,
        })
        .join(" ");
        assert!(!once.contains("-stream_loop"), "{once}");
        assert!(!once.contains("afade=t=out"), "{once}");
        assert!(once.contains("afade=t=in:st=0:d=0.03"), "{once}");

        let nan = arguments(&Bake {
            input: Path::new("a.wav"),
            output: Path::new("b.wav"),
            length: Some(f64::NAN),
        })
        .join(" ");
        assert!(!nan.contains("-t "), "{nan}");
        assert!(!nan.contains("-stream_loop"), "{nan}");
    }
}
