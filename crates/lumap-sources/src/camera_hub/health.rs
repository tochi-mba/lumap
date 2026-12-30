//! How a camera is, as a name instead of a sentence to search: every fault lumap can tell from
//! another has a [`Reason`], and one table says it in the same words wherever a camera is
//! mentioned (its card, the camera check before a scan, the go-live check, the pills).

use super::{CameraStatus, WENT_DARK, WENT_PAUSED, WENT_QUIET, WENT_STILL};
use crate::live_input::camera::actioncam::{
    needs_restart, out_of_reach, ACTIONCAM_AWAY_MSG, ACTIONCAM_BUSY_MSG, ACTIONCAM_SPENT_ADVICE,
    CARD_IN_USE,
};
use crate::live_input::camera::{
    AUTH_REQUIRED_MSG, PASSWORD_REFUSED_MSG, STORE_SILENT_MSG, WAITING_FOR_YOU,
};
use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

/// Plain-English badge shown on cameras running in monochrome infrared Night Vision.
pub const NIGHT_VISION_BADGE: &str = "Night vision";
/// Hover help for the Night vision badge.
pub const NIGHT_VISION_HOVER: &str =
    "This camera sees in the dark with infrared light. Its picture is black and white.";
/// Notice shown when a colour-sampling job only sees a Night vision camera.
pub const NIGHT_VISION_BORROW_COLOUR_NOTICE: &str =
    "This camera sees in black and white just now, so it cannot pick up a colour. \
     Turn its night light off, or choose another camera.";
/// Gentle hint shown when visible scan stripes may be washed out by IR illumination.
pub const NIGHT_VISION_SCAN_HINT: &str =
    "The camera's night light is on and may wash out the stripes. \
     If the scan fails, turn night vision off on the camera for the scan.";
/// Plain-English note shown for dark-room presence and beam-dimming camera selection.
pub const NIGHT_VISION_DARK_JOB_HINT: &str = "Good for seeing people in the dark";

fn ir_registry() -> &'static Mutex<BTreeSet<String>> {
    static ACTIVE: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// Records whether the camera opened by `key` is currently operating in IR Night Vision mode.
pub fn set_ir_night_vision(key: &str, active: bool) {
    let Ok(mut guard) = ir_registry().lock() else {
        return;
    };
    if active {
        guard.insert(key.to_string());
    } else {
        guard.remove(key);
    }
}

/// Clears any recorded IR Night Vision flag for `key`.
pub fn clear_ir_night_vision(key: &str) {
    set_ir_night_vision(key, false);
}

/// True when the camera opened by `key` is currently reported as running in IR Night Vision mode.
#[must_use]
pub fn ir_night_vision(key: &str) -> bool {
    ir_registry().lock().is_ok_and(|guard| guard.contains(key))
}

/// Said of a camera another program holds.
pub(crate) const HELD: &str = "it is connected, but another program is using the camera. Close \
                               that program";
/// Said of a camera the system will not hand out.
pub(crate) const DENIED: &str = "the computer does not let lumap use it. Allow desktop apps to \
                                 use the camera in the privacy settings, and close any other \
                                 program that uses it";
/// Said of a camera that will not start and does not say why.
pub(crate) const WILL_NOT_START: &str = "it is connected but will not start. If it is a phone, \
                                         unlock it and check it is still linked to this \
                                         computer; if another program is using the camera, \
                                         close that program";
/// Said of a camera that has gone.
pub(crate) const GONE: &str = "it is no longer connected. Plug it in or link it again";
/// Said of a camera the computer does not list.
pub(crate) const NO_SUCH: &str = "no camera by that name is connected";
/// Said when the computer lists no camera at all.
pub(crate) const NONE_AT_ALL: &str = "no camera is connected";
/// Said of a camera that answered nothing in the time it is given.
pub(crate) const SILENT: &str = "it did not answer in 30 seconds. If it is a phone, check it is \
                                 unlocked and still linked to this computer";
