//! Making an ambient sound ready to loop: one `ffmpeg` run that turns a sound file into a
//! stereo WAV the length of the film's loop, placed left or right, near or far, and (along a
//! track) moving as the thing that makes it moves. The player then loops the file as it is,
//! with nothing to work out while the show runs.

use super::Tools;
use std::path::Path;
use std::process::Stdio;

/// One sound to make ready.
#[derive(Debug, Clone, PartialEq)]
pub struct Bake<'a> {
    /// The sound file.
    pub input: &'a Path,
    /// Where the made file goes (a `.wav`).
    pub output: &'a Path,
    /// The loop's length in seconds; the file's own length when `None`.
    pub length: Option<f64>,
    /// Loudness, 0 to 1, from where it is.
    pub gain: f64,
    /// Left (-1) to right (1).
    pub pan: f64,
    /// The highest pitch that comes through.
    pub lowpass_hz: f64,
    /// `asendcmd` commands that move it along a track (`None` for a sound that stays put).
    pub commands: Option<&'a str>,
}

/// Each loop starts and ends with this short a fade, so the seam never clicks.
pub const SEAM: f64 = 0.03;

/// The file the commands are written to, beside the made file: no path in a filter graph, so
/// no drive letter's colon needs escaping.
fn commands_name(output: &Path) -> String {
    format!(
        "{}.cmd",
        output
            .file_stem()
            .map_or_else(|| "sound".into(), |s| s.to_string_lossy().into_owned())
    )
}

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
    out.extend(["-i".into(), bake.input.to_string_lossy().into_owned()]);
    let mut chain = vec!["aformat=channel_layouts=stereo".to_string()];
    if bake.commands.is_some() {
        chain.push(format!("asendcmd=f={}", commands_name(bake.output)));
    }
    chain.push(format!("volume={:.4}", bake.gain.clamp(0.0, 1.0)));
    chain.push(format!(
        "stereotools=balance_out={:.4}",
        bake.pan.clamp(-1.0, 1.0)
    ));
    chain.push(format!(
        "lowpass=f={:.0}",
        bake.lowpass_hz.clamp(20.0, 20_000.0)
    ));
    chain.push(format!("afade=t=in:st=0:d={SEAM}"));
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

/// Makes the sound ready: writes the commands beside the output and runs `ffmpeg`.
///
/// # Errors
/// What went wrong, in words for the person running the show.
pub fn bake(tools: &Tools, bake: &Bake<'_>) -> Result<(), String> {
    let folder = bake
        .output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|e| {
        format!(
            "The ambient sound has nowhere to go ({}): {e}",
            folder.display()
        )
    })?;
    if let Some(cmds) = bake.commands {
        std::fs::write(folder.join(commands_name(bake.output)), cmds)
            .map_err(|e| format!("The ambient sound's moves cannot be written: {e}"))?;
    }
    let made = crate::live_input::background(&tools.ffmpeg)
        .args(arguments(bake))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("ffmpeg would not start to make the ambient sound: {e}"))?;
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

    fn bake_of<'a>(input: &'a Path, output: &'a Path) -> Bake<'a> {
        Bake {
            input,
            output,
            length: Some(48.0),
            gain: 0.5,
            pan: -0.25,
            lowpass_hz: 4000.0,
            commands: None,
        }
    }

    #[test]
    fn a_placed_sound_is_looped_to_the_film_and_faded_at_the_seam() {
        let (i, o) = (
            Path::new("C:/sounds/birds.ogg"),
            Path::new("C:/cache/ab12.wav"),
        );
        let args = arguments(&bake_of(i, o)).join(" ");
        assert_eq!(
            args,
            "-hide_banner -loglevel error -y -stream_loop -1 -i C:/sounds/birds.ogg -t 48.000 \
             -af aformat=channel_layouts=stereo,volume=0.5000,stereotools=balance_out=-0.2500,\
             lowpass=f=4000,afade=t=in:st=0:d=0.03,afade=t=out:st=47.970:d=0.03 \
             -ar 48000 -c:a pcm_s16le ab12.wav"
        );
    }

    #[test]
    fn a_moving_sound_reads_its_moves_from_beside_the_file() {
        let (i, o) = (Path::new("steps.wav"), Path::new("cache/ff00.wav"));
        let b = Bake {
            commands: Some("0.000 volume volume 1;"),
            length: None,
            ..bake_of(i, o)
        };
        let args = arguments(&b).join(" ");
        assert!(args.contains("asendcmd=f=ff00.cmd,volume="), "{args}");
        assert!(
            !args.contains("-stream_loop"),
            "its own length: played once through"
        );
        assert!(!args.contains("afade=t=out"), "{args}");
    }

    #[test]
    fn odd_numbers_are_kept_in_range() {
        let (i, o) = (Path::new("a.wav"), Path::new("b.wav"));
        let b = Bake {
            gain: 3.0,
            pan: -9.0,
            lowpass_hz: 1.0e9,
            length: Some(f64::NAN),
            ..bake_of(i, o)
        };
        let args = arguments(&b).join(" ");
        assert!(args.contains("volume=1.0000,stereotools=balance_out=-1.0000,lowpass=f=20000"));
        assert!(!args.contains("-t "), "{args}");
    }
}
