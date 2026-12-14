//! Haptic clips the show keeps: shaped in the clip studio, saved under a name with the show
//! (`[[game.haptic_clips]]`), and offered in the studio's menu after the presets.

use super::{GameConfig, HapticClip};
use serde::{Deserialize, Serialize};

/// The most clips one show keeps.
pub const MAX_SAVED_CLIPS: usize = 32;
/// The longest clip name kept, in characters.
pub const MAX_CLIP_NAME: usize = 40;

/// One haptic clip saved with the show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedClip {
    /// Its name (unique in the show, compared without case).
    pub name: String,
    /// The clip.
    pub clip: HapticClip,
}

/// A clip name as kept: trimmed, at most [`MAX_CLIP_NAME`] characters; `None` when empty.
#[must_use]
pub fn clean_clip_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(MAX_CLIP_NAME).collect();
    let name = name.trim_end().to_string();
    (!name.is_empty()).then_some(name)
}

impl GameConfig {
    /// The clip saved under `name` (any case).
    #[must_use]
    pub fn saved_clip(&self, name: &str) -> Option<&HapticClip> {
        let name = name.trim();
        self.haptic_clips
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
            .map(|c| &c.clip)
    }

    /// Saves `clip` under `name`, replacing a clip of that name (any case). Returns the index
    /// it is kept at; `None` for an empty name, an empty clip, or a show already holding
    /// [`MAX_SAVED_CLIPS`] other clips.
    pub fn save_clip(&mut self, name: &str, clip: HapticClip) -> Option<usize> {
        let name = clean_clip_name(name)?;
        if clip.keys.is_empty() {
            return None;
        }
        if let Some(i) = self
            .haptic_clips
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(&name))
        {
            self.haptic_clips[i] = SavedClip { name, clip };
            return Some(i);
        }
        if self.haptic_clips.len() >= MAX_SAVED_CLIPS {
            return None;
        }
        self.haptic_clips.push(SavedClip { name, clip });
        Some(self.haptic_clips.len() - 1)
    }

    /// Removes the clip saved under `name` (any case). `false` when there was none.
    pub fn remove_clip(&mut self, name: &str) -> bool {
        let before = self.haptic_clips.len();
        let name = name.trim();
        self.haptic_clips
            .retain(|c| !c.name.eq_ignore_ascii_case(name));
        self.haptic_clips.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::haptics::{Ease, HapticKey};

    fn clip(ms: u32) -> HapticClip {
        HapticClip::new(
            vec![
                HapticKey::new(0, 1.0, 0.0, Ease::Step),
                HapticKey::new(ms, 0.0, 1.0, Ease::Linear),
            ],
            0.0,
            1.0,
        )
    }

    #[test]
    fn a_clip_is_saved_by_name_replaced_and_removed() {
        let mut g = GameConfig::default();
        assert!(g.is_empty());
        assert_eq!(g.save_clip("  Door slam ", clip(300)), Some(0));
        assert!(!g.is_empty());
        assert_eq!(g.haptic_clips[0].name, "Door slam");
        assert_eq!(
            g.saved_clip("door SLAM").map(HapticClip::length_ms),
            Some(300)
        );
        // The same name in another case replaces it.
        assert_eq!(g.save_clip("DOOR SLAM", clip(500)), Some(0));
        assert_eq!(g.haptic_clips.len(), 1);
        assert_eq!(
            g.saved_clip("Door slam").map(HapticClip::length_ms),
            Some(500)
        );
        assert_eq!(g.save_clip("Knock", clip(100)), Some(1));
        // No name, or no keys: nothing is saved.
        assert_eq!(g.save_clip("   ", clip(100)), None);
        assert_eq!(
            g.save_clip("Empty", HapticClip::new(Vec::new(), 0.0, 1.0)),
            None
        );
        assert!(g.remove_clip("knock"));
        assert!(!g.remove_clip("knock"));
        assert!(g.saved_clip("Knock").is_none());
    }

    #[test]
    fn names_are_cut_and_a_full_show_takes_no_new_clip() {
        let long = "x".repeat(100);
        assert_eq!(clean_clip_name(&long).map(|n| n.len()), Some(MAX_CLIP_NAME));
        assert_eq!(clean_clip_name(" \t "), None);
        let mut g = GameConfig::default();
        for i in 0..MAX_SAVED_CLIPS {
            assert_eq!(g.save_clip(&format!("Clip {i}"), clip(100)), Some(i));
        }
        assert_eq!(g.save_clip("One more", clip(100)), None);
        // Replacing one still works when full.
        assert_eq!(g.save_clip("clip 3", clip(200)), Some(3));
    }

    #[test]
    fn tilt_steering_is_a_game_parameter() {
        use crate::params::ParamValue;
        let mut g = GameConfig::default();
        assert_eq!(g.param(&["tilt"]), Some(ParamValue::Bool(false)));
        assert_eq!(g.apply(&["tilt"], &ParamValue::Bool(true)), Some(true));
        assert!(g.tilt_steer);
        assert_eq!(g.param(&["tilt"]), Some(ParamValue::Bool(true)));
        assert_eq!(
            g.apply(&["tilt"], &ParamValue::Text("x".into())),
            Some(false)
        );
        let text = toml::to_string(&g).unwrap_or_default();
        assert!(text.contains("tilt_steer = true"), "{text}");
    }

    #[test]
    fn saved_clips_go_with_the_show_file() {
        let mut g = GameConfig::default();
        g.save_clip("Rumble roll", clip(250));
        let text = toml::to_string(&g).unwrap_or_default();
        assert!(text.contains("Rumble roll"), "{text}");
        let back: GameConfig = toml::from_str(&text).unwrap_or_default();
        assert_eq!(back, g);
        // A show from before saved clips reads with none.
        let old: GameConfig = toml::from_str("enabled = true").unwrap_or_default();
        assert!(old.haptic_clips.is_empty());
    }
}
