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
pub fn arguments(bake: &Bake<'_>) -> Vec<std::ffi::OsString> {
    let mut out: Vec<std::ffi::OsString> = ["-hide_banner", "-loglevel", "error", "-y"]
        .iter()
        .map(std::ffi::OsString::from)
        .collect();
    let length = bake.length.filter(|l| l.is_finite() && *l > 0.0);
    if length.is_some() {
        out.extend(
            ["-stream_loop", "-1"]
                .into_iter()
                .map(std::ffi::OsString::from),
        );
    }
    out.extend(crate::local_path::ONLY_FILES.map(std::ffi::OsString::from));
    out.push("-i".into());
    out.push(crate::local_path::as_argument(bake.input).into_os_string());
    let mut chain = vec![
        "aformat=channel_layouts=stereo".to_string(),
        format!("afade=t=in:st=0:d={SEAM}"),
    ];
    if let Some(l) = length {
        chain.push(format!(
            "afade=t=out:st={:.3}:d={SEAM}",
            (l - SEAM).max(0.0)
        ));
        out.extend(["-t".into(), format!("{l:.3}").into()]);
    }
    out.extend(
        ["-af", &chain.join(","), "-ar", "48000", "-c:a", "pcm_s16le"]
            .into_iter()
            .map(std::ffi::OsString::from),
    );
    let out_name = bake
        .output
        .file_name()
        .map_or_else(|| Path::new("sound.wav"), Path::new);
    let safe_out = if out_name.to_string_lossy().starts_with('-') {
        Path::new(".").join(out_name)
    } else {
        out_name.to_path_buf()
    };
    out.push(safe_out.into_os_string());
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
        let args: Vec<String> = arguments(&Bake {
            input: Path::new("C:/sounds/birds.ogg"),
            output: Path::new("C:/cache/ab12.wav"),
            length: Some(48.0),
        })
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
        let joined = args
            .join(" ")
            .replace(&crate::local_path::ONLY_FILES.join(" "), "ONLY_FILES");
        assert!(
            joined.starts_with("-hide_banner -loglevel error -y -stream_loop -1 ONLY_FILES -i ")
        );
        assert!(
            joined.ends_with(
                "birds.ogg -t 48.000 \
                 -af aformat=channel_layouts=stereo,afade=t=in:st=0:d=0.03,\
                 afade=t=out:st=47.970:d=0.03 -ar 48000 -c:a pcm_s16le ab12.wav"
            ),
            "{joined}"
        );
    }

    #[test]
    fn unlooped_and_odd_lengths_fold_the_entry_seam_safely() {
        let once = arguments(&Bake {
            input: Path::new("steps.wav"),
            output: Path::new("cache/ff00.wav"),
            length: None,
        })
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ");
        assert!(!once.contains("-stream_loop"), "{once}");
        assert!(!once.contains("afade=t=out"), "{once}");
        assert!(once.contains("afade=t=in:st=0:d=0.03"), "{once}");

        let nan = arguments(&Bake {
            input: Path::new("a.wav"),
            output: Path::new("b.wav"),
            length: Some(f64::NAN),
        })
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ");
        assert!(!nan.contains("-t "), "{nan}");
        assert!(!nan.contains("-stream_loop"), "{nan}");
    }

    #[test]
    fn dash_prefixed_paths_cannot_be_read_as_ffmpeg_flags() {
        let args: Vec<String> = arguments(&Bake {
            input: Path::new("-evil.wav"),
            output: Path::new("-out.wav"),
            length: None,
        })
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
        let i_pos = args.iter().position(|a| a == "-i");
        assert!(i_pos.is_some());
        let input_arg = i_pos.and_then(|i| args.get(i + 1)).map(String::as_str);
        assert!(
            input_arg.is_some_and(|a| !a.starts_with('-')),
            "input arg must not start with '-': {input_arg:?}"
        );
        let out_arg = args.last().map(String::as_str);
        assert!(
            out_arg.is_some_and(|a| !a.starts_with('-')),
            "output arg must not start with '-': {out_arg:?}"
        );
    }
}
