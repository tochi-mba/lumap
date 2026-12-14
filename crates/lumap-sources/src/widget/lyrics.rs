//! Kinetic lyrics: `.lrc` files read into timed lines, and which line is sung when.
//!
//! An `.lrc` line is `[mm:ss.xx]words` (several stamps may share the words); `[ti:]` and
//! `[ar:]` name the song and `[offset:+/-ms]` moves every line sooner (positive) or later.
//! Text with no stamps at all is wall typography: each line holds for [`PLAIN_SECONDS`].

/// How long a line without a stamp, or the last line, is shown.
pub const PLAIN_SECONDS: f64 = 4.0;

/// A song's words in time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lyrics {
    /// `(seconds, words)`, in order.
    pub lines: Vec<(f64, String)>,
    /// The song's title from `[ti:]`.
    pub title: Option<String>,
    /// The singer from `[ar:]`.
    pub artist: Option<String>,
    /// True when the lines carried stamps (else they were timed evenly).
    pub timed: bool,
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss:xx` as seconds.
fn stamp(tag: &str) -> Option<f64> {
    let (m, rest) = tag.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    let rest = rest.replacen(':', ".", 1);
    let s: f64 = rest.trim().parse().ok()?;
    (m >= 0.0 && (0.0..60.0).contains(&s)).then_some(m * 60.0 + s)
}

/// Reads an `.lrc` text (or plain lines, see the module notes).
#[must_use]
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut lyrics = Lyrics::default();
    let mut offset = 0.0;
    let mut plain = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        let mut tagged = false;
        while let Some(inner) = rest.strip_prefix('[') {
            let Some((tag, after)) = inner.split_once(']') else {
                break;
            };
            tagged = true;
            if let Some(t) = stamp(tag) {
                stamps.push(t);
            } else if let Some((key, value)) = tag.split_once(':') {
                let value = value.trim().to_string();
                match key.trim().to_ascii_lowercase().as_str() {
                    "ti" if !value.is_empty() => lyrics.title = Some(value),
                    "ar" if !value.is_empty() => lyrics.artist = Some(value),
                    "offset" => offset = value.parse::<f64>().unwrap_or(0.0) / 1000.0,
                    _ => {}
                }
            }
            rest = after.trim_start();
        }
        let words = rest.trim().to_string();
        if stamps.is_empty() {
            if !tagged && !words.is_empty() {
                plain.push(words);
            }
            continue;
        }
        for t in stamps {
            lyrics.lines.push((t, words.clone()));
        }
    }
    if lyrics.lines.is_empty() {
        lyrics.lines = plain
            .into_iter()
            .enumerate()
            .map(|(i, w)| (i as f64 * PLAIN_SECONDS, w))
            .collect();
    } else {
        lyrics.timed = true;
        for (t, _) in &mut lyrics.lines {
            *t = (*t - offset).max(0.0);
        }
        lyrics
            .lines
            .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }
    lyrics
}

/// Where in the words a moment is.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment<'a> {
    /// The line being sung (`None` before the first).
    pub index: Option<usize>,
    /// Its words (empty before the first line or in a gap).
    pub line: &'a str,
    /// The words that come next.
    pub next: Option<&'a str>,
    /// Seconds since this line began.
    pub into: f64,
    /// How far through this line, 0 to 1 (until the next line or [`PLAIN_SECONDS`]).
    pub progress: f32,
}

impl Lyrics {
    /// When the words end: the last line plus [`PLAIN_SECONDS`].
    #[must_use]
    pub fn length(&self) -> f64 {
        self.lines.last().map_or(0.0, |(t, _)| t + PLAIN_SECONDS)
    }

    /// The line sung `t` seconds into the song.
    #[must_use]
    pub fn at(&self, t: f64) -> Moment<'_> {
        let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
        let index = self.lines.iter().rposition(|(start, _)| *start <= t);
        let next_i = index.map_or(0, |i| i + 1);
        let next = self.lines.get(next_i);
        let (start, line) = index.map_or((0.0, ""), |i| {
            let (s, w) = &self.lines[i];
            (*s, w.as_str())
        });
        let end = next.map_or(start + PLAIN_SECONDS, |(s, _)| *s);
        let span = (end - start).max(1e-6);
        Moment {
            index,
            line,
            next: next.map(|(_, w)| w.as_str()),
            into: t - start,
            progress: ((t - start) / span).clamp(0.0, 1.0) as f32,
        }
    }
}

/// Letters and digits only, lower case, for matching a song's name loosely.
fn loose(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Whether words named `name` (an `[ti:]` or a file's name) belong to the track `track`.
#[must_use]
pub fn matches_track(name: &str, track: &str) -> bool {
    let (a, b) = (loose(name), loose(track));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SONG: &str = "[ti:Glass Rooms]\n[ar:REX]\n[offset:+500]\n\
        [00:12.00]Second line\n[00:02.50][00:20.00]Chorus\n[00:30]\n[bad]words\nnoise";

    #[test]
    fn an_lrc_file_reads_into_sorted_lines_moved_by_its_offset() {
        let l = parse_lrc(SONG);
        assert!(l.timed);
        assert_eq!(l.title.as_deref(), Some("Glass Rooms"));
        assert_eq!(l.artist.as_deref(), Some("REX"));
        let times: Vec<f64> = l.lines.iter().map(|(t, _)| *t).collect();
        assert_eq!(times.len(), 4);
        for (got, want) in times.iter().zip([2.0, 11.5, 19.5, 29.5]) {
            assert!((got - want).abs() < 1e-9, "{times:?}");
        }
        assert_eq!(l.lines[0].1, "Chorus");
        assert_eq!(l.lines[3].1, "", "a stamp alone is a gap");
        assert!((l.length() - 33.5).abs() < 1e-9);
    }

    #[test]
    fn the_moment_interpolates_through_each_line() {
        let l = parse_lrc(SONG);
        let m = l.at(1.0);
        assert_eq!((m.index, m.line, m.next), (None, "", Some("Chorus")));
        let m = l.at(6.75);
        assert_eq!(m.index, Some(0));
        assert_eq!(m.line, "Chorus");
        assert_eq!(m.next, Some("Second line"));
        // 4.75 s into a line 9.5 s long: halfway.
        assert!((m.progress - 0.5).abs() < 1e-4 && (m.into - 4.75).abs() < 1e-9);
        let m = l.at(31.5);
        assert_eq!((m.index, m.next), (Some(3), None));
        assert!(
            (m.progress - 0.5).abs() < 1e-4,
            "the last line lasts four seconds"
        );
        assert!((l.at(1e9).progress - 1.0).abs() < 1e-6);
        assert_eq!(l.at(f64::NAN).index, None);
    }

    #[test]
    fn plain_lines_are_timed_evenly_and_songs_match_loosely() {
        let l = parse_lrc("Light finds the wall\n\nSlow and bright\n");
        assert!(!l.timed);
        assert_eq!(
            l.lines,
            vec![
                (0.0, "Light finds the wall".into()),
                (4.0, "Slow and bright".into())
            ]
        );
        assert_eq!(l.at(5.0).line, "Slow and bright");
        assert!(parse_lrc("").lines.is_empty());
        assert!((Lyrics::default().length()).abs() < 1e-9);
        assert!(matches_track("glass_rooms", "Glass Rooms (Live)"));
        assert!(matches_track("Glass Rooms (Live)", "glass rooms"));
        assert!(!matches_track("Other Song", "Glass Rooms"));
        assert!(!matches_track("", "Glass Rooms"));
        assert_eq!(stamp("01:02:50").map(|s| (s * 100.0).round()), Some(6250.0));
        assert_eq!(stamp("01:75"), None);
    }
}
