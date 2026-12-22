//! What lumap knows of the connected displays beyond their names: which monitor each one is and
//! what sort it is, whether that is being read just now, and what a person has to be asked.

use super::{same_name, MonitorInfo};
use crate::state::screens::ScreensState;
use lumap_core::project::DisplayIdentity;
use lumap_sources::live_input::display_id::{self, Kind, Seen};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// How long a projector window waits to be told which display is which before it goes by names
/// and places. Reading takes two or three seconds, and longer on a computer that is starting.
const PATIENCE: Duration = Duration::from_secs(12);

/// Something about a projector's display that lumap is not sure of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doubt {
    /// Its own display is not connected, and the display `free` has no projector.
    NotHere {
        /// A display it could go on, by its name.
        free: String,
    },
    /// The same model is on another connection than last time, so it was taken for the same one.
    OtherSocket {
        /// The display it is on now.
        on: String,
        /// Another display it could go on.
        free: Option<String>,
    },
    /// Another monitor is where the projector was, with its size, and was taken for it.
    NewDisplay {
        /// The display it is on now.
        on: String,
        /// Another display it could go on.
        free: Option<String>,
    },
    /// Two displays are the same model and neither is on last time's connection.
    LookAlike {
        /// The display it is on now.
        on: String,
        /// The projector that may have changed places with it.
        with: Option<String>,
        /// Another display it could go on.
        free: Option<String>,
    },
    /// The display has another shape than the picture was made for, so black bars keep it.
    OtherShape {
        /// The display it is on.
        on: String,
        /// The size the picture was made for.
        was: (u32, u32),
        /// The display's size now.
        now: (u32, u32),
    },
}

/// One question about one projector's display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayAsk {
    /// The projector.
    pub output: String,
    /// What is not sure.
    pub doubt: Doubt,
}

#[derive(Debug, Clone, Copy, Default)]
enum State {
    /// Never asked, or a system with nothing to ask: names and places are all there is.
    #[default]
    Unasked,
    /// Being read since then.
    Looking(Instant),
    /// Read, or given up.
    Read,
}

/// The display a projector's picture is on.
#[derive(Debug)]
pub(super) struct On {
    output: String,
    /// The display's name when it was last looked at.
    pub(super) name: String,
    /// Which monitor it is, when that was known.
    pub(super) identity: Option<DisplayIdentity>,
}

/// What is known of the connected displays.
#[derive(Debug, Default)]
pub struct DisplayBook {
    seen: Vec<Seen>,
    state: State,
    answer: Option<Receiver<Option<Vec<Seen>>>>,
    /// The displays as they were last listed.
    pub(super) listed: Vec<MonitorInfo>,
    /// What a person has to be asked now.
    pub(super) asks: Vec<DisplayAsk>,
    /// Projectors found on another connection, and the display each is on, until somebody has
    /// read that.
    pub(super) other_socket: Vec<(String, String)>,
    /// Questions somebody has put away.
    pub(super) put_away: Vec<DisplayAsk>,
    /// Displays that came back smaller or larger in the same shape, still to be said.
    pub(super) resized: Vec<(String, (u32, u32))>,
    /// The display each projector was last put on: during a show it may stay there, and goes on
    /// no other monitor without a person.
    on: Vec<On>,
    /// The displays that came since the show went live, by their names: one the system says
    /// nothing of may be another monitor under an old name.
    pub(super) came: Vec<String>,
    /// The open projectors whose display was missing before the last change, until what came of
    /// it can be told.
    missing_before: Option<Vec<String>>,
}

impl DisplayBook {
    /// True once the system has been asked which display is which.
    pub fn in_use(&self) -> bool {
        !matches!(self.state, State::Unasked)
    }

    /// True while which display is which is being read.
    pub fn looking(&self, now: Instant) -> bool {
        matches!(self.state, State::Looking(since) if now.saturating_duration_since(since) < PATIENCE)
    }

    /// Asks the system which display is which, on a thread. Nothing changes where the system
    /// cannot be asked.
    pub fn ask(&mut self, now: Instant) {
        self.answer = display_id::ask();
        if self.answer.is_some() {
            self.state = State::Looking(now);
        } else if self.in_use() {
            self.state = State::Read;
        }
    }

