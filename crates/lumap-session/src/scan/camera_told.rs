//! What a scan says about the camera it set: what was held, what the camera did better by itself,
//! whether its own settings are back, and why it could not be set.

use super::{Phase, ScanSession, Unset};
use crate::camera::keep::{Keeper, Returned};
use lumap_sources::live_input::camera::ControlKind;

/// What helps with a camera lumap cannot set.
const HELPS: &str = "If the scan missed places, keep the room's light steady and turn autofocus \
                     off in the camera's own app, then scan again.";

impl ScanSession {
    /// What lumap set on the camera for this scan and what became of it, or why it could not,
    /// in words. `None` while it is still at it, and when it was not to.
    pub fn camera_told(&self) -> Option<String> {
        let set = &self.camera_set;
        if matches!(self.phase, Phase::Showing | Phase::Adjust(_)) {
            return None;
        }
        let held: Vec<ControlKind> = set.before.iter().chain(&set.held).copied().collect();
        // One that was better by itself for one projector and held for another was held.
        let left = set.left.iter().filter(|k| !held.contains(k));
        let left: Vec<ControlKind> = left.copied().collect();
        let returned = set.keeper.as_ref().and_then(Keeper::returned);
        let mut told = Vec::new();
        if !held.is_empty() {
            told.push(set_and_back(&held, returned.as_ref()));
        }
        if !left.is_empty() {
            told.push(format!(
                "lumap did not change {} in the end, because the camera's own picture was as \
                 good or better.",
                named(&left)
            ));
        }
        told.extend(self.why_unset(!held.is_empty()));
        if returned == Some(Returned::Later) {
            told.push(
                "The camera has not taken all of its own settings back yet. lumap tries again \
                 when it next starts."
                    .into(),
            );
        }
        if set.changed && !held.is_empty() {
            told.push(
                "The wall still got brighter or darker during the scan. If the map looks wrong, \
                 keep the room's light steady and scan again."
                    .into(),
            );
        }
        if let Some((camera, here)) = set.mains {
            told.push(format!(
                "The camera is set for {} mains, but this computer is set to a country with {}. \
                 If faint bands run across the camera's picture, change that in the camera's own \
                 app.",
                hertz(camera),
                hertz(here)
            ));
        }
        (!told.is_empty()).then(|| told.join(" "))
    }

    /// Why the camera was not set, or not for a `later` projector.
    fn why_unset(&self, later: bool) -> Option<String> {
        let why = self.camera_set.unset?;
        if later {
            return (why != Unset::Dark).then(|| {
                "For a later projector the camera did not do as lumap asked, so it chose its \
                 focus and exposure itself there."
                    .into()
            });
        }
        let what = match why {
            Unset::Nothing => {
                "lumap cannot set this camera, so the camera chose its focus and exposure itself."
            }
            Unset::Unheeded => {
                "The camera did not follow the focus and exposure lumap asked for, so it chose \
                 them itself."
            }
            Unset::Silent => {
                "The camera did not answer in time when lumap set its focus and exposure, so it \
                 chose them itself."
            }
            Unset::Dark => return None,
        };
        Some(format!("{what} {HELPS}"))
    }

    /// Whether the camera's own settings are back, for tests and the lab: `None` while lumap
    /// holds them, or when it never did.
    pub fn camera_returned(&self) -> Option<Returned> {
        self.camera_set.keeper.as_ref()?.returned()
    }
}

/// What was `held`, and whether the camera has its own settings back.
fn set_and_back(held: &[ControlKind], returned: Option<&Returned>) -> String {
    let set = format!("lumap set {} for this scan", named(held));
    match returned {
        Some(Returned::Back(theirs)) if theirs.is_empty() => {
            format!("{set} and has put the camera's own settings back.")
        }
        Some(Returned::Back(theirs)) => format!(
            "{set} and has put the camera's own settings back. You changed {} meanwhile, so that \
             stays as you set it.",
            named(theirs)
        ),
        // What became of it is said in a sentence of its own.
        Some(Returned::Later) => format!("{set}."),
        Some(Returned::Untouched) | None => {
            format!("{set} and is putting the camera's own settings back.")
        }
    }
}

/// A mains frequency, as [`ControlKind::PowerLine`] has it, in words.
fn hertz(mains: i32) -> &'static str {
    if mains == 1 {
        "50 Hz"
    } else {
        "60 Hz"
    }
}

/// "focus, exposure and gain", in the order controls are listed.
fn named(kinds: &[ControlKind]) -> String {
    let words: Vec<&str> = ControlKind::ALL
        .into_iter()
        .filter(|k| kinds.contains(k))
        .map(ControlKind::word)
        .collect();
    match words.split_last() {
        Some((last, before)) if !before.is_empty() => {
            format!("the {} and {last}", before.join(", "))
        }
        Some((last, _)) => format!("the {last}"),
        None => String::new(),
    }
}
