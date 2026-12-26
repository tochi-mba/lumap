//! Opening a film on a thread with its first picture held ready, and trying one that stopped
//! again.
//!
//! A film stops when its file goes away (a drive pulled out, a folder moved), when its decoder
//! is ended from outside or falls over, or when it never opened. The surface keeps its last
//! picture, the film's clock goes on, and it is tried again after 2, 4 and then every 8
//! seconds, coming back where the clock is by then.

use super::{colour, probe, Decoder, ProbeState, VideoInfo, VideoSource};
use crate::SourceError;
use std::sync::mpsc::{sync_channel, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The longest the opening thread waits for a film's first picture before it hands the film
/// over without it.
const FIRST_PICTURE: Duration = Duration::from_secs(10);
/// How long a decoder that has closed its output may take to say how it ended (seconds of the
/// frame clock) before it is taken to have died.
const LAST_WORDS: f64 = 1.0;
/// A film that ends this close to its length (seconds) has played to its end.
const NEAR_THE_END: f64 = 1.0;
/// A cleanly-ended film must be at least this many seconds short of its probed length to be
/// reported as cut off (avoids false alarms from audio tails or container rounding).
pub(super) const CUT_SHORT_SECS: f64 = 2.0;
/// And at least this fraction short of its probed length.
pub(super) const CUT_SHORT_FRACTION: f64 = 0.10;
/// A film that has played this long since it was tried again (seconds) is well again: the next
/// time it stops, it is tried after two seconds once more.
const WELL_AGAIN: f64 = 10.0;

/// True when a film that delivered through `shown` seconds ended clearly before its probed
/// `length` seconds.
pub(super) fn is_cut_short(shown: f64, length: f64) -> bool {
    if !shown.is_finite() || !length.is_finite() || length <= 0.0 {
        return false;
    }
    let missing = length - shown;
    missing >= CUT_SHORT_SECS && missing >= length * CUT_SHORT_FRACTION
}

/// Formats `seconds` as `m:ss` (or `h:mm:ss` for an hour or longer).
pub(super) fn format_clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Plain-English notice for a film that ended cleanly well before its probed length.
pub(super) fn cut_short_message(shown: f64, length: f64) -> String {
    format!(
        "This film ends at {} of {}: the file looks cut off. Copy it again.",
        format_clock(shown),
        format_clock(length)
    )
}

/// How a decoder ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum End {
    /// Its output is closed, since this time, and it has not said how it ended.
    Closing(f64),
    /// It played all there was.
    Played,
    /// It stopped before that.
    Died,
}

/// A film opened on a thread.
pub(super) struct Opened {
    pub(super) info: VideoInfo,
    /// Its decoder from the first frame on, with that frame ready, when it started.
    pub(super) decoder: Option<Decoder>,
    /// How long that decoder took to its first picture.
    pub(super) took: f64,
}

impl Decoder {
    /// Waits here for the first picture, so whoever takes the decoder over has it at once.
    fn hold_first(&mut self, most: Duration) {
        match self.frames.recv_timeout(most) {
            Ok(frame) => self.held = Some(frame),
            // Said again when the next picture is asked for.
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
    }

    /// Whether its program ended well; `None` while it is still running.
    fn ended_well(&mut self) -> Option<bool> {
        let Some(child) = &mut self.child else {
            return Some(true);
        };
        match child.try_wait() {
            Ok(status) => status.map(|s| s.success()),
            Err(_) => Some(false),
        }
    }
}

impl VideoSource {
    /// Probes the film and decodes its first picture on a thread.
    pub(super) fn open_on_a_thread(&mut self) {
        let (tx, rx) = sync_channel(1);
        let (tools, path) = (self.tools.clone(), self.path.clone());
        let (looping, free) = (self.transport.playback.looping, Arc::clone(&self.free_bufs));
        self.started = Some(self.now);
        self.retry.started();
        let spawned = std::thread::Builder::new()
            .name("lumap-video-probe".into())
            .spawn(move || {
                let opened = probe(&tools, &path).map(|info| {
                    // Starting the decoder asks this ffmpeg what it can do (`-filters` and
                    // `-decoders`, up to their time limit) here, once per ffmpeg, so the
                    // answers are known before the frame loop needs them.
                    let from = Instant::now();
                    let mut decoder = Decoder::spawn(&tools, &path, &info, 0, looping, &free).ok();
                    if let Some(d) = &mut decoder {
                        d.hold_first(FIRST_PICTURE);
                    }
                    Opened {
                        info,
                        decoder,
                        took: from.elapsed().as_secs_f64(),
                    }
                });
                let _ = tx.send(opened);
            });
        match spawned {
            Ok(_) => {
                self.probe = ProbeState::Pending {
                    rx,
                    pending_seek: None,
                }
            }
            Err(e) => self.would_not_open(e.to_string()),
        }
    }

    fn would_not_open(&mut self, why: String) {
        self.probe = ProbeState::Failed(why.clone());
        self.stopped(why);
    }

