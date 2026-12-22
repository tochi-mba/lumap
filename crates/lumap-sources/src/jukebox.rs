//! The show's music, playing: the right song sounding at the right place for wherever the cue
//! list is, started a moment early so it is heard on time, and the cues told to wait when the
//! sound runs behind them. Headless: it plays through an [`AudioOut`], which tests fake.
//!
//! The computer's own player is lumap's mixer ([`MixedAudioOut`]), which can change a song
//! while it plays: its level at once, a hold and a let-go, another place in the music, and a
//! short ramp to silence for a blackout. A player that cannot (one `ffplay` a song, used when
//! the mixer has no sink) is stopped and started again instead, and its level waits for the
//! next song.
//!
//! While someone takes note ([`Jukebox::note`], the recorder does), it also keeps what was
//! heard and when ([`Heard`]), so a film of the show can be given the same music afterwards.

use crate::audio::delay::LONGEST;
use crate::audio::mixer::MixedAudioOut;
use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use lumap_core::soundtrack::{Segment, Soundtrack};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// How long a player is assumed to take from being asked to being heard, until one has been
/// timed. The next song is asked for this much early.
const LEAD: f64 = 0.3;
/// The longest a player may take to be heard before the wait is put down to something else.
const LONGEST_LEAD: f64 = 2.0;
/// Sound within this of the cues is in step.
const IN_STEP: f64 = 0.02;
/// A song that plays and has come to be this far from the cues is followed: the cues wait for
/// it (or skip ahead to it). More than [`IN_STEP`], so that a player's uneven reports of where
/// it is do not make the cues shuffle.
const DRIFT: f64 = 0.08;
/// A song this close to its end is not followed: a player that winds down says odd things.
const NEAR_END: f64 = 1.0;
/// How long the music takes to fall silent on a blackout, and to come back, in seconds.
pub const MUTE_RAMP: f64 = 0.4;
/// Micro-fade length (seconds) used for A/V sync soft-pause/resume to avoid pops.
pub const SOFT_PAUSE_FADE: f64 = 0.012;
/// Drift threshold (seconds) when strict A/V lock is active.
pub const STRICT_DRIFT: f64 = 0.02;

/// One song sounding.
struct Sounding {
    segment: Segment,
    voice: Box<dyn Voice>,
    /// Its position has been compared with the cues once.
    checked: bool,
    /// It was asked for before its place on the timeline, to be heard on time.
    early: bool,
    /// How loud it plays, 0 to 1.
    volume: f64,
    /// Where it said it was the last time it was asked, to tell a song that plays from one
    /// that stands still.
    seen: Option<f64>,
    /// How far behind the cues it would be heard if its player took no time at all: the
    /// speaker's part of it, which is not the player's lead.
    due: f64,
}

/// A stretch of the music as it was heard in the room: from one start of the music to its
/// stop (or to now, while it plays).
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// The clock time at which the music's timeline was at zero.
    pub origin: f64,
    /// Where on its timeline the music started, in seconds.
    pub from: f64,
    /// The clock time at which it stopped.
    pub until: f64,
    /// The songs it played, each with its file and how it was played. A song that would not
    /// play is not among them.
    pub songs: Vec<(PathBuf, Segment)>,
}

/// The music since it last started.
struct Span {
    /// Where on the timeline it started.
    from: f64,
    /// The songs it plays, once the first tick has seen the soundtrack.
    songs: Option<Vec<(PathBuf, Segment)>>,
}

/// What plays the songs.
enum Player {
    /// The one the jukebox was given.
    Given(Arc<dyn AudioOut>),
    /// The computer's own, made the first time it is needed: asking whether a player is there
    /// starts programs, which opening a project must not wait for.
    System(OnceLock<Arc<dyn AudioOut>>),
}

/// The computer's own player: lumap's mixer when it has a sink to play through, else one
/// `ffplay` a song.
fn system_player() -> Arc<dyn AudioOut> {
    if cfg!(test) {
        return Arc::new(Ffplay);
    }
    let mixed = MixedAudioOut::open_system_songs();
    if mixed.available() {
        Arc::new(mixed)
    } else {
        Arc::new(Ffplay)
    }
}

/// What is left of the music's level in a dip: 6 dB less.
const DIP: f64 = 0.5;
/// How long a dip lasts before the music comes back up, in seconds.
const DIP_TIME: f64 = 1.1;

