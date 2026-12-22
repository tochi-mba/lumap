//! What a frame does with the OSC that came in: a blackout first, the cue transport never held
//! up behind a flood of fader values, and a sentence back for every message lumap refuses.

use super::editor_ops::{OSC_PER_FRAME, OSC_TRANSPORT_PER_FRAME, OSC_WAITING_MAX};
use super::Editor;
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::project::SourceKind;
use lumap_core::words::count;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Where lumap answers a message it refused, on the address changes are sent back to: the
/// sentence, then how many it has refused since it started.
pub const OSC_ERROR_ADDRESS: &str = "/lumap/error";

/// The least time between two answers: a controller that sends a wrong address a hundred times
/// a second gets one sentence a second, with the count.
pub const REFUSALS_SAID_EVERY: Duration = Duration::from_secs(1);

/// The least time between two status lines that say the same sentence: a controller that keeps
/// sending one wrong address does not hold the status line for itself.
pub const SAME_REFUSAL_SHOWN_EVERY: Duration = Duration::from_secs(30);

/// The most letters of a refusal that are kept: a message may carry 64 KiB of text, and the
/// sentence goes on the status line and out in one packet.
const REFUSAL_LETTERS: usize = 200;

/// Why OSC may not start a recording, after the address. A message says nothing of who sent it,
/// and a recording films the room, so only a person starts one.
const RECORDING_NEEDS_A_PERSON: &str = "is refused: only a person can start a recording, on this \
                                        computer or on the phone remote. Send /record/stop to \
                                        stop one";

/// How soon a waiting message has to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Urgency {
    /// `/show/blackout` with a value it can take: before everything else, in the frame it
    /// arrives. One with a value it cannot take is [`Self::Plain`], so it never stands in for
    /// a good one.
    Blackout,
    /// What ends a recording: right after a blackout, in the frame it arrives, and never let go.
    EndRecording,
    /// `/cue/stop`: in the frame it arrives, however many others that frame runs. What would set
    /// the show going, was sent before it and has not run yet is dropped: a stop means stop.
    Stop,
    /// `/cue/pause`: as [`Self::Stop`].
    Pause,
    /// `/cue/back`: it drops the same, but starts a cue itself, so it counts among the
    /// [`OSC_TRANSPORT_PER_FRAME`]. Only seeks and other Backs can make it wait.
    Back,
    /// GO, resume and GO of one cue: ahead of any fader values that wait, in the order sent,
    /// [`OSC_TRANSPORT_PER_FRAME`] a frame.
    Go,
    /// `/cue/seek` to a number: in line with the transport, so a GO sent after a jump never runs
    /// before it. A slider sends many, so of several with no other transport message between
    /// them only the newest runs, and a STOP never waits behind a scrub.
    Seek,
    /// Everything else: [`OSC_PER_FRAME`] a frame, in order.
    Plain,
}

fn urgency(patch: &ParamPatch) -> Urgency {
    if super::control::ends_a_recording(patch) {
        return Urgency::EndRecording;
    }
    // The letting go of a button (0) does nothing, so it drops nothing either. `/cue/stop`
    // stops whatever its value.
    let pressed = patch.value.as_bool() != Some(false);
    let segs = patch.address.segments();
    let seg = |i: usize| segs.get(i).map(String::as_str);
    match (seg(0), seg(1), seg(2), segs.len()) {
        (Some("show"), Some("blackout"), None, _) if patch.value.as_bool().is_some() => {
            Urgency::Blackout
        }
        (Some("cue"), Some("stop"), None, _) => Urgency::Stop,
        (Some("cue"), Some("pause"), None, _) if pressed => Urgency::Pause,
        (Some("cue"), Some("back"), None, _) if pressed => Urgency::Back,
        (Some("cue"), Some("go" | "back" | "pause" | "resume"), None, _)
        | (Some("cue"), Some(_), Some("go"), 3) => Urgency::Go,
        (Some("cue"), Some("seek"), None, _) if matches!(patch.value, ParamValue::Number(_)) => {
            Urgency::Seek
        }
        _ => Urgency::Plain,
    }
}

