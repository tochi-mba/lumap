//! The mixer's thread: it feeds the mix to a sink by the clock for as long as something plays,
//! lets the sink go when nothing does, and opens another when one is lost (see `sink_watch.rs`
//! for a sink that stops taking its sound).

use super::close::{OutSink, Stopper};
use super::watch::{Done, Watch, HEALED, SOUND_LOST};
use super::{
    blocks_due, frames_unheard, FfplaySink, MixerEngine, BLOCK_FRAMES, CHANNELS, LEAD_BLOCKS,
    MAX_BURST, SAMPLE_RATE, WAKE,
};
use crate::video::Tools;
use lumap_core::room_sound::SpeakerTopology;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a sink that was lost, or would not open, is left alone before another is tried: an
/// `ffplay` that will not run must not be started over and over.
const RETRY: Duration = Duration::from_secs(1);

/// What the mixer's thread is doing with nothing playing, for the log of a hang.
const RESTING: &str = "waiting for something to play";
/// The same while it lets a sink go, which waits for what was written to be heard.
const CLOSING: &str = "closing the sound output";

/// Opens the sink for a speaker topology and output device.
pub(crate) type OpenSink<'a> =
    dyn Fn(SpeakerTopology, Option<&str>) -> Result<Box<dyn OutSink>, String> + 'a;

/// An open sink, and the clock it is fed by. Let go of, it closes its sink gently, so what was
/// written is heard to the end (see `sink_close.rs`).
struct Feeding<'w> {
    /// `None` when `ffplay` would not start or has gone: the mix is rendered all the same, so
    /// songs go on and end, and another start is tried later.
    sink: Option<Box<dyn OutSink>>,
    /// How to stop the sink's player while a write to it is held.
    stopper: Option<Stopper>,
    /// Who watches the writes.
    watch: &'w Watch,
    topology: SpeakerTopology,
    device: Option<String>,
    since: Instant,
    written: u64,
    /// When the sink was lost.
    lost: Option<Instant>,
}

impl<'w> Feeding<'w> {
    fn open(
        open: &OpenSink<'_>,
        topology: SpeakerTopology,
        device: Option<String>,
        watch: &'w Watch,
    ) -> Self {
        let sink = open(topology, device.as_deref()).ok();
        Self {
            lost: sink.is_none().then(Instant::now),
            stopper: sink.as_ref().and_then(|s| s.stopper()),
            sink,
            watch,
            topology,
            device,
            since: Instant::now(),
            written: 0,
        }
    }

    /// Writes the blocks that are due. False when it is time to open another sink.
    fn feed(
        &mut self,
        engine: &Mutex<MixerEngine>,
        pcm: &mut Vec<i16>,
        bytes: &mut Vec<u8>,
    ) -> bool {
        let block = BLOCK_FRAMES as u64;
        let mut elapsed = self.since.elapsed().as_secs_f64();
        let wanted = (elapsed * f64::from(SAMPLE_RATE)) as u64 + LEAD_BLOCKS * block;
        let behind = wanted.saturating_sub(self.written);
        if behind > MAX_BURST * block {
            // Far behind (the computer slept, or stalled): take up from now, and leave what
            // was missed unplayed.
            let skip = (behind - MAX_BURST * block) as f64 / f64::from(SAMPLE_RATE);
            self.since += Duration::from_secs_f64(skip);
            elapsed -= skip;
        }
        for _ in 0..blocks_due(elapsed, self.written) {
            {
                let mut guard = engine.lock().unwrap_or_else(PoisonError::into_inner);
                let played = self.sink.as_ref().and_then(|s| s.played());
                guard.set_latency(if self.sink.is_some() {
                    frames_unheard(self.written, played)
                } else {
                    0
                });
                guard.render_frames(BLOCK_FRAMES, pcm);
            }
            self.written += block;
            let Some(sink) = self.sink.as_mut() else {
                continue;
            };
            bytes.clear();
            for s in pcm.iter() {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            let wrote = self
                .watch
                .during(self.stopper.as_ref(), || sink.write_s16(bytes));
            if let Err(why) = wrote {
                self.lose(engine, &why);
            }
        }
        if self.sink.is_some() && self.since.elapsed() >= HEALED {
            self.watch.healed();
        }
        self.lost.is_none_or(|at| at.elapsed() < RETRY)
    }

    /// The sink would not take what it was sent: it is let go of (and its player stopped),
    /// and that is said, once until the sound plays well again.
    fn lose(&mut self, engine: &Mutex<MixerEngine>, said: &str) {
        self.sink = None;
        self.stopper = None;
        self.lost = Some(Instant::now());
        let Some(why) = self.watch.why_lost(said) else {
            return;
        };
        if self.watch.first_loss() {
            log::warn!("the sound output was lost ({why}); another is started in a moment");
            engine
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .tell_sound_lost(SOUND_LOST);
        }
    }
}

impl Drop for Feeding<'_> {
    fn drop(&mut self) {
        if let Some(sink) = self.sink.take() {
            let unheard = frames_unheard(self.written, sink.played());
            // Closing writes a little silence: watched too, so a player that stopped reading
            // cannot hold it.
            let stopper = self.stopper.take();
            self.watch.during(stopper.as_ref(), || sink.close(unheard));
        }
    }
}

