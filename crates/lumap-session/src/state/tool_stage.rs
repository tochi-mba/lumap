//! Tool stage: a Set up pattern shown pixel for pixel on one projector, over the show, through
//! `Editor::scan_pattern`. The show underneath, its undo history and `show_mode` are untouched.
//!
//! One click on a tile puts a tool up; a second click, Escape or *Take it off* takes it down.
//! Whatever else needs the projector (a scan, a check, the show going live) takes it down
//! first, and it comes down by itself when nobody has been at the controls for [`LEFT_ALONE`].

use super::stage::WallOwner;
use super::Editor;
use crate::scan::{fine_grid, ScanData};
use lumap_core::command::Actor;
use lumap_core::project::TestPattern;
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a tool stays up with nobody at the controls.
pub const LEFT_ALONE: Duration = Duration::from_mins(20);

/// Which calibration tool currently holds the tool stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// A Set up test pattern drawn pixel for pixel at the projector's native resolution.
    Pattern(TestPattern),
    /// Thin lines drawn through the projector's scan (see [`fine_grid`]).
    FineGrid,
}

impl ToolKind {
    /// Human-readable label for status messages.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pattern(TestPattern::Grid) => "Grid",
            Self::Pattern(TestPattern::Bars) => "Colour bars",
            Self::Pattern(TestPattern::Checker) => "Checker",
            Self::Pattern(TestPattern::Ramp) => "Grey ramp",
            Self::FineGrid => fine_grid::NAME,
        }
    }
}

/// The tool on the wall: which one, and on which projector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolUp {
    /// The tool.
    pub kind: ToolKind,
    /// The projector's id.
    pub projector: String,
}

#[derive(Debug)]
struct ActiveTool {
    up: ToolUp,
    /// The picture put up. The tool is up only while this very picture is on the wall.
    frame: Arc<Frame>,
    /// The scan the picture was drawn through, when it was.
    scan: Option<Arc<ScanData>>,
    /// The projector's window was closed, and was opened for the tool.
    opened: bool,
    /// When somebody was last at the controls. Set on the first tick.
    last_hand: Option<Instant>,
    /// The last command on the bus that was looked at for a hand.
    seen_command: u64,
}

/// The tool stage of one editor.
#[derive(Debug, Default)]
pub struct ToolStage {
    active: Option<ActiveTool>,
    /// What to tell whoever comes back after a tool came off by itself.
    note: Option<String>,
}

impl Editor {
    /// The tool on the wall. `None` as soon as anything else has the wall, whoever put it there.
    #[must_use]
    pub fn tool_up(&self) -> Option<&ToolUp> {
        let tool = self.tool.active.as_ref()?;
        let (_, showing) = self.scan_pattern.as_ref()?;
        Arc::ptr_eq(showing, &tool.frame).then_some(&tool.up)
    }

    /// True while a tool is on the wall.
    #[must_use]
    pub fn tool_stage_active(&self) -> bool {
        self.tool_up().is_some()
    }

    /// Puts `kind` on `projector`, opening its window when it is closed. Refused in show mode,
    /// while a scan or a check has the wall, and when the tool needs a scan there is not.
    pub fn enter_tool_stage(&mut self, projector: &str, kind: ToolKind) -> bool {
        let name = kind.label();
        if self.show_mode {
            self.problem("Leave show mode before opening a Set up tool.");
            return false;
        }
        let Some(output) = self.project.output(projector) else {
            self.problem(format!("No projector {projector}."));
            return false;
        };
        let (width, height) = (output.width.max(1), output.height.max(1));
        if matches!(
            self.stage_state().owner,
            WallOwner::Scan | WallOwner::Beacon | WallOwner::Reveal
        ) {
            self.problem(format!(
                "{name} was not opened: a scan or a check has the projector. Wait for it to end, \
                 or choose Off under Test pattern in Rig."
            ));
            return false;
        }
        let (scan, picture) = match kind {
            ToolKind::Pattern(pattern) => (
                None,
                lumap_sources::pattern::generate(pattern, width, height),
            ),
            ToolKind::FineGrid => match fine_grid::draw(self, projector) {
                Ok((scan, picture)) => (Some(scan), picture),
                Err(why) => {
                    self.problem(format!("{name} was not opened. {why}"));
                    return false;
                }
            },
        };
        // Another tool on this projector hands its window on; one elsewhere gives its own back.
        let hands_on = self
            .tool_up()
            .is_some_and(|up| up.projector == projector && self.window_open(projector))
            && self.tool.active.as_ref().is_some_and(|t| t.opened);
        if !hands_on {
            self.exit_tool_stage();
        }
        let opened = hands_on || !self.window_open(projector);
        if !self.window_open(projector) {
            self.open_outputs.push(projector.to_string());
        }
        let frame = Arc::new(picture);
        self.tool = ToolStage {
            active: Some(ActiveTool {
                up: ToolUp {
                    kind,
                    projector: projector.to_string(),
                },
                frame: Arc::clone(&frame),
                scan,
                opened,
                last_hand: None,
                seen_command: self.last_command_seq(),
            }),
            note: None,
        };
        self.scan_pattern = Some((projector.to_string(), frame));
        self.scan_generation = self.scan_generation.saturating_add(1);
        let floating = self
            .project
            .output(projector)
            .is_some_and(|o| o.placement.is_none());
        let unplaced = self
            .unplaced_projectors(&self.screens.monitors)
            .iter()
            .any(|id| id == projector);
        self.status = if self.project.blackout {
            format!(
                "{name} is on projector {projector}, but Blackout is on, so the wall stays \
                 black. End the blackout to see it."
            )
        } else if unplaced && floating {
            format!(
                "{name} is in a window on this screen: projector {projector} has no display yet. \
                 Pick its Display in Rig."
            )
        } else if unplaced {
            format!(
                "The display of projector {projector} is not plugged in, so {name} cannot be \
                 seen yet."
            )
        } else {
            format!("{name} is on projector {projector}. Press Esc to take it off.")
        };
        true
    }