/// What stands before the last words of a camera that stopped by itself.
pub(crate) const STOPPED: &str = "the camera stopped";

/// Why a camera is as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Nothing uses it.
    Idle,
    /// It is lent to another app ([`super::CameraHub::lend`]).
    Lent,
    /// It is being opened.
    Starting,
    /// It sends pictures.
    Good,
    /// It repeats one picture.
    Frozen,
    /// It has stopped sending pictures.
    Quiet,
    /// It sends only black.
    Black,
    /// A phone shows a sign on black, a padlock mostly, instead of its camera.
    PhonePaused,
    /// Another program holds it.
    HeldByAnotherApp,
    /// The system does not let lumap use it.
    NotAllowed,
    /// It is there and does not start, without saying why.
    WillNotStart,
    /// It is not connected any more.
    Gone,
    /// It never answered.
    NoAnswer,
    /// It ran and stopped by itself.
    Stopped,
    /// An action camera that has given its one picture.
    NeedsRestart,
    /// An action camera this computer cannot reach.
    OutOfReach,
    /// An action camera that something else is connected to.
    ActionCameraTaken,
    /// An action camera whose card lumap is reading.
    CardInUse,
    /// Nobody at this computer has said yes to calling its address.
    WaitingForYou,
    /// It asks for a password lumap has not got, or did not take the one lumap has.
    WantsPassword,
    /// This computer remembers its password, and the store that has it did not give it.
    PasswordNotGiven,
    /// Something lumap has no name for: its own words say it.
    Other,
}

impl Reason {
    /// The reason in a message about a camera. Every message lumap makes itself is known by the
    /// words it was made from; what ffmpeg or the system says otherwise is [`Reason::Other`].
    #[must_use]
    pub fn of(why: &str) -> Self {
        if needs_restart(why) {
            return Self::NeedsRestart;
        }
        if out_of_reach(why) {
            return Self::OutOfReach;
        }
        [
            (WAITING_FOR_YOU, Self::WaitingForYou),
            (AUTH_REQUIRED_MSG, Self::WantsPassword),
            (PASSWORD_REFUSED_MSG, Self::WantsPassword),
            (STORE_SILENT_MSG, Self::PasswordNotGiven),
            (CARD_IN_USE, Self::CardInUse),
            (ACTIONCAM_BUSY_MSG, Self::ActionCameraTaken),
            (WENT_PAUSED, Self::PhonePaused),
            (WENT_DARK, Self::Black),
            (WENT_STILL, Self::Frozen),
            (WENT_QUIET, Self::Quiet),
            (HELD, Self::HeldByAnotherApp),
            (DENIED, Self::NotAllowed),
            (WILL_NOT_START, Self::WillNotStart),
            (GONE, Self::Gone),
            (NO_SUCH, Self::Gone),
            (NONE_AT_ALL, Self::Gone),
            (SILENT, Self::NoAnswer),
            (STOPPED, Self::Stopped),
        ]
        .into_iter()
        .find_map(|(words, reason)| why.contains(words).then_some(reason))
        .unwrap_or(Self::Other)
    }