/// Plays a [`Soundtrack`] along a clock.
#[allow(clippy::struct_excessive_bools)]
pub struct Jukebox {
    player: Player,
    sounding: Vec<Sounding>,
    /// Songs that have played out (or would not start) since the music last started.
    done: Vec<usize>,
    /// The clock time at which the music's timeline is at zero, while it plays.
    origin: Option<f64>,
    /// How long the player takes, without the speaker after it ([`Jukebox::set_delay`]).
    lead: f64,
    /// How much later the room hears a sound than it sees a picture sent at the same moment,
    /// in seconds; negative when the projector is the slower one.
    delay: f64,
    /// A change of `delay` the cues have not taken up yet.
    owed: f64,
    /// Whether the player is there, once asked.
    able: OnceLock<bool>,
    /// Why the music does not play, when it should.
    pub trouble: Option<String>,
    /// The music since it last started, while it plays.
    span: Option<Span>,
    /// What was heard and has stopped, while someone takes note.
    heard: Vec<Heard>,
    noting: bool,
    /// The clock time the jukebox last saw.
    last: f64,
    /// How loud songs play, 0 to 1.
    volume: f64,
    /// Where on its timeline the music is held, while it is.
    paused: Option<f64>,
    /// True when the current pause was triggered by A/V sync buffer hold rather than the user.
    soft_paused: bool,
    /// When true, [`Jukebox::drift`] tracks audio tightly within [`STRICT_DRIFT`].
    strict_sync: bool,
    /// Silent for a blackout: the music runs on, at no level.
    muted: bool,
    /// The clock time until which it makes room for something else ([`Jukebox::dip`]).
    dip: Option<f64>,
    /// Ducked under spoken companion audio to [`crate::voice::DUCK_SCALE`].
    voice_ducked: bool,
}

impl Default for Jukebox {
    fn default() -> Self {
        // Whether ffplay is there is asked now, aside, so the first song never waits for it.
        if !cfg!(test) {
            crate::audio::player_check::ask_early(&crate::video::Tools::from_env());
        }
        Self::with(Player::System(OnceLock::new()))
    }
}

impl Jukebox {
    /// A jukebox that plays through `out`.
    pub fn new(out: Arc<dyn AudioOut>) -> Self {
        Self::with(Player::Given(out))
    }

    fn with(player: Player) -> Self {
        Self {
            player,
            sounding: Vec::new(),
            done: Vec::new(),
            origin: None,
            lead: LEAD,
            delay: 0.0,
            owed: 0.0,
            able: OnceLock::new(),
            trouble: None,
            span: None,
            heard: Vec::new(),
            noting: false,
            last: 0.0,
            volume: 1.0,
            paused: None,
            soft_paused: false,
            strict_sync: false,
            muted: false,
            dip: None,
            voice_ducked: false,
        }
    }

    /// The player, made now when it is the computer's own and was not needed before.
    fn out(&self) -> &Arc<dyn AudioOut> {
        match &self.player {
            Player::Given(out) => out,
            Player::System(made) => made.get_or_init(system_player),
        }
    }

    /// The player, when it has been made: asking it something must not make it.
    fn made_out(&self) -> Option<&Arc<dyn AudioOut>> {
        match &self.player {
            Player::Given(out) => Some(out),
            Player::System(made) => made.get(),
        }
    }

    /// Says how much later the room hears a sound than it sees a picture sent at the same
    /// moment, in seconds: what the speaker adds after the player, less what the projector adds
    /// ([`crate::audio::delay::light_waits`]). The player cannot know it. From then on every
    /// place this jukebox gives is what the room hears while it sees the picture made now, and
    /// songs are asked for that much earlier. Music that plays is put right at the next
    /// [`Jukebox::tick`]. At most [`LONGEST`] either way; not-a-number is none.
    pub fn set_delay(&mut self, seconds: f64) {
        let delay = if seconds.is_finite() {
            seconds.clamp(-LONGEST, LONGEST)
        } else {
            0.0
        };
        let change = delay - self.delay;
        if change.abs() < 1e-9 {
            return;
        }
        self.delay = delay;
        self.owed += change;
        for s in self.sounding.iter_mut().filter(|s| !s.checked) {
            s.due += change;
        }
    }

