//! What a frame does with the OSC that came in: a blackout first, the cue transport never held
//! up behind a flood of fader values, and a sentence back for every message lumap refuses.

use super::editor_ops::{OSC_PER_FRAME, OSC_WAITING_MAX};
use super::Editor;
use lumap_core::params::{ParamPatch, ParamValue};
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

/// How soon a waiting message has to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Urgency {
    /// `/show/blackout` with a value it can take: before everything else, in the frame it
    /// arrives. One with a value it cannot take is [`Self::Plain`], so it never stands in for
    /// a good one.
    Blackout,
    /// GO, Back, stop, pause, resume and GO of one cue: in the frame it arrives, in its place
    /// among what that frame runs.
    Transport,
    /// Everything else: [`OSC_PER_FRAME`] a frame, in order.
    Plain,
}

fn urgency(patch: &ParamPatch) -> Urgency {
    let segs = patch.address.segments();
    let seg = |i: usize| segs.get(i).map(String::as_str);
    match (seg(0), seg(1), seg(2), segs.len()) {
        (Some("show"), Some("blackout"), None, _) if patch.value.as_bool().is_some() => {
            Urgency::Blackout
        }
        (Some("cue"), Some("go" | "back" | "stop" | "pause" | "resume"), None, _)
        | (Some("cue"), Some(_), Some("go"), 3) => Urgency::Transport,
        _ => Urgency::Plain,
    }
}

/// Takes what this frame runs out of `waiting`, in the order it runs: the newest blackout
/// message first (an older one in the same frame is superseded by it), then the rest in the
/// order they came, the transport's all the way to the back of the queue and at most
/// [`OSC_PER_FRAME`] of each kind. What stays is trimmed to [`OSC_WAITING_MAX`], the oldest
/// fader values first; the number let go is returned with the frame's messages.
fn take_for_frame(waiting: &mut VecDeque<ParamPatch>) -> (Vec<ParamPatch>, usize) {
    let all = std::mem::take(waiting);
    let newest_blackout = all.iter().rposition(|p| urgency(p) == Urgency::Blackout);
    let mut run = Vec::new();
    let (mut plain, mut transport) = (0, 0);
    for (i, patch) in all.into_iter().enumerate() {
        match urgency(&patch) {
            Urgency::Blackout => {
                if Some(i) == newest_blackout {
                    run.insert(0, patch);
                }
            }
            Urgency::Transport if transport < OSC_PER_FRAME => {
                transport += 1;
                run.push(patch);
            }
            Urgency::Plain if plain < OSC_PER_FRAME => {
                plain += 1;
                run.push(patch);
            }
            _ => waiting.push_back(patch),
        }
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
    /// What the newest one put on the status line itself, shown there instead of [`Self::line`].
    own_words: Option<String>,
    /// How many have not been said yet.
    unsaid: u64,
    /// When the last sentence went out.
    said_at: Option<Instant>,
    /// The sentence last put on the status line, and when.
    shown: Option<(String, Instant)>,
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

    fn note(&mut self, why: String) {
        self.total += 1;
        self.unsaid += 1;
        self.last = Some(clipped(&why));
        self.own_words = None;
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

fn said(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(true) => "on".into(),
        ParamValue::Bool(false) => "off".into(),
        ParamValue::Number(n) => format!("the number {n}"),
        ParamValue::Text(t) => format!("the text \"{t}\""),
    }
}

impl Editor {
    /// Applies pending OSC patches directly (no undo: live control is not an edit).
    ///
    /// A blackout message runs first, in the frame it arrives, whatever else is waiting, and is
    /// never let go. GO, Back, stop, pause and resume run in the frame they arrive too. Of the
    /// rest a frame runs at most `OSC_PER_FRAME`; the others wait, in order, for the next
    /// frames (see [`super::command_bus::CommandBus::osc_waiting`]), so a flood from a
    /// controller cannot hold a frame up. Past `OSC_WAITING_MAX` waiting, the oldest of those
    /// are let go.
    ///
    /// A message lumap refuses is counted and answered (see [`Self::say_osc_refusals`]).
    pub fn poll_osc(&mut self) -> usize {
        let Some(osc) = &self.osc else { return 0 };
        let unread = osc.drain_refused();
        self.bus.osc_waiting.extend(osc.drain());
        for refusal in unread {
            self.bus.osc_refused.note(refusal.why);
        }
        let (patches, let_go) = take_for_frame(&mut self.bus.osc_waiting);
        if let_go > 0 {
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
        if address == "/screens/cover" {
            return match self.handle_osc_screens_cover(&patch.value, now) {
                Ok(changed) => changed,
                Err(why) => {
                    self.bus.osc_refused.note(format!("{address}: {why}"));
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
        // the reason, and they are put back at the pace of `say_osc_refusals`.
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
                let sentence = self.osc_refusal_sentence(patch, own.as_ref().unwrap_or(&why));
                self.bus.osc_refused.note(sentence);
                self.bus.osc_refused.own_words = own;
                false
            }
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
        if super::control::is_never_an_edit(&address) || address.starts_with("/lumap/") {
            // These answer only that nothing happened, so every reason there is gets named.
            format!(
                "{address} did nothing: it was so already, it cannot be done now or with that \
                 value, or there is no such address"
            )
        } else {
            format!("{address} is not an address lumap knows")
        }
    }

    /// Says the refusals not said yet, at most once in [`REFUSALS_SAID_EVERY`]: one line on the
    /// status line (what refused it said there, else the count and the newest in words) and the
    /// same sentence to the address changes are sent back to, on [`OSC_ERROR_ADDRESS`], with the
    /// count after it. The status line is left alone while the sentence is the one it was given less than
    /// [`SAME_REFUSAL_SHOWN_EVERY`] ago.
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
        let own_words = refused.own_words.clone();
        let total = i32::try_from(refused.total).unwrap_or(i32::MAX);
        let shown_lately = refused.shown.as_ref().is_some_and(|(sentence, when)| {
            *sentence == last && at.saturating_duration_since(*when) < SAME_REFUSAL_SHOWN_EVERY
        });
        if !shown_lately {
            refused.shown = Some((last.clone(), at));
        }
        log::info!("{line}");
        if let Some(feedback) = &self.feedback {
            feedback.send_text_and_count(OSC_ERROR_ADDRESS, &last, total);
        }
        if !shown_lately {
            self.status = own_words.unwrap_or(line);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "osc_queue_tests.rs"]
mod tests;
