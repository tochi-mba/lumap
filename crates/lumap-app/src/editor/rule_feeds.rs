//! What the automation rules read from the computer: its device status (the battery and the
//! Wi-Fi, for `Battery low` and `Wi-Fi lost`) and its media session (what music plays, for
//! `Music changes`). Each is read only while an enabled rule waits for it, through the same
//! shared readers the wall's status and now-playing panels use, so a rule never starts a
//! second reader.

use super::LumapApp;
use lumap_sources::live_input::device_status::{Readings, SystemReadings};
use lumap_sources::live_input::feed::{is_lost, Reader};
use lumap_sources::live_input::now_playing::{MediaFeed, MediaReading, SystemMediaFeed};
use std::time::{Duration, Instant};

/// How often the device status is handed to the rules (the reader itself reads every 20 s).
const DEVICE_EVERY: Duration = Duration::from_secs(2);

/// The readers' state between frames.
#[derive(Default)]
pub struct RuleFeeds {
    media: SystemMediaFeed,
    track: Option<(bool, String)>,
    device_at: Option<Instant>,
}

/// What a media reading says plays: `(playing, "title - artist")`, or nothing.
#[must_use]
pub fn track_of(reading: &MediaReading) -> (bool, String) {
    reading.track.as_ref().map_or((false, String::new()), |t| {
        let name = match (t.title.trim(), t.artist.trim()) {
            (title, "") => title.to_string(),
            ("", artist) => artist.to_string(),
            (title, artist) => format!("{title} - {artist}"),
        };
        (t.playing, name)
    })
}

impl LumapApp {
    /// Hands the rules what they wait for from the computer this frame.
    pub(crate) fn feed_rules(&mut self, now: Instant) {
        let clock = self.editor.sources.time();
        let due = self
            .rule_feeds
            .device_at
            .is_none_or(|at| now.saturating_duration_since(at) >= DEVICE_EVERY);
        if due && self.editor.rules_need_device() {
            self.rule_feeds.device_at = Some(now);
            if let Some((_, reading)) = SystemReadings.latest(false) {
                self.editor.tick_rule_device(&reading, clock);
            }
        }
        if self.editor.rules_need_music() {
            // Asking keeps the reader wanted. One that stopped says nothing plays, which is not
            // the music stopping: the rules keep what they last knew until it is back.
            let read = self.rule_feeds.media.latest(false);
            if let Some((_, reading)) = read.filter(|_| !is_lost(Reader::Music)) {
                self.rule_feeds.track = Some(track_of(&reading));
            }
            let track = self.rule_feeds.track.clone();
            self.editor.tick_rule_music(track, clock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_sources::live_input::now_playing::Track;

    fn reading(title: &str, artist: &str, playing: bool) -> MediaReading {
        MediaReading {
            track: Some(Track {
                title: title.into(),
                artist: artist.into(),
                app: "Spotify".into(),
                playing,
                position_s: 0.0,
                length_s: 0.0,
                art: None,
            }),
            ..MediaReading::default()
        }
    }

    #[test]
    fn a_media_reading_names_the_song_and_whether_it_plays() {
        assert_eq!(track_of(&MediaReading::default()), (false, String::new()));
        assert_eq!(
            track_of(&reading("Rain", "Band", true)),
            (true, "Rain - Band".into())
        );
        assert_eq!(
            track_of(&reading("Rain", " ", false)),
            (false, "Rain".into())
        );
        assert_eq!(track_of(&reading("", "Band", true)), (true, "Band".into()));
    }
}