    /// Takes the answer when it has come, and stops waiting for one that takes too long.
    pub(super) fn listen(&mut self, now: Instant) {
        match self.answer.as_ref().map(Receiver::try_recv) {
            Some(Ok(Some(seen))) => self.heard(seen),
            Some(Ok(None) | Err(TryRecvError::Disconnected)) => {
                log::info!("the system did not say which display is which: going by their names");
                self.answer = None;
                self.state = State::Read;
            }
            // One that comes after the wait is still taken.
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        if matches!(self.state, State::Looking(_)) && !self.looking(now) {
            self.state = State::Read;
        }
    }

    /// Takes what the system said of its displays.
    pub fn heard(&mut self, seen: Vec<Seen>) {
        self.seen = seen;
        self.answer = None;
        self.state = State::Read;
    }

    /// The displays are `listed` now and were `before`. What was known of a display that has
    /// not changed still holds; the rest has to be read again.
    pub fn changed(&mut self, before: &[MonitorInfo], listed: &[MonitorInfo], now: Instant) {
        if !self.in_use() {
            return;
        }
        self.seen.retain(|s| {
            listed
                .iter()
                .any(|m| same_name(&m.name, &s.name) && before.contains(m))
        });
        for new in listed.iter().filter(|m| !before.contains(m)) {
            // Only the name said that a picture was on it, and the name may be another's now.
            self.on
                .retain(|on| on.identity.is_some() || !same_name(&on.name, &new.name));
            if !self.has_come(&new.name) {
                self.came.push(new.name.clone());
            }
        }
        self.answer = None;
        self.state = State::Looking(now);
    }

    /// True when the display `name` came since the show went live.
    pub(super) fn has_come(&self, name: &str) -> bool {
        self.came.iter().any(|came| same_name(came, name))
    }

    /// The display projector `output` was last put on.
    pub(super) fn last_on(&self, output: &str) -> Option<&On> {
        self.on.iter().find(|on| on.output == output)
    }

    /// Projector `output` is on the display `name` now.
    pub(super) fn is_on(&mut self, output: &str, name: &str) {
        let now = On {
            output: output.to_string(),
            name: name.to_string(),
            identity: self.identity(name).cloned(),
        };
        match self.on.iter_mut().find(|on| on.output == output) {
            Some(on) => *on = now,
            None => self.on.push(now),
        }
    }

    fn of(&self, name: &str) -> Option<&Seen> {
        self.seen.iter().find(|s| same_name(&s.name, name))
    }

    /// Which monitor the display `name` is, when that is known.
    pub fn identity(&self, name: &str) -> Option<&DisplayIdentity> {
        self.of(name)?.identity.as_ref()
    }

    /// What sort of display `name` is; an ordinary one until the system says otherwise.
    pub fn kind(&self, name: &str) -> Kind {
        self.of(name).map_or(Kind::Plain, |s| s.kind)
    }

    /// True for a display that a program made up, which nobody can see.
    pub fn is_virtual(&self, name: &str) -> bool {
        self.kind(name) == Kind::Virtual
    }

    /// The connected display called `name`, as it was last listed.
    pub fn display(&self, name: &str) -> Option<&MonitorInfo> {
        self.listed.iter().find(|m| same_name(&m.name, name))
    }

    /// What a person has to be asked about the open projectors' displays.
    pub fn asks(&self) -> &[DisplayAsk] {
        &self.asks
    }

    /// Displays that came back in another size of the same shape since the last call.
    pub fn take_resized(&mut self) -> Vec<(String, (u32, u32))> {
        std::mem::take(&mut self.resized)
    }

    /// Keeps the open projectors whose display was `missing` before a change of displays. While
    /// one change is still being read, the first of them counts.
    pub fn remember_missing(&mut self, missing: Vec<String>) {
        if self.missing_before.is_none() {
            self.missing_before = Some(missing);
        }
    }

    /// The projectors kept by [`Self::remember_missing`], once, when the displays are known.
    pub fn take_missing(&mut self, now: Instant) -> Option<Vec<String>> {
        if self.looking(now) {
            return None;
        }
        self.missing_before.take()
    }

    /// Puts a question away for as long as nothing about it changes.
    pub(super) fn put_away(&mut self, ask: &DisplayAsk) {
        self.other_socket
            .retain(|(output, _)| *output != ask.output);
        self.asks.retain(|a| a != ask);
        if !self.put_away.contains(ask) {
            self.put_away.push(ask.clone());
        }
    }
}

impl ScreensState {
    /// Another show opens in the same room: what is known of the displays stays, and what was
    /// asked about the last show's projectors goes.
    pub(crate) fn adopt_displays(&mut self, old: &mut Self) {
        let known = std::mem::take(&mut old.displays);
        self.editor_monitor.clone_from(&old.editor_monitor);
        self.displays = DisplayBook {
            seen: known.seen,
            state: known.state,
            answer: known.answer,
            on: known.on,
            came: known.came,
            ..DisplayBook::default()
        };
    }
}
