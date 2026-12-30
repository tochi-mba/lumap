//! The show's music under a recording.
//!
//! A recording is filmed without sound. When music sounded while it was made, every stretch of
//! every song that was heard is a [`Clip`]: which file, from where to where in it, and at which
//! second of the film. [`sound_args`] turns the clips into one ffmpeg run that copies the
//! pictures as they are, lays each clip where it belongs with the fades the player gave it, and
//! encodes the result as AAC (which every ffmpeg build has, the LGPL one lumap ships included).
//!
//! The clips are laid out in whole samples on as many lanes as ever sound at once (two, for a
//! crossfade). A lane is silence and clips end to end, as long as the film, and the lanes are
//! added together: where no music played the film has silence, not a missing stretch of sound.
//! Nothing in the graph leaves the timing to a filter's own rules (no `adelay`, no `amix`), so
//! a clip sits on its sample whichever ffmpeg runs it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Samples per second of a recording's sound.
pub const SOUND_RATE: u32 = 48_000;
/// The most characters the arguments of one ffmpeg run may come to: Windows takes 32 767 for a
/// whole command line, the program's own path included.
pub const LONGEST_COMMAND: usize = 30_000;

/// A stretch of one song as it sounded while a film was recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The audio file.
    pub file: PathBuf,
    /// The second of the film at which the stretch starts.
    pub at: f64,
    /// Where in the file it starts, in seconds.
    pub from: f64,
    /// Where in the file it stops.
    pub to: f64,
    /// The song was played with a fade in over this long from the file's beginning (`0` for
    /// none).
    pub fade_in: f64,
    /// It was played with a fade out over this long, ending at `end` (`0` for none).
    pub fade_out: f64,
    /// Where in the file the song was to stop: the end of its fade out.
    pub end: f64,
}

impl Clip {
    /// How long the stretch is, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.to - self.from
    }

    fn sane(&self) -> bool {
        [
            self.at,
            self.from,
            self.to,
            self.fade_in,
            self.fade_out,
            self.end,
        ]
        .iter()
        .all(|v| v.is_finite())
            && self.at >= 0.0
            && self.from >= 0.0
    }
}

/// Why a run that was given up did not finish.
pub const HALTED: &str = "lumap was closed before it was done";

/// Word from another thread that a long ffmpeg run is to be given up (lumap is closing).
#[derive(Debug, Clone, Default)]
pub struct Halt(Arc<AtomicBool>);

