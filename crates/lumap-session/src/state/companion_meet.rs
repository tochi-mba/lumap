//! Meeting the companion: the ready-made friends to pick from, the hello that puts one on the
//! wall with no account and no key, and the owner's plain switches for what it may do. A
//! companion met for the first time starts with every one of them off.

use super::companion_tell::{Listener, TellFrom};
use super::notify::with_manners_mut;
use super::Editor;
use lumap_core::companion::manners::CompanionManners;
use lumap_core::companion::{
    AvatarStyle, CompanionCommand, CompanionConfig, CompanionMood, CompanionViewMode,
};

/// Said when the wall is a show's, so nobody can be put on it.
pub const WALL_TAKEN: &str = "A show has the wall. Say hello again when it is over.";
/// Said aloud when the owner lets it talk, so they hear what they chose.
pub const VOICE_SAMPLE: &str = "This is how I sound.";

/// A ready-made character: a name and a face.
#[derive(Debug, PartialEq)]
pub struct Friend {
    /// What it is called, and answers to.
    pub name: &'static str,
    /// How it is drawn.
    pub style: AvatarStyle,
    /// Its colour.
    pub accent: [f32; 4],
    /// What it looks like, in a sentence.
    pub says: &'static str,
}

/// The friends to pick from. The first is what a new show has.
pub const FRIENDS: [Friend; 4] = [
    Friend {
        name: "Nova",
        style: AvatarStyle::Face,
        accent: [0.35, 0.90, 1.0, 1.0],
        says: "A face whose eyes and mouth show its mood.",
    },
    Friend {
        name: "Ember",
        style: AvatarStyle::Orb,
        accent: [1.0, 0.62, 0.25, 1.0],
        says: "A warm glowing ball with eyes.",
    },
    Friend {
        name: "Dot",
        style: AvatarStyle::Minimal,
        accent: [0.80, 0.75, 1.0, 1.0],
        says: "Small and plain: a ring with a dot in it.",
    },
    Friend {
        name: "Pixel",
        style: AvatarStyle::Retro,
        accent: [0.45, 1.0, 0.55, 1.0],
        says: "A face on an old green computer screen.",
    },
];

impl Friend {
    /// The friend `cfg` looks like and is called, or `None` once the person made it their own.
    #[must_use]
    pub fn of(cfg: &CompanionConfig) -> Option<&'static Self> {
        FRIENDS.iter().find(|f| {
            let mut same = cfg.clone();
            f.put_on(&mut same);
            same == *cfg
        })
    }

    /// Gives `cfg` this friend's name and face. What it may do stays as it is.
    fn put_on(&self, cfg: &mut CompanionConfig) {
        cfg.name = self.name.into();
        cfg.avatar_style = self.style;
        cfg.accent = self.accent;
        cfg.avatar_path.clear();
        cfg.avatar_rig = None;
    }
}

/// One thing the owner may let the companion do. Each is a setting that is enforced where the
/// thing happens; the switch only turns that setting on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionMay {
    /// Say its words aloud.
    Talk,
    /// Give a connected AI pictures from the room camera.
    Look,
    /// Change the ambient pieces and their brightness.
    ChangeLight,
}

impl CompanionMay {
    /// Every one, in the order they are shown.
    pub const ALL: [Self; 3] = [Self::Talk, Self::Look, Self::ChangeLight];

    /// Whether `cfg` lets it.
    #[must_use]
    pub const fn on(self, cfg: &CompanionConfig) -> bool {
        match self {
            Self::Talk => cfg.speak_audio,
            Self::Look => cfg.allow_camera_view,
            Self::ChangeLight => cfg.allow_ambient_edits,
        }
    }

    fn set(self, cfg: &mut CompanionConfig, on: bool) {
        match self {
            Self::Talk => cfg.speak_audio = on,
            Self::Look => {
                cfg.allow_camera_view = on;
                if on {
                    cfg.vision.enabled = true;
                    cfg.vision.mode = CompanionViewMode::LiveCamera;
                } else if cfg.vision.mode == CompanionViewMode::LiveCamera {
                    cfg.vision.mode = CompanionViewMode::SimulatedWall;
                }
            }
            Self::ChangeLight => cfg.allow_ambient_edits = on,
        }
    }
}

impl Editor {
    /// Puts the companion on the wall and has it say hello, as `friend` when one was picked,
    /// else as it already is. Meeting it for the first time (a show whose companion nobody has
    /// set up) turns everything in [`CompanionMay`] off; after that the owner's choices stay.
    /// `false`, with the reason on the status line, while a show has the wall.
    pub fn meet_companion(&mut self, friend: Option<&Friend>) -> bool {
        if self.show_mode && !self.wall_can_be_borrowed() {
            self.problem(WALL_TAKEN);
            return false;
        }
        let first = self.project.companion.is_empty();
        self.companion_settings(|c| {
            if first {
                for what in CompanionMay::ALL {
                    what.set(c, false);
                }
            }
            if let Some(friend) = friend {
                friend.put_on(c);
            }
            c.met = true;
            c.enabled = true;
        });
        // Told to go away before, it comes back when it is greeted.
        with_manners_mut(self.session_id, CompanionManners::call_back);
        self.apply_companion_command(CompanionCommand::SetEnabled(true));
        let name = self.project.companion.name.trim();
        let name = if name.is_empty() {
            "your companion"
        } else {
            name
        };
        let hello = if self.companion_has_a_brain() {
            format!("Hello, I am {name}. Ask me anything.")
        } else {
            format!(
                "Hello, I am {name}. I can do small things now, like a timer. I can chat \
                 properly once I have a brain."
            )
        };
        self.push_companion_note(TellFrom::Lumap, &hello);
        self.speak_companion_reply(&hello, Some(CompanionMood::Happy), None);
        true
    }

    /// Whether anything can hold a real conversation for it now: Claude on the owner's key, or
    /// an AI of their own that is listening.
    #[must_use]
    pub fn companion_has_a_brain(&self) -> bool {
        matches!(
            self.companion_listener(),
            Listener::CoPilot | Listener::OutsideAi
        )
    }

    /// The owner's own switch for `what`, pressed in lumap. The camera is a consent, kept as
    /// its other tick boxes are. `false` when nothing changed.
    pub fn let_companion(&mut self, what: CompanionMay, on: bool) -> bool {
        let changed = if what == CompanionMay::Look {
            self.by_consent_control(|e| e.companion_settings(|c| what.set(c, on)))
        } else {
            self.companion_settings(|c| what.set(c, on))
        };
        if changed && on && what == CompanionMay::Talk {
            self.speak_companion_reply(VOICE_SAMPLE, Some(CompanionMood::Happy), None);
        }
        changed
    }
}

#[cfg(test)]
#[path = "companion_meet_tests.rs"]
mod tests;