    /// The pill's word or two.
    #[must_use]
    pub const fn pill(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Lent => "lent",
            Self::Starting => "starting",
            Self::Good => "on",
            Self::Frozen => "frozen",
            Self::Quiet => "no new pictures",
            Self::Black => "black",
            Self::PhonePaused => "paused",
            Self::HeldByAnotherApp | Self::ActionCameraTaken => "used by another app",
            Self::NotAllowed => "not allowed",
            Self::WillNotStart => "will not start",
            Self::Gone => "not connected",
            Self::NoAnswer => "no answer",
            Self::Stopped => "stopped",
            Self::NeedsRestart => "needs restarting",
            Self::OutOfReach => "out of reach",
            Self::CardInUse => "copying a film",
            Self::WaitingForYou => "Waiting for you",
            Self::WantsPassword | Self::PasswordNotGiven => "needs its password",
            Self::Other => "problem",
        }
    }

    /// The headline over the sentence, where there is room for one.
    #[must_use]
    pub const fn headline(self) -> &'static str {
        match self {
            Self::Idle => "Nothing is using the camera",
            Self::Lent => "Camera is lent to another app",
            Self::Starting => "Waking the camera",
            Self::Good => "Camera is on",
            Self::Frozen => "Camera feed is frozen",
            Self::Quiet => "Camera has gone quiet",
            Self::Black => "Camera sends only black",
            Self::PhonePaused => "The phone's camera is paused",
            Self::HeldByAnotherApp => "Camera is busy in another app",
            Self::NotAllowed => "lumap may not use the camera",
            Self::WillNotStart | Self::Other => "Camera could not start",
            Self::Gone => "Camera is not connected",
            Self::NoAnswer => "Phone or Wi-Fi camera looks offline",
            Self::Stopped => "Camera stopped",
            Self::NeedsRestart => "The action camera needs restarting",
            Self::OutOfReach => "The action camera cannot be reached",
            Self::ActionCameraTaken => "The action camera is in use",
            Self::CardInUse => "The action camera's card is being read",
            Self::WaitingForYou => "The camera waits for your yes",
            Self::WantsPassword => "The camera wants its password",
            Self::PasswordNotGiven => "The camera's password did not come",
        }
    }

    /// What it means and the one thing to do, in a sentence or two. Empty for
    /// [`Reason::Other`], whose own words say it.
    #[must_use]
    pub fn say(self) -> String {
        match self {
            Self::Idle => "Nothing is using this camera now.",
            Self::Lent => "It is lent to another app until you take it back.",
            Self::Starting => "Waiting for its first picture. A phone can take half a minute.",
            Self::Good => "It sends pictures.",
            Self::Frozen => {
                "It repeats one picture. lumap starts it again by itself. If that does not help, \
                 unplug it and plug it in again, or restart the phone's camera app."
            }
            Self::Quiet => {
                "It has stopped sending pictures. lumap starts it again by itself. If it is a \
                 phone, check that it is awake and on the same Wi-Fi."
            }
            Self::Black => {
                "It sends only black. If it is a phone, unlock it; otherwise check that nothing \
                 covers the lens."
            }
            Self::PhonePaused => {
                "Your phone is locked, or its camera is paused. Unlock it, and check that it is \
                 not too hot and that no other app took its camera."
            }
            Self::HeldByAnotherApp => {
                "Another app is using it. Close Zoom, OBS, Teams or whichever app has the camera."
            }
            Self::NotAllowed => {
                "The computer does not let lumap use it. Allow desktop apps to use the camera in \
                 the privacy settings, and close any other app that uses it."
            }
            Self::WillNotStart => {
                "It is connected but does not start. If it is a phone, unlock it and check it is \
                 still linked to this computer. If another app uses it, close that app."
            }
            Self::Gone => "It is not connected. Plug it in, or link the phone again.",
            Self::NoAnswer => {
                "It did not answer. If it is a phone, unlock it and check that it is on the same \
                 Wi-Fi as this computer."
            }
            Self::Stopped => {
                "It stopped. lumap starts it again by itself as soon as it answers. If it is a \
                 phone, check that it is unlocked."
            }
            Self::NeedsRestart => ACTIONCAM_SPENT_ADVICE,
            Self::OutOfReach => return format!("{ACTIONCAM_AWAY_MSG}."),
            Self::ActionCameraTaken => {
                return format!("{ACTIONCAM_BUSY_MSG}. Close that app; it answers one at a time.")
            }
            Self::CardInUse => {
                "lumap is copying a film off its card. It gives no picture meanwhile."
            }
            Self::WaitingForYou => {
                "The show names this camera's address, and nobody at this computer has allowed \
                 lumap to call it. Nothing was sent. Answer when lumap asks, or allow it under \
                 Smart Home & Webhooks."
            }
            Self::WantsPassword => {
                "It asks for a username and password, or did not take the ones lumap has. lumap \
                 does not try them again by itself, because many cameras lock after a few wrong \
                 ones. Type them on the camera's row, on Rig's Camera card."
            }
            Self::PasswordNotGiven => {
                "This computer remembers its password, but its password store did not give it to \
                 lumap. lumap asks again by itself. You can also type it on the camera's row, on \
                 Rig's Camera card."
            }
            Self::Other => "",
        }
        .to_string()
    }

    /// True when something is wrong and somebody should know.
    #[must_use]
    pub const fn is_trouble(self) -> bool {
        !matches!(
            self,
            Self::Idle | Self::Lent | Self::Starting | Self::Good | Self::CardInUse
        )
    }

    /// True when opening the camera again now can help.
    #[must_use]
    pub const fn retry_helps(self) -> bool {
        self.is_trouble()
            && !matches!(
                self,
                Self::NeedsRestart | Self::WaitingForYou | Self::WantsPassword
            )
    }
}