    /// The delay set with [`Jukebox::set_delay`], in seconds.
    pub fn delay(&self) -> f64 {
        self.delay
    }

    /// How loud songs play, 0 to 1.
    pub fn volume(&self) -> f64 {
        self.volume
    }

    /// The level songs sound at right now: [`Jukebox::volume`], half of it in a dip, 35%
    /// while companion speech is playing, or nothing while muted.
    fn level(&self) -> f64 {
        if self.muted {
            return 0.0;
        }
        let scale = match (self.dip.is_some(), self.voice_ducked) {
            (true, true) => DIP.min(crate::voice::DUCK_SCALE),
            (true, false) => DIP,
            (false, true) => crate::voice::DUCK_SCALE,
            (false, false) => 1.0,
        };
        self.volume * scale
    }

    /// Ducks active songs down to 35% while the companion speaks, ramping back over 0.6 s.
    pub fn set_voice_duck(&mut self, ducked: bool) {
        if ducked == self.voice_ducked {
            return;
        }
        self.voice_ducked = ducked;
        if !self.playing() || self.paused.is_some() || !self.out().live() {
            return;
        }
        let secs = if ducked {
            0.08
        } else {
            crate::voice::DUCK_RETURN_SECS
        };
        self.ramp(secs);
    }

    /// Takes the sounding songs to their level over `secs` seconds.
    fn ramp(&mut self, secs: f64) {
        let level = self.level();
        for s in &mut self.sounding {
            if s.voice.set_volume_over(level, secs) {
                s.volume = level;
            }
        }
    }

    /// Makes room for something short: the music goes down by 6 dB for a little over a second
    /// and comes back by itself. Nothing happens with no music, or a player that cannot change
    /// a playing song.
    pub fn dip(&mut self) {
        if !self.playing() || self.paused.is_some() || !self.out().live() {
            return;
        }
        let was = self.dip.replace(self.last + DIP_TIME);
        if was.is_none() {
            self.ramp(0.08);
        }
    }

