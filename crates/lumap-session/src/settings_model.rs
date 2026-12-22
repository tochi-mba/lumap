//! Moving settings that hold the Co-Pilot's earlier default model to the current one, once.

use super::{AssistantSettings, Settings};
use std::path::Path;

impl AssistantSettings {
    /// Moves settings that still hold the old default model to the current one, once, and
    /// returns the sentence that tells the person. Any other model is kept, and so is the old
    /// default when it is set again after this has run. Someone who chose the old default by
    /// hand before that cannot be told from someone who never chose, and is moved too.
    pub fn move_old_default_model(&mut self) -> Option<String> {
        use crate::assistant_anthropic::{DEFAULT_MODEL, OLD_DEFAULT_MODEL};
        if std::mem::replace(&mut self.model_default_moved, true) || self.model != OLD_DEFAULT_MODEL
        {
            return None;
        }
        self.model = DEFAULT_MODEL.into();
        Some(format!(
            "The Co-Pilot now uses the newer Claude model {DEFAULT_MODEL} instead of \
             {OLD_DEFAULT_MODEL}."
        ))
    }
}

impl Settings {
    /// Settings just read from `path`, with the old default model moved on. The move
    /// is saved at once so it happens, and is said, only one time.
    pub(super) fn with_current_model(mut settings: Self, path: &Path) -> (Self, Option<String>) {
        let was_looked_at = settings.assistant.model_default_moved;
        let said = settings.assistant.move_old_default_model();
        if !was_looked_at {
            if let Err(e) = settings.save_to(path) {
                log::warn!("cannot save settings to {}: {e}", path.display());
            }
        }
        (settings, said)
    }
}