/// How one camera is: the reason, and the words it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    /// Why it is as it is.
    pub reason: Reason,
    /// The message the reason was found in, for whoever wants every word. May be empty.
    pub detail: String,
}

impl Health {
    /// The health a status stands for.
    #[must_use]
    pub fn of(status: &CameraStatus) -> Self {
        let (reason, detail) = match status {
            CameraStatus::Off => (Reason::Idle, String::new()),
            CameraStatus::Starting => (Reason::Starting, String::new()),
            CameraStatus::On { size: (w, h), .. } => (Reason::Good, format!("{w} x {h}")),
            CameraStatus::Frozen { same_frames, .. } => (
                Reason::Frozen,
                format!("{same_frames} identical pictures in a row"),
            ),
            CameraStatus::Failed(why) | CameraStatus::NeedsRestart(why) => {
                (Reason::of(why), why.clone())
            }
        };
        Self { reason, detail }
    }

    /// What it means and what to do. A fault without a name says it in its own words.
    #[must_use]
    pub fn say(&self) -> String {
        match self.reason {
            Reason::Other => self.detail.clone(),
            reason => reason.say(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_input::camera::actioncam::{ACTIONCAM_COST, ACTIONCAM_KEEP};
    use crate::live_input::camera::camera_error;

    const ALL: [Reason; 22] = [
        Reason::Idle,
        Reason::Lent,
        Reason::Starting,
        Reason::Good,
        Reason::Frozen,
        Reason::Quiet,
        Reason::Black,
        Reason::PhonePaused,
        Reason::HeldByAnotherApp,
        Reason::NotAllowed,
        Reason::WillNotStart,
        Reason::Gone,
        Reason::NoAnswer,
        Reason::Stopped,
        Reason::NeedsRestart,
        Reason::OutOfReach,
        Reason::ActionCameraTaken,
        Reason::CardInUse,
        Reason::WaitingForYou,
        Reason::WantsPassword,
        Reason::PasswordNotGiven,
        Reason::Other,
    ];

    #[test]
    fn every_message_lumap_makes_about_a_camera_has_its_reason() {
        use crate::live_input::camera::explain;
        let says = |why: &str, reason: Reason| {
            // As it arrives: with the camera's name in front, whatever that name holds.
            let told = camera_error("Zoom phone, locked", why).to_string();
            assert_eq!(Reason::of(&told), reason, "{told}");
        };
        // The phone is locked: its padlock on black, or no picture from the start.
        says(WENT_PAUSED, Reason::PhonePaused);
        assert!(Reason::PhonePaused.say().contains("Your phone is locked"));
        says(WENT_DARK, Reason::Black);
        says(WENT_STILL, Reason::Frozen);
        says(WENT_QUIET, Reason::Quiet);
        says(SILENT, Reason::NoAnswer);
        says(NO_SUCH, Reason::Gone);
        says(NONE_AT_ALL, Reason::Gone);
        // What ffmpeg ends with, through the words lumap makes of it.
        let held = "Could not run graph (sometimes caused by a device already in use) / I/O error";
        for (last, reason) in [
            (held, Reason::HeldByAnotherApp),
            (
                "/dev/video0: Device or resource busy",
                Reason::HeldByAnotherApp,
            ),
            ("Error opening input files: I/O error", Reason::WillNotStart),
            ("Access is denied.", Reason::NotAllowed),
            (
                "Could not find video device with name [Phone]",
                Reason::Gone,
            ),
            ("/dev/video7: No such file or directory", Reason::Gone),
            ("Unrecognized option 'fps_mode'", Reason::Other),
        ] {
            says(&explain(last), reason);
            let stopped = format!("{STOPPED}: {}", explain(last));
            let reason = if reason == Reason::Other {
                Reason::Stopped
            } else {
                reason
            };
            says(&stopped, reason);
        }
        // The action camera's.
        says(
            &format!("The camera ended it. {ACTIONCAM_SPENT_ADVICE}"),
            Reason::NeedsRestart,
        );
        says(
            &format!("{ACTIONCAM_AWAY_MSG}. Nothing answered"),
            Reason::OutOfReach,
        );
        says(
            &format!("{ACTIONCAM_BUSY_MSG} (it answered 453)"),
            Reason::ActionCameraTaken,
        );
        says(CARD_IN_USE, Reason::CardInUse);
        says(WAITING_FOR_YOU, Reason::WaitingForYou);
        says(AUTH_REQUIRED_MSG, Reason::WantsPassword);
        says(PASSWORD_REFUSED_MSG, Reason::WantsPassword);
        says(STORE_SILENT_MSG, Reason::PasswordNotGiven);
        // Advice is no fault.
        for advice in [ACTIONCAM_COST, ACTIONCAM_KEEP] {
            assert_eq!(Reason::of(advice), Reason::Other);
        }
    }

    #[test]
    fn every_reason_says_what_to_do_and_none_blames_another() {
        for reason in ALL {
            assert!(!reason.pill().is_empty() && !reason.headline().is_empty());
            assert_eq!(reason.say().is_empty(), reason == Reason::Other);
            let words = format!("{} {}", reason.headline(), reason.say());
            assert!(words.is_ascii(), "{words}");
            assert_eq!(
                words.contains("Zoom"),
                reason == Reason::HeldByAnotherApp,
                "{words}"
            );
        }
        let odd = Health::of(&CameraStatus::Failed("no such mode".into()));
        assert_eq!(
            (odd.reason, odd.say().as_str()),
            (Reason::Other, "no such mode")
        );
        assert!(!Reason::NeedsRestart.retry_helps() && !Reason::WantsPassword.retry_helps());
        assert!(Reason::PasswordNotGiven.retry_helps() && Reason::Gone.retry_helps());
    }

    #[test]
    fn ir_night_vision_registry_tracks_and_clears_cameras() {
        let key = "test-ir-cam-registry-key";
        clear_ir_night_vision(key);
        assert!(!ir_night_vision(key));
        set_ir_night_vision(key, true);
        assert!(ir_night_vision(key));
        set_ir_night_vision(key, false);
        assert!(!ir_night_vision(key));
        for copy in [
            NIGHT_VISION_BADGE,
            NIGHT_VISION_HOVER,
            NIGHT_VISION_BORROW_COLOUR_NOTICE,
            NIGHT_VISION_SCAN_HINT,
            NIGHT_VISION_DARK_JOB_HINT,
        ] {
            assert!(!copy.is_empty());
            assert!(!copy.contains('!'), "no exclamation marks: {copy}");
            assert!(copy.is_ascii(), "ascii only: {copy}");
        }
    }
}