/// Takes what this frame runs out of `waiting`, in the order it runs: the newest blackout
/// message first (an older one in the same frame is superseded by it), then the rest in the
/// order they came, the transport's (seeks with it, in one line that is never reordered) all the
/// way to the back of the queue, at most [`OSC_TRANSPORT_PER_FRAME`] of the transport's and
/// [`OSC_PER_FRAME`] of the others. So the last blackout message of a frame decides whether it
/// ends black: on, then off, ends lit. What stays is trimmed to [`OSC_WAITING_MAX`], the oldest
/// fader values first; the number let go is returned with the frame's messages.
///
/// A stop, pause or Back drops every GO and resume sent before it that has not run yet. A stop
/// or pause always runs in this frame, so what the bound keeps from running before it (a seek,
/// a Back) is dropped too and never runs after it. Of several stops the newest runs, and of
/// several pauses.
fn take_for_frame(waiting: &mut VecDeque<ParamPatch>) -> (Vec<ParamPatch>, usize) {
    let all = std::mem::take(waiting);
    let newest = |kind: Urgency| all.iter().rposition(|p| urgency(p) == kind);
    let newest_blackout = newest(Urgency::Blackout);
    let (stop, pause) = (newest(Urgency::Stop), newest(Urgency::Pause));
    // `None` is before every place in the queue.
    let held = stop.max(pause);
    let halted = held.max(newest(Urgency::Back));
    let mut run = Vec::new();
    let (mut blackout, mut end_recording) = (None, None);
    let (mut plain, mut transport, mut dropped) = (0, 0, 0_usize);
    // Where in `run` the newest transport message is, while it is a seek.
    let mut seek_at: Option<usize> = None;
    for (i, patch) in all.into_iter().enumerate() {
        let at = Some(i);
        match urgency(&patch) {
            Urgency::Blackout => {
                if at == newest_blackout {
                    blackout = Some(patch);
                }
            }
            Urgency::EndRecording => end_recording = Some(patch),
            Urgency::Stop | Urgency::Pause => {
                if at == stop || at == pause {
                    transport += 1;
                    seek_at = None;
                    run.push(patch);
                }
            }
            Urgency::Go if at < halted => dropped += 1,
            kind @ (Urgency::Go | Urgency::Back | Urgency::Seek) => {
                let seek = kind == Urgency::Seek;
                if let Some(place) = seek_at.filter(|_| seek) {
                    run[place] = patch;
                } else if transport < OSC_TRANSPORT_PER_FRAME {
                    transport += 1;
                    seek_at = seek.then_some(run.len());
                    run.push(patch);
                } else if at < held {
                    dropped += 1;
                } else {
                    seek_at = None;
                    waiting.push_back(patch);
                }
            }
            Urgency::Plain if plain < OSC_PER_FRAME => {
                plain += 1;
                run.push(patch);
            }
            Urgency::Plain => waiting.push_back(patch),
        }
    }
    for first in [end_recording, blackout].into_iter().flatten() {
        run.insert(0, first);
    }
    if dropped > 0 {
        log::info!("OSC: {dropped} GO or seek messages were stopped before they ran");
    }
    let mut extra = waiting.len().saturating_sub(OSC_WAITING_MAX);
    let let_go = extra;
    if extra > 0 {
        waiting.retain(|p| {
            let goes = extra > 0 && urgency(p) == Urgency::Plain;
            extra -= usize::from(goes);
            !goes
        });
        // Only a flood of the transport's own messages is left: its oldest go.
        waiting.drain(..extra.min(waiting.len()));
    }
    (run, let_go)
}

/// The OSC messages lumap refused in this run.
#[derive(Debug, Default)]
pub struct Refused {
    /// How many, since lumap started.
    total: u64,
    /// The sentence for the newest one.
    last: Option<String>,
    /// The newest one gave its own reason on the status line, so [`Self::line`] is not put there.
    on_line: bool,
    /// The newest one was answered already, on `/lumap/refused` (the game messages').
    pub(super) answered: bool,
    /// How many were never run, because they came faster than lumap could run them.
    let_go: usize,
    /// How many have not been said yet.
    unsaid: u64,
    /// When the last sentence went out.
    said_at: Option<Instant>,
    /// What was last put on the status line.
    shown: Option<Shown>,
}