/// Feeds the mixer's blocks to `ffplay` by the clock for as long as something plays, and lets
/// the sink go when nothing does.
pub(crate) fn pump_system_sink(engine: &Mutex<MixerEngine>, stop: &AtomicBool, tools: &Tools) {
    pump_with(engine, stop, &|topology, device| {
        FfplaySink::open_with(tools, topology, device).map(|s| Box::new(s) as Box<dyn OutSink>)
    });
}

/// [`pump_system_sink`] through the sinks `open` makes, with a thread of its own watching every
/// write (see `sink_watch.rs`). Returns soon after `stop` is set, even while a sink will not
/// take what it is sent.
pub(crate) fn pump_with(engine: &Mutex<MixerEngine>, stop: &AtomicBool, open: &OpenSink<'_>) {
    let watch = Watch::default();
    std::thread::scope(|s| {
        // Should no watcher start, the mix plays all the same, unwatched.
        let _ = std::thread::Builder::new()
            .name("lumap-sink-watch".into())
            .spawn_scoped(s, || watch.watch(stop));
        let _done = Done(&watch);
        feed_until_stopped(engine, stop, open, &watch);
    });
}

fn feed_until_stopped(
    engine: &Mutex<MixerEngine>,
    stop: &AtomicBool,
    open: &OpenSink<'_>,
    watch: &Watch,
) {
    let mut feeding: Option<Feeding<'_>> = None;
    let mut pcm = Vec::new();
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * CHANNELS * 2);
    let mut applied_ver = u64::MAX;
    let doing = lumap_core::flight::thread("sound mixer", RESTING);
    while !stop.load(Ordering::Relaxed) {
        let ver = lumap_core::room_sound::active_speaker_setup_version();
        let (active, topology, device) = {
            let mut guard = engine.lock().unwrap_or_else(PoisonError::into_inner);
            if ver != applied_ver {
                applied_ver = ver;
                guard.set_speaker_setup(lumap_core::room_sound::active_speaker_setup());
            }
            (
                guard.active_count() > 0,
                guard.output_topology(),
                guard.output_device().map(str::to_string),
            )
        };
        if !active {
            if feeding.is_some() {
                doing.now(CLOSING);
                feeding = None;
            }
            doing.now(RESTING);
            std::thread::sleep(Duration::from_millis(12));
            continue;
        }
        if feeding
            .as_ref()
            .is_some_and(|f| f.topology != topology || f.device != device)
        {
            doing.now(CLOSING);
            feeding = None;
        }
        let fed = feeding.get_or_insert_with(|| {
            doing.now("opening the sound output");
            Feeding::open(open, topology, device, watch)
        });
        doing.now("sending sound to the output");
        if !fed.feed(engine, &mut pcm, &mut bytes) {
            doing.now(CLOSING);
            feeding = None;
        }
        // Said on every pass, so a hang's line gives how long this write has taken and not how
        // long the song has played.
        doing.now("waiting to send more sound");
        std::thread::sleep(WAKE);
    }
}
