//! What each page of first light says: its question, one sentence, the one thing to press, the
//! quiet way beside it, and what helps when it does not go as it should.

use super::{Asked, Run, View};
use crate::editor::panels::steps::setup::display_name;
use lumap_session::first_light::{name, Eye, Page, Press};
use std::time::Duration;

/// The button of the start page, the menu and the command palette that begins it.
pub const START: &str = "Light up my wall";
/// The same for a run that was closed in the middle.
pub const GO_ON: &str = "Go on lighting up my wall";
/// The way out of every page.
pub const NOT_NOW: &str = "Not now";
/// The way back.
pub const BACK: &str = "Back";
/// Opens and closes what helps.
pub const HELP: &str = "I need help";
/// Goes on without a camera.
pub const NO_CAMERA: &str = "Go on without a camera";
/// Looks at the wall again.
pub const LOOK_AGAIN: &str = "Look again";
/// Says that every free display is a projector.
pub const EVERY: &str = "They are all projectors";
/// Keeps what plays.
pub const KEEP: &str = "Keep this one";
/// Saves in a folder somebody picks.
pub const ELSEWHERE: &str = "Save it somewhere else";
/// Bright button on the Kept page.
pub const PLAY_NOW: &str = "Play it on the wall now";
/// Secondary button on the Kept page that opens the editor.
pub const CHANGE_THINGS: &str = "Change things";
/// Quiet button on the Kept page to go back to the picker.
pub const PICK_ANOTHER: &str = "Pick another one";

/// A button: its words and what it asks.
pub type Way = (&'static str, Asked);

/// The words of a page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Words {
    /// The question, or what is so.
    pub title: String,
    /// One sentence under it.
    pub says: String,
    /// The one thing to press.
    pub main: Option<Way>,
    /// The quiet way beside it.
    pub other: Option<Way>,
    /// Optional third choice under the quiet way.
    pub extra: Option<Way>,
    /// How far something is, 0 to 1.
    pub far: Option<f32>,
}

impl Words {
    fn new(title: &str, says: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            says: says.into(),
            ..Self::default()
        }
    }

    fn main(mut self, text: &'static str, press: Press) -> Self {
        self.main = Some((text, Asked::Press(press)));
        self
    }

    fn other(mut self, text: &'static str, press: Press) -> Self {
        self.other = Some((text, Asked::Press(press)));
        self
    }
}

/// What the page that is up says.
pub fn of(run: &Run, view: &View<'_>) -> Words {
    let first = &run.machine;
    match first.page() {
        Page::Plug if first.lost() => {
            let words = Words::new(
                "The projector is gone",
                "Switch it on, or plug it in again. lumap goes on where it was.",
            );
            if first.has_other_display() {
                words.other("Try another display", Press::OtherDisplay)
            } else {
                words.other("I have no projector here", Press::Practice)
            }
        }
        Page::Plug => Words::new(
            "Plug in your projector",
            "Then press the Windows key and P together, and choose Extend. lumap goes on by \
             itself.",
        )
        .other("I have no projector here", Press::Practice),
        Page::Which => Words::new("Which one is the projector?", which(view)),
        Page::Glow => Words::new(
            "Is your wall glowing?",
            format!("lumap put a warm light on {}.", called(first.lit(), view)),
        )
        .main("Yes, it glows", Press::Glows)
        .other("No light on my wall", Press::NoLight),
        Page::NoLight => {
            let words = Words::new(
                "No light yet?",
                "Switch the projector on, and wait until it is warm.\nPress Source on it, and \
                 pick this computer.",
            )
            .main("I see it now", Press::Glows);
            if first.has_other_display() {
                words.other("Try another display", Press::OtherDisplay)
            } else {
                words
            }
        }
        Page::Look => look(view),
        Page::Looking => looking(first.eye()),
        Page::NotSeen => Words::new(
            "The camera does not see the light",
            "Turn it to the glowing wall, then look again.",
        )
        .main(LOOK_AGAIN, Press::Look)
        .other(NO_CAMERA, Press::NoCamera),
        Page::Failed => {
            let why = match first.eye() {
                Eye::Failed(why) => why.clone(),
                _ => String::new(),
            };
            Words::new("That did not work", why)
                .main(LOOK_AGAIN, Press::Look)
                .other(NO_CAMERA, Press::NoCamera)
        }
        Page::Fit => Words::new(
            "Drag the corners to fit",
            "The light on your wall follows. Leave it if it fits already.",
        )
        .main("It fits", Press::Fits),
        Page::Pick => pick(run),
        Page::Kept => kept(run),
    }
}

