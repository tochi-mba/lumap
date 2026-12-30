//! Tool stage: a Set up card shown on one projector, or on one of its surfaces, over the show,
//! through `Editor::scan_pattern`. The show underneath, its undo history and `show_mode` are
//! untouched. The card is drawn again when what it is made from settles somewhere else: the
//! size of the window, the corners of its surface, the projector's colours.
//!
//! One click on a tile puts a tool up; a second click, Escape or *Take it off* takes it down.
//! Whatever else needs the projector (a scan, a check, the show going live) takes it down
//! first, and it comes down by itself when nobody has been at the controls for [`LEFT_ALONE`].

use super::stage::WallOwner;
use super::Editor;
use card_picture::Drawn;
use lumap_core::command::Actor;
use lumap_core::project::TestPattern;
use lumap_sources::cards::Card;
use lumap_sources::Frame;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a tool stays up with nobody at the controls.
pub const LEFT_ALONE: Duration = Duration::from_mins(20);

#[path = "tool_card.rs"]
mod card_picture;

/// How long a corner, a size or a colour is left alone before the card is drawn again for it.
const SETTLED: Duration = Duration::from_millis(150);

/// Which tool currently holds the tool stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// A Set up test pattern drawn pixel for pixel at the projector's native resolution.
    Pattern(TestPattern),
    /// A fine grid (about 20 projector pixels apart) drawn through the scan's own map of a flat
    /// wall, so waves or steps in the scan show directly.
    FineGridFromScan,
    /// A Set up card that answers a question about the picture.
    Card(Card),
}

impl ToolKind {
    /// Its name in a sentence.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pattern(TestPattern::Grid) => "Grid",
            Self::Pattern(TestPattern::Bars) => "Colour bars",
            Self::Pattern(TestPattern::Checker) => "Checker",
            Self::Pattern(TestPattern::Ramp) => "Grey ramp",
            Self::FineGridFromScan => "Fine grid from the scan",
            Self::Card(card) => card.question(),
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
    /// The surface it is on, when it does not cover the projector's whole picture.
    pub surface: Option<String>,
}

impl ToolUp {
    /// Where it is, in a sentence: "projector left", or "logo, on projector left".
    #[must_use]
    pub fn place(&self) -> String {
        match &self.surface {
            Some(surface) => format!("{surface}, on projector {}", self.projector),
            None => format!("projector {}", self.projector),
        }
    }

    /// Exact sentence shown on the computer and phone: `"On the wall: Grid, on projector left."`
    #[must_use]
    pub fn line(&self) -> String {
        format!("On the wall: {}, on {}.", self.kind.label(), self.place())
    }
}

#[derive(Debug)]
struct ActiveTool {
    up: ToolUp,
    /// What the picture was made from.
    drawn: Option<Drawn>,
    /// What it would be made from now, and since when.
    due: Option<(Drawn, Instant)>,
    /// The size of the window it is shown in, in the projector's own pixels.
    window: Option<(u32, u32)>,
    /// The picture put up. The tool is up only while this very picture is on the wall.
    frame: Arc<Frame>,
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

    /// Exact sentence for the tool currently on the wall, or `None` when none is up or in a live
    /// show (where tools are already taken down).
    #[must_use]
    pub fn tool_up_line(&self) -> Option<String> {
        (!self.show_mode)
            .then(|| self.tool_up().map(ToolUp::line))
            .flatten()
    }