/// A refusal on the status line.
#[derive(Debug)]
struct Shown {
    /// Why the message was refused.
    sentence: String,
    /// The words on the line: the sentence with the count, or the command's own.
    words: String,
    at: Instant,
}

impl Refused {
    /// How many OSC messages lumap has refused since it started.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Why the newest one was refused, as a sentence.
    #[must_use]
    pub fn last(&self) -> Option<&str> {
        self.last.as_deref()
    }

    /// The one line for the status bar and the answer: the count, then the newest in words.
    #[must_use]
    pub fn line(&self) -> Option<String> {
        let last = self.last.as_deref()?;
        Some(if self.total == 1 {
            format!("1 OSC message refused. Last: {last}")
        } else {
            format!("{} OSC messages refused. Last: {last}", self.total)
        })
    }

    /// How many messages were let go in this run without being run, as a sentence; `None` when
    /// none was.
    #[must_use]
    pub fn let_go_line(&self) -> Option<String> {
        (self.let_go > 0).then(|| {
            format!(
                "{} let go: they came faster than lumap could run them",
                count(self.let_go, "OSC message")
            )
        })
    }

    /// Whether a refusal waits for its turn to be said: a frame has to come for it.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.unsaid > 0
    }

    fn note(&mut self, why: &str) {
        self.total += 1;
        self.unsaid += 1;
        self.last = Some(clipped(why));
        self.on_line = false;
        self.answered = false;
    }
}

/// `why` on one line and no longer than [`REFUSAL_LETTERS`].
fn clipped(why: &str) -> String {
    let mut letters = why.chars().map(|c| if c.is_control() { ' ' } else { c });
    let mut out: String = letters.by_ref().take(REFUSAL_LETTERS).collect();
    if letters.next().is_some() {
        out.push_str("...");
    }
    out
}

/// What a value is, in the words of the refusal.
fn kind(value: &ParamValue) -> &'static str {
    match value {
        ParamValue::Bool(_) => "on or off (1 or 0)",
        ParamValue::Number(_) => "a number",
        ParamValue::Text(_) => "text",
    }
}

/// The value a message carried, as a refusal quotes it: of a text only its first letters.
fn said(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(true) => "on".into(),
        ParamValue::Bool(false) => "off".into(),
        ParamValue::Number(n) => format!("the number {n}"),
        ParamValue::Text(t) => format!("the text \"{}\"", super::game::switch::quoted(t)),
    }
}

impl Editor {
    /// Applies pending OSC patches directly (no undo: live control is not an edit).
    ///
    /// A blackout message runs first, in the frame it arrives, whatever else is waiting, and is
    /// never let go; so does what ends a recording. A stop or pause runs in the frame it arrives
    /// too, and a GO sent before it that has not run yet never does (see `take_for_frame`). GO,
    /// Back, stop, pause, resume and seek do not wait behind the rest: a frame
    /// runs `OSC_TRANSPORT_PER_FRAME` of them, in the order they were sent, and `OSC_PER_FRAME` of
    /// the rest. The others wait, in order, for the next frames (see
    /// [`super::command_bus::CommandBus::osc_waiting`]). That bounds how many a frame runs, not
    /// how long they take. Past `OSC_WAITING_MAX` waiting, the oldest of those are let go.
    ///
    /// A message lumap refuses is counted and answered (see `say_osc_refusals`). One that would
    /// start a recording always is.
    pub fn poll_osc(&mut self) -> usize {
        let Some(osc) = &self.osc else { return 0 };
        let unread = osc.drain_refused();
        self.bus.osc_waiting.extend(osc.drain());
        for refusal in unread {
            self.bus.osc_refused.note(&refusal.why);
        }
        let (patches, let_go) = take_for_frame(&mut self.bus.osc_waiting);
        if let_go > 0 {
            let refused = &mut self.bus.osc_refused;
            refused.let_go = refused.let_go.saturating_add(let_go);
            log::warn!("OSC came in faster than lumap could run it: let {let_go} old messages go");
        }
        let now = self.sources.time();
        let applied = patches.into_iter().filter(|p| self.run_osc(p, now)).count();
        self.say_osc_refusals(Instant::now());
        applied
    }

