//! What *Put last night's show back on the wall* did, said beside the line about the wall until
//! somebody deals with it: which projectors came back, which one waits to be turned on, and
//! what the quiet position check found. It stays until the person presses
//! [`LAST_NIGHT_DONE`] or opens another show, never for a few seconds only.

use crate::resume::LastNightOutcome;
use crate::state::PlacedReport;
use lumap_core::words::count;

/// The button beside the note that says it has been read.
pub const LAST_NIGHT_DONE: &str = "Noted";

/// Why the position check did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckWaits {
    /// Blackout is on: the check's white would light the room.
    Blackout,
    /// No camera to see the projector's light with.
    NoCamera,
}

impl CheckWaits {
    /// The sentence the note says.
    pub const fn says(self) -> &'static str {
        match self {
            Self::Blackout => {
                "Blackout is on, so lumap did not check that the projector has not moved. Press \
                 Check position when it ends."
            }
            Self::NoCamera => {
                "There is no camera, so lumap could not check that the projector has not moved."
            }
        }
    }
}

/// The note about last night's show, kept in the wall's state while it matters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastNightNote {
    /// The show's name.
    pub show: String,
    /// What came back, as [`crate::resume::resume_last_night`] said it.
    pub said: String,
    /// Projectors whose window waits for its display to be turned on.
    pub waiting: Vec<String>,
    /// Projectors that were waiting and have come on since.
    pub came_on: Vec<String>,
    /// Projectors whose position is being checked now.
    pub checking: Vec<String>,
    /// What the check said about each projector it checked, in order.
    pub verdicts: Vec<PlacedReport>,
    /// Why the check did not start, when it did not.
    pub check_waits: Option<CheckWaits>,
}

impl LastNightNote {
    /// The note for what `outcome` put back of `show`.
    pub fn new(show: &str, outcome: &LastNightOutcome) -> Self {
        Self {
            show: show.to_string(),
            said: outcome.status_line.clone(),
            waiting: outcome.waiting_outputs.clone(),
            ..Self::default()
        }
    }

    /// The check started on `projectors`.
    pub fn check_started(&mut self, projectors: &[String]) {
        for p in projectors {
            if !self.checking.contains(p) {
                self.checking.push(p.clone());
            }
        }
        self.check_waits = None;
    }

    /// The check could not start, for `why`.
    pub fn check_waits(&mut self, why: CheckWaits) {
        self.check_waits = Some(why);
    }

    /// Of the waiting projectors, those not in `still_missing` have come on: they leave the
    /// waiting list and are returned, so their position can be checked.
    pub fn displays_seen(&mut self, still_missing: &[String]) -> Vec<String> {
        let (back, wait): (Vec<String>, Vec<String>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|p| !still_missing.contains(p));
        self.waiting = wait;
        self.came_on.extend(back.iter().cloned());
        back
    }

    /// Takes in what the check said, for each projector it was checking.
    pub fn take_verdicts(&mut self, reports: &[PlacedReport]) {
        for r in reports {
            if let Some(i) = self.checking.iter().position(|p| *p == r.projector) {
                self.checking.remove(i);
                self.verdicts.retain(|v| v.projector != r.projector);
                self.verdicts.push(r.clone());
            }
        }
    }

    /// Something is still to be done: a projector to turn on, one that moved, or one that
    /// could not be checked.
    pub fn needs_doing(&self) -> bool {
        !self.waiting.is_empty()
            || self.check_waits.is_some()
            || self.verdicts.iter().any(|v| v.moved != Some(false))
    }

    /// The note in words.
    pub fn line(&self) -> String {
        let mut parts = Vec::new();
        if !self.waiting.is_empty() || self.came_on.is_empty() {
            parts.push(self.said.clone());
        } else {
            parts.push(format!(
                "Projector {} came on: {} is back on the wall.",
                self.came_on.join(", "),
                self.show
            ));
        }
        if !self.checking.is_empty() {
            parts.push(format!(
                "Checking that {} did not move.",
                if self.checking.len() == 1 {
                    format!("projector {}", self.checking[0])
                } else {
                    count(self.checking.len(), "projector")
                }
            ));
        }
        parts.extend(self.verdicts.iter().map(|v| v.say.clone()));
        if let Some(why) = self.check_waits {
            parts.push(why.says().to_string());
        }
        parts.push("Live Show Mode stays off until you press Go live.".into());
        parts.join(" ")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::recover::LastWorkspace;

    fn outcome(said: &str, waiting: &[&str]) -> LastNightOutcome {
        LastNightOutcome {
            open_outputs: Vec::new(),
            size_remapped: Vec::new(),
            missing_outputs: waiting.iter().map(|s| (*s).to_string()).collect(),
            waiting_outputs: waiting.iter().map(|s| (*s).to_string()).collect(),
            needs_identify: false,
            workspace: LastWorkspace::Perform,
            should_check_placed: false,
            status_line: said.into(),
        }
    }

    fn report(projector: &str, moved: Option<bool>, say: &str) -> PlacedReport {
        PlacedReport {
            projector: projector.into(),
            moved,
            say: say.into(),
        }
    }

    #[test]
    fn the_note_says_what_came_back_and_what_the_check_found_until_it_is_read() {
        let mut note =
            LastNightNote::new("Garden", &outcome("Put Garden back on 1 projector.", &[]));
        note.check_started(&["left".into()]);
        assert_eq!(
            note.line(),
            "Put Garden back on 1 projector. Checking that projector left did not move. Live \
             Show Mode stays off until you press Go live."
        );
        // A report about a projector it was not checking is not its business.
        note.take_verdicts(&[report("right", Some(true), "right has moved.")]);
        assert_eq!(note.checking, ["left"]);
        note.take_verdicts(&[report("left", Some(false), "left is where it was scanned.")]);
        assert!(note.checking.is_empty());
        assert!(!note.needs_doing());
        assert_eq!(
            note.line(),
            "Put Garden back on 1 projector. left is where it was scanned. Live Show Mode stays \
             off until you press Go live."
        );
        // A moved projector is something to do.
        note.check_started(&["left".into()]);
        note.take_verdicts(&[report("left", Some(true), "left has moved since its scan.")]);
        assert!(note.needs_doing());
        assert_eq!(note.verdicts.len(), 1);
        assert!(note.line().contains("left has moved since its scan."));
    }

    #[test]
    fn a_projector_that_is_off_is_waited_for_and_said_to_have_come_on() {
        let mut note = LastNightNote::new(
            "Garden",
            &outcome(crate::resume::PROJECTOR_OFF_LINE, &["left"]),
        );
        assert!(note.needs_doing());
        assert!(note.line().starts_with(crate::resume::PROJECTOR_OFF_LINE));
        assert!(note.displays_seen(&["left".into()]).is_empty());
        assert_eq!(note.waiting, ["left"]);
        assert_eq!(note.displays_seen(&[]), ["left"]);
        assert!(note.waiting.is_empty());
        assert!(note
            .line()
            .starts_with("Projector left came on: Garden is back on the wall."));
        note.check_waits(CheckWaits::Blackout);
        assert!(note.needs_doing());
        assert!(note.line().contains(CheckWaits::Blackout.says()));
        note.check_started(&["left".into()]);
        assert_eq!(note.check_waits, None);
    }
}