    /// Takes a test card or tool off the wall without creating an undo step. Returns
    /// `Some("Taken off.")` when one was up, or `None` otherwise.
    pub fn take_off_tool(&mut self) -> Option<&'static str> {
        if !self.exit_tool_stage() {
            return None;
        }
        self.status = "Taken off.".into();
        Some("Taken off.")
    }

    /// Puts `kind` on `projector`, opening its window when it is closed. Refused in show mode
    /// and while a scan or a check has the wall.
    pub fn enter_tool_stage(&mut self, projector: &str, kind: ToolKind) -> bool {
        self.put_tool_up(projector, None, kind)
    }

    /// Puts `kind` on one surface, in its shape, with everything round it black. Refused as
    /// [`Editor::enter_tool_stage`] is.
    pub fn enter_tool_on_surface(&mut self, surface: &str, kind: ToolKind) -> bool {
        let Some(projector) = self.project.surface(surface).map(|s| s.output.clone()) else {
            self.problem(format!("No surface {surface}."));
            return false;
        };
        self.put_tool_up(&projector, Some(surface), kind)
    }

    /// Puts the card after the one that is up in its place. Says whether one was up.
    pub fn next_tool(&mut self) -> bool {
        let Some(up) = self.tool_up().cloned() else {
            return false;
        };
        let ToolKind::Card(card) = up.kind else {
            return false;
        };
        self.put_tool_up(
            &up.projector,
            up.surface.as_deref(),
            ToolKind::Card(card.next()),
        )
    }

    fn put_tool_up(&mut self, projector: &str, surface: Option<&str>, kind: ToolKind) -> bool {
        let name = kind.label();
        if self.show_mode {
            self.problem("Leave show mode before opening a Set up tool.");
            return false;
        }
        if self.project.output(projector).is_none() {
            self.problem(format!("No projector {projector}."));
            return false;
        }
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
        let window = self
            .tool
            .active
            .as_ref()
            .filter(|tool| tool.up.projector == projector)
            .and_then(|tool| tool.window);
        let Some(output) = self.project.output(projector) else {
            return false;
        };
        let (width, height) = window.unwrap_or((output.width.max(1), output.height.max(1)));
        let mut drawn = None;
        let frame = match kind {
            ToolKind::Card(card) => {
                let Some(picture) = Drawn::new(&self.project, projector, surface, card, window)
                else {
                    self.problem(format!("{name} was not opened: its surface is gone."));
                    return false;
                };
                let frame = Arc::new(picture.picture());
                drawn = Some(picture);
                frame
            }

            ToolKind::Pattern(pattern) => {
                Arc::new(lumap_sources::pattern::generate(pattern, width, height))
            }
            ToolKind::FineGridFromScan => {
                let Some(scan) = self.scans.get(projector) else {
                    self.problem(format!(
                        "{name} needs a scan of projector {projector} first. Scan the room in Rig."
                    ));
                    return false;
                };
                let Some(wall) = scan.wall.as_ref() else {
                    self.problem(format!(
                        "{name} needs a flat wall in the scan of projector {projector}. Scan again."
                    ));
                    return false;
                };
                Arc::new(crate::scan::fine_grid::render(
                    &scan.map, wall, width, height,
                ))
            }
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
        let up = ToolUp {
            kind,
            projector: projector.to_string(),
            surface: surface.map(str::to_string),
        };
        let place = up.place();
        self.tool = ToolStage {
            active: Some(ActiveTool {
                up,
                drawn,
                due: None,
                window,
                frame: Arc::clone(&frame),
                opened,
                last_hand: None,
                seen_command: self.last_command_seq(),
            }),
            note: None,
        };
        self.scan_pattern = Some((projector.to_string(), frame));
        self.scan_generation = self.scan_generation.saturating_add(1);
        self.status = self.said_of_tool(projector, name, &place);
        true
    }

    /// What is said when tool `name` goes up at `place`, on `projector`.
    fn said_of_tool(&self, projector: &str, name: &str, place: &str) -> String {
        let floating = self
            .project
            .output(projector)
            .is_some_and(|o| o.placement.is_none());
        let unplaced = self
            .unplaced_projectors(&self.screens.monitors)
            .iter()
            .any(|id| id == projector);
        if self.project.blackout {
            format!(
                "{name} is on {place}, but Blackout is on, so the wall stays \
                 black. End the blackout to see it."
            )
        } else if unplaced && floating {
            format!(
                "{name} is on {place}, in a window on this screen: projector {projector} has no \
                 display yet. Pick its Display in Rig."
            )
        } else if unplaced {
            format!(
                "The display of projector {projector} is not plugged in, so {name} cannot be \
                 seen yet."
            )
        } else {
            format!("{name} is on {place}. Press Esc to take it off.")
        }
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
                "{} is off {}. Your show is as it was.",
                tool.up.kind.label(),
                tool.up.place()
            );
        }
        was_up
    }

    /// Puts `kind` on `projector`, or takes it off when it is there, on all of it or on one of
    /// its surfaces. Returns `true` when it is up now.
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
        let (projector, seen) = (&tool.up.projector, tool.seen_command);
        if !up || !self.window_open(projector) || self.project.output(projector).is_none() {
            self.exit_tool_stage();
            return;
        }
        if !self.redraw_tool(now) {
            return;
        }
        let asked = self.hand_on_the_bus(seen);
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
            "{} came off {} by itself: nobody was at the controls for {} minutes.",
            tool.up.kind.label(),
            tool.up.place(),
            LEFT_ALONE.as_secs() / 60
        );
        self.exit_tool_stage();
        log::info!("{said}");
        self.status.clone_from(&said);
        self.tool.note = Some(said);
    }

    /// Draws the card again once what it is made from has changed and then stayed as it is for a
    /// moment, so that a corner being dragged is not followed step by step. False when the card
    /// came off because its surface is gone.
    fn redraw_tool(&mut self, now: Instant) -> bool {
        let Some(tool) = &mut self.tool.active else {
            return false;
        };
        let ToolKind::Card(card) = tool.up.kind else {
            return true;
        };
        let surface = tool.up.surface.as_deref();
        let wanted = Drawn::new(
            &self.project,
            &tool.up.projector,
            surface,
            card,
            tool.window,
        );
        let Some(wanted) = wanted else {
            self.exit_tool_stage();
            return false;
        };
        if tool.drawn.as_ref() == Some(&wanted) {
            tool.due = None;
            return true;
        }
        let since = tool.due.as_ref().filter(|due| due.0 == wanted).map(|d| d.1);
        let Some(since) = since else {
            tool.due = Some((wanted, now));
            return true;
        };
        if now.saturating_duration_since(since) < SETTLED {
            return true;
        }
        let frame = Arc::new(wanted.picture());
        tool.drawn = Some(wanted);
        tool.due = None;
        tool.frame = Arc::clone(&frame);
        self.scan_pattern = Some((tool.up.projector.clone(), frame));
        self.scan_generation = self.scan_generation.saturating_add(1);
        true
    }

    /// The window of `projector` is `size` pixels of the projector's own, as it was drawn last:
    /// a card in it is drawn at that size, whatever the show says the projector has.
    pub fn tool_window(&mut self, projector: &str, size: (u32, u32)) {
        if let Some(tool) = &mut self.tool.active {
            if tool.up.projector == projector && size.0 > 0 && size.1 > 0 {
                tool.window = Some(size);
            }
        }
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