    /// Runs one OSC message; `true` when it changed something.
    fn run_osc(&mut self, patch: &ParamPatch, now: f64) -> bool {
        let address = patch.address.to_string();
        // lumap's own answer, sent back to its own port by a wrong address in "Send changes
        // to": heard and left alone, or each answer would be refused and answered again.
        if address == OSC_ERROR_ADDRESS {
            return false;
        }
        self.note_osc(
            super::game_dev::OscDir::In,
            &address,
            super::game_dev::value_text(&patch.value),
        );
        // Here, where every OSC message passes, and not in `handle_control`: a MIDI button and
        // the phone remote's Record button go through that too, and a person presses those.
        if super::control::starts_a_recording(patch) {
            let why = format!("{address} {RECORDING_NEEDS_A_PERSON}");
            self.bus.osc_refused.note(&why);
            return false;
        }
        if address == "/screens/cover" {
            return match self.handle_osc_screens_cover(&patch.value, now) {
                Ok(changed) => changed,
                Err(why) => {
                    self.bus.osc_refused.note(&format!("{address}: {why}"));
                    false
                }
            };
        }
        let cmd = lumap_core::command::Command::SetParam {
            address,
            value: patch.value.clone(),
        };
        let env = lumap_core::command::CommandEnvelope::new(lumap_core::command::Actor::Osc, cmd);
        // What refuses it may say why on the status line, once for every message. Those words are
        // the reason; what stood there before is put back, and they go beside it.
        self.bus.osc_refused.answered = false;
        let status = std::mem::take(&mut self.status);
        match self.dispatch(env, now) {
            Ok(outcome) => {
                if self.status.is_empty() {
                    self.status = status;
                }
                outcome.changed
            }
            Err(why) => {
                let own = std::mem::replace(&mut self.status, status);
                let own = (!own.is_empty()).then_some(own);
                let silent = own.is_none() && why == format!("Refused {}", patch.address);
                if silent && self.is_so_already(patch) {
                    return false;
                }
                let sentence = self.osc_refusal_sentence(patch, own.as_ref().unwrap_or(&why));
                let answered = self.bus.osc_refused.answered;
                self.bus.osc_refused.note(&sentence);
                self.bus.osc_refused.answered = answered;
                if let Some(words) = own {
                    self.bus.osc_refused.on_line = true;
                    self.show_osc_refusal(clipped(&sentence), words, Instant::now());
                }
                false
            }
        }
    }

    /// Whether what `patch` asks for is so already. Those commands say only that nothing
    /// changed, and a controller that sends its state again has made no mistake.
    fn is_so_already(&self, patch: &ParamPatch) -> bool {
        let segs: Vec<&str> = patch
            .address
            .segments()
            .iter()
            .map(String::as_str)
            .collect();
        let on = patch.value.as_bool();
        match segs.as_slice() {
            ["ambient", "focus"] => on == Some(self.is_focus_active()),
            ["ambient", "grab"] => {
                let on = match &patch.value {
                    ParamValue::Bool(b) => *b,
                    ParamValue::Number(n) => *n >= 0.5,
                    ParamValue::Text(_) => return false,
                };
                on == self.grab_config().enabled
            }
            ["ambient" | "lumap", "follower", "pin"] => {
                let slots = &self.project.followers.slots;
                match on {
                    Some(true) => {
                        !slots.is_empty() && slots.iter().all(|s| s.pinned_surface.is_some())
                    }
                    Some(false) => !self.any_follower_pinned(),
                    None => false,
                }
            }
            ["ambient" | "lumap", "follower", id, "pin"] => {
                let pinned = self.project.followers.slot(id);
                on.is_some() && pinned.map(|s| s.pinned_surface.is_some()) == on
            }
            ["cue", "pause"] => self.show_paused(),
            ["cue", "resume"] => self.show_running() && !self.show_paused(),
            // Nothing is painted there.
            ["paint", id, "clear"] => self
                .project
                .source(id)
                .is_some_and(|s| matches!(s.kind, SourceKind::Paint { .. })),
            // No tool is up.
            ["tool_stage", "button"] => matches!(
                &patch.value,
                ParamValue::Text(t) if t.trim().eq_ignore_ascii_case("back")
            ),
            _ => self.project.get_param(&patch.address).as_ref() == Some(&patch.value),
        }
    }