fn which(view: &View<'_>) -> String {
    let here = view.here.and_then(|h| view.monitor(h));
    let here = here.or(view.monitors.first());
    let press = "The light goes to the one you press.";
    here.map_or_else(
        || press.to_string(),
        |d| format!("lumap is on {}. {press}", display_name(d)),
    )
}

/// The displays `names`, as somebody would say them: "Display 2 and Display 3".
fn called(names: &[String], view: &View<'_>) -> String {
    let said: Vec<String> = names
        .iter()
        .map(|n| view.monitor(n).map_or_else(|| n.clone(), display_name))
        .collect();
    match said.as_slice() {
        [] => "your projector".into(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn look(view: &View<'_>) -> Words {
    let title = "Let lumap see your wall";
    if view.cameras == 0 && view.searching {
        return Words::new(title, "Looking for a camera.").other(NO_CAMERA, Press::NoCamera);
    }
    if view.cameras == 0 {
        let mut words = Words::new(
            title,
            "There is no camera yet. Plug one in, or use your phone as one: the help says how. \
             It also works without.",
        )
        .main(NO_CAMERA, Press::NoCamera);
        words.other = Some(("Look for a camera again", Asked::FindCameras));
        return words;
    }
    let mut says = "Point a camera at the light. Stripes run over the wall for about a minute, \
                    and lumap learns where your things are."
        .to_string();
    if view.cameras > 1 {
        says.push_str(" With several cameras, it uses the one that sees the light best.");
    }
    Words::new(title, says)
        .main("Look at my wall", Press::Look)
        .other(NO_CAMERA, Press::NoCamera)
}

fn looking(eye: &Eye) -> Words {
    let title = "lumap is looking";
    let still = "Keep still, and out of the light.";
    let (says, far) = match eye {
        Eye::Turn { advice, blind } => {
            let says = format!("{advice} It goes on by itself once it sees the light well.");
            let words = Words::new("Turn the camera a little", says).main(LOOK_AGAIN, Press::Look);
            return if *blind {
                words.other(NO_CAMERA, Press::NoCamera)
            } else {
                words.other("Good enough", Press::GoodEnough)
            };
        }
        Eye::Waking(Some(why)) => {
            return Words::new("The camera is not ready", why.as_str())
                .other(NO_CAMERA, Press::NoCamera);
        }
        Eye::Choosing(far) => ("Finding the camera that sees the light.".to_string(), *far),
        Eye::Reading(far, left) => {
            let left = left.map(|l| format!(" {}", about(l))).unwrap_or_default();
            (format!("{still}{left}"), *far)
        }
        Eye::Thinking => ("Working out what is where on your wall.".to_string(), 1.0),
        Eye::Showing | Eye::Ready => ("This is what it found.".to_string(), 1.0),
        Eye::Idle | Eye::Waking(None) | Eye::NotSeen | Eye::Failed(_) => {
            ("The camera wakes up.".to_string(), 0.0)
        }
    };
    let mut words = Words::new(title, says);
    words.far = Some(far);
    words
}

/// How long something still takes, in steps that do not jump about.
pub fn about(left: Duration) -> String {
    match left.as_secs() {
        0..10 => "Nearly done.".into(),
        s @ 10..90 => format!("About {} seconds.", s.div_ceil(10) * 10),
        s => format!("About {} minutes.", s.div_ceil(60)),
    }
}

fn pick(run: &Run) -> Words {
    let first = &run.machine;
    let says = if first.practice() {
        "This is the practice wall. Plug in a projector any time."
    } else if first.lost() {
        "The projector is gone. Switch it on, and this plays on your wall again."
    } else {
        "Each one plays on your wall as you press it."
    };
    Words::new("Pick what you like", says).main(KEEP, Press::Keep)
}

fn kept(run: &Run) -> Words {
    let first = &run.machine;
    let title = if first.practice() {
        "Your show is ready"
    } else {
        "Your wall is alive"
    };
    let says = first.file().map_or_else(
        || {
            "It plays while lumap is open. Save the show to see it again tomorrow under Recent \
             shows."
                .into()
        },
        |file| {
            let show = name::of(file);
            format!(
                "Saved as {show}, in {}. It plays while lumap is open. To see it again tomorrow: \
                 open lumap and press {show} under Recent shows.",
                name::place(file)
            )
        },
    );
    let mut words = Words::new(title, says)
        .main(PLAY_NOW, Press::Open)
        .other(CHANGE_THINGS, Press::Open);
    words.extra = Some((PICK_ANOTHER, Asked::Press(Press::Back)));
    words
}

/// What helps on `page`, one thing a line.
pub fn tips(page: Page) -> &'static [&'static str] {
    match page {
        Page::Plug => &[
            "Join the projector to this computer with its cable, and switch it on.",
            "If the projector shows the same as this screen, press the Windows key and P, and \
             choose Extend.",
            "With no projector here, go on without one: everything works on the practice wall.",
        ],
        Page::Which => &[
            "The display that is not in front of you is the projector.",
            "If the light goes to the wrong one, press Back and pick another.",
        ],
        Page::Glow | Page::NoLight => &[
            "A projector takes up to a minute to warm up.",
            "Look for its lens cap, and for a button called Source or Input.",
            "In a bright room the light is faint. Close the curtains.",
        ],
        Page::Look | Page::Looking | Page::NotSeen | Page::Failed => &[
            "Stand the camera still, a little to the side of the projector, with the whole light \
             in its picture.",
            "Close the curtains. The darker the room, the better it sees.",
            "A phone works as a camera through an app such as Camo, Iriun or DroidCam.",
            "The pictures stay on this computer.",
        ],
        Page::Fit => &[
            "Each round handle is a corner of the light. Drag it to where the wall ends.",
            "On the keyboard, Tab goes to a corner and the arrow keys move it.",
        ],
        Page::Pick | Page::Kept => &[
            "Press a picture, and look at the wall.",
            "It is saved each time you press one. Everything can be changed later.",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_is_said_in_calm_steps() {
        let said = |s| about(Duration::from_secs(s));
        assert_eq!(said(4), "Nearly done.");
        assert_eq!((said(31), said(40)), (said(40), "About 40 seconds.".into()));
        assert_eq!(said(90), "About 2 minutes.");
        assert_eq!(said(121), "About 3 minutes.");
    }

    #[test]
    fn every_page_has_help_in_short_sentences() {
        for page in Page::ALL {
            let tips = tips(page);
            assert!((2..=4).contains(&tips.len()), "{page:?}");
            for tip in tips {
                assert!(tip.split_whitespace().count() <= 25, "{tip}");
            }
        }
    }

    #[test]
    fn kept_page_says_how_to_see_the_show_again_tomorrow() {
        let (mut machine, _) =
            lumap_session::first_light::FirstLight::begin(&["DISPLAY2".to_string()]);
        let file = std::path::PathBuf::from("home/ada/Documents/lumap/Birthday.lumap.toml");
        machine.saved(file);
        let run = Run::new(machine, None, true);
        let words = kept(&run);
        assert_eq!(words.title, "Your wall is alive");
        assert!(words.says.contains("Birthday"), "{}", words.says);
        assert!(words.says.contains("Documents, lumap"), "{}", words.says);
        assert!(words.says.contains("while lumap is open"), "{}", words.says);
        assert!(words.says.contains("tomorrow"), "{}", words.says);
        assert!(words.says.contains("Recent shows"), "{}", words.says);
        assert_eq!(words.main, Some((PLAY_NOW, Asked::Press(Press::Open))));
        assert_eq!(
            words.other,
            Some((CHANGE_THINGS, Asked::Press(Press::Open)))
        );
        assert_eq!(words.extra, Some((PICK_ANOTHER, Asked::Press(Press::Back))));

        let (mut practice_machine, _) = lumap_session::first_light::FirstLight::begin(&[]);
        let _ = practice_machine.press(Press::Practice);
        let unsaved = Run::new(practice_machine, None, true);
        let practice = kept(&unsaved);
        assert_eq!(practice.title, "Your show is ready");
        assert!(
            practice.says.contains("while lumap is open"),
            "{}",
            practice.says
        );
        assert!(practice.says.contains("Recent shows"), "{}", practice.says);
    }
}
