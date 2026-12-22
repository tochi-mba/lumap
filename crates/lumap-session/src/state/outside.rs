//! Other programs at work in this show: an AI on the MCP server or the companion API, and the
//! lab. The person at the computer can pause them all at once: they may still look, and nothing
//! they ask changes anything until the person lets them go on. The lab's own requests are held
//! in `lumap-app` (`editor/lab/`) by the same [`Editor::outside_paused`]; everything that comes
//! through the phone remote's server is held here, before it is looked at any further.
//!
//! A phone is a person's: it is never paused. What the companion's rights call an outside AI
//! ([`CompanionAsker::OutsideAi`]) is a program, and a link no phone was paired with counts as
//! one there and here.

use super::companion_rights::companion_command_says;
use super::Editor;
use lumap_control::mcp_tools::PAUSED;
use lumap_control::web::RemoteCommand;
use lumap_core::companion::rights::CompanionAsker;
use std::collections::VecDeque;

/// At most this many requests wait to be shown; the oldest go first.
const HEARD_MAX: usize = 50;

/// One thing another program asked for, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// What it asked for, in words.
    pub says: String,
    /// Why it was refused, when it was.
    pub refused: Option<String>,
}

/// Whether other programs are paused, and what they asked for lately.
#[derive(Debug, Default)]
pub struct OutsidePrograms {
    paused: bool,
    heard: VecDeque<Heard>,
}

/// What `command` asks for in words, when it is another program's and would change something;
/// `None` for a phone's, and for one that only looks.
fn program_asks(command: &RemoteCommand) -> Option<String> {
    match command {
        RemoteCommand::BusCall(req) => Some(req.command.meta().says),
        RemoteCommand::Bus(command) => Some(command.meta().says),
        // Without who asked it, a companion request is an outside AI's.
        RemoteCommand::Companion(cmd) => Some(companion_command_says(cmd)),
        RemoteCommand::CompanionAmbient(op) => Some(op.says()),
        RemoteCommand::Asked {
            asker: CompanionAsker::OutsideAi,
            command,
            ..
        } => Some(program_asks(command).unwrap_or_else(|| "talk to the companion".into())),
        _ => None,
    }
}

impl Editor {
    /// Whether the person here has paused other programs.
    #[must_use]
    pub fn outside_paused(&self) -> bool {
        self.outside.paused
    }

    /// Pauses other programs, or lets them go on. Only a person at this computer may let them
    /// go on: whoever calls this with `false` has made sure of that.
    pub fn pause_outside(&mut self, paused: bool) {
        self.outside.paused = paused;
        self.remote_dirty = true;
    }

    /// What other programs asked for over the network since this was last called, oldest first.
    pub fn take_outside_heard(&mut self) -> Vec<Heard> {
        self.outside.heard.drain(..).collect()
    }

    /// Executes one queued [`RemoteCommand`], unless it is another program's and those are
    /// paused: then it is refused, and told so where it waits for an answer. Returns whether it
    /// changed live state, or why it was refused.
    pub(crate) fn run_remote_command(
        &mut self,
        command: RemoteCommand,
        now: f64,
    ) -> Result<bool, String> {
        let Some(says) = program_asks(&command) else {
            return self.carry_out_remote_command(command, now);
        };
        let done = if self.outside.paused {
            if let RemoteCommand::BusCall(req) = command {
                req.reply(Err(PAUSED.into()));
            }
            Err(PAUSED.to_string())
        } else {
            self.carry_out_remote_command(command, now)
        };
        if self.outside.heard.len() >= HEARD_MAX {
            self.outside.heard.pop_front();
        }
        self.outside.heard.push_back(Heard {
            says,
            refused: done.clone().err(),
        });
        done
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "outside_tests.rs"]
mod tests;