    /// Sets how loud songs play, 0 to 1 (anything else is taken as the nearest of the two, and
    /// not-a-number as 1). Every song that starts from now on plays at it; a song that is
    /// sounding changes at once when its player can do that while it plays.
    pub fn set_volume(&mut self, volume: f64) {
        let volume = if volume.is_nan() {
            1.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        if (volume - self.volume).abs() < 1e-9 {
            return;
        }
        self.volume = volume;
        if self.muted {
            // Heard when the mute lifts.
            return;
        }
        let level = self.level();
        for s in &mut self.sounding {
            if s.voice.set_volume(level) {
                s.volume = level;
            }
        }
    }

    /// True while a song sounds at an older level than [`Jukebox::volume`]: its player cannot
    /// change the level of a song that is already playing, so the new one is heard from the
    /// next song.
    pub fn volume_waits(&self) -> bool {
        let level = self.level();
        self.sounding
            .iter()
            .any(|s| (s.volume - level).abs() > 1e-9)
    }

    /// Takes the music down to silence over [`MUTE_RAMP`] (`true`) or brings it back up to its
    /// level: what a blackout does to the sound. The music runs on while it is muted, so it
    /// comes back where the show is. False when it plays through a player that cannot change
    /// a playing song: stop the music instead.
    pub fn set_muted(&mut self, on: bool) -> bool {
        if on && self.playing() && !self.out().live() {
            return false;
        }
        if on == self.muted {
            return true;
        }
        self.muted = on;
        self.ramp(MUTE_RAMP);
        true
    }

    /// True while the music is muted.
    pub fn muted(&self) -> bool {
        self.muted
    }

    /// How loud the songs are right now, left and right, 0 to 1: `None` when the player has
    /// no meter to read (or has not been needed yet).
    pub fn levels(&self) -> Option<[f32; 2]> {
        match &self.player {
            Player::Given(out) => out.levels(),
            Player::System(made) => made.get().and_then(|out| out.levels()),
        }
    }

    /// How loud each frequency band of the songs is right now: `None` when the player has no
    /// samples to look at (or has not been needed yet).
    pub fn bands(&self) -> Option<crate::bands::Bands> {
        match &self.player {
            Player::Given(out) => out.bands(),
            Player::System(made) => made.get().and_then(|out| out.bands()),
        }
    }

    /// True when songs can be played: the player is there. Asked once and remembered until
    /// [`Jukebox::forget`]. Asking does not make the computer's own player: both kinds of it
    /// need `ffplay`, so whether that is there is the answer.
    pub fn can_play(&self) -> bool {
        *self.able.get_or_init(|| match &self.player {
            Player::Given(out) => out.available(),
            Player::System(made) => made
                .get()
                .map_or_else(|| Ffplay.available(), |out| out.available()),
        })
    }

    /// Forgets whether the player is there (the tools lumap uses may have changed). The
    /// computer's own player is made anew the next time it is needed, unless music plays
    /// through it now.
    pub fn forget(&mut self) {
        self.able = OnceLock::new();
        if let (Player::System(made), false) = (&mut self.player, self.origin.is_some()) {
            *made = OnceLock::new();
        }
    }

    /// True while music plays (or is about to), held or not.
    pub fn playing(&self) -> bool {
        self.origin.is_some()
    }

    /// True while the music is held where it is.
    pub fn paused(&self) -> bool {
        self.paused.is_some()
    }

    /// True while the music is held by an A/V sync soft-pause (not a user pause).
    pub fn soft_paused(&self) -> bool {
        self.paused.is_some() && self.soft_paused
    }

    /// Enables tighter drift correction (`<= 20 ms`) for strict A/V lock mode.
    pub fn set_strict_sync(&mut self, strict: bool) {
        self.strict_sync = strict;
    }

    /// True when an active sounding voice reports buffering/underrun while unpaused.
    #[must_use]
    pub fn is_buffering(&self) -> bool {
        self.origin.is_some()
            && self.paused.is_none()
            && self.sounding.iter().any(|s| s.voice.is_buffering())
    }

    /// Authoritative timeline position reported directly by the newest active voice, if any,
    /// less the speaker's delay ([`Jukebox::set_delay`]). `None` while the first of the music is
    /// still on its way to the room: told as the beginning, it would have the audio and video
    /// lock start the timeline too soon, and the cues made to wait a second time.
    #[must_use]
    pub fn authoritative_position(&self) -> Option<f64> {
        if self.origin.is_none() || self.paused.is_some() {
            return None;
        }
        let leader = self.sounding.iter().rev().find(|s| s.checked)?;
        let pos = leader.voice.position()?;
        if pos + NEAR_END >= leader.segment.end {
            return None;
        }
        let at = leader.segment.start + pos - self.delay;
        if self.delay > 0.0 && at < 0.0 {
            return None;
        }
        Some(at.max(0.0))
    }

    /// How far the song that sounds has played on since the last [`Jukebox::tick`], in seconds.
    /// `None` while the music is held and before any song is heard.
    #[must_use]
    pub fn heard_past_last_tick(&self) -> Option<f64> {
        Some(self.authoritative_position()? - (self.last - self.origin?))
    }

    /// Snaps the jukebox timeline origin so `position(now)` equals `audio_pos`.
    pub fn sync_origin_to(&mut self, audio_pos: f64, now: f64) {
        if self.origin.is_some() && self.paused.is_none() && audio_pos.is_finite() {
            self.origin = Some(now - audio_pos.max(0.0));
        }
    }

    /// Where the music is on its timeline at clock time `now`, in seconds, while it plays.
    pub fn position(&self, now: f64) -> Option<f64> {
        let origin = self.origin?;
        Some(self.paused.unwrap_or((now - origin).max(0.0)))
    }

    /// Where the music was on its timeline at the last tick, hold, scrub, or start.
    pub fn last_position(&self) -> Option<f64> {
        let origin = self.origin?;
        Some(self.paused.unwrap_or((self.last - origin).max(0.0)))
    }

    /// Which song is heard and how far into its file, in seconds, as of the last
    /// [`Jukebox::tick`]: the newest song whose player has said where it is (in a crossfade,
    /// the one coming in), by then put in step with the cues, so this is where the sound is,
    /// not where it was asked to be. `None` before any song is heard, while the music is held
    /// or muted, and when nothing plays.
    pub fn heard_place(&self) -> Option<(usize, f64)> {
        if self.paused.is_some() || self.muted {
            return None;
        }
        self.song_place()
    }

    /// As [`Jukebox::heard_place`], and also while the music is held or muted: where the song
    /// is, for a picture that stands still or runs on with it.
    pub fn song_place(&self) -> Option<(usize, f64)> {
        let at = self.last - self.origin?;
        let at = self.paused.unwrap_or(at);
        // With a late speaker the song coming in plays before the room hears it.
        let on_its_way = |s: &Sounding| self.delay > 0.0 && at < s.segment.start;
        let mut songs = self.sounding.iter().rev();
        let song = songs.find(|s| s.checked && !on_its_way(s))?;
        let into = at - song.segment.start;
        (0.0..song.segment.end)
            .contains(&into)
            .then_some((song.segment.track, into))
    }

    /// Starts the music `at` seconds into its timeline, at clock time `now`. The songs
    /// themselves start on the next [`Jukebox::tick`].
    pub fn play(&mut self, at: f64, now: f64) {
        self.last = now;
        self.stop();
        self.trouble = None;
        self.origin = Some(now - at.max(0.0));
        self.span = Some(Span {
            from: at.max(0.0),
            songs: None,
        });
    }

    /// Ends the stretch of music that is being heard, and notes it when someone takes note.
    fn close_span(&mut self) {
        if let (Some(span), Some(origin), true) = (self.span.take(), self.origin, self.noting) {
            self.heard.push(Heard {
                origin,
                from: span.from,
                until: self.last,
                songs: span.songs.unwrap_or_default(),
            });
        }
    }

    /// Stops the music.
    pub fn stop(&mut self) {
        self.close_span();
        self.sounding.clear();
        self.done.clear();
        self.origin = None;
        self.paused = None;
        self.soft_paused = false;
        self.owed = 0.0;
    }

    /// Holds the music where it is at clock time `now`. Songs stay as they are when the player
    /// can hold them; otherwise they stop, and start again there on [`Jukebox::resume`]. False
    /// when no music plays or it is held already.
    pub fn pause(&mut self, now: f64) -> bool {
        if self.paused.is_some() {
            // Promote a buffer soft-pause into an explicit user pause.
            if self.soft_paused {
                self.soft_paused = false;
                return true;
            }
            return false;
        }
        self.hold_inner(now, None)
    }

    /// Soft-pauses the music with a short micro-fade (`fade_secs`, typically 10-15 ms) for A/V
    /// buffer holds. Marked distinct from a user pause so [`Self::soft_resume`] never overrides
    /// a manual pause.
    pub fn soft_pause(&mut self, now: f64, fade_secs: f64) -> bool {
        if self.paused.is_some() {
            return false;
        }
        self.hold_inner(now, Some(fade_secs))
    }

    fn hold_inner(&mut self, now: f64, soft_fade: Option<f64>) -> bool {
        let Some(origin) = self.origin else {
            return false;
        };
        self.last = now;
        self.close_span();
        self.paused = Some((now - origin).max(0.0));
        self.soft_paused = soft_fade.is_some();
        let mut held = true;
        for s in &mut self.sounding {
            held &= match soft_fade {
                Some(fade) => s.voice.set_soft_paused(true, fade),
                None => s.voice.set_paused(true),
            };
        }
        if !held {
            self.sounding.clear();
        }
        true
    }

    /// Lets held music play on from where it was held, at clock time `now`. False when it is
    /// not held.
    pub fn resume(&mut self, now: f64) -> bool {
        self.release_inner(now, None)
    }

    /// Releases an A/V sync soft-pause with a short micro-fade (`fade_secs`). Does nothing if
    /// the pause was requested by the user.
    pub fn soft_resume(&mut self, now: f64, fade_secs: f64) -> bool {
        if !self.soft_paused {
            return false;
        }
        self.release_inner(now, Some(fade_secs))
    }

    fn release_inner(&mut self, now: f64, soft_fade: Option<f64>) -> bool {
        let Some(at) = self.paused.take() else {
            return false;
        };
        self.soft_paused = false;
        self.last = now;
        self.origin = Some(now - at);
        self.span = Some(Span {
            from: at,
            songs: None,
        });
        for s in &mut self.sounding {
            match soft_fade {
                Some(fade) => {
                    s.voice.set_soft_paused(false, fade);
                }
                None => {
                    s.voice.set_paused(false);
                }
            }
        }
        true
    }

    /// Keeps matching voices alive when editing the soundtrack while it plays or is held.
    /// Voices whose song still sounds at the current timeline position are kept untouched when
    /// their timing and fade-in did not change, or sought to their new offset when the player can
    /// seek; changed or removed segments stop, and the next tick starts any missing song at the
    /// current timeline position. Returns `true` when what is heard changes (a voice stopped,
    /// sought, or replaced, or playback ended because no song covers this point).
    pub fn replan(&mut self, before: &Soundtrack, after: &Soundtrack) -> bool {
        let Some(at) = self.last_position() else {
            return false;
        };
        let plan = after.segments();
        let before_segments = before.segments();
        let mut changed = false;
        let mut claimed = Vec::new();
        let mut kept = Vec::with_capacity(self.sounding.len());
        let mut moved = Vec::new();

        for mut s in std::mem::take(&mut self.sounding) {
            let Some(old_path) = before.tracks.get(s.segment.track).map(|t| &t.path) else {
                changed = true;
                continue;
            };
            if let Some(seg) = plan.iter().find(|seg| {
                !claimed.contains(&seg.track)
                    && after.tracks.get(seg.track).map(|t| &t.path) == Some(old_path)
                    && (seg.start - s.segment.start).abs() < 1e-9
                    && (seg.end - s.segment.end).abs() < 1e-9
                    && (seg.fade_in - s.segment.fade_in).abs() < 1e-9
            }) {
                claimed.push(seg.track);
                s.segment = *seg;
                kept.push(s);
            } else {
                moved.push(s);
            }
        }

        for mut s in moved {
            changed = true;
            let Some(old_path) = before.tracks.get(s.segment.track).map(|t| &t.path) else {
                continue;
            };
            let shifted = plan.iter().find(|seg| {
                !claimed.contains(&seg.track)
                    && seg.sounds_at(at)
                    && after.tracks.get(seg.track).map(|t| &t.path) == Some(old_path)
                    && (seg.end - s.segment.end).abs() < 1e-9
                    && (seg.fade_in - s.segment.fade_in).abs() < 1e-9
            });
            if let Some(seg) = shifted {
                let (from, due) = asked(at - seg.start, self.delay);
                if s.voice.seek(from) {
                    claimed.push(seg.track);
                    s.segment = *seg;
                    (s.checked, s.early, s.seen, s.due) = (false, false, None, due);
                    kept.push(s);
                }
            }
        }

        self.sounding = kept;
        self.retain_done(before, &before_segments, after, &plan);
        self.trouble = None;

        if !changed {
            fn track_path(s: &Soundtrack, at: f64) -> Option<&str> {
                s.tracks.get(s.track_at(at)?).map(|t| t.path.as_str())
            }
            if track_path(before, at) != track_path(after, at) {
                changed = true;
            }
        }

        let over = plan.last().is_none_or(|s| at >= s.start + s.end);
        if over && self.sounding.is_empty() {
            self.stop();
            return true;
        }

        self.close_span();
        if self.paused.is_none() {
            self.span = Some(Span {
                from: at,
                songs: None,
            });
        }
        changed
    }

    fn retain_done(
        &mut self,
        before: &Soundtrack,
        before_segments: &[Segment],
        after: &Soundtrack,
        after_segments: &[Segment],
    ) {
        let old_done = std::mem::take(&mut self.done);
        for old_track in old_done {
            let Some(old_seg) = before_segments.iter().find(|s| s.track == old_track) else {
                continue;
            };
            let Some(old_path) = before.tracks.get(old_track).map(|t| &t.path) else {
                continue;
            };
            if let Some(new_seg) = after_segments.iter().find(|seg| {
                after.tracks.get(seg.track).map(|t| &t.path) == Some(old_path)
                    && (seg.start - old_seg.start).abs() < 1e-9
                    && (seg.end - old_seg.end).abs() < 1e-9
            }) {
                self.done.push(new_seg.track);
            }
        }
    }

    /// Moves the music to `at` seconds on its timeline at clock time `now`, playing or held:
    /// the scrub. A song that sounds at the new place too is moved there when its player can
    /// do that; the others stop, and the next [`Jukebox::tick`] starts what is missing. False
    /// when no music plays.
    pub fn seek(&mut self, at: f64, now: f64) -> bool {
        if self.origin.is_none() || !at.is_finite() {
            return false;
        }
        let at = at.max(0.0);
        self.last = now;
        self.close_span();
        self.trouble = None;
        self.done.clear();
        let delay = self.delay;
        self.sounding.retain_mut(|s| {
            let place = at - s.segment.start;
            let sounds = place >= 0.0 && place < s.segment.end;
            let (from, due) = asked(place, delay);
            if sounds && s.voice.seek(from) {
                // Heard anew: compared with the cues again when it says where it is.
                (s.checked, s.early, s.seen, s.due) = (false, false, None, due);
                true
            } else {
                false
            }
        });
        if self.paused.is_some() {
            self.paused = Some(at);
        } else {
            self.origin = Some(now - at);
            self.span = Some(Span {
                from: at,
                songs: None,
            });
        }
        true
    }

    /// Starts or stops taking note of what is heard. Music that already plays when the noting
    /// starts is noted from where it started; stopping forgets what was noted.
    pub fn note(&mut self, on: bool) {
        if on != self.noting {
            self.noting = on;
            self.heard.clear();
        }
    }

    /// What has been heard since the noting started, in order, up to clock time `now`.
    pub fn heard(&self, now: f64) -> Vec<Heard> {
        let mut heard = self.heard.clone();
        if let (Some(span), Some(origin), true) = (&self.span, self.origin, self.noting) {
            heard.push(Heard {
                origin,
                from: span.from,
                until: now,
                songs: span.songs.clone().unwrap_or_default(),
            });
        }
        heard
    }

    /// A song of the music that plays turned out not to sound: it was not heard.
    fn unheard(span: &mut Option<Span>, track: usize) {
        if let Some(songs) = span.as_mut().and_then(|s| s.songs.as_mut()) {
            songs.retain(|(_, segment)| segment.track != track);
        }
    }

    /// Keeps the right songs sounding at clock time `now`, files resolved against `base`.
    /// Returns how many seconds the cues should wait when the sound has turned out to run
    /// behind them (or ahead: a negative wait), so the two stay in step. That is found out
    /// when a song is first heard, and again whenever a song that plays has drifted.
    pub fn tick(&mut self, soundtrack: &Soundtrack, base: &Path, now: f64) -> Option<f64> {
        let t = now - self.origin?;
        if self.paused.is_some() {
            return None;
        }
        self.last = now;
        // Over, or the clock was set back.
        let over = |until: f64| now >= until || until - now > 2.0 * DIP_TIME;
        if self.dip.is_some_and(over) {
            self.dip = None;
            self.ramp(0.4);
        }
        let segments = soundtrack.segments();
        if let Some(span) = self.span.as_mut().filter(|s| s.songs.is_none()) {
            let songs = segments.iter().filter_map(|segment| {
                let track = soundtrack.tracks.get(segment.track)?;
                Some((crate::resolve(&track.path, base), *segment))
            });
            span.songs = Some(songs.collect());
        }
        self.reap(soundtrack);
        self.start_wanted(soundtrack, &segments, base, t);
        // What the player found out after the fact: its sound stopped reaching the speakers.
        // The player has logged it already.
        if let Some(why) = self.made_out().and_then(|out| out.take_trouble()) {
            self.trouble = Some(why);
        }
        let over = segments.last().is_none_or(|s| t >= s.start + s.end);
        if over && self.sounding.is_empty() {
            self.stop();
            return None;
        }
        // A song heard for the first time is compared with the new delay already; a song that
        // was in step is moved by what the delay changed, however little that is.
        let owed = std::mem::take(&mut self.owed);
        let before = self.compared();
        let mut wait = self.first_heard(t);
        if wait.is_none() && before > 0 && self.compared() == before && owed.abs() > 1e-9 {
            wait = Some(owed);
        }
        let wait = wait.or_else(|| self.drift(t));
        if let (Some(wait), Some(origin)) = (wait, &mut self.origin) {
            *origin += wait;
        }
        wait
    }

    /// How many of the sounding songs have been compared with the cues.
    fn compared(&self) -> usize {
        self.sounding.iter().filter(|s| s.checked).count()
    }

    /// Lets go of the songs that have played out, and says which ended without a sound.
    fn reap(&mut self, soundtrack: &Soundtrack) {
        let (done, trouble, span) = (&mut self.done, &mut self.trouble, &mut self.span);
        self.sounding.retain_mut(|s| {
            let over = s.voice.finished();
            if over {
                done.push(s.segment.track);
                // A song that ends without ever being heard did not play: say which.
                if !s.checked && s.voice.position().is_none() {
                    Self::unheard(span, s.segment.track);
                    if let Some(track) = soundtrack.tracks.get(s.segment.track) {
                        *trouble = Some(format!(
                            "{} would not play. Is it still an audio file lumap can read?",
                            track.label()
                        ));
                    }
                }
            }
            !over
        });
    }

    /// Starts every song that should sound at `t` on the timeline and does not.
    fn start_wanted(&mut self, soundtrack: &Soundtrack, segments: &[Segment], base: &Path, t: f64) {
        for segment in segments {
            let lead = self.lead + self.delay;
            let wanted = t >= segment.start - lead && t < segment.start + segment.end;
            let known = self.done.contains(&segment.track)
                || self
                    .sounding
                    .iter()
                    .any(|s| s.segment.track == segment.track);
            if !wanted || known {
                continue;
            }
            let Some(track) = soundtrack.tracks.get(segment.track) else {
                continue;
            };
            let level = self.level();
            let (from, due) = asked(t - segment.start, self.delay);
            let play = Play {
                from,
                end: segment.end,
                fade_in: segment.fade_in,
                fade_out: segment.fade_out,
                looping: false,
                volume: level,
            };
            let started = crate::local_path::check_song(&track.path)
                .and_then(|()| self.out().start(&crate::resolve(&track.path, base), &play));
            match started {
                Ok(voice) => self.sounding.push(Sounding {
                    segment: *segment,
                    voice,
                    checked: false,
                    early: t < segment.start,
                    volume: level,
                    seen: None,
                    due,
                }),
                Err(why) => {
                    log::warn!("soundtrack: {why}");
                    self.trouble = Some(why);
                    self.done.push(segment.track);
                    Self::unheard(&mut self.span, segment.track);
                }
            }
        }
    }

    /// The first time a song says where it is, compares it with where the cues are: how far
    /// the sound is behind them, when that is more than a player's unevenness.
    fn first_heard(&mut self, t: f64) -> Option<f64> {
        let longest = LONGEST_LEAD + self.delay.abs();
        let mut wait = None;
        for s in &mut self.sounding {
            if s.checked {
                continue;
            }
            let Some(position) = s.voice.position() else {
                continue;
            };
            s.checked = true;
            s.seen = Some(position);
            let behind = t - (s.segment.start + position - self.delay);
            let took = behind - s.due;
            if !s.early && (0.0..=LONGEST_LEAD).contains(&took) {
                self.lead = took;
            }
            if behind.abs() > IN_STEP && behind.abs() <= longest && wait.is_none() {
                wait = Some(behind);
            }
        }
        wait
    }

    /// How far the song the cues go by has drifted from them while it plays. That song is the
    /// newest one that has been heard: in a crossfade, the one coming in. A song that stands
    /// still says nothing (its player may only have stopped reporting), so a dead player
    /// never holds the show; when it moves again, the cues take up what it fell behind.
    fn drift(&mut self, t: f64) -> Option<f64> {
        let leader = self.sounding.iter_mut().rev().find(|s| s.checked)?;
        let position = leader.voice.position()?;
        let moved = leader.seen.is_some_and(|seen| position > seen + 1e-6);
        leader.seen = Some(position);
        if !moved || position + NEAR_END >= leader.segment.end {
            return None;
        }
        let behind = t - (leader.segment.start + position - self.delay);
        let threshold = if self.strict_sync {
            STRICT_DRIFT
        } else {
            DRIFT
        };
        (behind.abs() > threshold && behind.abs() <= LONGEST_LEAD).then_some(behind)
    }
}

/// Where in its file a song is asked for when the cues are `place` seconds into it, and how far
/// behind them it is then due to be heard with the `delay` of [`Jukebox::set_delay`]. A late
/// speaker makes the cues wait, so nothing of the song is skipped; a projector later than the
/// sound shows the picture of a moment ago, so the song starts from there.
fn asked(place: f64, delay: f64) -> (f64, f64) {
    let from = (place + delay.min(0.0)).max(0.0);
    (from, place - from + delay)
}

#[cfg(test)]
mod tests;