    /// Takes over a film that has opened, without waiting. True once it has one.
    pub(super) fn poll_probe(&mut self) -> bool {
        if matches!(self.probe, ProbeState::Failed(_)) && self.retry.is_due(self.now) {
            self.open_on_a_thread();
        }
        let ProbeState::Pending { rx, pending_seek } = &mut self.probe else {
            return matches!(self.probe, ProbeState::Ready);
        };
        let opened = match rx.try_recv() {
            Ok(opened) => opened,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(SourceError::Video(
                self.path.clone(),
                "ffprobe ended unexpectedly".into(),
            )),
        };
        let asked = *pending_seek;
        match opened {
            Ok(opened) => {
                self.take_over(opened, asked);
                true
            }
            Err(e) => {
                self.would_not_open(e.to_string());
                false
            }
        }
    }

    fn take_over(&mut self, opened: Opened, asked: Option<f64>) {
        self.info = opened.info;
        self.size = opened.info.decoded_size();
        self.warning = colour::warning(&self.tools, &self.path, &opened.info);
        self.cut_short = None;
        self.probe = ProbeState::Ready;
        if let Some(at) = asked {
            crate::FrameSource::seek(self, at);
            return;
        }
        // The first picture is the one wanted unless the film's clock ran while it would not
        // open, or it was told to loop (or not to) since.
        let from_the_start = self.stream_pos <= 0.0;
        let decoder = opened
            .decoder
            .filter(|d| from_the_start && d.looping == self.transport.playback.looping);
        self.update_transport_position();
        if decoder.is_some() {
            self.decoder = decoder;
            self.began = self.now;
            self.started = Some(self.now - opened.took);
        } else if self.resting.is_none() {
            self.start_at_the_playhead();
        }
    }

    /// Starts a decoder at the frame the film's clock is at.
    pub(super) fn start_at_the_playhead(&mut self) {
        let fps = self.info.fps.max(1.0);
        let first = ((self.transport.position * fps).floor() as i64).max(0);
        self.stream_pos = first as f64 / fps;
        self.start_at(first);
    }

    /// The film stopped, or would not start: its last picture stays, and it is tried again.
    pub(super) fn stopped(&mut self, why: String) {
        let tries = self.retry.failed(self.now);
        if tries == 1 {
            log::warn!("{}: {why}", self.path.display());
        }
        self.decoder = None;
        self.started = None;
        self.error = Some(why);
    }

    /// A picture came: whatever was wrong is over.
    pub(super) fn plays(&mut self, t: f64) {
        self.error = None;
        if self.retry.tries() > 0 && t - self.began >= WELL_AGAIN {
            self.retry.worked();
        }
    }

    /// The decoder has no more pictures: the film goes round again, stays on its last picture,
    /// or, when it stopped before its end, is tried again.
    pub(super) fn at_the_end(&mut self, t: f64) {
        match self.how_it_ended(t) {
            Some(End::Played) if self.transport.playback.looping => {
                // A film that cannot be wound back by ffmpeg itself.
                self.restart();
            }
            Some(End::Played) => {
                // Hold the last frame; keep the position parked at the end.
                let index = self.decoder.as_ref().map_or(0, |d| d.index.max(0));
                self.stream_pos = index as f64 / self.info.fps;
                self.update_transport_position();
            }
            Some(End::Died) => {
                let why = if std::fs::metadata(&self.path).is_err() {
                    "This film's file is not there any more. lumap looks for it again every few \
                     seconds."
                } else {
                    "This film stopped playing. lumap starts it again in a few seconds."
                };
                self.stopped(why.into());
            }
            Some(End::Closing(_)) | None => {}
        }
    }

    fn how_it_ended(&mut self, t: f64) -> Option<End> {
        let length = self.info.duration.filter(|d| *d > 0.0);
        let looping = self.transport.playback.looping;
        let fps = self.info.fps.max(1.0);
        let path = &self.path;
        let d = self.decoder.as_mut()?;
        let since = match d.end {
            Some(End::Closing(since)) => since,
            Some(known) => return Some(known),
            None => t,
        };
        let well = match d.ended_well() {
            Some(well) => well,
            None if (0.0..LAST_WORDS).contains(&(t - since)) => {
                d.end = Some(End::Closing(since));
                return d.end;
            }
            None => false,
        };
        let shown = (d.index + 1) as f64 / fps;
        let near_the_end = length.is_some_and(|l| {
            if looping {
                // Any time round, its end is also its start.
                let place = shown.rem_euclid(l);
                place >= l - NEAR_THE_END || place <= NEAR_THE_END / 2.0
            } else {
                shown >= l - NEAR_THE_END
            }
        });
        let file_missing = std::fs::metadata(path).is_err();
        let died = if d.delivering() {
            // Ended by someone, or short of its end with its file gone.
            (!well && (looping || !near_the_end))
                || (length.is_some() && !near_the_end && file_missing)
        } else {
            // Started in its last moments, there may be nothing left to show.
            looping || !near_the_end
        };
        if !died && well && d.delivering() && !file_missing {
            if let Some(l) = length {
                let short_pass = (!looping || shown < l) && is_cut_short(shown, l);
                if short_pass {
                    self.cut_short = Some(cut_short_message(shown, l));
                }
            }
        }
        d.end = Some(if died { End::Died } else { End::Played });
        d.end
    }
}