impl Halt {
    /// Gives the run up. There is no taking it back.
    pub fn raise(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// True once the run was given up.
    #[must_use]
    pub fn raised(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Seconds as whole samples of the recording's sound.
fn samples(seconds: f64) -> u64 {
    (seconds.max(0.0) * f64::from(SOUND_RATE)).round() as u64
}

/// A clip on its lane: which ffmpeg input it is, and where it sits, in samples.
struct Placed<'a> {
    clip: &'a Clip,
    input: usize,
    start: u64,
    len: u64,
}

/// The filters that make input `p.input` the clip it is: stereo at the recording's rate, faded
/// as the player faded the song, and exactly as long as its place on the lane.
fn chain(p: &Placed<'_>) -> String {
    let clip = p.clip;
    let mut filters = vec![format!(
        "[{}:a:0]aformat=sample_fmts=fltp:sample_rates={SOUND_RATE}:channel_layouts=stereo",
        p.input
    )];
    // The player fades by the song's own clock (a song joined halfway through its fade in is
    // heard halfway up), so the clip gets that clock back for as long as it is faded.
    let fade_in = clip.fade_in > 0.0 && clip.from < clip.fade_in;
    let fade_out = clip.fade_out > 0.0 && clip.to > clip.end - clip.fade_out;
    if fade_in || fade_out {
        filters.push(format!("asetpts=(N/SR+{:.6})/TB", clip.from));
    }
    if fade_in {
        filters.push(format!("afade=t=in:st=0:d={:.6}", clip.fade_in));
    }
    if fade_out {
        filters.push(format!(
            "afade=t=out:st={:.6}:d={:.6}",
            (clip.end - clip.fade_out).max(0.0),
            clip.fade_out
        ));
    }
    // A file that turns out shorter than its song was said to be is filled up with silence,
    // or every clip after it on the lane would come early.
    filters.push(format!(
        "asetpts=N/SR/TB,apad=whole_len={len},atrim=end_sample={len}[c{}]",
        p.input,
        len = p.len
    ));
    filters.join(",")
}

/// The clips on lanes: each goes on the first lane that is free where it starts.
fn lanes(clips: &[Clip]) -> Vec<Vec<Placed<'_>>> {
    let mut order: Vec<&Clip> = clips
        .iter()
        .filter(|c| c.sane() && samples(c.seconds()) > 0)
        .collect();
    order.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut lanes: Vec<Vec<Placed<'_>>> = Vec::new();
    for (n, clip) in order.into_iter().enumerate() {
        let placed = Placed {
            clip,
            input: n + 1,
            start: samples(clip.at),
            len: samples(clip.seconds()),
        };
        let free = lanes.iter_mut().find(|lane| {
            lane.last()
                .is_none_or(|last| last.start + last.len <= placed.start)
        });
        match free {
            Some(lane) => lane.push(placed),
            None => lanes.push(vec![placed]),
        }
    }
    lanes
}

/// The filter graph that makes `[sound]` of the clips on `lanes`, at least `film` samples long.
fn graph(lanes: &[Vec<Placed<'_>>], film: u64) -> String {
    let total = lanes
        .iter()
        .filter_map(|lane| lane.last())
        .map(|last| last.start + last.len)
        .max()
        .unwrap_or(0)
        .max(film);
    let mut graph: Vec<String> = Vec::new();
    let mut silences = 0;
    for (l, lane) in lanes.iter().enumerate() {
        let mut parts: Vec<String> = Vec::new();
        let mut silence = |graph: &mut Vec<String>, parts: &mut Vec<String>, len: u64| {
            graph.push(format!(
                "anullsrc=r={SOUND_RATE}:cl=stereo,aformat=sample_fmts=fltp,\
                 atrim=end_sample={len}[s{silences}]"
            ));
            parts.push(format!("[s{silences}]"));
            silences += 1;
        };
        let mut cursor = 0;
        for placed in lane {
            if placed.start > cursor {
                silence(&mut graph, &mut parts, placed.start - cursor);
            }
            graph.push(chain(placed));
            parts.push(format!("[c{}]", placed.input));
            cursor = placed.start + placed.len;
        }
        // Every lane lasts as long as the film, and lanes that are added together end
        // together: the sum stops with the shortest.
        if cursor < total {
            silence(&mut graph, &mut parts, total - cursor);
        }
        graph.push(format!(
            "{}concat=n={}:v=0:a=1[l{l}]",
            parts.concat(),
            parts.len()
        ));
    }
    if lanes.len() == 1 {
        graph.push("[l0]anull[sound]".into());
    } else {
        // Left is every lane's left and right every lane's right, at the level they were heard.
        let inputs = (0..lanes.len())
            .map(|l| format!("[l{l}]"))
            .collect::<Vec<_>>()
            .concat();
        let sum = |first: usize| {
            (0..lanes.len())
                .map(|l| format!("c{}", l * 2 + first))
                .collect::<Vec<_>>()
                .join("+")
        };
        graph.push(format!(
            "{inputs}amerge=inputs={},pan=stereo|c0={}|c1={}[sound]",
            lanes.len(),
            sum(0),
            sum(1)
        ));
    }
    graph.join(";")
}

/// ffmpeg's arguments for laying `clips` under the pictures of `film`, which is `seconds` long,
/// and writing the result, an ordinary MP4 with its index at the front, to `out`. The pictures
/// are copied, not encoded again; the sound is AAC, silent wherever no clip is. `None` when no
/// clip has anything to be heard.
#[must_use]
pub fn sound_args(film: &Path, clips: &[Clip], seconds: f64, out: &Path) -> Option<Vec<OsString>> {
    let lanes = lanes(clips);
    if lanes.is_empty() {
        return None;
    }
    let film_samples = if seconds.is_finite() {
        samples(seconds)
    } else {
        0
    };
    let mut args: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-nostats"]
        .iter()
        .map(OsString::from)
        .collect();
    args.extend(crate::local_path::ONLY_FILES.map(OsString::from));
    args.push("-i".into());
    args.push(crate::local_path::as_argument(film).into_os_string());
    let mut placed: Vec<&Placed<'_>> = lanes.iter().flatten().collect();
    placed.sort_by_key(|p| p.input);
    for p in placed {
        // A song the show names is read as a local file only.
        args.extend(crate::local_path::ONLY_FILES.map(OsString::from));
        // Only as much of a song is read as was heard.
        if samples(p.clip.from) > 0 {
            args.extend(["-ss".into(), format!("{:.6}", p.clip.from).into()]);
        }
        args.extend([
            "-t".into(),
            format!("{:.6}", p.clip.seconds()).into(),
            "-vn".into(),
            "-i".into(),
        ]);
        args.push(crate::local_path::as_argument(&p.clip.file).into_os_string());
    }
    args.extend(["-filter_complex".into(), graph(&lanes, film_samples).into()]);
    args.extend(
        [
            "-map",
            "0:v:0",
            "-map",
            "[sound]",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart+write_colr",
            "-f",
            "mp4",
            "-y",
        ]
        .iter()
        .map(OsString::from),
    );
    args.push(crate::local_path::as_argument(out).into_os_string());
    Some(args)
}

/// How many characters `args` come to on a command line, each quoted and set apart.
#[must_use]
pub fn command_len(args: &[OsString]) -> usize {
    args.iter().map(|a| a.len() + 3).sum()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn clip(file: &str, at: f64, from: f64, to: f64) -> Clip {
        Clip {
            file: file.into(),
            at,
            from,
            to,
            fade_in: 0.0,
            fade_out: 0.0,
            end: to,
        }
    }

    fn words(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    /// The arguments in one line, the options that keep ffmpeg on files shortened.
    fn line_of(args: &[String]) -> String {
        let only = crate::local_path::ONLY_FILES.join(" ");
        args.join(" ").replace(&only, "ONLY_FILES")
    }

    fn graph_of(args: &[String]) -> Vec<String> {
        let at = args.iter().position(|a| a == "-filter_complex").unwrap();
        args[at + 1].split(';').map(str::to_string).collect()
    }

    #[test]
    fn one_song_from_the_start_is_copied_pictures_and_aac_sound() {
        let film = Path::new("takes/a - take 01.recording.mp4");
        let song = Path::new("songs/one.flac");
        let out = Path::new("takes/a - take 01.sound.tmp");
        let args = words(
            &sound_args(
                film,
                &[clip(&song.to_string_lossy(), 0.0, 0.0, 12.5)],
                0.0,
                out,
            )
            .unwrap(),
        );
        let line = line_of(&args);
        let film_arg = crate::local_path::as_argument(film);
        let song_arg = crate::local_path::as_argument(song);
        let out_arg = crate::local_path::as_argument(out);
        assert!(
            line.starts_with(&format!(
                "-hide_banner -loglevel error -nostats ONLY_FILES -i {} \
                 ONLY_FILES -t 12.500000 -vn -i {} -filter_complex ",
                film_arg.display(),
                song_arg.display()
            )),
            "{line}"
        );
        assert!(
            line.ends_with(&format!(
                "-map 0:v:0 -map [sound] -c:v copy -c:a aac -b:a 192k -movflags \
                 +faststart+write_colr -f mp4 -y {}",
                out_arg.display()
            )),
            "{line}"
        );
        // From the film's first sample, as long as it was heard to the sample, no fades.
        assert_eq!(
            graph_of(&args),
            vec![
                "[1:a:0]aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,\
                 asetpts=N/SR/TB,apad=whole_len=600000,atrim=end_sample=600000[c1]",
                "[c1]concat=n=1:v=0:a=1[l0]",
                "[l0]anull[sound]",
            ]
        );
    }

    #[test]
    fn music_that_starts_later_or_further_in_is_led_in_by_silence_and_sought() {
        let film = Path::new("film.mp4");
        // The music starts 3.25 s into the film, 40 s into the song.
        let args = words(
            &sound_args(
                film,
                &[clip("one.flac", 3.25, 40.0, 50.0)],
                0.0,
                Path::new("out"),
            )
            .unwrap(),
        );
        let song_arg = crate::local_path::as_argument(Path::new("one.flac"));
        assert!(args.join(" ").contains(&format!(
            "-ss 40.000000 -t 10.000000 -vn -i {}",
            song_arg.display()
        )));
        assert_eq!(
            graph_of(&args),
            vec![
                "anullsrc=r=48000:cl=stereo,aformat=sample_fmts=fltp,atrim=end_sample=156000[s0]",
                "[1:a:0]aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,\
                 asetpts=N/SR/TB,apad=whole_len=480000,atrim=end_sample=480000[c1]",
                "[s0][c1]concat=n=2:v=0:a=1[l0]",
                "[l0]anull[sound]",
            ]
        );
    }

    #[test]
    fn a_crossfade_is_two_lanes_faded_by_the_songs_own_clocks_and_added() {
        // Song one fades out over its last 4 s (96..100) while song two fades in over its
        // first 4; the film starts 90 s into song one, which stops at 100.
        let one = Clip {
            fade_out: 4.0,
            end: 100.0,
            ..clip("one.flac", 0.0, 90.0, 100.0)
        };
        let two = Clip {
            fade_in: 4.0,
            fade_out: 6.0,
            end: 60.0,
            ..clip("two.mp3", 6.0, 0.0, 20.0)
        };
        // Given out of order: the film's order is what counts.
        let args =
            words(&sound_args(Path::new("f"), &[two.clone(), one], 0.0, Path::new("o")).unwrap());
        let line = line_of(&args);
        let one_arg = crate::local_path::as_argument(Path::new("one.flac"));
        let two_arg = crate::local_path::as_argument(Path::new("two.mp3"));
        assert!(
            line.contains(&format!(
                "-ss 90.000000 -t 10.000000 -vn -i {} ONLY_FILES \
                 -t 20.000000 -vn -i {}",
                one_arg.display(),
                two_arg.display()
            )),
            "{line}"
        );
        let graph = graph_of(&args);
        assert_eq!(graph.len(), 7, "{graph:#?}");
        // One: on the song's clock from 90 s, fading out from 96; then silence to the end.
        assert!(
            graph[0].contains("asetpts=(N/SR+90.000000)/TB,afade=t=out:st=96.000000:d=4.000000,")
                && graph[0].ends_with("apad=whole_len=480000,atrim=end_sample=480000[c1]"),
            "{}",
            graph[0]
        );
        assert!(graph[1].ends_with("atrim=end_sample=768000[s0]"));
        assert_eq!(graph[2], "[c1][s0]concat=n=2:v=0:a=1[l0]");
        // Two: six seconds of silence, then fading in; its fade out is not reached.
        assert!(graph[3].ends_with("atrim=end_sample=288000[s1]"));
        assert!(
            graph[4].contains("asetpts=(N/SR+0.000000)/TB,afade=t=in:st=0:d=4.000000,asetpts")
                && !graph[4].contains("t=out"),
            "{}",
            graph[4]
        );
        assert_eq!(graph[5], "[s1][c2]concat=n=2:v=0:a=1[l1]");
        assert_eq!(
            graph[6],
            "[l0][l1]amerge=inputs=2,pan=stereo|c0=c0+c2|c1=c1+c3[sound]"
        );
        // A song joined past its fade in is not faded; one cut before its fade out neither.
        let late = Clip {
            from: 5.0,
            to: 20.0,
            ..two
        };
        let graph = graph_of(&words(
            &sound_args(Path::new("f"), &[late], 0.0, Path::new("o")).unwrap(),
        ));
        assert!(!graph.join(";").contains("afade"), "{graph:#?}");
    }

    #[test]
    fn songs_one_after_another_share_a_lane_and_a_third_voice_gets_its_own() {
        let clips = [
            clip("a.wav", 1.0, 0.0, 2.0),
            clip("b.wav", 3.0, 0.0, 2.0),
            clip("c.wav", 3.5, 0.0, 1.0),
            clip("d.wav", 3.75, 0.0, 0.5),
            clip("e.wav", 7.0, 0.0, 1.0),
        ];
        let graph = graph_of(&words(
            &sound_args(Path::new("f"), &clips, 0.0, Path::new("o")).unwrap(),
        ));
        let lanes: Vec<&String> = graph.iter().filter(|g| g.contains("concat=")).collect();
        // a, b back to back (no silence between them), then two seconds to e; c and d apart.
        assert_eq!(lanes[0], "[s0][c1][c2][s1][c5]concat=n=5:v=0:a=1[l0]");
        assert_eq!(lanes[1], "[s2][c3][s3]concat=n=3:v=0:a=1[l1]");
        assert_eq!(lanes[2], "[s4][c4][s5]concat=n=3:v=0:a=1[l2]");
        assert!(graph[0].ends_with("end_sample=48000[s0]") && graph[3].contains("=96000[s1]"));
        assert_eq!(
            graph.last().unwrap(),
            "[l0][l1][l2]amerge=inputs=3,pan=stereo|c0=c0+c2+c4|c1=c1+c3+c5[sound]"
        );
    }

    #[test]
    fn the_sound_lasts_as_long_as_the_film_with_silence_after_the_music() {
        // Two seconds of music one second into a ten-second film: seven seconds of silence
        // follow it.
        let clips = [clip("a.wav", 1.0, 0.0, 2.0)];
        let graph = graph_of(&words(
            &sound_args(Path::new("f"), &clips, 10.0, Path::new("o")).unwrap(),
        ));
        assert!(graph[0].ends_with("end_sample=48000[s0]"), "{graph:#?}");
        assert!(graph[2].ends_with("end_sample=336000[s1]"), "{graph:#?}");
        assert_eq!(graph[3], "[s0][c1][s1]concat=n=3:v=0:a=1[l0]");
        // A film whose length is no number is as long as its music.
        let graph = graph_of(&words(
            &sound_args(Path::new("f"), &clips, f64::NAN, Path::new("o")).unwrap(),
        ));
        assert_eq!(graph[2], "[s0][c1]concat=n=2:v=0:a=1[l0]");
    }

    #[test]
    fn nothing_to_be_heard_is_no_run_at_all() {
        let (film, out) = (Path::new("f"), Path::new("o"));
        assert_eq!(sound_args(film, &[], 9.0, out), None);
        // Shorter than a sample, backwards, or no number at all: not clips.
        let odd = [
            clip("a.wav", 1.0, 2.0, 2.0),
            clip("a.wav", 1.0, 2.0, 1.0),
            clip("a.wav", f64::NAN, 0.0, 1.0),
            clip("a.wav", -1.0, 0.0, 1.0),
            clip("a.wav", 0.0, 0.0, f64::INFINITY),
        ];
        assert_eq!(sound_args(film, &odd, 9.0, out), None);
        // They are left out of a run that has something to play.
        let mut some = odd.to_vec();
        some.push(clip("b.wav", 0.0, 0.0, 1.0));
        let args = words(&sound_args(film, &some, 0.0, out).unwrap());
        assert_eq!(args.iter().filter(|a| *a == "-i").count(), 2);
        assert!(command_len(&sound_args(film, &some, 0.0, out).unwrap()) > args.join(" ").len());
    }

    #[test]
    fn a_run_can_be_given_up_from_another_thread() {
        let halt = Halt::default();
        let theirs = halt.clone();
        assert!(!halt.raised());
        std::thread::spawn(move || theirs.raise()).join().unwrap();
        assert!(halt.raised());
    }
}