    /// Why `patch` was refused, for the person who sent it: the reason the command gave when
    /// it gave one, else whether the address is unknown, was sent the wrong kind of value, or
    /// names something that cannot be done now.
    fn osc_refusal_sentence(&self, patch: &ParamPatch, why: &str) -> String {
        let address = patch.address.to_string();
        // "Refused <address>" is the command saying only that nothing happened.
        if why != format!("Refused {address}") {
            return if why.contains(&address) {
                why.to_string()
            } else {
                format!("{address}: {why}")
            };
        }
        if let Some(now) = self.project.get_param(&patch.address) {
            let (sent, takes) = (said(&patch.value), kind(&now));
            return if kind(&patch.value) == takes {
                format!("{address} cannot take {sent}: it is not one of the values it can have")
            } else {
                format!("{address} cannot take {sent}: it takes {takes}")
            };
        }
        if super::control::is_never_an_edit(&address)
            || address.starts_with("/lumap/")
            || address.starts_with("/tool_stage/")
        {
            // These answer only that nothing happened, so every reason there is gets named.
            format!(
                "{address} did nothing: it cannot be done now or with that value, or there is no \
                 such address"
            )
        } else {
            format!("{address} is not an address lumap knows")
        }
    }

    /// Says the refusals not said yet, at most once in [`REFUSALS_SAID_EVERY`] whoever sent
    /// them: the count and the newest in words on the status line (unless that one gave its own
    /// reason there), and the sentence with the count to the address changes are sent back to
    /// and nowhere else, on [`OSC_ERROR_ADDRESS`] (unless it was answered on `/lumap/refused`).
    pub(crate) fn say_osc_refusals(&mut self, at: Instant) {
        let refused = &mut self.bus.osc_refused;
        let due = refused
            .said_at
            .is_none_or(|said| at.saturating_duration_since(said) >= REFUSALS_SAID_EVERY);
        if refused.unsaid == 0 || !due {
            return;
        }
        refused.unsaid = 0;
        refused.said_at = Some(at);
        let (Some(line), Some(last)) = (refused.line(), refused.last.clone()) else {
            return;
        };
        let (on_line, answered) = (refused.on_line, refused.answered);
        let total = i32::try_from(refused.total).unwrap_or(i32::MAX);
        log::info!("{line}");
        if let Some(feedback) = self.feedback.as_ref().filter(|_| !answered) {
            feedback.send_text_and_count(OSC_ERROR_ADDRESS, &last, total);
        }
        if !on_line {
            self.show_osc_refusal(last, line, at);
        }
    }

    /// Puts `words` on the status line, in place of the refusal that stands there and otherwise
    /// after what it says: a message from the network never takes away words it did not put
    /// there (a save that failed). Left alone while the same `sentence` was put there less than
    /// [`SAME_REFUSAL_SHOWN_EVERY`] ago.
    fn show_osc_refusal(&mut self, sentence: String, words: String, at: Instant) {
        let before = match self.bus.osc_refused.shown.take() {
            Some(s)
                if s.sentence == sentence
                    && at.saturating_duration_since(s.at) < SAME_REFUSAL_SHOWN_EVERY =>
            {
                self.bus.osc_refused.shown = Some(s);
                return;
            }
            before => before.map(|s| s.words),
        };
        self.say_instead(before.as_deref(), &words);
        self.bus.osc_refused.shown = Some(Shown {
            sentence,
            words,
            at,
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "osc_queue_tests.rs"]
mod tests;