    /// Takes the tool off and closes the window that was opened for it. The show and the undo
    /// history are as they were. Says whether a tool was up.
    pub fn exit_tool_stage(&mut self) -> bool {
        let was_up = self.tool_stage_active();
        let Some(tool) = self.tool.active.take() else {
            return false;
        };
        if was_up {
            self.scan_pattern = None;
            // What the window drew was the tool: nobody else's picture has been seen yet.
            self.scan_shown = None;
        }
        // Something else's picture may need the window by now.
        if tool.opened && self.scan_pattern.is_none() && !self.show_mode {
            self.open_outputs.retain(|o| *o != tool.up.projector);
        }
        if was_up {
            self.status = format!(
                "{} is off projector {}. Your show is as it was.",
                tool.up.kind.label(),
                tool.up.projector
            );
        }
        was_up
    }

    /// Puts `kind` on `projector`, or takes it off when it is there. Returns `true` when it is
    /// up now.
    pub fn toggle_tool_stage(&mut self, projector: &str, kind: ToolKind) -> bool {
        let same = self
            .tool_up()
            .is_some_and(|up| up.kind == kind && up.projector == projector);
        if same {
            self.exit_tool_stage();
            false
        } else {
            self.enter_tool_stage(projector, kind)
        }
    }

    /// Looks after the tool once a frame. `hand` is when somebody last touched the mouse, the
    /// keys or a controller, as far as the app knows; what a phone or a MIDI controller asked
    /// for counts too, and nothing a program, a rule or the camera did.
    pub fn tick_tool_stage(&mut self, now: Instant, hand: Option<Instant>) {
        let up = self.tool_stage_active();
        let latest = self.last_command_seq();
        let Some(tool) = &self.tool.active else {
            return;
        };
        let projector = &tool.up.projector;
        // A picture of a scan that was replaced or taken back says nothing about the one there is.
        let old_scan = tool.scan.as_ref().is_some_and(|drawn| {
            let now = self.scans.get(projector);
            now.is_none_or(|now| !Arc::ptr_eq(drawn, &now))
        });
        if old_scan
            || !up
            || !self.window_open(projector)
            || self.project.output(projector).is_none()
        {
            self.exit_tool_stage();
            return;
        }
        let asked = self.hand_on_the_bus(tool.seen_command);
        let Some(tool) = &mut self.tool.active else {
            return;
        };
        tool.seen_command = latest;
        let hand = if asked { Some(now) } else { hand };
        let last = tool.last_hand.unwrap_or(now);
        let last = hand.map_or(last, |at| at.max(last));
        tool.last_hand = Some(last);
        if now.saturating_duration_since(last) < LEFT_ALONE {
            return;
        }
        let said = format!(
            "{} came off projector {} by itself: nobody was at the controls for {} minutes.",
            tool.up.kind.label(),
            tool.up.projector,
            LEFT_ALONE.as_secs() / 60
        );
        self.exit_tool_stage();
        log::info!("{said}");
        self.status.clone_from(&said);
        self.tool.note = Some(said);
    }

    /// Somebody touched a projector's window at `now`.
    pub fn tool_touched(&mut self, now: Instant) {
        if let Some(tool) = &mut self.tool.active {
            tool.last_hand = Some(now);
        }
    }

    /// What to tell whoever is back at the controls about a tool that came off by itself, once.
    pub fn take_tool_note(&mut self) -> Option<String> {
        self.tool.note.take()
    }

    fn window_open(&self, projector: &str) -> bool {
        self.open_outputs.iter().any(|o| o == projector)
    }

    fn last_command_seq(&self) -> u64 {
        self.bus.audit.back().map_or(0, |entry| entry.seq)
    }

    /// True when a person asked for something since command `seen`.
    fn hand_on_the_bus(&self, seen: u64) -> bool {
        self.bus
            .audit
            .iter()
            .rev()
            .take_while(|entry| entry.seq > seen)
            .any(|entry| {
                matches!(
                    entry.actor,
                    Actor::Person
                        | Actor::Palette
                        | Actor::Shortcut
                        | Actor::PhoneRemote
                        | Actor::Midi
                )
            })
    }
}

#[cfg(test)]
#[path = "tool_stage_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
